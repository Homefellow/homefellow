# ADR 005: Native-first chrome and controls

**Status:** Accepted (2026-12-03)

## Context

Custom controls lost pointer feedback, keyboard focus, screen reader
traits and text scaling. Depending on private view hierarchies also
made system updates risky. The app still needs a recognizable visual
language across devices.

## Decision

1. **Chrome and controls are each platform's own,** themed with the tokens in `assets/design/tokens.json`: navigation
   (tab bar, sidebar, rail, toolbars, inspector, Settings), buttons (`Button` with `.bordered`/`.borderless`,
   roles and tint; Material 3 `Button`/`OutlinedButton`/`FilledIconButton`), lists and forms, fields, switches,
   pickers, menus, sheets, popovers, dialogs, snackbars, search and scroll edges.
2. **Use custom drawing for distinctive content.** Examples include the sun main button (as a style on the native button), the
   paintings and the night discs and veil over them, the to-do check, faces, person rules, stars, the board's panels
   and groups, the motion moments, and iOS's undo note (iOS has no snackbar).
3. Prefer public platform APIs. Record exceptions and check focus,
   input, accessibility and text sizing on the affected platform.
   The [Mac sidebar](006-unified-bento-today.md) is one example.

## Consequences

- Less code to own, and behaviour (focus, accessibility, hover, Dynamic Type, new OS looks) arrives with each release.
- Some screens look a little more like their platform than before (an upright iPad may show the system's tab bar;
  Mac controls dim in a window that isn't in front). That is intended.
- New controls start from the native component and a style; a hand-drawn control needs a reason in review.
