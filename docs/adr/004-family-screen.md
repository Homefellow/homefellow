# ADR 004: The Shared Family Screen (iPadOS & Android Tablets)

**Status:** Accepted (layout & navigation chrome evolved by [ADR 006](006-unified-bento-today.md); privacy boundary, PIN, resting photo frame, and weather rules remain active)

## Context

Families want a shared kitchen or wall display — showing Today, the Week calendar, Kids' Chores with stars, and
Shared Lists — without buying proprietary single-purpose hardware or subscribing to a cloud calendar service.

An existing iPad or budget Android tablet can serve as a Family Screen using the exact same Homefellow app and
Rust core as a phone, with a layout designed to be readable from across a kitchen.

## Decision

1. **One app, two layouts — governed by device role and settings.**
   - **Personal tablet.** The layout adapts to width and text size.
   - **Family Screen mode:** Enabled on any personal tablet via device settings, and always active on a device
     joined with role `shared` ("The household's, shared", with no single person attached).
   - **Privacy boundary in the core (`crates/core`):** Whenever a device is `shared` or has `family_screen` turned
     on, private to-dos, private notes, and private lists are filtered out at the core layer, `screen_calendar`
     visibility overrides apply (`off` hides the calendar; `busy_only` strips titles, places, and notes), and
     personal inspection/Ask commands are refused (`not_on_a_screen`).
   - **App choices.** A household can disable an app without erasing its
     records. Individual screens can hide more. See [app registration](../clients.md#built-in-household-apps).

2. **Readability.** A kitchen display needs to work from across a room.
   [ADR 006](006-unified-bento-today.md) supersedes the original fixed
   dimensions and separate layout. The [Family Screen commands](../../crates/commands/src/family_screen.rs)
   still control the data and actions available to the board.

3. **Grown-up PIN, configurable wall event editing, and short undo handled by the core.**
   - Sensitive screen actions (taking back a child's star, marking a reward given, and editing/removing events)
     require a 4-digit grown-up code verified by the core (`check_screen_code`, stored as a salted hash, with backoff
     after 5 wrong attempts).
   - Adding and changing Homefellow-owned events directly on the Family Screen is configurable per screen via
     `device_settings.events_edit` (`off` view-only for households with toddlers, `code` default requiring the
     4-digit PIN, or `anyone` allowing anyone to add events freely while edits/removals still require the PIN).
   - Quick accidental taps on a shared screen (chore ticks, list items, and newly added events) can be reversed via
     `undo_on_screen` (5 s UI window inside the core's 10 s allowance) without needing the grown-up code.

4. **Resting display.** The screen can dim at night and show the house
   paintings or selected pictures while resting. Local frame photos stay on
   the device. A shared collection or hub album has its own access checks.
   Weather is optional. A configured native client uses coarse town
   coordinates for forecasts.

## Consequences

The shared layout can reuse the app’s controls without exposing a personal
session. Check [shared actions](../../apps/web/tests/wall.spec.ts), access
changes, accidental taps and resting behavior on the affected platforms.
A browser test cannot measure power use or certify a tablet or picture frame.
