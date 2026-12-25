# Changelog

All notable changes to Homefellow are documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and Semantic Versioning (`VERSION`).

## [Unreleased]

### Added
- Explore the Riveras or start a fictional household in the [browser client](apps/web/README.md). Try phone, tablet, desktop and Family Screen layouts side by side, pause sync and see what changes when the devices reconnect.
- In the native apps, add what you know about a pet, vehicle or appliance and fill in the rest later. Record a service visit and complete its reminders together.
- Ask can propose changes to events, to-dos, chores, lists, household details and contacts. Review or edit a draft, save it and undo it from the chat. Automatic additions are optional on each personal device.
- A choice of Ask models matched to device memory. Builds with local speech support also offer on-device voice conversations.
- Native Mac app, updated setup and Today layouts across phones, tablets and Family Screens, and a shared app picker with room for two favorites.
- Local reminder catch-up, an Android Family Screen home app option, and the Family AI Benchmark tools.
- Shared Rust core (`crates/`): local SQLite store with single commit door, cell-level change log, conflict-free sync, undo with provenance, RFC 5545 recurring calendar, repeating to-dos, shared lists, kids' chores with stars, sealed backups, and on-device Ask agent (`oi-kit` + `llama.cpp`).
- Native iOS & iPadOS app (`apps/ios/`) and Android app (`apps/android/`) sharing `crates/ffi` via UniFFI, including the shared Family Screen layout and Keychain / Android Keystore key custody.
- Cross-platform side-by-side QR pairing over iroh QUIC (`crates/near/`) with self-hostable fallback relay (`services/relay/`).
- Self-hostable blind E2EE mailbox (`services/mailbox/`) and empty-push wake relay (`services/wake/`).
- Unified versioning (`VERSION`, `scripts/bump-version.sh`), zero-network contract checks (`scripts/check-contracts.sh`), tiered test runner (`scripts/test.sh`), and codified release/deploy scripts (`docs/releases.md`).

### Fixed
- Ask waits for clarification when several Household records match. Edits to stale records are checked before saving.
- A personal tablet in Family Screen mode shows only photo collections intended for the shared display.
- Turning a household app off and back on preserves its contents across devices.
