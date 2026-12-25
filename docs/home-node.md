# The home hub

An always-on computer — a mini PC, a NAS, a Raspberry Pi, a Mac that stays on, Home Assistant — can join the
household as **one more device**. It runs `homefellow-node` (`crates/node`), the same core as every phone, and
does what phones can't while they sleep. The apps call it "Home hub" or "Always-on Homefellow"; this guide is for
the person who sets it up.

Nothing needs it. A household works the same with no hub, and unplugging one loses nothing: every phone keeps
its own copy (see [product.md](product.md), "Phones are enough").

## What it does

| | |
|---|---|
| **Keeps a full copy** | It keeps in step every 15 seconds and fetches every photo and file the household has. |
| **Helps other devices catch up** | A device that joins with no copy, or comes back too far behind, asks for a copy (formats section 16). The hub answers on its next tick, whether or not any phone is awake. |
| **Heals missing photos** | A device that can't find a photo at the mailbox asks for it (formats section 17); the hub stores it again from its own copy. |
| **Backs up** | Every day (or as set), a snapshot: the household's backup file and every photo, all sealed to the recovery code, with a SHA-256 manifest. Old snapshots go by a retention policy; a hook can copy each one off the machine. |
| **Hosts a mailbox (optional)** | The blind mailbox (`crates/mailbox`) in the same process, for a household started on it. |
| **Shows how it's going** | A small console on this computer: keeping up to date, copies and photos it helped with, backups, joining, and each connector below. |
| **Photos from Immich (optional)** | Serves the family's own Immich albums to family screens and phones over the LAN or Tailscale, every answer sealed under the household key, so gigabytes of photos never go near the mailbox. |
| **Away from home (optional)** | Phones away from home reach its photos and Ask over iroh, with no port forwarding and no VPN, at a stable `iroh://` address: the same signed requests and sealed answers as on the LAN. See [Away from home](#away-from-home). |
| **Ask on the hub (optional)** | A phone leaves an Ask question with the hub and picks up the answer later: the household's own model (llama-server, Ollama, a Spark on the LAN) answers it with Ask's lookups while the phone is locked or away. The hub's side, the core's hub client and the FFI commands (`hub_ask_start`, `hub_ask_poll`) are wired across the apps: their Ask screens can leave a question with the hub. See [Ask on the hub](#ask-on-the-hub). |
| **Calendar feeds (optional)** | Reads subscribed `.ics` feeds and CalDAV calendars (school, sports, work) around the clock and writes their events into the household, as a phone does with its own calendars. See [Calendar feeds](#calendar-feeds). |
| **Home Assistant, a REST API, webhooks and MCP (optional)** | A scoped local REST API (today's agenda, lists, to-dos; adding to Groceries by voice), signed webhooks when something happens, and a local MCP server over Ask's lookups. |

Everything optional is off until it's turned on in `node.toml`, and nothing the hub writes into the household is
on until both `[writes]` says so and a grown-up lets it from their phone (see [What it writes](#what-it-writes)).

## What it protects, and what it doesn't

**It is never a grown-up's device.** It joins as the household's always-on home hub (`limits::Role::Node`), with an
invite for a device that isn't a grown-up's (or side by side), and the signed member list every device checks says
`adult: false`. So the hub
can't invite, admit or remove anyone or change the recovery code — not because it chooses not to, but because
no other device or mailbox would accept it. That holds even if the computer is taken over. If an invite turns
out to be a grown-up's, the hub deletes its keys and its copy at once and says so; `run` refuses to start on a
grown-up's device at all.

**It reads the household, like every member.** Every device holds the household key; the hub needs it to keep a
copy, answer copies and back up. Someone in control of the computer could read the household and make changes
that show as the hub's. A grown-up removes it in Settings, then Devices, on their phone: the household gets a new
key with that change, and the hub gets nothing new after it.

**At rest:**

- **The database and the photos are plain files**, as on any computer: `household.sqlite` and
  `household.files/` in the data folder. **Keep the data folder on an encrypted disk** (LUKS, FileVault, an
  encrypted ZFS dataset, BitLocker). This is required, not a suggestion.
- **The device's keys are sealed.** Its signing and sealing keys, the household keys and the tunnel's iroh key
  (`keys/hub-tunnel-key.sealed`) are each sealed with XChaCha20-Poly1305 under a 32-byte **master key** kept apart
  from the data folder (a systemd credential or a Docker secret). A copy of the data folder alone — a disk image, a careless backup of it — doesn't carry
  usable keys. The master key is on the same machine, so this doesn't stop someone who is root on it while it
  runs.
- **Backups are sealed.** Every file in a snapshot opens only with the household's recovery code (the 24 words).
  Its manifest holds random ids, lengths and hashes, never a name or a photo's id. A snapshot can go to a NAS
  or a cloud bucket.
- **The console** listens on this computer only unless told otherwise, and needs its token.
- **Immich's pictures** kept for family screens (`[immich] cache_dir`) are plain files too, on the same
  encrypted disk.

**No one can make a grown-up's phone a hub.** Who's a grown-up's goes by the signed member list first: a device
that member list calls a grown-up's is one, whatever its `device_settings.node` (or `shared`) says. A member
writing `node = true` for a parent's phone changes nothing on it.

**It reads everything.** As the household's hub it reads the whole household, private notes and the address book
included (for backups, copies, lookups and the API), and has no family screen whatever its `family_screen` says.
The REST API and the MCP server still leave private things out (a dashboard, or a model on the LAN, is outside
the household, like a family screen).

**What leaves the hub, and where:**

- **To the household's own devices** (photos, Ask's answers): every answer sealed under the household key, to a
  request signed by a device on the member list (see [The hub's API](#the-hubs-api)), whose question, if it has
  one, came sealed too. Plain LAN HTTP is enough; through the tunnel, a relay carries only QUIC's ciphertext as
  well.
- **To Ask's model** (`[ask] endpoint`): the question, the chat's earlier turns, Ask's guidance (the household's
  name, zone, people and things) and what each lookup finds, in plain JSON. Point it at a model on this computer
  or the LAN, the household's own; an `https://` address elsewhere is the household's choice to trust. Its API key
  goes only to it.
- **To Immich** and **to calendar feeds**: the hub asks; Immich's API key and a feed's password go only to them.
  A feed's address can be a secret itself (a private calendar link): it's never logged or shown.
- **To the REST API's callers and webhooks' receivers**: plain JSON about the household (agenda, lists, to-dos,
  names), to programs you've given a token or an address. Keep the API on the LAN or Tailscale (or behind HTTPS),
  give each program its own token with only the scopes it needs, and use `https://` for a webhook that leaves the
  house. Private lists and private to-dos never show there.

### What it writes

**What it writes is a guardrail, not a lock.** A write needs both of two switches, each off by default:

- **The hub's own `[writes]`** in `node.toml` (`calendars`, `lists`, `todos`): its check against a connector gone
  wrong. The REST API also needs a token allowed that write.
- **A grown-up's say, from their phone** (Settings, then Devices, then the home hub): `device_settings.node_write_lists`,
  `_calendars`, `_todos` and `_home`, kept in the household like any setting, so every device sees them. In turn
  they let it add to lists and tick items; take its own calendar feeds' readings (the calendars the hub sends
  itself, `sent_by` the hub, with their events and occurrences); add to-dos, change them and say they're done; set
  the details of the household's entities (never their name, picture or whether they're gone) and add or change
  notes. The hub's own door refuses what they don't allow. A hub a grown-up's phone says isn't the household's home hub (`node`
  turned off) writes nothing through its API or calendar feeds at all, whatever `[writes]` says: it fails closed
  until a grown-up makes it the home hub again.

Whatever they say, the hub's door never removes anything (an item, a to-do, a note, a calendar, an event, an
entity), never changes devices' settings (its own included), a screen's calendars, a calendar a phone sends (nor
takes one over by writing itself into its `sent_by`), the household's apps, chores, the address book or photo picks,
and takes nothing back (no undo). Anyone in control of the computer could change
`node.toml` and the hub's code, and every member holds the household key, so these protect against mistakes, not
against the host. Whatever the hub writes goes through the household's one door like any phone's and says it came
from the hub's API or a calendar (full provenance). The console and `/api/status` show both switches for each kind
(`connectors.writes`: `calendars`, `lists`, `todos` from `[writes]`; `node`; `household`: what a grown-up allows).

## Setting up

Every command takes `--config <file>`; without it the hub reads `HOMEFELLOW_NODE_CONFIG`, else
`/etc/homefellow/node.toml`.

**1. Make the configuration and a master key.**

```sh
homefellow-node gen-master-key /etc/homefellow/master.key      # root only; keep a copy somewhere safe
homefellow-node init --data-dir /var/lib/homefellow --config /etc/homefellow/node.toml --name "Home hub"
```

`init` writes `node.toml` and prints the **console token** once. Keep it in a password manager; `node.toml`
holds only its salted hash (`homefellow-node ops-token` makes a new one). Lose the master key and the hub's keys
can't be opened: it needs a new invite, and its backups are untouched (they're sealed to the recovery code, not
to the master key).

The hub reads the master key from the file `HOMEFELLOW_NODE_MASTER_KEY_FILE` names (32 raw bytes or 64 hex
characters), or from the systemd credential `master_key`. Without one it refuses to start; `--dev-file-keys`
keeps keys in plain files for a throwaway test hub only.

**2. Join, as a device that isn't a grown-up's.** Any of:

- **An invite link.** On a grown-up's phone: Settings, then Devices, then Invite someone, then **A child's
  device**, then Send a link. Then:

  ```sh
  homefellow-node join --invite "homefellow://join?invite=hf1-…"
  ```

- **Side by side.** `homefellow-node join-near` shows a code in the terminal. On a grown-up's phone: Settings,
  then Devices, then **Add a device side by side**; scan the code, check both show the same six digits, and when
  it asks whose it is, choose **The household's, shared**. The phone then marks it shared, with the family-screen
  layout, as it does for any shared device; the hub is the household's home hub all the same (a hub outranks
  shared) and has no screen to show it on.
- **From the console**, once it runs: paste the invite link, or **Show a code to scan** (ten minutes). This is
  the easy way under systemd, Docker or Home Assistant.

Either way it joins as the household's home hub (`Device::join_as_node`, `join_near_node`), nobody's device, with
no person, writing nothing until a grown-up lets it. A hub that joined with an earlier build (as a device that isn't
a grown-up's, or as the household's, shared) becomes the household's home hub the next time it starts, unless a
grown-up's phone has said it isn't one.

**3. Run it.** `homefellow-node run`, or one of the services below. Only one `homefellow-node` opens a data folder
at a time: `join` and `restore` want the running one stopped; `status` and `backup-now` talk to it.

## `node.toml`

Everything but `data_dir` has a default. Unknown keys are refused. Relative paths are from the file's folder.

| Key | Default | |
|---|---|---|
| `data_dir` | (required) | The database, its files, the sealed keys (`keys/`), `status.json`. On an encrypted disk. |
| `device_name` | `"Home hub"` | What the household sees it called. |
| `sync_interval_secs` | `60` | Time between fallback ticks when all is well. When connected to a remote mailbox that supports live WebSocket watch (`GET /v1/watch`), pokes wake the hub immediately and idle ticks drop to a 10-minute safety net (disabled automatically when the hub hosts an embedded `[mailbox]`). Ticks come at once while there's more to do, and double (to five minutes at most) while the mailbox can't be reached. |
| `[backup] enabled` | `true` | Back up on its own. A backup can always be asked for. |
| `[backup] dir` | `<data_dir>/backups` | Where snapshots go. |
| `[backup] interval_hours` | `24` | Time between backups. The first comes an interval after the newest snapshot, or at once. |
| `[backup] keep_last` | `3` | The newest snapshots always kept. |
| `[backup] keep_daily` / `keep_weekly` / `keep_monthly` | `7` / `4` / `6` | Also the newest of each of this many days, weeks (Monday to Sunday) and months, in UTC. |
| `[backup] post_hook` | none | A program to run after each snapshot, as a list: `["rclone", "copy", "/var/lib/homefellow/backups", "nas:homefellow"]`. No shell; write `["sh", "-c", "…"]` for one. It gets `HOMEFELLOW_BACKUP_SNAPSHOT` and `HOMEFELLOW_BACKUP_DIR`, and is stopped after an hour. |
| `[mailbox] enabled` | `false` | Run the mailbox in this process. |
| `[mailbox] bind` | `127.0.0.1:7421` | Where it listens. |
| `[mailbox] db_path` | `<data_dir>/mailbox.db` | Its database. |
| `[mailbox] limit_ms` | none | Left out: keep each bundle and file until every device has it (and three days more). Set: keep at most this long. |
| `[mailbox] max_household_bytes` | the mailbox's (2 GiB) | The most one household may keep there. |
| `[mailbox] max_households` | `1` | The most households it holds (1 to 10000): the family's own. Starting another on it is refused (the mailbox is full), so nobody else who reaches it can fill the disk. |
| `[ops] enabled` | `true` | Run the console. |
| `[ops] bind` | `127.0.0.1:7420` | Where it listens. A LAN or Tailscale address makes it reachable there; it's plain HTTP. |
| `[ops] token_hash` | from `init` | The console token's salted SHA-256, `sha256:<salt>:<hash>`. |
| `[api] enabled` | `false` | Run the hub's API: photos, Ask on the hub, the REST API, MCP. |
| `[api] bind` | `127.0.0.1:7422` | Where it listens. Family screens and Home Assistant need a LAN or Tailscale address. |
| `[tunnel] enabled` | `false` | Run the tunnel for phones away from home ([Away from home](#away-from-home)). |
| `[tunnel] relay_urls` | `[]` | The relays it's reached through when not directly. Empty: Homefellow's (`https://relay.homefellow.org`). `["none"]`: direct addresses only (the LAN, or a forwarded UDP port). Your own relay: `["https://relay.example"]` (services/relay). |
| `[tunnel] bind` | any free UDP port | The UDP address it listens on: `"0.0.0.0:7423"` for a fixed port. |
| `[tunnel] max_concurrent` | `16` | The most requests answered at once (1 to 256); more wait. |
| `[ask] enabled` | `false` | Take Ask questions ([Ask on the hub](#ask-on-the-hub)). |
| `[ask] endpoint` | `http://127.0.0.1:8080/v1` | The model's OpenAI-compatible address, up to `/v1`. Plain `http://` only on the home network (this computer, a private LAN address, Tailscale's `100.64.0.0/10`, a `.local` name), as Ask on a phone allows; a model anywhere else needs `https://`. |
| `[ask] model` | (required when on) | The model's name as its address knows it. |
| `[ask] api_key_file` | none | A file holding the model's API key, sent as `Authorization: Bearer …`. Never logged. |
| `[ask] max_steps` | `8` | The most model calls one question may take (1 to 16); the last is asked to answer. |
| `[ask] timeout_secs` | `300` | The longest one question may take (10 to 3600). |
| `[ask] job_ttl_secs` | `3600` | How long a question and its answer are kept for the phone that asked (60 to 604800). |
| `[ask] max_jobs` | `64` | The most questions kept at once (1 to 1024). |
| `[ask] workers` | `1` | How many questions are answered at once (1 to 8); the rest wait their turn. |
| `[writes] calendars` / `lists` / `todos` | `false` | What the hub may write into the household: calendar feeds' events; list items and ticks, and to-dos, through the REST API. A grown-up must also let it, from their phone ([What it writes](#what-it-writes)). |
| `[immich] enabled` | `false` | Run the Immich photo bridge. |
| `[immich] base_url` | (required when on) | Immich on the LAN or Tailscale: `http://immich:2283`. |
| `[immich] api_key_file` | (required when on) | A file holding an API key made in Immich (Account settings, then API keys). `api_key` in the file itself works for a test hub, with a warning. |
| `[immich] album_ids` | `[]` | The albums shown, by id. Empty: every album shared with the key's user. |
| `[immich] refresh_interval_secs` | `900` | How often the albums are read again (60 to 86400). |
| `[immich] cache_dir` | `<data_dir>/immich-cache` | Where thumbnails and display-size pictures are kept: a folder of its own. One that is or holds the data folder, or is in or around the keys, the household's files or the backups, is refused. Only the cache's own pictures (`<asset id>.thumb`, `.display`) are ever let go from it. |
| `[immich] cache_max_bytes` | `536870912` (512 MiB) | The most the cache keeps; the pictures used longest ago go first. |
| `[immich] max_original_bytes` | `67108864` (64 MiB) | The largest original fetched for printing. |
| `[immich] allow_library_search` | `false` | Let household phones' photo search reach Immich's whole library (people, year, favourites and words, through Immich's own search), not just the albums shown. Off, search looks only through the albums shown. |
| `[immich.person_map]` | none | Immich person id = the person's id in Homefellow, so a feed says who is in each picture and a search can name them. Someone it doesn't name is linked by name to the one person in Home with the same name (case and spacing aside), when there's just one and the map doesn't link that person already. The console lists Immich's people with these lines ready to paste. |
| `[[calendars]]` | none | One block per feed: `name`, `url`, `kind` (`"ics"` or `"caldav"`), `username` and `password_file` (HTTP Basic, optional), `interval_secs` (`900`), `horizon_days` (`90`), `past_days` (`7`). |
| `[[api_tokens]]` | none | One block per token: `name`, `hash` (from `api-token`), `scopes`. |
| `[[webhooks]]` | none | One block per webhook: `name`, `url`, `secret_file`, `events`. |

## The console

`http://127.0.0.1:7420/` in a browser asks for a user name (anything) and a password (the token). The page
shows the household, whether it's up to date, the copies and photos it has helped other devices with, the photos
it keeps, the backups (with **Back up now** and a download of each backup file), and, before it has joined, the
ways to join. It reloads itself; it runs no script.

| Request | Token | Answer |
|---|---|---|
| `GET /healthz` | no | `200 ok` while the process is up. |
| `GET /api/status` | yes | The health as JSON: state, household, device, position, last sync, consecutive errors, copies answered, files healed, files held and missing, backups. |
| `POST /api/backup-now` | yes | Asks for a backup now. `202`. |
| `POST /api/join` | yes | Joins with an invite: form field `invite`, or JSON `{"invite": "…"}`. |
| `POST /api/pair` | yes | Shows a code to scan on the page for ten minutes. |
| `GET /api/backups/<snapshot>/household.hfbackup` | yes | That snapshot's backup file. |
| `GET /` | yes | The page. |

Programs send `Authorization: Bearer <token>`. A change asked from another website is refused, even when the
browser has the password. With connectors on, the page and `/api/status` also show Immich's albums, how many
pictures are kept and sent, whether phones search the whole library and how many searches were answered, the people
Immich knows by name with who each is in Home and how they were linked (by `[immich.person_map]` or by name), and
the `[immich.person_map]` lines to pin each link or fill one in, ready to paste (with Home's people no one in Immich
is linked to yet, by id), each calendar feed's last read and event count (and whether it waits for a grown-up to
let the hub write calendars), the latest webhook deliveries, the API's address, request counts and each token's name
and scopes, what the hub may write (`[writes]`, and what a grown-up allows), the tunnel's `iroh://` address and
request counts (**Away from home**), and Ask's model and counts of questions asked, answered, failed and waiting.
Never a token, a key, a password, a feed's address, a question or an answer.

## The hub's API

With `[api] enabled = true` the hub serves a second small HTTP server at `[api] bind`, separate from the console
(which can stay on this computer only):

| Request | Who may ask | Answer |
|---|---|---|
| `GET /healthz` | anyone | `200 ok`. |
| `GET /api/v1/photos/…` | a device of the household, its request signed (people and search: not a family screen) | Photos, people and search, sealed. See [Photos from Immich](#photos-from-immich). |
| `POST /api/v1/ask/jobs`, `GET /api/v1/ask/jobs[/<id>]` | a device of the household, its request signed and its question sealed | Questions and answers, sealed. See [Ask on the hub](#ask-on-the-hub). |
| `GET /api/v1/today`, `/home`, `/lists`, `/todos`, `/contacts` | a token allowed `read:…` | JSON. See [The REST API](#the-rest-api). |
| `POST /api/v1/lists/…`, `POST /api/v1/todos…` | a token allowed `write:…`, with `[writes]` on and a grown-up letting the hub write it | JSON. |
| `POST /mcp` | a token allowed `read:mcp` | MCP. See [The MCP server](#the-mcp-server). |

**Tokens** are made with `homefellow-node api-token --name home-assistant --scopes read:today,read:todos,write:lists`,
which prints the token once and the block for `node.toml`:

```toml
[[api_tokens]]
name = "home-assistant"
hash = "sha256:…"
scopes = ["read:today", "read:todos", "write:lists"]
```

The file keeps only the token's salted SHA-256 (under a context of its own, so a console token's hash never works
as an API token's). The scopes are `read:today`, `read:home`, `read:lists`, `read:todos`, `read:contacts`,
`read:mcp`, `write:lists` and `write:todos`. Programs send `Authorization: Bearer hfapi_…`. A missing or wrong
token is `401`; a token without the scope, a write `[writes]` doesn't allow, or one no grown-up has let the hub make,
is `403` saying what to change.

## Photos from Immich

The hub reads the albums named in `[immich] album_ids` (or every album shared with the key's user) from the
family's Immich every `refresh_interval_secs`, keeps a list of their pictures (videos are left out), fetches the
newest thumbnails ahead of time, and keeps thumbnails and display-size pictures in its cache once asked for. A
print-size original is fetched from Immich each time it's asked for and never kept. Only pictures in the albums
shown can be asked for, whatever else the API key can reach — unless `allow_library_search` is on, when a picture
a search gave lately can be fetched too (below). Immich's API key goes only to Immich (`x-api-key`) and is never
logged; if Immich can't be reached, the hub keeps serving what it has and the console says why.

| Request | Sealed answer |
|---|---|
| `GET /api/v1/photos/albums` | `{"albums": [{"id", "name", "asset_count", "feed_url"}]}` |
| `GET /api/v1/photos/feed?album=<id>` | `{"album", "assets": [{"asset_id", "source_ref": "immich:<id>", "taken_at", "width", "height", "entity_ids", "album_ids", "is_favorite", "thumb_url", "display_url", "original_url"}]}`, newest first (every album's without `album`). `entity_ids` are the household's people in it, through `[immich.person_map]` or by name (see People below). |
| `GET /api/v1/photos/asset/<id>?size=thumb\|display\|original` | The picture (`thumb` is Immich's thumbnail, `display` its preview, `original` the original). |
| `GET /api/v1/photos/people` | `{"people": [{"id", "name", "entity_id", "is_favorite"}], "library_search_enabled"}`: the people Immich knows by name (never the hidden or unnamed), those linked to someone in Home first, then in Immich's order. `name` is Home's when linked, else Immich's; `entity_id` is the person in Home, or null. With `allow_library_search` off, only those in the albums shown. |
| `GET /api/v1/photos/search?people=<id>,<id>&year=<YYYY>&favorites=true&query=<words>&album=<id>&page=<n>&limit=<n>` | `{"assets": [...], "page", "has_more", "library_search_enabled"}`, each picture as the feed gives it. Every part may be left out. |

`is_favorite` is whether the picture is one of Immich's favourites.

**People.** On each read of the albums the hub also reads the people Immich knows
(`GET /api/people?withHidden=false`, page by page; a plain list, from an older Immich, reads too), leaving out the
hidden and the unnamed, and links each to someone in Home: the one `[immich.person_map]` names, else the one person
in Home with the same name, when Home has just one of that name and the map doesn't already link them to someone
in Immich. A feed's and a search's `entity_ids` come from these links. If the people can't be read (an Immich API
key without `person.read`, say), the albums are still shown, with the people read last time, and the console says
why.

**Search.** `people` names people who are all in each picture (at most ten), each by Immich's id or by the id in
Home of someone linked to an Immich person; someone in Home linked to no one in Immich is in no picture. `year` is
four digits, 1900 to 2999; `favorites=true`, only Immich's favourites; `query`, words of at most 120 characters;
`album`, one album; `page` from 1 (default 1); `limit` 1 to 100 (default 60; a number outside that is taken as the
nearest). A search that isn't one is `400` saying why.

- With `allow_library_search` off (the default) the hub looks through the albums shown, in memory, and never asks
  Immich: `query` looks through the albums' names and the dates taken, `album` must be one shown (another is
  `404`), and pictures come newest first.
- On, it asks Immich's whole library: `POST /api/search/smart` with words, otherwise `POST /api/search/metadata`
  (newest first), each with `type: "IMAGE"`, not trashed or archived, and the people (`personIds`), the year
  (`takenAfter`, `takenBefore`), `isFavorite`, the album (`albumIds`, and an album shown is held to the pictures the
  hub knows are in it), `page` and `size`. `has_more` is Immich's `nextPage`. Videos and pictures Immich keeps out
  of its timeline (archived, hidden, locked) are never given. Each picture a search gives is remembered, the newest
  5,000 given or fetched, so its thumbnail, display-size picture and original can be fetched afterwards; a picture
  no search gave is `404`, as one outside the albums always is. Someone in Home linked to more than one person in
  Immich is searched for by the one Immich lists first.

**Family screens** see the albums, their feeds and their pictures, nothing more: `people` and `search` are `403`,
and a picture only a phone's search gave is `404` to them.

**Signed requests.** Each request carries the mailbox's four headers — `Homefellow-Device` (the device's id),
`Homefellow-At` (when it signed, as a UTC moment), `Homefellow-Nonce` (16 random bytes, hex) and
`Homefellow-Signature` (base64) — and is signed with the device's Ed25519 key as a mailbox request is, but under
the context `homefellow/v1/hub-request` and with the hub's own device id inside:

```text
homefellow/v1/hub-request
<method>
<path and query, exactly as sent>
<the hub's device id>
<at>
<nonce, hex>
<SHA-256 of the body, hex>
```

(lines joined by `\n`). So a request signed for the mailbox never passes here, nor one signed for another hub.
A request with a body (an Ask question) has it **sealed** first and is signed over the sealed bytes: the body is the
household key's number (4 bytes, big-endian), a 24-byte nonce, then XChaCha20-Poly1305 ciphertext under a key made
with HKDF-SHA-256 (no salt) from that household key (the newest the device holds) and the label
`homefellow/v1/hub-request-body`, of the body's own content type, a newline and its bytes; associated data
`homefellow/v1/hub-request-body\n<hub id>\n<device id>\n<method>\n<path and query>`. It's sent with the content
type `application/vnd.homefellow.hub-sealed`. A body that doesn't open is `400`; one under a key the hub doesn't
hold yet, `503`.
The hub checks the device against the household's signed member list (it must belong now), the signature with
the key the list has for it, the time within five minutes of its own clock either way, and that it hasn't seen
the nonce from that device within the window. Missing, malformed, wrongly signed, stale or replayed requests get
`401` (a stale one with the hub's time in `Homefellow-Hub-Time`, to correct by); a device that isn't one of the
household's, or was removed, gets `403`. Nonces are remembered in memory, the same for the API and the tunnel (a
request seen on the LAN can't be made again through the tunnel), so a request replayed within five minutes of the
hub restarting is answered again — but only with an answer sealed for the original request, which nobody without
the household key can open.

**Sealed answers.** A successful answer is `200` with content type `application/vnd.homefellow.hub-sealed` and a
`Homefellow-Key` header naming the household key it's sealed under (the newest the hub holds). The body is a
24-byte nonce then XChaCha20-Poly1305 ciphertext, under a key made with HKDF-SHA-256 (no salt) from that
household key and the label `homefellow/v1/hub-response` — the same shape as a sealed file. What's sealed is the
answer's own content type, a newline, then its bytes. The associated data is

```text
homefellow/v1/hub-response
<hub id>
<device id>
<method>
<path and query>
<the request's nonce, hex>
```

so an answer opens only as the answer to the request it was made for, from that hub. When a grown-up removes a
device the hub refuses it at once (`403`), and the household moves to a new key with that change: what the hub
seals from then on doesn't open for the removed device even if it saw it on the network. No certificates are
needed on the LAN for any of this. A refusal is a short plain message that says nothing about the household.

**One wire format, one client.** The signing and sealing above, and the tunnel's framing and addresses, live in
`homefellow_protocol::hub`, used by both the hub (`homefellow_node::hub_auth`, which re-exports `sign_hub_request`
and `unseal_hub_response`) and every device that asks it, so the two can't drift. A phone asks through the core:
`Device::hub_photo_albums`, `hub_photo_feed`, `hub_photo_asset`, `hub_photo_people`, `hub_photo_search`,
`hub_ask_start` and `hub_ask_poll`
(`crates/core/src/device/hub.rs`), over the `HubLink` the app gives it (`homefellow_mailbox_client::HubClient`:
HTTP for `http://` and `https://` addresses, the tunnel for `iroh://` ones), and the apps through the FFI's commands
of the same names ([FFI](ffi.md#home-hub)) — no crypto in Swift or Kotlin. The core signs by the mailbox's
clock as the device knows it, signs again once at `Homefellow-Hub-Time` when the hub finds it stale, and opens the
answer under the household key `Homefellow-Key` names: one the device doesn't hold yet (the household moved on and
it hasn't caught up) is `MissingKey` until it syncs. A photo fetched as a thumbnail is ready to be picked into a
collection as an `immich:<asset id>` pick, the thumbnail its proof.

## Away from home

With `[tunnel] enabled = true` the hub also listens on [iroh](https://iroh.computer): a phone away from home (on
mobile data, at a friend's) reaches its photos and Ask with no port forwarding, no VPN and no certificates. The
phone dials the hub's own key — directly when it can (on the LAN, or once iroh has punched through the two
networks), otherwise through a relay that passes on QUIC's ciphertext and can read nothing. The relay is
Homefellow's own unless `[tunnel] relay_urls` names another (the same relay side by side uses; `services/relay`
runs one of your own). Homefellow's relay limits each client's rate and its own monthly transfer, so a household
whose phones often fetch print-size originals through it, rather than directly, is better off with its own.

**The hub's address** is `iroh://<endpoint id>`: the tunnel key's public half, 64 hex digits. The key is made the
first time the tunnel starts and kept sealed with the hub's other keys (`keys/hub-tunnel-key.sealed`), so the
address stays the same across restarts and upgrades; it changes only in a new data folder. `homefellow-node status`
(running or not) and the console's **Away from home** show it, with `?relay=<url>` when the relay isn't
Homefellow's (`?relay=none` for direct addresses only). While it runs they also show the address with this run's
direct addresses as hints (`&addr=192.0.2.20:7423`, quicker on the same network; they change with the network).
A grown-up gives the phone the address as they would an `http://` one.

```text
iroh://<endpoint id, 64 hex>[?relay=<https://…>|none][&addr=<ip:port>]…
```

**What goes through it.** Only what household devices sign for: `/api/v1/photos/…` (people and search too) and
`/api/v1/ask/jobs…`.
Never the console, `/healthz`, the token REST API or the MCP server (`404`, as if not there). Each request is
exactly the signed request a phone sends over HTTP, checked by the same code against the member list, the clock and
the same nonce memory, and answered with the same sealed answer; a removed phone is refused the same way (`403`).
At most `max_concurrent` requests are answered at once and 64 connections kept; more wait or are refused.

**On the wire** (ALPN `homefellow/hub/1`), each request is one bidirectional QUIC stream. The phone sends the
head's length (4 bytes, big-endian), the head as JSON — `{"method", "target", "headers": [[name, value], …]}`, the
four signed headers and a content type with a body — the body's length (4 bytes, big-endian) and the body, then
finishes its side. The hub sends the answer's head length (4 bytes), its head as JSON — `{"status", "headers"}`, the
content type and `Homefellow-Key` or `Homefellow-Hub-Time` as over HTTP — the body's length (8 bytes, big-endian)
and the body (sealed), then finishes. A head is at most 16 KiB with at most 32 headers, a request body 64 KiB, an
answer 256 MiB; anything larger is refused before it's read, and a request must arrive whole within ten seconds. The
phone dials with an iroh key made for that run of the app only, never tied to the household's keys.

## Ask on the hub

With `[ask] enabled = true` (and `[api]` or `[tunnel]` on to reach it) a phone can leave a question with the hub and
pick up the answer later, so it's answered by the household's own model even while the phone is locked, asleep or
away. The model is any OpenAI-compatible chat-completions address: `llama-server`, Ollama
(`http://127.0.0.1:11434/v1`), vLLM, a Spark on the LAN.

**What's ready.** The hub's side (below), the core's hub client (`Device::hub_ask_start`, `hub_ask_poll`) and the
FFI commands the apps call ([ffi.md](ffi.md), "Home hub") are in place and tested end to end, and the apps' Ask
screens use them to ask the home hub.

**How it answers.** Exactly as Ask on a phone does with a model at an address: the same guidance (the household's
name, today, zone, people and things, the asking phone's person named as the one asking), the chat's earlier turns
the phone sends, and every one of Ask's lookups (`address_book`, `whats_on`, `entity_page`, `search`, …) as a
function tool, made from the core's own list (`homefellow_core::ask::hub`). Each tool the model calls runs as that
lookup against the hub's copy of the household, with its small, capped answer handed back. Code never reads the
question nor changes a word of the answer; its hard limits are `[ask] max_steps` model calls (the last asked to
answer with no more lookups), three lookups a call and six a question (beyond them the model is told to answer from
what it has), and `timeout_secs` in all.

| Request | Sealed answer |
|---|---|
| `POST /api/v1/ask/jobs`, its body sealed: `{"question", "today"?, "history"?: [{"question", "answer"}]}` | `202` and the question as the hub holds it: `{"job_id", "status": "running", "tools_used": [], "created_at"}` |
| `GET /api/v1/ask/jobs/<id>` | `{"job_id", "status", "answer", "tools_used", "error_code", "error", "created_at", "finished_at"}`: `status` is `running`, `done` (with `answer`, word for word, and `tools_used`, each lookup run in the order first run) or `failed` (with `error_code`: `ask_unreachable`, `ask_model_failed`, `ask_too_slow` or `ask_core`, and `error` in words) |
| `GET /api/v1/ask/jobs` | `{"jobs": [...]}`: this phone's questions still kept, newest first |

`question` is 1 to 2000 characters; `today` the phone's today (`YYYY-MM-DD`; the household's today on the hub when
left out); `history` at most six earlier turns of at most 2000 characters each.

**Privacy.** A question is bound to the phone that signed it: only that phone sees it or its answer. Any other
device of the household asking after its id, and anyone after one let go, is told `404`, the same as for an id that
never was. A family screen can't ask (`403`), as on the screen itself. Questions wait their turn for one of
`workers` model calls, at most four at once from one phone (`429`) and `max_jobs` kept in all: when that many are
kept, the one answered (or failed) longest ago is let go to make room, and a new question is refused (`429`) only
when every one kept is still waiting or being answered. Each is let go, answer and all, `job_ttl_secs` after it
was asked, and none survive a restart. Questions and answers are never logged nor shown on the console. The
question travels sealed under the household key (above), the answer sealed back; only the model at `[ask]
endpoint` sees them in plain text, so keep it the household's own.

## Calendar feeds

Each `[[calendars]]` block is a feed the hub reads around the clock — a school's or a sports club's `.ics`
subscription, or a CalDAV calendar (its `url` is the calendar's own collection address) — and, with
`[writes] calendars = true`, writes into the household as a phone does with the calendars on it: a calendar named
as the block's `name`, from **Home hub**, kept up to date by the hub, once a grown-up has let the hub write
calendars from their phone (until then each feed says it's waiting for a grown-up). Phones see its events like any
other calendar's.

```toml
[writes]
calendars = true

[[calendars]]
name = "School"
url = "https://school.example/calendar.ics"     # for a webcal:// link, write https://

[[calendars]]
name = "Soccer club"
url = "https://dav.example/calendars/riveras/soccer/"
kind = "caldav"
username = "riveras"
password_file = "/etc/homefellow/soccer-caldav.password"
```

- **Reading.** An `.ics` feed is fetched whole (up to 8 MiB), asking with `If-None-Match` / `If-Modified-Since`
  so an unchanged feed answers `304`. A CalDAV calendar is asked with a `REPORT` (`calendar-query`, `Depth: 1`)
  for the events touching the days read, and the calendar text inside each answer is read. A `username` and
  `password_file` are sent as HTTP Basic (use `https://`); a feed with a password is never followed to another
  address (a redirect is said as "the feed moved").
- **The days read** run from `past_days` before today to `horizon_days` after, in the household's zone, and move
  on each day.
- **What's understood** (RFC 5545): folded lines, escaped text, all-day events, times in UTC, in a named zone
  (the zone database's names, Windows names as Outlook writes them, and Mozilla-style paths), or floating (taken
  in the household's zone), `DURATION`, place, notes, `STATUS:CANCELLED`, and repeats: the rule (`RRULE`) is kept
  as it is, as a phone's reading keeps it, with `EXDATE`s as skipped occurrences and `RECURRENCE-ID` changes as
  moved or changed ones. The hub works the rule out itself (daily, weekly by day, monthly and yearly, with
  interval, count and until) only to know which repeating events touch the days read.
- **Bounded work.** Working out one reading is bounded as a whole, not only rule by rule: every event and every
  period of every repeat rule in a feed takes from one budget (20 million days looked at, well under a second of a
  core; a feed of thousands of everyday repeating events takes a small part of it). A feed that needs more — tens
  of thousands of rules each looking back centuries — is refused with nothing changed, and its console line says
  so; it's tried again at its next interval. Stopping the hub stops a feed being read or worked out at once (a
  fetch under way still finishes within its timeout).
- **Completeness.** Only a complete UTF-8 calendar or a complete DAV multistatus can report missing events.
  Each CalDAV resource needs a distinct address, a successful property status and readable event data.
  A partial HTTP response, unclosed component, unreadable time, unsupported extra dates, missing start,
  excess occurrences or other incomplete conversion leaves the previous appointments in place. The console
  shows a read error. An empty calendar or a successful report with no resources can mark an appointment
  gone within the days read. This changes its status in Homefellow and leaves the provider untouched.
- **Writing.** The hub can read up to 50,000 events across the feed. It checks every part before writing,
  with up to 5,000 events and 20,000 exceptions per part. An event stays with its exceptions. If one event
  has more than 200 exceptions, the hub withholds the whole reading. It checks the household's permission
  again when it writes and commits all parts together. Only the last part can report missing appointments.
  An interruption rolls the local import back. The next successful poll can take it from the beginning.
  An unchanged reading makes no entries. If another device already sends a calendar with the same name,
  the hub writes nothing and the console asks for another name.
- **With `[writes] calendars = false`** feeds are still read and their event counts shown, and nothing is
  written.
- **Privacy.** A feed's address (a private calendar link is a secret in itself), user name and password are never
  logged or shown; errors say what to do without them.

## The REST API

Small JSON answers for Home Assistant and scripts, each needing a token with its scope. Reads answer `503` until
the hub has joined. **Nothing private is ever in an answer or written to** — private lists and private to-dos
are left out, as on a family screen — since a dashboard is a shared surface.

| Request | Scope | Answer |
|---|---|---|
| `GET /api/v1/today` | `read:today` | `{"today", "zone", "counts": {"events", "todos", "chores_left"}, "events", "todos", "chores"}`: today's agenda in the household's zone (a busy-only calendar's events say only "Busy"), the to-dos showing today, and each child's chores. |
| `GET /api/v1/home` | `read:home` | The people, animals, vehicles, appliances and providers, with counts. |
| `GET /api/v1/lists` | `read:lists` | Every list with what's to get and what's ticked, and who added each item. |
| `GET /api/v1/todos` | `read:todos` | Every open to-do with when it's due (or the week of), whether it's overdue, who and what it's about. |
| `GET /api/v1/contacts` | `read:contacts` | The address book's households. |
| `POST /api/v1/lists/{list}/items` | `write:lists` | Adds `{"text": "milk"}` or `{"items": ["milk", "eggs"]}`; `201` with the items' ids. Something already to get is left as it is; something ticked comes back. |
| `POST /api/v1/lists/{list}/items/{item}/tick` | `write:lists` | Ticks it; `{"ticked": false}` puts it back. |
| `POST /api/v1/todos` | `write:todos` | Adds `{"title", "note"?, "due"?: "YYYY-MM-DD"}`; `201` with its id. |
| `POST /api/v1/todos/{id}/done` | `write:todos` | Marks it done today or on `"on": "YYYY-MM-DD"`. The optional `"by"` credits a person by name or id. Omitted credit stays unknown. The same tick again the same day saves nothing. |

`{list}` is `groceries`, a list's id, or its name in any case (Groceries is made the first time something is
added to it); `{item}` is an item's id or its words. Every write also needs `[writes] lists` or `[writes] todos`
and a grown-up letting the hub write lists or to-dos from their phone, runs on the hub's own device through the
household's one door, and shows in the household as **Via Home Hub API (<token name>)** with no person.
The device checks membership, the household's grant, the task's visibility and the named person again when it
records a completion. A task made private while waiting is unavailable even on a retry. The hub's door never
makes or renames lists, removes items or removes to-dos.

Completing a repeating to-do before its appointment clears the link and counts the next interval from the
completion. The event stays on the calendar. On another device the person who recorded a phone completion
can Undo that entry to restore both the previous round and its booking. A hub completion belongs to the
automation, even if Sam gets credit. Sam's Undo cannot reverse it.

To correct a hub completion on a personal device, open the repeating to-do and choose **Not done after all**.
This takes back the latest completion. To restore the booking, reopen the to-do, choose **Not booked yet**
(or **Book an appointment**) and select the original event. These are two separate edits. The picker offers
eligible events from today onward within the due week. An event outside that window may be unavailable to
re-link. Reopen a changed sheet and review the latest round before correcting it.

Use an `Idempotency-Key` header of up to 128 bytes for each intended write. Retry with the same token,
key, operation and normalized arguments. The hub remembers the resolved IDs and arguments as a digest
and keeps the effective completion day with the local save. Retrying after midnight reports the original
day. After someone takes a tick back, a retry leaves it corrected and reports `changed: false` and
`already_done: false`.

A missing or private target returns `404`. Disallowed writes return `403` and invalid arguments return
`422`. Reusing a key with different arguments, another operation or a replacement token of the same name
returns `409`. Older records that contain only a save token also return `409` because the original request
cannot be verified. Check the household before deliberately making another change. A timeout returns
`503` and says whether the operation may have started. Retrying the same keyed request is safe either way.

## The MCP server

`POST /mcp` speaks MCP (JSON-RPC 2.0, answered as one JSON object per request) for a model running on the LAN,
with a token allowed `read:mcp`: `initialize` (protocol versions 2025-06-18, 2025-03-26 and 2024-11-05),
`ping`, `tools/list`, `tools/call`, and notifications (taken with `202`). Its tools are Ask's read-only lookups —
`entity_page`, `whats_on`, `todos`, `last_done`, `search`, `history`, `address_book`, and any added later — made
from the core's own list of them, and each call runs the same lookup Ask does, with its small, capped answer from
the household's shared tables (never what one device keeps to itself). Nothing can be changed through it.

- **`address_book` needs `read:contacts` too**, as `GET /api/v1/contacts` does: a token allowed `read:mcp` alone is
  neither shown it (`tools/list`, `initialize`'s instructions) nor may call it (`tools/call` answers `-32602`
  saying the token isn't allowed `read:contacts`).
- **Nothing private is in an answer**, whatever the token: the MCP client is outside the household, so the lookups
  run as on a family screen (`Store::lookup_without_private`) — no private to-do, no private note and no private
  list, as the REST API leaves them out. Ask on the hub, for the household's own signed devices, still looks
  everywhere a phone's Ask does.

## Webhooks

Each `[[webhooks]]` block names an address and the events it wants. The choices are `list.item_added`,
`list.item_ticked`, `chore.ticked`, `todo.added`, `todo.completed` and `contact.changed`. The hub tracks its
place in this device's log with keyed identifiers for each subscription. Only an unchanged name, URL,
secret and event can pick up where it left off. A new subscription starts at the end of the first complete
sync. This also applies after starting with the subscription removed, or upgrading from a hub that kept only
a log position. The records stay in the household. The receiver gets no catch-up notifications in those
cases. The hub waits for sync to finish before queuing events. If more than 500 entries arrive together,
it skips that batch and logs a count.

A joined hub checks the entry, the current item and its parent before queuing and again immediately
before each request. Undo, removal, a missing lookup, a changed payload or a disabled app cancels the
delivery. Turning an app back on does not release older events. A list or to-do with **any private
history** stays out of webhooks, including after it becomes shared again. An old item can still contain
the words someone entered in private. A new shared list or to-do can send events.

The in-memory queue holds a local position, a delivery identifier, routing information and a signature.
The sender rebuilds the body from current records and sends it only if it still matches the original
signature. Closing the hub drops pending retries. The checks reflect changes already received by this
hub. They cannot recall a request already sent.

A receiver gets a JSON `POST` like this one.

```json
{"event": "list.item_added", "delivery": "<id>", "household": "The Riveras", "at": "2026-11-28T09:41:00.000Z",
 "entry": "<log id>", "by": {"id": "…", "name": "Sam"}, "actor": null,
 "data": {"list": {"id": "…", "name": "Groceries"}, "item": {"id": "…", "text": "Dog treats"}}}
```

The headers include `X-Homefellow-Event`, `X-Homefellow-Delivery` (the same id) and
`X-Homefellow-Signature-256: sha256=<hex>`, the HMAC-SHA256 of the body under the secret in `secret_file`.
A receiver checks the signature against the raw body before trusting it. A `2xx` answer completes the delivery.
Other answers allow up to three retries, after 1, 4 and 16 seconds. The sender never follows redirects.
The console shows recent deliveries and omits the address and secret. Webhooks leave the hub in plain JSON.
Keep the receiver on the LAN or use `https://`.

## Home Assistant

`services/node/home-assistant/` is a package for Home Assistant: sensors for today's agenda, to-dos and chores and
the open to-dos, a `rest_command` and script to add to Groceries, an Assist intent ("add milk to groceries"), and
an automation for the hub's webhooks. Its README says how to set up both sides; the hub's address, token and
webhook id live in Home Assistant's `secrets.yaml`. Home Assistant's webhook trigger can't check a signature, so
there the webhook id is the shared secret: make it long and random. (The Home Assistant add-on in
`services/node/home-assistant-addon/` runs the hub itself; the package works with a hub run either way.)

## Backups

```text
<backup dir>/2026-11-28T030000.000Z/
    household.hfbackup        the household, sealed to the recovery code (the same file as the apps' backups)
    files/000001.sealed       each photo and file with its id, sealed to the recovery code
    manifest.json             format, when, the household's and the hub's ids, position, and each file's
                              length and SHA-256
```

Each snapshot starts in a staging folder. Unconfirmed entries, gaps, an outstanding copy or
a change of membership during export leave earlier generations in place. The hub checks the
file bytes, household, maker and recovery key before renaming the folder. The manifest, status
and console report separately how many photos and other files the hub could not include.
The scheduled loop retries failed exports within an hour. Retention protects a verified
snapshot per household, preferring a complete set of files and the highest confirmed position.
If no snapshot verifies, the hub leaves that household's files in place. A household with no recovery code yet gets no snapshot: the console and the log say "Backups need a
recovery code", and the hub carries on.

```sh
homefellow-node backup-now                       # through the running hub, or directly when it isn't running
homefellow-node verify-backup <snapshot folder>  # every file's length and SHA-256; needs no recovery code
homefellow-node restore --snapshot <snapshot folder> [--words-file <file>]   # the 24 words on standard input otherwise
```

`restore` runs on a hub that belongs to the household: it loads the backup file (a union, so an older backup
changes nothing a fuller copy holds), then opens each photo with the words, checks it's the file it names, and
puts back those that aren't there. The hub then stores them again for any device that asks.

**After losing everything** (every phone and the hub): recover the household on a new phone with the 24 words;
set up a hub again and join it; `homefellow-node restore` the newest snapshot onto it. A backup loads only while
the device that made it still belongs, so restore **before** removing the old hub in Settings, then Devices.

## The mailbox in the hub

With `[mailbox] enabled = true`, the hub also runs the blind mailbox: the same code as the hosted one, with its
SQLite storage. It holds only sealed bundles and files, and self-hosted it keeps everything until every device
has it rather than for at most 30 days. It holds one household — the family's own — unless `[mailbox]
max_households` says more: anyone who can reach it trying to start another is refused, so it can't be used to
fill the hub's disk.

**It serves households started on it.** A household uses the mailbox it was started on, and moving a household
from one mailbox to another isn't possible yet. To use it, start the household on the hub's address — phones must
reach it, so put HTTPS in front (a reverse proxy, or Tailscale's HTTPS) and give the phones that address. The hub
itself joins through the same address, like any device.

## Running it

### systemd

`services/node/homefellow-node.service` runs it as a user made for it (`DynamicUser=yes`), with its data in
`/var/lib/homefellow`, the master key handed over as the credential `master_key` (`LoadCredential=`), and the
system read-only to it (`ProtectSystem=strict`, `PrivateTmp=yes`, and the rest).

```sh
install -m 0755 homefellow-node /usr/local/bin/
install -d -m 0755 /etc/homefellow
homefellow-node gen-master-key /etc/homefellow/master.key
homefellow-node init --data-dir /var/lib/homefellow --config /etc/homefellow/node.toml
chmod 0644 /etc/homefellow/node.toml
install -m 0644 services/node/homefellow-node.service /etc/systemd/system/
systemctl daemon-reload && systemctl enable --now homefellow-node
```

Then join from the console. `homefellow-node status` and `homefellow-node backup-now` work as root while it runs;
other commands refuse a data folder that belongs to another user, so the database's files never change owner. For
a vault on another disk, set `[backup] dir` and add it to `ReadWritePaths=`.

### Docker

`services/node/Dockerfile` builds the binary and runs it as an unprivileged user with `/data` as a volume;
`services/node/docker-compose.yml` adds the master key as a Docker secret, a read-only root filesystem, no
capabilities, and the console on `127.0.0.1:7420`.

```sh
cd services/node
head -c 32 /dev/urandom > master.key && chmod 600 master.key
docker compose run --rm homefellow-node init --data-dir /data --ops-bind 0.0.0.0:7420 --mailbox-bind 0.0.0.0:7421
docker compose up -d
```

Inside the container the console listens on all addresses; the port mapping keeps it to this computer. Joining
side by side from a bridged container goes through the relay; `network_mode: host` gives the direct path on the
same network.

### macOS

`services/node/org.homefellow.node.plist` is a LaunchAgent: put the data folder under
`~/Library/Application Support` (FileVault keeps it encrypted), the master key elsewhere, replace `YOU` in the
file, and `launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/org.homefellow.node.plist`. It's started again
if it stops on its own, and not after it's asked to stop.

### Home Assistant

`services/node/home-assistant-addon/` is a local add-on. Build the binary for the machine's architecture, copy it
into that folder as `homefellow-node`, copy the folder into Home Assistant's `/addons`, and install it from the
add-on store's Local add-ons. The first start makes a master key in the add-on's private storage and `node.toml`
in its config folder (the File editor opens it), and prints the console token in the add-on's log.

**The console stays inside the add-on** (`127.0.0.1:7420`) unless the add-on's `expose_console_lan` option is on
(off by default). Turn it on to join the household or check on the hub from another computer
(`http://<home-assistant>:7420/`, the token is its password), then off again. The add-on sets `[ops] bind` from
the option at every start, so change the option rather than that line.

**The hub runs as its own user, never root.** The add-on starts as root only to make the master key and
`node.toml` the first time and to make the hub's data folder, master key and `node.toml` belong to the user
`homefellow` (uid and gid 10001; a folder from an older add-on is handed over at its first start); then it drops to
that user with no capabilities (`setpriv`, no new privileges). For a vault on Home Assistant's share, set
`[backup] dir = "/share/homefellow-backups"`: the add-on makes a folder `[backup] dir` names under `/share` the
hub's too. Anything else the hub writes outside its data folder must be writable by uid 10001.

Home Assistant OS doesn't encrypt its disk, and the add-on's master key sits on the same disk as its data, so
there the keys are only as safe as the machine and Home Assistant's own (encrypted) backups.

## Commands

| Command | |
|---|---|
| `init --data-dir <dir> [--config <file>] [--name <name>] [--master-key-out <file>] [--ops-bind <addr>] [--mailbox-bind <addr>] [--force]` | Writes `node.toml`, prints the console token once. |
| `gen-master-key <file>` | A new random master key, readable only by you. Never writes over a file. |
| `ops-token` | A new console token and the `token_hash` line for it. |
| `api-token --name <name> --scopes <scope,…>` | A new API token, shown once, and its `[[api_tokens]]` block. |
| `join --invite <link or code> [--name <name>]` | Joins with an invite for a device that isn't a grown-up's. |
| `join-near [--name <name>] [--relay <url\|none>] [--wait-mins <n>]` | Joins side by side. |
| `run` | Runs the hub until SIGTERM or Ctrl-C (a second one stops it at once). |
| `status [--json] [--if-running]` | The health: the running hub's, or what the data folder holds, with the tunnel's `iroh://` address when `[tunnel]` is on and Ask's counts. `--if-running` never opens the household (for health checks). |
| `backup-now` | A snapshot now. |
| `verify-backup <folder>` | Checks a snapshot. |
| `restore --snapshot <folder> [--words-file <file>]` | Restores a snapshot with the recovery words. |

Commands that open the household take `--dev-file-keys`. The exit status is 0 on success, 1 on failure, and 2
for a command line that isn't one.
