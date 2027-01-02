# Homefellow task runner — thin delegates to canonical scripts (nothing here is required to use the repo).
# Run `just --list` to see available tasks.

set shell := ["bash", "-euo", "pipefail", "-c"]

# Show available recipes
default:
    @just --list

# Explain the CI jobs and focused examples for current edits
focus:
    scripts/test.sh focus

# Run the first local checks again after edits
watch:
    scripts/test.sh verify --watch

# Rust development checks and guards
dev:
    scripts/test.sh dev

# Broader local checks with optional tools. See scripts/test.sh --help for skips.
full:
    scripts/test.sh full

# Exercise three disposable clients, optionally including a hub and scripted Ask
household tier="quick":
    scripts/test-household.sh "{{tier}}"

# Check the browser client against the current Rust core
browser:
    scripts/test.sh browser

# Fast zero-network contract checks
contracts:
    scripts/check-contracts.sh

# Check Rust formatting across all 5 Cargo workspaces
fmt-check:
    cargo fmt --all --check
    cargo fmt --manifest-path services/mailbox/Cargo.toml --check
    cargo fmt --manifest-path apps/web/Cargo.toml --check
    cargo fmt --manifest-path services/wake/Cargo.toml --check
    cargo fmt --manifest-path services/relay/check/Cargo.toml --check

# Format all 5 Cargo workspaces in place
fmt:
    cargo fmt --all
    cargo fmt --manifest-path services/mailbox/Cargo.toml
    cargo fmt --manifest-path apps/web/Cargo.toml
    cargo fmt --manifest-path services/wake/Cargo.toml
    cargo fmt --manifest-path services/relay/check/Cargo.toml

# Run Clippy (-D warnings) across workspace, ask-agent, and standalone services
clippy:
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked -p homefellow-core -p homefellow-ffi --features homefellow-ffi/ask-agent --all-targets -- -D warnings
    cargo clippy --locked --manifest-path services/mailbox/Cargo.toml --all-targets -- -D warnings
    cargo clippy --locked --manifest-path services/wake/Cargo.toml --all-targets -- -D warnings
    cargo clippy --locked --manifest-path services/relay/check/Cargo.toml --all-targets -- -D warnings

# Run cargo-deny across all 5 Cargo workspaces
deny:
    cargo deny --locked check
    cargo deny --locked --manifest-path services/mailbox/Cargo.toml --config deny.toml check
    cargo deny --locked --manifest-path apps/web/Cargo.toml --config deny.toml check
    cargo deny --locked --manifest-path services/wake/Cargo.toml --config deny.toml check
    cargo deny --locked --manifest-path services/relay/check/Cargo.toml --config deny.toml check

# Lint all tracked shell scripts
shellcheck:
    git ls-files -z '*.sh' | xargs -0 shellcheck -S warning

# Fast lint gate (contracts, fmt, shellcheck, cargo-deny, relay config)
check: contracts fmt-check shellcheck deny relay-check

# Android: rebuild native Rust .so libraries & Kotlin UniFFI bindings
android-core:
    apps/android/scripts/build-core.sh

# Android JVM tests with current UniFFI bindings
android-test:
    scripts/test.sh android

# Android: build & verify Release APK (pass extra args e.g. --dry-run, --bundle)
android-release *ARGS:
    apps/android/release-app.sh {{ARGS}}

# iOS: build simulator app on macOS (pass --debug-only for fast loop)
ios-sim *ARGS:
    apps/ios/build.sh {{ARGS}}

# iOS: build or publish device release via build Mac (e.g. `just ios-release build https://mailbox.homefellow.org`)
ios-release *ARGS:
    apps/ios/scripts/release.sh {{ARGS}}

# Relay: verify systemd, journald, and transfer budget config locally
relay-check:
    services/relay/check-config.sh

# Mailbox Worker: run local wrangler dev integration suite
mailbox-check:
    services/mailbox/check.sh

# Wake Worker: run local wrangler dev integration suite
wake-check:
    services/wake/check.sh

# Deploy Mailbox Worker (e.g. `just deploy-mailbox --env staging --dry-run`)
deploy-mailbox *ARGS:
    services/mailbox/deploy.sh {{ARGS}}

# Deploy Wake Relay Worker (e.g. `just deploy-wake --env staging --dry-run`)
deploy-wake *ARGS:
    services/wake/deploy.sh {{ARGS}}

# Synchronize version across VERSION, all 5 Cargo manifests, iOS, Android, and lockfiles
bump-version VERSION *ARGS:
    scripts/bump-version.sh {{ARGS}} {{VERSION}}

# Pre-release readiness gate (clean tree, contracts, changelog, full checks, tag instructions)
release-preflight *ARGS:
    scripts/release-preflight.sh {{ARGS}}

# Check local preview prerequisites
doctor profile="browser":
    @python3 -IB scripts/local.py doctor {{quote(profile)}}

# Serve the Riveras, run the household exercise or build a native Dev client
up profile="browser":
    @python3 -IB scripts/local.py up {{quote(profile)}}

# Stop only this checkout's local preview
down:
    @python3 -IB scripts/local.py down
