#!/usr/bin/env bash
# Package a release archive of homefellow-node for releases.homefellow.org / GitHub Releases.
# Does NOT push or upload anything; writes artifacts to services/node/out/release/.
#
# Usage:
#   services/node/package.sh [--target <rust-triple>] [--binary <path>] [--out <dir>] [--dry-run]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="$(tr -d ' \r\n' < "$ROOT/VERSION")"
OUT_DIR="$ROOT/services/node/out/release"
TARGET=""
BINARY=""
DRY_RUN=0

usage() {
    cat <<'EOF'
Usage: services/node/package.sh [options]

Options:
  --target <triple>  Rust target triple (default: host target)
  --binary <path>    Package a prebuilt homefellow-node binary (skip cargo build)
  --out <dir>        Output root (default: services/node/out/release)
  --dry-run          Print planned build and artifact names without building
  -h, --help         Show this help
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --target) TARGET="${2:?--target needs a value}"; shift 2 ;;
        --binary) BINARY="${2:?--binary needs a path}"; shift 2 ;;
        --out) OUT_DIR="${2:?--out needs a directory}"; shift 2 ;;
        --dry-run) DRY_RUN=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "package.sh: unknown option '$1'" >&2; usage >&2; exit 2 ;;
    esac
done

detect_os_arch() {
    if [[ -n "$TARGET" ]]; then
        case "$TARGET" in
            x86_64-unknown-linux-*) echo "linux x86_64" ;;
            aarch64-unknown-linux-*) echo "linux aarch64" ;;
            aarch64-apple-darwin) echo "darwin aarch64" ;;
            x86_64-apple-darwin) echo "darwin x86_64" ;;
            *) echo "package.sh: unsupported target triple '$TARGET'" >&2; exit 1 ;;
        esac
    else
        local os arch
        case "$(uname -s)" in
            Linux) os="linux" ;;
            Darwin) os="darwin" ;;
            *) echo "package.sh: unsupported host OS '$(uname -s)'" >&2; exit 1 ;;
        esac
        case "$(uname -m)" in
            x86_64|amd64) arch="x86_64" ;;
            aarch64|arm64) arch="aarch64" ;;
            *) echo "package.sh: unsupported host arch '$(uname -m)'" >&2; exit 1 ;;
        esac
        echo "$os $arch"
    fi
}

read -r OS ARCH <<< "$(detect_os_arch)"
ARCHIVE="homefellow-node-${VERSION}-${OS}-${ARCH}.tar.gz"
VER_DIR="$OUT_DIR/$VERSION"

if [[ $DRY_RUN -eq 1 ]]; then
    echo "[dry-run] version: $VERSION ($OS/$ARCH)"
    if [[ -n "$BINARY" ]]; then
        echo "[dry-run] binary:  $BINARY"
    else
        echo "[dry-run] build:   python3 -IB scripts/build_paths.py cargo build --locked --release -p homefellow-node${TARGET:+ --target $TARGET}"
    fi
    echo "[dry-run] output:  $VER_DIR/$ARCHIVE"
    echo "[dry-run] sums:    $VER_DIR/SHA256SUMS.txt"
    echo "[dry-run] stage:   $OUT_DIR/latest, $OUT_DIR/install.sh"
    exit 0
fi

if [[ -z "$BINARY" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
    export CARGO_PROFILE_RELEASE_DEBUG=0
    build_cmd=(python3 -IB "$ROOT/scripts/build_paths.py" cargo build --locked --release -p homefellow-node)
    [[ -n "$TARGET" ]] && build_cmd+=(--target "$TARGET")
    echo "==> Building homefellow-node v${VERSION} (${OS}/${ARCH})"
    (cd "$ROOT" && "${build_cmd[@]}")
    target_dir="${CARGO_TARGET_DIR:-$ROOT/target}"
    if [[ -n "$TARGET" ]]; then
        BINARY="$target_dir/$TARGET/release/homefellow-node"
    else
        BINARY="$target_dir/release/homefellow-node"
    fi
fi

[[ -x "$BINARY" ]] || { echo "package.sh: binary not found or not executable: $BINARY" >&2; exit 1; }
python3 -IB "$ROOT/scripts/build_paths.py" check "$BINARY"
if [[ -z "$TARGET" ]]; then
    reported="$("$BINARY" --version)"
    [[ "$reported" == "homefellow-node $VERSION" ]] || {
        echo "package.sh: binary version '$reported' does not match VERSION '$VERSION'" >&2
        exit 1
    }
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$VER_DIR"
cp "$BINARY" "$WORK/homefellow-node"
chmod 0755 "$WORK/homefellow-node"
tar -C "$WORK" -czf "$VER_DIR/$ARCHIVE" homefellow-node

# Update or create SHA256SUMS.txt preserving any other target archives in the same version dir.
if command -v sha256sum >/dev/null 2>&1; then
    (cd "$VER_DIR" && sha256sum homefellow-node-*.tar.gz > SHA256SUMS.txt)
else
    (cd "$VER_DIR" && shasum -a 256 homefellow-node-*.tar.gz > SHA256SUMS.txt)
fi

printf '%s\n' "$VERSION" > "$OUT_DIR/latest"
cp "$ROOT/services/node/install.sh" "$OUT_DIR/install.sh"
chmod 0755 "$OUT_DIR/install.sh"

echo "OK: packaged $VER_DIR/$ARCHIVE"
cat "$VER_DIR/SHA256SUMS.txt"
