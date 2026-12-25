"""Mirror Apple sources to a dedicated build directory, retaining excluded local outputs."""
from pathlib import Path
import re
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]


def copy_sources(source: Path, destination: str):
    # Two edits can share a size and mtime. Compare bytes and let the receiver
    # timestamp files that actually changed, so Xcode and Cargo rebuild them.
    subprocess.run(["rsync", "-rlp", "--checksum", "--delete", "--exclude-from",
                    ROOT / "tools/harness/apple-sync.exclude", "--", f"{source}/", destination], check=True)


def mirror(host: str, directory: str):
    # Never aim --delete at the account home or a parent of the build folder.
    if not host or host.startswith("-") or "/" in host or not re.fullmatch(r"[A-Za-z0-9_./-]+", directory):
        raise ValueError("Expected a build host and a relative build directory")
    path = Path(directory)
    if path.is_absolute() or not path.parts or ".." in path.parts or path.parts[0].startswith("-"):
        raise ValueError("Use a dedicated build directory under the remote home")
    subprocess.run(["ssh", "-o", "BatchMode=yes", host, f"mkdir -p {path}"], check=True)
    copy_sources(ROOT, f"{host}:{path}/")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: apple_sync.py HOST DIRECTORY")
    mirror(*sys.argv[1:])
