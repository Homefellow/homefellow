#!/usr/bin/env bash
# Provision only disposable GitHub-hosted jobs. No shared build directory.
set -euo pipefail
[[ ${HF_RUNNER_ENVIRONMENT:-} == github-hosted ]]
df -h "$RUNNER_TEMP"
{
    echo "CARGO_TARGET_DIR=$RUNNER_TEMP/target"
    echo "CARGO_INCREMENTAL=0"
} >> "$GITHUB_ENV"

case "$RUNNER_OS/$RUNNER_ARCH" in
    Linux/X64) ;;
    macOS/ARM64)
        brew install xcodegen openssl@3
        # Select an installed Xcode for this job only.
        for app in /Applications/Xcode*.app; do
            export DEVELOPER_DIR="$app/Contents/Developer"
            if xcodebuild -version | grep -E '^Xcode 26[.]6([.]|$)'; then
                echo "DEVELOPER_DIR=$DEVELOPER_DIR" >> "$GITHUB_ENV"
                break
            fi
        done
        xcodebuild -version | grep -E '^Xcode 26[.]6([.]|$)'
        ;;
    *) echo "Unexpected runner platform" >&2; exit 1 ;;
esac
python3 -c 'import tomllib, hashlib; assert hasattr(hashlib, "file_digest")'
# The hosted image provides ANDROID_HOME without adding its tools to PATH.
case "$GITHUB_JOB" in
    android|android-arm32|android-gradle|android-test-apks|android-installed)
        export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
        command -v sdkmanager
        ;;
esac
case "$GITHUB_JOB" in
    fast-gate)
        command -v shellcheck
        GOBIN="$RUNNER_TEMP/bin" go install github.com/rhysd/actionlint/cmd/actionlint@v1.7.12
        echo "$RUNNER_TEMP/bin" >> "$GITHUB_PATH"
        cargo install cargo-deny --version '=0.20.2' --locked
        ;;
    browser)
        # A slow but responsive Azure mirror can use the entire Playwright job.
        # Prefer the hosted image's existing Ubuntu archive and keep all fallbacks.
        mirrors=/etc/apt/apt-mirrors.txt
        if [[ -f "$mirrors" ]] && grep -Fqx $'https://archive.ubuntu.com/ubuntu/\tpriority:2' "$mirrors"; then
            sudo sed -i -E 's|^(http://azure[.]archive[.]ubuntu[.]com/ubuntu/[[:space:]]+)priority:1$|\1priority:4|' "$mirrors"
        fi
        ;;
    browser-build)
        sudo apt-get update
        sudo apt-get install -y clang-18 llvm-18
        cargo install wasm-bindgen-cli --version '=0.2.130' --locked
        ;;
    android|android-arm32|android-gradle|android-test-apks)
        sdkmanager "platforms;android-37.2" "build-tools;36.0.0" "build-tools;36.1.0" "ndk;$ANDROID_NDK_VERSION"
        ;;
    android-installed)
        sdkmanager "platform-tools" "emulator"
        # A truncated image ZIP can fail during extraction. sdkmanager checks
        # the previous download against the package checksum before reusing it.
        image="system-images;android-36;google_apis;x86_64"
        for attempt in 1 2 3; do
            if sdkmanager "$image" && [[ -s "$ANDROID_HOME/${image//;/\/}/system.img" ]]; then
                break
            fi
            echo "Android system image installation failed (attempt $attempt of 3)" >&2
            if [[ $attempt == 3 ]]; then exit 1; fi
            sleep "$((5 * attempt))"
        done
        sudo chown "$(id -u)" /dev/kvm
        ;;
esac
