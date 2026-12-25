"""Fingerprint an explicitly selected flat, self-contained Safetensors checkpoint."""

import argparse
import hashlib
import json
from pathlib import Path


def fingerprint(folder):
    # No recursion, cache links or implicit tokenizer/model directories.
    if folder.is_symlink() or not folder.is_dir():
        raise ValueError("expected a checkpoint directory")
    files = sorted(folder.iterdir())
    if (not any(p.suffix == ".safetensors" for p in files)
            or any(p.is_symlink() or not p.is_file() for p in files)):
        raise ValueError("expected a flat directory of regular files including Safetensors")
    digest = hashlib.sha256()
    for path in files:
        with path.open("rb") as f:
            file_sha = hashlib.file_digest(f, "sha256").hexdigest()
        digest.update(json.dumps([path.name, file_sha], separators=(",", ":")).encode() + b"\n")
    return digest.hexdigest()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    try:
        print(fingerprint(parser.parse_args().directory))
    except (OSError, ValueError) as exc:
        parser.error(str(exc))
