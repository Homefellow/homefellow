# Homefellow in Home Assistant (`services/node/home-assistant/`)

A Home Assistant package for the Homefellow home hub (`homefellow-node`): sensors for today's agenda and the open
to-dos, adding to Groceries from a dashboard, a script or Assist ("add milk to groceries"), and an automation that
reacts to the hub's webhooks. The hub's API and webhooks are described in
[docs/home-node.md](../../../docs/home-node.md).

| File | |
|---|---|
| `homefellow_package.yaml` | The package: `rest` sensors, `rest_command`, a script, an `intent_script`, and a webhook automation. |

Everything specific to a home (the hub's address, the API token, the webhook id) lives in Home Assistant's
`secrets.yaml`, never in the package.

## On the hub

1. Turn the API on and let it add to lists, in `node.toml`:

   ```toml
   [api]
   enabled = true
   bind = "0.0.0.0:7422"        # an address Home Assistant can reach: the LAN or Tailscale

   [writes]
   lists = true                 # only if Home Assistant may add to Groceries
   ```

2. Make a token for Home Assistant, with only what it needs:

   ```sh
   homefellow-node api-token --name home-assistant --scopes read:today,read:todos,write:lists
   ```

   It prints the token once and the `[[api_tokens]]` block to paste into `node.toml` (which keeps only the token's
   salted hash). Restart the hub.

3. For webhooks, add one pointing at Home Assistant, with a secret of its own in a file only the hub can read:

   ```toml
   [[webhooks]]
   name = "home-assistant"
   url = "http://homeassistant.local:8123/api/webhook/<the homefellow_webhook_id from secrets.yaml>"
   secret_file = "/etc/homefellow/home-assistant-webhook.secret"
   events = ["list.item_added", "list.item_ticked", "todo.completed"]
   ```

   The hub signs every delivery (`X-Homefellow-Signature-256: sha256=<HMAC-SHA256 of the body>`). Home Assistant's
   webhook trigger can't check a signature, so for it the webhook id is the shared secret: make it long and random.
   A receiver that can check the signature (Node-RED, n8n, a script) should.

## In Home Assistant

1. Turn on packages in `configuration.yaml`, if they aren't already:

   ```yaml
   homeassistant:
     packages: !include_dir_named packages
   ```

2. Copy `homefellow_package.yaml` to `config/packages/homefellow.yaml`.

3. Add to `secrets.yaml` (the Riveras' hub, as an example; use your hub's address and your token):

   ```yaml
   homefellow_today_url: "http://homefellow-hub.local:7422/api/v1/today"
   homefellow_todos_url: "http://homefellow-hub.local:7422/api/v1/todos"
   homefellow_groceries_url: "http://homefellow-hub.local:7422/api/v1/lists/groceries/items"
   homefellow_api_token: "Bearer hfapi_<the token api-token printed>"
   homefellow_webhook_id: "<a long random string, also in the hub's [[webhooks]] url>"
   ```

   The token is written with `Bearer ` in front: it's the whole `Authorization` header.

4. For Assist, add `config/custom_sentences/en/homefellow.yaml`:

   ```yaml
   language: "en"
   intents:
     HomefellowAddToGroceries:
       data:
         - sentences:
             - "add {item} to [the] groceries"
             - "add {item} to [the] grocery list"
             - "put {item} on [the] grocery list"
   lists:
     item:
       wildcard: true
   ```

5. Restart Home Assistant (or reload the YAML configuration).

## What you get

| Entity | State | Attributes |
|---|---|---|
| `sensor.homefellow_events_today` | events today | `today`, `events` (title, starts, ends, place, calendar, who it's for) |
| `sensor.homefellow_to_dos_today` | to-dos showing today | `todos` (title, who, due, overdue) |
| `sensor.homefellow_chores_left_today` | chores still to do today | `chores` (each child's chores) |
| `sensor.homefellow_agenda` | today's first few events, as one line | |
| `sensor.homefellow_open_to_dos` | open to-dos | `todos` |
| `rest_command.homefellow_add_to_groceries` | | data: `item` |
| `script.homefellow_add_to_groceries` | | field: `item`; says so if the hub refuses |

Anything marked private in Homefellow (a private list or to-do) is never in the API's answers: a dashboard is a
shared screen.

What the hub adds is recorded in the household as made by "Via Home Hub API (home-assistant)", by no person, so
everyone's phones show where it came from. Each request can carry an `Idempotency-Key` header; the same key twice
adds nothing more.

## Checking it by hand

```sh
curl -s -H "Authorization: Bearer $TOKEN" http://homefellow-hub.local:7422/api/v1/today
curl -s -X POST -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"text": "Milk"}' http://homefellow-hub.local:7422/api/v1/lists/groceries/items
```

A `401` is a missing or wrong token; a `403` says which scope the token lacks, or that the hub's own `[writes]`
guardrail is off.
