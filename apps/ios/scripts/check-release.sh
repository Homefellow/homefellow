#!/bin/sh
# Check completed simulator products, even when built in separate derived data directories.
set -eu
if [ "$#" -ne 2 ] || [ -z "$1" ] || [ -z "$2" ]; then
    echo "usage: check-release.sh DEBUG.app RELEASE.app" >&2
    exit 64
fi
for bundle in "$@"; do
    if [ ! -f "$bundle/Homefellow" ] || [ ! -s "$bundle/Homefellow" ]; then
        echo "expected Debug and Release app bundles with Homefellow executables" >&2
        exit 1
    fi
done
root=$(cd "$(dirname "$0")/../../.." && pwd)
python3 -IB "$root/scripts/build_paths.py" check "$2/Homefellow"

# Map each file once for all markers. Directory and file errors must fail the check,
# even in Release where silently skipping a file could otherwise look like success.
python3 -IB - "$1" "$2" <<'PY'
import mmap
from pathlib import Path
import stat
import sys

markers = (
    b"HFPreview", b"HFDemoFamily", b"HFSeedMailbox", b"HFPlace", b"HFDemoEvents",
    b"HFJoinInvite", b"HFWriteInvite", b"HFResetHousehold",
    b"At the largest text size", b"setting the Riveras up",
)


def scan(bundle, *, debug):
    root = Path(bundle).resolve(strict=True)
    directories = [root]
    found = set()
    while directories:
        for path in directories.pop().iterdir():
            entry = path.lstat()
            if stat.S_ISDIR(entry.st_mode):
                # A hosted test must not supply a missing positive control.
                if not debug or path.suffix != ".xctest":
                    directories.append(path)
            elif stat.S_ISLNK(entry.st_mode):
                # Internal framework links point to files we already visit.
                if not path.resolve(strict=True).is_relative_to(root):
                    sys.exit("link outside simulator app bundle")
            elif not stat.S_ISREG(entry.st_mode):
                sys.exit("unexpected entry in simulator app bundle")
            elif entry.st_size:
                with path.open("rb") as src, mmap.mmap(src.fileno(), 0, access=mmap.ACCESS_READ) as data:
                    found.update(word for word in markers if data.find(word) >= 0)
    return found


try:
    release = scan(sys.argv[2], debug=False)
    debug = scan(sys.argv[1], debug=True)
except OSError as error:
    sys.exit(f"could not scan simulator app bundle ({error.strerror})")
for word in markers:
    if word in release:
        sys.exit(f'the release build holds "{word.decode()}"')
    if word not in debug:
        sys.exit(f'the debug build lacks "{word.decode()}": the check is looking in the wrong place')
PY
echo "checked: the release build holds no debug-only switches"
