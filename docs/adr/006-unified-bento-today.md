# ADR 006 · One Today board across personal and shared screens

**Accepted for the board and adaptive layout.** This replaces the fixed
layout in [ADR 004](004-family-screen.md). Its privacy and code checks remain.

## Context

Separate Today implementations drifted. A feature such as a person filter
or an inline forecast could work on the kitchen tablet and be missing
on the phone. Fixed columns also left gaps when a family disabled an app
or changed the text size. A glance at the next appointment should work
on a wall display and in a narrow window.

## Decision

The [core board](../../crates/core/src/today_board.rs) resolves presets,
enabled cards, order, sizes and styles for a device. Changing the available
width changes how cards fit. It leaves the saved order alone. The default
depends on the household. A newly available card should not silently
rearrange a custom board.

Each native mobile client shares its card views between personal Today
and Family Screen. The [shared projection](../../crates/commands/src/family_screen.rs)
filters records and actions before rendering. A shared display never
needs a personal controller or a personal Ask session to fill its cards.

Wide layouts leave room for a list beside the selected item. The Mac
sidebar can shrink to a rail so navigation remains visible. This is a
deliberate exception to the preference for system navigation in
[ADR 005](005-native-first-chrome.md). On smaller displays the same
selection can open on its own page.

Setup saves a draft locally. A device joining an existing household uses
that household’s choices. First-week suggestions are device preferences,
so an example task cannot turn into a real shared commitment.

## Consequences

The core tests exercise family and minimal defaults, disabled apps,
duplicate cards and invalid variants. Check [Today](../app.md#8-today),
[setup](../architecture.md#setup-and-device-layouts) and
[shared screen interactions](../../apps/web/tests/wall.spec.ts) at
different widths and text sizes. Calendar visibility and permission
changes still need independent checks on each device.
