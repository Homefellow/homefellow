# homefellow-protocol

[The exact formats](../../docs/formats.md) as code: everything the core and the mailbox must agree on. No
database, no network, no model. Each module is one section of that page.

| Module | Section | Main items |
|---|---|---|
| `value` | 1 | `Value` (text, number, yes/no, null, a group's object), `FullDate`, `Date` (year or day left out; read with `parts`), `WallDateTime`, `EventStart`, `Moment` (UTC, ms), `Length` (`P8W`), `ListWord` |
| `ids` | 2 | `EntryId`, `DeviceId`, `HouseholdId` (random), `RowId` with one made-from constructor per table (`RowId::entity_name`, `event_for`, `todo_about`, `event_change`, `event_source`, `file`, `event_by_rule`, `todo_by_rule`), `plain_name` |
| `line` | 3 | `Line` (table, row, column), `Column`, `DetailsKey` (`filter_size`, `meals:diet`, `free:Shoe size`), the groups `TodoTiming`, `EventTime`, `EventChangeTime`, `EntityLeft`, `GroupKind` |
| `clock` | 5 | `Hlc` (a device's clock: `make`, `receive`), `Clock` (one entry's, text form that sorts), `EffectiveClock` (what's compared: effective time, then the entry's own clock), `clocks_not_rising` |
| `entry` | 6 | `Entry`, `Change`, `Kind`, `Audience`, `NewEntry` (to make one), `Received` / `HeldEntry` (as opened from a bundle) |
| `winner` | 7 | `winner(&[Candidate])` (rank, effective clock, then entry id), `undo_counts(undo, target)` |
| `keys` | 8 | `DeviceSigningKey` / `VerifyingKey` (Ed25519), `SealingSecretKey` / `SealingPublicKey` (X25519), `HouseholdKey`, `KeyRing` (and `KeyRing::file_address`, always from key 1), `SealedHouseholdKey`, `RecoveryCode` (24 words), `Ticket`, `FileAddress` |
| `membership` | 9 | `MemberList` (with `RecoveryPublic`), `Member`, `Signed<T>`, `Start`, `InviteCode`, `WelcomePackage`, `Authorisation`, `Join`, `Remove`, `SetRecovery`, `UseRecovery`, `Admission`, `MemberList::apply` / `catch_up` / `check_same`, and the checks every device runs: `verify_join`, `verify_removal`, `verify_set_recovery` (`MembershipError`) |
| `bundle` | 10 | `Bundle` (`seal`, `seal_all`, `verify`, `open`), `OpenedBundle`, `StampedBundle`, `MAX_BUNDLE_BYTES` |
| `mailbox` | 11 | the `Mailbox` trait, a request type per request, `Authed<R>`, `RequestAuth`, `ClockOffset`, `SealedFile`, `Delivery`, `MailboxError` |
| `hub` | [home-node](../../docs/home-node.md) | a device's signed requests to the home hub (`homefellow/v1/hub-request`) and the hub's sealed answers (`homefellow/v1/hub-response`): `sign_hub_request`, `verify_hub_signature`, `seal_hub_response`, `unseal_hub_response`, the `HubLink` trait |
| `canonical` | 6 | RFC 8785 canonical JSON, used for everything signed or hashed |

## Things to know

- **Text is always composed (NFC).** `Value::text` and `DetailsKey::free` compose what a person typed. Anything
  else that isn't composed is refused: by every parser, and by `Entry::check` (which also checks every value,
  group member, column and details key built by hand), so an entry that passes `check` opens byte for byte the
  same.
- **Whole numbers stay within ±9,007,199,254,740,991,** checked with inclusive bounds the same way in every
  build. Counts read from JSON (versions, numbers in the household's count) are refused beyond that, and nothing
  reachable from untrusted bytes panics: writing canonically, a request's body and every check return errors.
- **A version-1 entry has rank 0.** Any other rank is refused when built or parsed.
- **Every path to an `Entry` runs `Entry::check`,** `serde` included. It runs each group line through its typed
  validator (every member present, none extra, each of the right type, or `null`), refuses an object on any other
  line, refuses a group's member written as a line of its own (`todo` / `due`: only `todo` / `timing` is a line;
  `Line::check`), refuses an add, edit, tick or calendar reading that sets nothing, and refuses a details key that wouldn't
  read back as itself (no add-on is called `free`).
- **Lengths of time** have one unit and a count from 1 to 9,999, the same at construction and parsing.
- **A device's clocks only go up.** `Bundle::seal` refuses entries whose clocks don't rise in number order;
  `OpenedBundle::not_rising_after(last kept clock)` says which received entries to ignore, comparing each with
  the last one kept. `Hlc::receive` counts an entry beyond its stamp plus five minutes as that capped time with
  counter 0, and never moves the time beyond the latest of its own, `now` and the stamp plus five minutes: where
  a full counter would, the clock stops at that time with the counter full. Making an entry with nowhere left to
  go is `Error::ClockExhausted`.
- **Public keys are checked when made.** A low-order X25519 sealing key, which would give a shared secret anyone
  could work out, is refused by `SealingPublicKey::from_bytes` (and so when read from JSON), and sealing refuses
  an all-zero shared secret as a second line. A weak Ed25519 key is refused by `VerifyingKey::from_bytes`. A
  sealed household key must be exactly `SEALED_KEY_BYTES` long with a non-weak ephemeral key
  (`SealedHouseholdKey::check_shape`), checked when read, in removals, in recovery changes and in `apply`.
- **Order never matters in membership.** Two member lists with the same members are equal, and are written out
  in the order of their device ids, each device once. Recovery and welcome-package key sets are checked as sets
  (every number from 1 to the key number, once, any order), comparing lengths before anything else so a claimed
  number never sizes memory.
- **Parse entries with `Entry::from_json`** (or get them from `Bundle::open`): it insists on every field and
  checks the rules inside one entry (`Entry::check`). An entry needing unsupported rules (including 2 through 1000) comes back
  as `Received::Held`, its JSON kept to apply after an update.
- **Secrets don't print.** Secret types have a `Debug` that shows only a public half or nothing, and are zeroed
  on drop. Secret bytes leave only through `to_secret_bytes`, for the device's secure storage.
- **Every signature names what it signs.** The signed bytes are a context line (`homefellow/v1/bundle`,
  `homefellow/v1/remove`, …), a newline, then canonical JSON. A request's signature covers
  `POST\n<path>\n<time>\n<hex nonce>\n<hex SHA-256 of the body>`.
- **A bundle** is JSON: `version`, `household`, `key_number`, `device`, `first`, `last`, `sealed` (base64 of a
  24-byte nonce and the XChaCha20-Poly1305 ciphertext of the entries as a canonical JSON array, with the plain
  part as associated data) and `signature`. The 256 KB limit is on that JSON, as `Bundle::to_bytes` writes it.
- **Derived values** use HKDF-SHA-256 with no salt and one label each: `homefellow/v1/invite/ticket`,
  `…/invite/wrap`, `…/invite/sign`, `…/recovery/key`, `…/recovery/sign`, `…/recovery/ticket`, `…/file/address`.
- **The mailbox orders membership but can't forge it.** An invite code makes a ticket, a wrap key and an invite
  signing key. The adult's signed `Authorisation` names the invite key's public half and the list's version; the
  joining device signs its id, its two public keys and the household with the invite key
  (`InviteCode::sign_keys`). A device recovering signs its keys with the recovery code's signing key
  (`RecoveryCode::sign_keys`), whose public half is on the member list. Every `Joined` change carries the
  `Admission` that proves it, and every device runs `verify_join` against the list as it stood, with the
  mailbox's stamp. Removals and changes of recovery key carry their adult's signature too. The secret invite and
  recovery signing keys are never handed out: only their public halves and the one signature each makes.
- **A device works out the member list itself.** `MemberList::start` makes the first list (the first device is
  trusted as given); `MemberList::apply` checks and applies one numbered change; `MemberList::catch_up` follows
  every change after a list's `as_of`, refusing gaps. A joining device starts from the list in its welcome
  package, catches up, and compares with the mailbox's list (`check_same`, `ListMismatch` if they differ).
  The list keeps `key_changed_at`, the version at which the key last changed, and `verify_join` refuses an
  invite made against an earlier version (`InviteCancelled`). It also keeps `used_invites`, the ticket hashes of
  invites that have let a device in; a second join on one is `InviteUsed`.
- **Recovering is two steps.** `LookupRecovery` (by the recovery ticket's hash, unauthenticated) returns the
  household and the list's version; `UseRecovery` then carries the new device's keys signed with the recovery
  key over the household, that version and the keys. Setting recovery must carry every household key from 1 to
  the list's key number, each once, in any order (`BadKeySet` otherwise).
- **Recovery is anchored by the words.** `SetRecovery::build` takes the recovery code and adds `list` (the
  member list as it stands) and `anchor`: a signature with the recovery signing key, under
  `homefellow/v1/recovery_anchor`, over the household, that list, the recovery key's public halves and the
  sealed keys (in key-number order). `verify_set_recovery` and `apply` check it (`AnchorInvalid`), as well as the
  adult's signature. A device with only the words calls `recover_from_changes(code, household, items)`: it finds
  the latest `RecoverySet` for the key the words make, checks the anchor with that key, starts from the anchored
  list, applies every later item with the ordinary checks, opens the anchored keys and later keys only from
  checked removals sealed to this recovery key, and refuses anything else (`RecoveryError`: `NoRecoveryChange`,
  `AnchorInvalid`, `ChangeRefused`, `CodeReplaced`, `KeyUnreadable`, `KeyMissing`). Nothing before the anchored
  change, a `Started` item included, is trusted.
  What the words alone can't detect: a mailbox that hands over a history cut short, consistently. Old words
  recover the household as it was before their replacement, and a dropped last removal goes unseen if the
  mailbox also reports the shorter history's version at lookup; either leaves the device holding only keys a
  removed device also has. A dropped removal with the honest version reported is caught, because the device's
  own join names that version.
- **A bundle counts** only if its number is after its device joined and before it was removed.
- **The same bundle** under the same numbers is known by `Bundle::fingerprint`, the SHA-256 of its whole wire
  form, signature included (`is_same_bundle` compares two). Sealing the same entries again picks a new nonce and
  makes a different bundle, so a device keeps the bytes it sent until the mailbox confirms them.
- **A join can be asked again.** A repeat with the same ticket and the same keys gets the same `SealedWelcome`
  bytes; a different device on that ticket gets `TicketUsed`.
- **A removal** seals the new key to each remaining device and, when the list has one, to the recovery key. The
  mailbox applies it in one step, including cancelling every waiting invite; the `Removed` change lists the
  cancelled tickets' hashes.

## The `Mailbox` trait

One blocking method per request. An HTTP client and an in-process mailbox both implement it. Each request is a
`POST` of the request's canonical JSON to its `Request::PATH`; all but four are wrapped in `Authed<R>`, whose
`RequestAuth` travels in the headers `Homefellow-Device`, `Homefellow-At`, `Homefellow-Nonce` and
`Homefellow-Signature`. A request is good for five minutes either side of the mailbox's clock, and once (the
mailbox remembers nonces). Outside the window the refusal is `StaleRequest { mailbox_time }`: the client keeps a
`ClockOffset`, `learn`s from the refusal, and signs the retry with `ClockOffset::sign`.

```text
start(&StartRequest)                  -> MemberList        /v1/start          not authenticated
join(&JoinRequest)                    -> JoinResponse      /v1/join           not authenticated
leave_invite(&Authed<LeaveInvite>)    -> Done              /v1/invite
remove_device(&Authed<RemoveRequest>) -> MemberList        /v1/remove
read_members(&Authed<ReadMembers>)    -> MemberList        /v1/members
collect_keys(&Authed<CollectKeys>)    -> CollectedKeys     /v1/keys
send_bundle(&Authed<SendBundle>)      -> Receipt           /v1/send
collect(&Authed<CollectAfter>)        -> Collected         /v1/collect
put_file(&Authed<PutFile>)            -> Done              /v1/file/put
get_file(&Authed<GetFile>)            -> SealedFile        /v1/file/get
set_wake(&Authed<SetWake>)            -> Done              /v1/wake
set_recovery(&Authed<SetRecoveryRequest>) -> Done          /v1/recovery/set
lookup_recovery(&LookupRecovery)      -> RecoveryLookup    /v1/recovery/lookup not authenticated
use_recovery(&UseRecoveryRequest)     -> RecoveryResponse  /v1/recovery/use   not authenticated
```

Every method returns `Result<_, MailboxError>`; refusals (`StaleKey`, `StaleList`, `TicketUsed`, `ChildDevice`,
…) are typed and serialise as `{"error": "stale_key", "current": 2}`. Among them: `NumbersDontCarryOn {
last_stored }` (a gap or overlap in a device's entry numbers, saying the last stored so only what's missing is
sent), `DifferentBundle` (other content under numbers already stored), `TooManyTries { retry_after }` (the
recovery rate limit; not a transport failure), and `UnknownTicket`, which covers an invite never left and one
cancelled by a key change alike. `collect` returns bundles and membership
changes (`Started`, `Joined`, `Removed`, `RecoverySet`) in one numbered order. A file's address is
`KeyRing::file_address`, always made with the household's first key.

## Example: make an entry, seal it into a bundle, open it

```rust
use homefellow_protocol::membership::{Member, MemberList};
use homefellow_protocol::*;

// Sam's phone and the household.
let sam = RowId::random(); // Sam's entity
let phone = DeviceId::random();
let signing = DeviceSigningKey::generate();
let sealing = SealingSecretKey::generate();
let household = HouseholdId::random();
let key = HouseholdKey::generate(1);

// Sam changes the Honda's plate: one save, one entry.
let now = Moment::parse("2026-12-02T19:10:44.031Z")?;
let mut clock = Hlc::default();
let honda = RowId::random();
let plate = Line::plain("vehicle", honda, "plate")?;
let entry = NewEntry::edit(sam, vec![Change::new(plate, "ABC 123")]).finish(phone, 1, &mut clock, now)?;

// Sealed and signed for the mailbox.
let bundle = Bundle::seal(household, &[entry.clone()], &key, phone, &signing)?;

// Jo's phone checks who sent it, then opens it.
let list = MemberList::start(
    household,
    Member {
        device: phone,
        signing_key: signing.verifying_key(),
        sealing_key: sealing.public_key(),
        adult: true,
        joined_at: 1,
        removed_at: None,
    },
);
bundle.verify(&list, None)?;
let ring: KeyRing = [key].into_iter().collect();
assert_eq!(bundle.open(&ring)?.entries, vec![Received::Known(entry)]);
# Ok::<(), homefellow_protocol::Error>(())
```

Tests: `cargo test -p homefellow-protocol` (or `scripts/test.sh` for the workspace). They need no model and no
network.
