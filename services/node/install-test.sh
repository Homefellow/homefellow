#!/usr/bin/env bash
# Zero-network end-to-end test for services/node/install.sh:
#   1. Fresh install from a local file:// release mirror
#   2. Upgrade from 0.1.0 -> 0.2.0 (preserving homefellow-node.prev)
#   3. Refusal on tampered SHA-256 archive (leaves installed binary intact)
#   4. --rollback restores 0.1.0 cleanly
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
INSTALL="$HERE/install.sh"

case "$(uname -s)" in
    Linux) OS="linux" ;;
    Darwin) OS="darwin" ;;
    *) echo "install-test.sh: unsupported OS" >&2; exit 1 ;;
esac
case "$(uname -m)" in
    x86_64|amd64) ARCH="x86_64" ;;
    aarch64|arm64) ARCH="aarch64" ;;
    *) echo "install-test.sh: unsupported arch" >&2; exit 1 ;;
esac

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

MIRROR="$WORK/mirror"
BIN_DIR="$WORK/bin"
mkdir -p "$MIRROR" "$BIN_DIR"

make_release() {
    local ver="$1"
    local vdir="$MIRROR/$ver"
    local stage="$WORK/stage-$ver"
    local archive="homefellow-node-${ver}-${OS}-${ARCH}.tar.gz"
    mkdir -p "$vdir" "$stage"
    cat > "$stage/homefellow-node" <<EOF
#!/bin/sh
echo "homefellow-node $ver"
EOF
    chmod 0755 "$stage/homefellow-node"
    tar -C "$stage" -czf "$vdir/$archive" homefellow-node
    if command -v sha256sum >/dev/null 2>&1; then
        (cd "$vdir" && sha256sum "$archive" > SHA256SUMS.txt)
    else
        (cd "$vdir" && shasum -a 256 "$archive" > SHA256SUMS.txt)
    fi
}

# Cross-built binaries skip the host version probe. They still need the path check.
fixture="$WORK/homefellow-node"
printf '#!/bin/sh\n# %s/source.rs\n' "$HOME" > "$fixture"
chmod 0755 "$fixture"
if "$HERE/package.sh" --binary "$fixture" --target aarch64-apple-darwin \
    --out "$WORK/rejected" > "$WORK/reason" 2>&1; then
    echo "Packaged a binary with local paths" >&2
    exit 1
fi
grep -q 'local build path' "$WORK/reason"
[[ ! -e "$WORK/rejected" ]]

make_release "0.1.0"
make_release "0.2.0"
printf '0.1.0\n' > "$MIRROR/latest"

export HOMEFELLOW_RELEASES_BASE="file://$MIRROR"

# 1. Fresh install (reads `latest` = 0.1.0)
sh "$INSTALL" --bin-dir "$BIN_DIR" --no-restart >/dev/null
got="$("$BIN_DIR/homefellow-node" --version)"
[[ "$got" == "homefellow-node 0.1.0" ]] || { echo "FAIL fresh install: got '$got'" >&2; exit 1; }

# 2. Upgrade to 0.2.0 (preserves .prev = 0.1.0)
printf '0.2.0\n' > "$MIRROR/latest"
sh "$INSTALL" --bin-dir "$BIN_DIR" --no-restart >/dev/null
got="$("$BIN_DIR/homefellow-node" --version)"
[[ "$got" == "homefellow-node 0.2.0" ]] || { echo "FAIL upgrade: got '$got'" >&2; exit 1; }
prev="$("$BIN_DIR/homefellow-node.prev" --version)"
[[ "$prev" == "homefellow-node 0.1.0" ]] || { echo "FAIL prev backup: got '$prev'" >&2; exit 1; }

# 3. Tampered archive must fail checksum verification and leave 0.2.0 untouched
make_release "0.3.0"
printf 'corrupted' >> "$MIRROR/0.3.0/homefellow-node-0.3.0-${OS}-${ARCH}.tar.gz"
if sh "$INSTALL" --version 0.3.0 --bin-dir "$BIN_DIR" --no-restart >/dev/null 2>&1; then
    echo "FAIL: tampered archive was accepted!" >&2
    exit 1
fi
got="$("$BIN_DIR/homefellow-node" --version)"
[[ "$got" == "homefellow-node 0.2.0" ]] || { echo "FAIL tamper altered installed binary: got '$got'" >&2; exit 1; }

# 4. Rollback restores 0.1.0
sh "$INSTALL" --rollback --bin-dir "$BIN_DIR" --no-restart >/dev/null
got="$("$BIN_DIR/homefellow-node" --version)"
[[ "$got" == "homefellow-node 0.1.0" ]] || { echo "FAIL rollback: got '$got'" >&2; exit 1; }

echo "OK: services/node/install-test.sh passed (fresh install, upgrade, tamper refusal, rollback)"
