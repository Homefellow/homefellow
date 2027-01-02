#!/usr/bin/env bash
# Tiered local test runner for Homefellow. No model downloads or cloud credentials. The browser build may fetch wasi-libc on first use.
#
#   scripts/test.sh focus    Explain affected PR jobs and available edit checks
#   scripts/test.sh verify   Run focused edit checks once or as files change
#   scripts/test.sh [dev]    Rust development checks and guards (default)
#   scripts/test.sh full     Broader Rust checks and available tools (see --help for skips)
#   scripts/test.sh android  Kotlin bindings and Android JVM tests (no Android native library build)
#   scripts/test.sh growth   Release-optimized calendar, backlog and recovery checks
#   scripts/test.sh browser  Browser build and WASI checks (see apps/web/README.md for setup)
#   scripts/test.sh --help   Show usage and what each tier runs
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/test.sh [focus|verify|dev|full|android|browser|growth|--help]

Tiers (default: dev):
  focus [--base COMMIT | --path FILE ...] [--run CHECK]
        Explain PR selection and show edit checks. Dry run unless --run names a suggested check.

  verify [--base COMMIT] [--plan | --watch | --status] [--path FILE ...] [--ios-runner PATH]
        Run local edit checks in a trusted checkout. Use --plan for JSON without execution.
        Use --status to check the current watcher. --watch rechecks on edits.
        An explicit external iOS helper can sync tracked changes.

  dev   Rust development checks and guards:
          - cargo test --locked --workspace --exclude homefellow-sim --exclude homefellow-near --quiet
          - cargo test --locked -p homefellow-core --features agent --lib ask:: --quiet
          - cargo check --locked -p homefellow-ffi --no-default-features --quiet
          - cargo check --locked -p homefellow-mailbox --no-default-features --quiet
          - scripts/check-contracts.sh

  full [--require-all]  Broader local check (browser and installed clients run separately):
          - --require-all fails on missing tools and verifies all 620 history seeds.
          - Workspace tests including sim and near with the Ask agent (rustls)
          - Ask FFI without an agent, feature checks and contract checks
          - Standalone mailbox check (requires rustup target add wasm32-unknown-unknown)
          - cargo fmt --check across all 5 Cargo workspaces
          - cargo clippy --locked --workspace --all-targets -- -D warnings (+ ask-agent & service crates)
          - Unit tests for standalone mailbox and wake services
          - cargo test --locked -p homefellow-ffi --no-default-features --test open_versions --quiet
          - cargo check --locked -p homefellow-ffi --no-default-features --features ask-local --quiet
          - shellcheck -S warning on all tracked *.sh scripts (when shellcheck is installed)
          - cargo deny --locked check across all 5 Cargo workspaces (when cargo-deny is installed)
          - services/relay/check-config.sh (on Linux with systemd-analyze)
          - apps/android/gradlew :app:testDebugUnitTest (when Java and ANDROID_HOME or ~/Android/Sdk are available)
          - Swift screen inventory (when Node is installed)

  growth  Time the multi-year calendar, foreground saves during sync and offline backup restore.
          - Runs seven named tests in release mode. Requires no model or external endpoint.
          - HF_GROWTH_TASKS selects the foreground workload (100, 3300 or 20000, default 3300).

  android [--tests CLASS.METHOD]
           Generate Kotlin bindings from the host Rust library and run the JVM tests.
           Requires Java and the Android SDK. No Android native toolchain is needed.

  browser  Browser client (requires Node, npm ci in apps/web, WASI and wasm-bindgen, see apps/web/README.md):
          - TypeScript, Prettier, Rust formatting and Clippy for both WebAssembly targets
          - Locked browser build and offline core integration tests
          - Install Chromium and WebKit and run (cd apps/web && npm run test:smoke) separately
          - For all standard UI specs run (cd apps/web && npm test)

Environment:
  CARGO_TARGET_DIR   Preserved if set by the caller.
  TMPDIR             Preserved if set; otherwise uses tmpfs (/dev/shm) on Linux for faster SQLite tests.
EOF
}

tier="${1:-dev}"
case "$tier" in
    verify)
        shift
        exec python3 -IBu "$(dirname "$0")/../tools/verification/verify.py" "$@"
        ;;
    focus)
        shift
        exec python3 -IB "$(dirname "$0")/contracts/focus.py" "$@"
        ;;
    dev|full|android|browser|growth) ;;
    -h|--help|help)
        usage
        exit 0
        ;;
    *)
        echo "unknown tier: $tier" >&2
        echo "run 'scripts/test.sh --help' for usage." >&2
        exit 64
        ;;
esac

require_all=0
android_options=(-PskipCore)
if [[ "$tier" = full && "$#" = 2 && "$2" = --require-all ]]; then
    require_all=1
elif [[ "$tier" = android && "$#" = 3 && "$2" = --tests && "$3" =~ ^[[:alnum:]_.]+$ ]]; then
    android_options+=(--rerun --tests "$3")
elif [ "$#" -gt 1 ]; then
    echo "unexpected extra arguments: ${*:2}" >&2
    exit 64
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
export PATH="$HOME/.cargo/bin:$PATH"
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    export CARGO_TARGET_DIR
fi

# Put SQLite test temp files on tmpfs (/dev/shm) when available so commits don't wait on disk fsync.
created_tmp=""
if [ -z "${TMPDIR:-}" ] && [ -d /dev/shm ] && [ -w /dev/shm ]; then
    created_tmp="$(mktemp -d /dev/shm/homefellow-test.XXXXXX)"
    export TMPDIR="$created_tmp"
    trap 'rm -rf "$created_tmp"' EXIT
fi

started="$(date +%s)"
step() { printf '==> %s\n' "$*"; }

growth_case() {
    local name="$1"
    shift
    step "$name"
    # Cargo succeeds on an empty filter. Require the individual result.
    cargo test --locked --release "$@" "$name" -- --ignored --exact --nocapture --format=pretty --color=never |
        awk '{ print } /^test result: ok\. 1 passed; 0 failed; 0 ignored;/ { seen=1 } END { exit !seen }'
}

run_growth() {
    growth_case tests::calendar_size::six_thousand_events_over_four_years -p homefellow-core --lib
    growth_case tests::calendar_size::three_thousand_events_read_and_read_again -p homefellow-core --lib
    growth_case tests::screens::a_year_of_the_agenda_for_a_busy_household -p homefellow-core --lib
    growth_case complete::earlier_events_keep_all_appointments_from_ics -p homefellow-node --test calendars
    growth_case complete::earlier_events_keep_all_appointments_from_caldav -p homefellow-node --test calendars
    growth_case exchange::foreground_during_catchup -p homefellow-ffi --test keychain
    growth_case tests::handle::growth::reader_replacement_and_recovery_over_time -p homefellow-ffi --lib
}

run_dev_checks() {
    if [ "$tier" = full ]; then
        step "cargo test (Ask FFI without the agent)"
        cargo test --locked -p homefellow-ffi --lib --quiet ask::
    else
        step "cargo test (core workspace, excluding sim and near)"
        cargo test --locked --workspace --exclude homefellow-sim --exclude homefellow-near --quiet
        step "cargo test (homefellow-core Ask agent unit tests)"
        cargo test --locked -p homefellow-core --features agent --lib ask:: --quiet
    fi

    step "cargo check (homefellow-ffi without file-keys)"
    cargo check --locked -p homefellow-ffi --no-default-features --quiet

    step "cargo check (homefellow-mailbox without default features)"
    cargo check --locked -p homefellow-mailbox --no-default-features --quiet

    step "contract checks"
    scripts/check-contracts.sh

}

run_android() {
    local sdk="${ANDROID_HOME:-$HOME/Android/Sdk}"
    local target="${CARGO_TARGET_DIR:-$root/target}"
    local bindings="$root/apps/android/app/build/generated/uniffi"
    # JVM tests compile the Kotlin API without loading any Android library. Use
    # the host's UniFFI metadata with the same key-store boundary as the APK.
    step "Android JVM bindings (host Rust library)"
    cargo build --locked --no-default-features -p homefellow-ffi --features bindgen \
        --target-dir "$target" --lib --bin uniffi-bindgen
    "$target/debug/uniffi-bindgen" generate --library "$target/debug/libhomefellow_ffi.a" \
        --language kotlin --out-dir "$bindings" --no-format
    step "Android JVM unit tests"
    (cd "$root/apps/android" && ANDROID_HOME="$sdk" ./gradlew :app:testDebugUnitTest "${android_options[@]}")
}

# A release rehearsal needs the complete local set. A normal full run
# continues to report tools unavailable on this developer's platform.
unavailable() {
    if [ "$require_all" -eq 1 ]; then
        echo "Required check unavailable: $1" >&2
        exit 1
    fi
    step "$1"
}

require_inputs() {
    local key
    for key in FROM RUNS STEPS DEVICES HOMEFELLOW_SEED HOMEFELLOW_ROUGH_RUNS HOMEFELLOW_SYNC_RANDOM_RUNS \
               HOMEFELLOW_SIM_MAILBOX HF_GROCERY_CASES HF_GROCERY_TRACE; do
        if [ -n "${!key+x}" ]; then
            echo "Full history coverage requires the default inputs. Unset $key." >&2
            exit 1
        fi
    done
    for key in shellcheck cargo-deny systemd-analyze java node npm; do
        command -v "$key" >/dev/null || unavailable "$key"
    done
    [ -d "${ANDROID_HOME:-$HOME/Android/Sdk}" ] || unavailable "Android SDK"
}

large_host() {
    [ "$(nproc 2>/dev/null || getconf _NPROCESSORS_ONLN || echo 1)" -ge 16 ]
}

run_workspace() (
    local tests=(cargo test --locked --workspace --features homefellow-ffi/ask-agent --quiet)
    local verification=(python3 -IB scripts/contracts/histories.py)
    if [ "$require_all" -eq 1 ]; then
        if [ -z "${HF_HISTORY_RECEIPTS:-}" ]; then
            HF_HISTORY_RECEIPTS="$(mktemp -d)"
            trap 'rm -rf -- "$HF_HISTORY_RECEIPTS"' EXIT
        else
            # An old receipt must never fill a hole in this run.
            mkdir -- "$HF_HISTORY_RECEIPTS"
        fi
        HF_HISTORY_RECEIPTS="$(cd "$HF_HISTORY_RECEIPTS" && pwd)"
        export HF_HISTORY_RECEIPTS
    fi

    if [ "$require_all" -eq 0 ] && [[ -n "${RUNS:-}" || -n "${HF_HISTORY_PARTS:-}" ]]; then
        # Respect explicit partition counts and single-seed replays.
        "${tests[@]}"
    elif large_host; then
        # The four histories contend in one process. Start them separately and
        # give the 300-seed mailbox case the largest share of 16 workers.
        local job pid status=0 pids=() skip=()
        for job in 4:review_q1::p10_ 3:review_q2::p_plain_ 3:review_q2::p_members_ 6:review_q2::p_a_misbehaving_; do
            HF_HISTORY_PARTS="${job%%:*}" "${tests[@]}" --test all "${job#*:}" &
            pids+=("$!")
            skip+=(--skip "${job#*:}")
        done
        "${tests[@]}" -- "${skip[@]}" || status=$?
        for pid in "${pids[@]}"; do
            wait "$pid" || status=$?
        done
        if [ "$status" -ne 0 ]; then return "$status"; fi
        verification+=(--balanced)
    else
        HF_HISTORY_PARTS=2 "${tests[@]}"
    fi
    if [ "$require_all" -eq 1 ]; then
        "${verification[@]}" "$HF_HISTORY_RECEIPTS"
    fi
)

run_full() (
    if [ "$require_all" -eq 1 ]; then require_inputs; fi
    # Reuse compilation, but require fresh JVM outcomes even without source edits.
    android_options+=(--rerun)
    step "cargo test (full workspace with Ask agent)"
    if large_host && [ -d "${CARGO_TARGET_DIR:-$root/target}/debug/deps" ]; then
        # Cargo serializes builds in the same target. Once built, the simulation
        # can run alongside the other checks. Keep the two transcripts separate.
        local log workspace checks status=0
        log="$(mktemp)"
        trap 'rm -f -- "$log"' EXIT
        step "running feature, contract and client checks in parallel"
        run_workspace &
        workspace=$!
        run_full_checks >"$log" 2>&1 &
        checks=$!
        wait "$workspace" || status=$?
        wait "$checks" || status=$?
        cat "$log"
        return "$status"
    fi
    run_workspace
    run_full_checks
)

run_full_checks() {
    run_dev_checks

    step "cargo check (standalone mailbox for WebAssembly)"
    cargo check --locked -p homefellow-mailbox --no-default-features --target wasm32-unknown-unknown

    step "cargo fmt (all 5 Cargo workspaces)"
    cargo fmt --all --check
    cargo fmt --manifest-path services/mailbox/Cargo.toml --check
    cargo fmt --manifest-path apps/web/Cargo.toml --check
    cargo fmt --manifest-path services/wake/Cargo.toml --check
    cargo fmt --manifest-path services/relay/check/Cargo.toml --check

    step "cargo clippy (workspace + ask-agent + standalone service crates)"
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked -p homefellow-core -p homefellow-ffi --features homefellow-ffi/ask-agent --all-targets -- -D warnings
    cargo clippy --locked --manifest-path services/mailbox/Cargo.toml --all-targets -- -D warnings
    cargo clippy --locked --manifest-path services/wake/Cargo.toml --all-targets -- -D warnings
    cargo clippy --locked --manifest-path services/relay/check/Cargo.toml --all-targets -- -D warnings

    step "cargo test (standalone service unit tests)"
    cargo test --locked --manifest-path services/mailbox/Cargo.toml --lib --quiet
    cargo test --locked --manifest-path services/wake/Cargo.toml --lib --quiet

    step "refuse unsupported household rules without simulator controls"
    cargo test --locked -p homefellow-ffi --no-default-features --test open_versions --quiet

    step "cargo check (homefellow-ffi with ask-local, no file-keys)"
    cargo check --locked -p homefellow-ffi --no-default-features --features ask-local --quiet

    if command -v shellcheck >/dev/null 2>&1; then
        step "shellcheck (all tracked *.sh scripts)"
        git ls-files -z '*.sh' | xargs -0 shellcheck -S warning
    else
        unavailable "shellcheck (skipped: shellcheck not installed)"
    fi

    if command -v cargo-deny >/dev/null 2>&1; then
        step "cargo deny (all 5 Cargo workspaces)"
        cargo deny --locked check
        cargo deny --locked --manifest-path services/mailbox/Cargo.toml --config deny.toml check
        cargo deny --locked --manifest-path apps/web/Cargo.toml --config deny.toml check
        cargo deny --locked --manifest-path services/wake/Cargo.toml --config deny.toml check
        cargo deny --locked --manifest-path services/relay/check/Cargo.toml --config deny.toml check
    else
        unavailable "cargo deny (skipped: cargo-deny not installed)"
    fi

    if command -v systemd-analyze >/dev/null 2>&1; then
        step "relay config check"
        services/relay/check-config.sh
    else
        unavailable "relay config check (skipped: systemd-analyze not available)"
    fi

    local android_sdk="${ANDROID_HOME:-$HOME/Android/Sdk}"
    if [ -d "$android_sdk" ] && command -v java >/dev/null 2>&1; then
        run_android
    else
        unavailable "Android JVM unit tests (skipped: Android SDK or Java not available)"
    fi

    if command -v node >/dev/null 2>&1; then
        step "Swift screen inventory"
        (cd apps/web && node scripts/coverage.mjs)
    else
        unavailable "Swift screen inventory (skipped: Node unavailable)"
    fi


}

case "$tier" in
    dev) run_dev_checks ;;
    full) run_full ;;
    growth) run_growth ;;
    android) run_android ;;
    browser)
        step "browser client (types, formatting, WASI build and integration)"
        (
            cd apps/web
            npm run check
            npm run check:format
            cargo fmt --check
            cargo fmt --manifest-path agent/Cargo.toml --check
            cargo clippy --locked --manifest-path agent/Cargo.toml --release --target wasm32-unknown-unknown -- -D warnings
            npm run check:rust
            npm run build
            npm run test:core
        )
        node tools/verification/scenarios/browser.mjs
        ;;
esac

elapsed=$(( $(date +%s) - started ))
printf 'PASS: scripts/test.sh %s (%ss)\n' "$tier" "$elapsed"
