#!/bin/sh
# Homefellow Home Node one-line installer, upgrader, and rollback helper.
# Use a reviewed copy with an operator's published release directory.
#
# Usage:
#   HOMEFELLOW_RELEASES_BASE=https://releases.example.org sh install.sh --version "$version"
#   sh install.sh --rollback [--bin-dir /usr/local/bin]
#
# Environment overrides:
#   HOMEFELLOW_RELEASES_BASE   default https://releases.homefellow.org (accepts file:// for local tests)
#   HOMEFELLOW_BIN_DIR         override install directory (default /usr/local/bin if root, else ~/.local/bin)
set -eu

RELEASES_BASE="${HOMEFELLOW_RELEASES_BASE:-https://releases.homefellow.org}"
RELEASES_BASE="${RELEASES_BASE%/}"
BIN_DIR="${HOMEFELLOW_BIN_DIR:-}"
VERSION=""
ROLLBACK=0
NO_RESTART=0
DRY_RUN=0

usage() {
    cat <<'EOF'
Usage: install.sh [options]

Options:
  --version <X.Y.Z>   Install or upgrade to a specific release version (default: latest)
  --bin-dir <dir>     Install directory (default: /usr/local/bin as root, else ~/.local/bin)
  --rollback          Restore the previous homefellow-node.prev binary
  --no-restart        Do not restart systemd/launchd service after installing
  --dry-run           Print planned actions without changing files
  -h, --help          Show this help
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --version)
            [ "$#" -ge 2 ] || { echo "install.sh: --version requires a value" >&2; exit 2; }
            VERSION="$2"; shift 2 ;;
        --bin-dir)
            [ "$#" -ge 2 ] || { echo "install.sh: --bin-dir requires a value" >&2; exit 2; }
            BIN_DIR="$2"; shift 2 ;;
        --rollback) ROLLBACK=1; shift ;;
        --no-restart) NO_RESTART=1; shift ;;
        --dry-run) DRY_RUN=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "install.sh: unknown option '$1'" >&2; usage >&2; exit 2 ;;
    esac
done

if [ -z "$BIN_DIR" ]; then
    if [ "$(id -u)" -eq 0 ]; then
        BIN_DIR="/usr/local/bin"
    else
        BIN_DIR="${HOME}/.local/bin"
    fi
fi

TARGET_BIN="$BIN_DIR/homefellow-node"
PREV_BIN="$BIN_DIR/homefellow-node.prev"

fetch() {
    src="$1"
    dst="$2"
    case "$src" in
        file://*)
            local_path="${src#file://}"
            [ -f "$local_path" ] || { echo "install.sh: file not found: $local_path" >&2; return 1; }
            cp "$local_path" "$dst"
            ;;
        https://*)
            if command -v curl >/dev/null 2>&1; then
                curl -fsSL --proto '=https' --tlsv1.2 "$src" -o "$dst"
            elif command -v wget >/dev/null 2>&1; then
                wget -qO "$dst" "$src"
            else
                echo "install.sh: curl or wget is required to download releases" >&2
                return 1
            fi
            ;;
        *)
            echo "install.sh: refusing non-HTTPS release URL: $src" >&2
            return 1
            ;;
    esac
}

sha256_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print $1}'
    else
        echo "install.sh: sha256sum or shasum is required to verify downloads" >&2
        return 1
    fi
}

restart_service() {
    [ "$NO_RESTART" -eq 0 ] || return 0
    if command -v systemctl >/dev/null 2>&1 && [ "$(id -u)" -eq 0 ]; then
        if systemctl is-active --quiet homefellow-node.service 2>/dev/null; then
            echo "==> Restarting homefellow-node.service (systemd)"
            if ! systemctl restart homefellow-node.service; then
                return 1
            fi
            sleep 2
            systemctl is-active --quiet homefellow-node.service || return 1
        fi
    elif [ "$(uname -s)" = "Darwin" ] && command -v launchctl >/dev/null 2>&1; then
        uid="$(id -u)"
        if launchctl print "gui/${uid}/org.homefellow.node" >/dev/null 2>&1; then
            echo "==> Restarting org.homefellow.node (launchd)"
            launchctl kickstart -k "gui/${uid}/org.homefellow.node" || return 1
        fi
    fi
    return 0
}

if [ "$ROLLBACK" -eq 1 ]; then
    [ -x "$PREV_BIN" ] || { echo "install.sh: no previous binary found at $PREV_BIN" >&2; exit 1; }
    if [ "$DRY_RUN" -eq 1 ]; then
        echo "[dry-run] would restore $PREV_BIN -> $TARGET_BIN"
        exit 0
    fi
    cp -p "$PREV_BIN" "$TARGET_BIN.rollback"
    mv "$TARGET_BIN.rollback" "$TARGET_BIN"
    chmod 0755 "$TARGET_BIN"
    echo "==> Restored $("$TARGET_BIN" --version 2>/dev/null || echo "$TARGET_BIN")"
    restart_service
    exit 0
fi

# Detect platform & architecture.
RAW_OS="$(uname -s)"
case "$RAW_OS" in
    Linux) OS="linux" ;;
    Darwin) OS="darwin" ;;
    *) echo "install.sh: unsupported OS '$RAW_OS' (supported: Linux, macOS)" >&2; exit 1 ;;
esac

RAW_ARCH="$(uname -m)"
case "$RAW_ARCH" in
    x86_64|amd64) ARCH="x86_64" ;;
    aarch64|arm64) ARCH="aarch64" ;;
    *) echo "install.sh: unsupported architecture '$RAW_ARCH' (supported: x86_64, aarch64/arm64)" >&2; exit 1 ;;
esac

WORK="$(mktemp -d)"
cleanup() { rm -rf "$WORK"; }
trap cleanup EXIT INT TERM

if [ -z "$VERSION" ]; then
    if ! fetch "$RELEASES_BASE/latest" "$WORK/latest"; then
        echo "install.sh: could not fetch latest version from $RELEASES_BASE/latest" >&2
        exit 1
    fi
    VERSION="$(tr -d ' \r\n' < "$WORK/latest")"
fi

case "$VERSION" in
    ""|*[!0-9A-Za-z.+-]*)
        echo "install.sh: invalid release version '$VERSION'" >&2
        exit 1
        ;;
esac

ARCHIVE="homefellow-node-${VERSION}-${OS}-${ARCH}.tar.gz"
ARCHIVE_URL="${RELEASES_BASE}/${VERSION}/${ARCHIVE}"
SUMS_URL="${RELEASES_BASE}/${VERSION}/SHA256SUMS.txt"

if [ "$DRY_RUN" -eq 1 ]; then
    echo "[dry-run] version: $VERSION ($OS/$ARCH)"
    echo "[dry-run] download: $ARCHIVE_URL"
    echo "[dry-run] verify:   $SUMS_URL"
    echo "[dry-run] install:  $TARGET_BIN (backup previous -> $PREV_BIN)"
    exit 0
fi

echo "==> Downloading Homefellow Home Node v${VERSION} (${OS}/${ARCH})"
fetch "$ARCHIVE_URL" "$WORK/$ARCHIVE"
fetch "$SUMS_URL" "$WORK/SHA256SUMS.txt"

EXPECTED_SHA="$(awk -v f="$ARCHIVE" '$2 == f || $2 == ("*" f) { print $1; exit }' "$WORK/SHA256SUMS.txt")"
[ -n "$EXPECTED_SHA" ] || { echo "install.sh: $ARCHIVE not listed in SHA256SUMS.txt" >&2; exit 1; }
ACTUAL_SHA="$(sha256_file "$WORK/$ARCHIVE")"
if [ "$ACTUAL_SHA" != "$EXPECTED_SHA" ]; then
    echo "install.sh: SHA-256 mismatch for $ARCHIVE" >&2
    echo "  expected: $EXPECTED_SHA" >&2
    echo "  actual:   $ACTUAL_SHA" >&2
    exit 1
fi
echo "  OK SHA-256 verified (${ACTUAL_SHA})"

tar -xzf "$WORK/$ARCHIVE" -C "$WORK"
[ -f "$WORK/homefellow-node" ] || { echo "install.sh: archive did not contain homefellow-node binary" >&2; exit 1; }
chmod 0755 "$WORK/homefellow-node"
"$WORK/homefellow-node" --version >/dev/null

mkdir -p "$BIN_DIR"
HAD_PREV=0
if [ -x "$TARGET_BIN" ]; then
    cp -p "$TARGET_BIN" "$PREV_BIN.tmp"
    mv "$PREV_BIN.tmp" "$PREV_BIN"
    HAD_PREV=1
fi

cp "$WORK/homefellow-node" "$TARGET_BIN.new"
chmod 0755 "$TARGET_BIN.new"
mv "$TARGET_BIN.new" "$TARGET_BIN"

echo "==> Installed $("$TARGET_BIN" --version) to $TARGET_BIN"

if ! restart_service; then
    echo "install.sh: service failed to start after upgrade!" >&2
    if [ "$HAD_PREV" -eq 1 ] && [ -x "$PREV_BIN" ]; then
        echo "install.sh: rolling back to previous binary..." >&2
        cp -p "$PREV_BIN" "$TARGET_BIN.rollback"
        mv "$TARGET_BIN.rollback" "$TARGET_BIN"
        chmod 0755 "$TARGET_BIN"
        restart_service || true
    fi
    exit 1
fi

case ":${PATH:-}:" in
    *":${BIN_DIR}:"*) ;;
    *) echo "Note: add ${BIN_DIR} to your PATH to run 'homefellow-node' directly." ;;
esac
