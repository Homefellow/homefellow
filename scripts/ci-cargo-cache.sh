#!/usr/bin/env bash
# Key the disposable job's Cargo dependencies and, for eligible PRs, native
# outputs. Never cache Cargo home, apps, receipts, signing inputs or test data.
set -euo pipefail
[[ "$HF_RUNNER_ENVIRONMENT" == github-hosted && "$CARGO_TARGET_DIR" == "$RUNNER_TEMP/target" ]]
case "$1" in
    key)
        digest=$(
            {
                rustc -Vv
                printf '%s\n' "$RUNNER_OS" "$RUNNER_ARCH" "${ImageVersion:-}" "${ANDROID_NDK_VERSION:-}"
                if [[ "$RUNNER_OS" == macOS ]]; then xcodebuild -version; fi
                git ls-files -s -- Cargo.lock rust-toolchain.toml '*/Cargo.lock' Cargo.toml '*/Cargo.toml' \
                    .cargo vendor scripts/ci-host.sh scripts/ci-cargo-cache.sh scripts/build_paths.py crates/ffi/generate-bindings.sh \
                    crates/ffi/src/bin/uniffi-bindgen.rs .github/workflows/ci.yml 'apps/*/scripts/build-*.sh'
            } | shasum -a 256 | cut -d' ' -f1
        )
        echo "key=cargo-$GITHUB_JOB-$digest" >> "$GITHUB_OUTPUT"
        case "$GITHUB_JOB" in
            android|android-arm32|android-test-apks|ios-build|macos)
                if [[ $GITHUB_EVENT_NAME == pull_request ||
                      ( $GITHUB_EVENT_NAME == push && ${GITHUB_REF:-} == refs/heads/main ) ]]; then
                    python3 -IB scripts/contracts/native_cache.py key "$digest" >> "$GITHUB_OUTPUT"
                fi
                ;;
        esac
        ;;
    prune)
        # The dependency cache keeps only the pinned host generator. Native
        # outputs and their matching API have a separate, source-specific key.
        if [[ -x "$CARGO_TARGET_DIR/release/uniffi-bindgen" ]]; then
            mv "$CARGO_TARGET_DIR/release/uniffi-bindgen" "$CARGO_TARGET_DIR/ci-bindgen"
        fi
        # Cargo cleans only one profile and target at a time. Native jobs
        # build for the host and at least one cross-compilation target.
        for dir in "$CARGO_TARGET_DIR" "$CARGO_TARGET_DIR"/*-*-*; do
            args=(clean --workspace --frozen)
            if [[ "$dir" != "$CARGO_TARGET_DIR" ]]; then args+=(--target "${dir##*/}"); fi
            if [[ -d "$dir/debug" ]]; then cargo "${args[@]}"; fi
            if [[ -d "$dir/release" ]]; then cargo "${args[@]}" --release; fi
        done
        if [[ "$GITHUB_JOB" == rust-checks ]]; then
            for service in mailbox wake relay/check; do
                cargo clean --workspace --frozen --manifest-path "services/$service/Cargo.toml"
            done
        fi
        ;;
    *) exit 64 ;;
esac
