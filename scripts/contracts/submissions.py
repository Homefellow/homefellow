"""Run from the base archive, reading only added files from the candidate Git tree."""
import os
from pathlib import Path
import re
import subprocess
import sys


def git(*args):
    return subprocess.check_output(["git", *args])


def validate(base, head, trusted, *, queue):
    rows = git("diff", "--raw", "--no-renames", "-z", base, head, "--").split(b"\0")[:-1]
    changes = list(zip(rows[::2], rows[1::2], strict=True))
    submitted = [(meta, path) for meta, path in changes if path.startswith(b"bench/submissions/")]
    if not submitted:
        return
    if not queue and len(changes) != len(submitted):
        raise ValueError("Keep benchmark submissions separate from code changes")
    manifests = []
    for meta, path in submitted:
        if (meta.split()[1] != b"100644" or meta.split()[-1] != b"A"
                or not re.fullmatch(rb"bench/submissions/[a-z0-9][a-z0-9._-]*\.(json|txt)", path)):
            raise ValueError("Only new regular submission manifests and guidance are allowed")
        name = path.decode("ascii")
        blob = head + ":" + name
        if int(git("cat-file", "-s", blob)) > 16384:
            raise ValueError("Oversized submission file")
        target = trusted / name
        with target.open("xb") as out:
            out.write(git("cat-file", "blob", blob))
        if target.suffix == ".json":
            manifests.append(target)
    if not manifests or (not queue and len(manifests) > 3):
        raise ValueError("Expected one to three submission manifests per PR")
    for path in manifests:
        subprocess.run([sys.executable, "-IB", trusted / "tools/bench.py", "validate-submission",
                        "--check-collision", path], check=True, capture_output=True)


if __name__ == "__main__":
    validate(*sys.argv[1:], Path(__file__).resolve().parents[2], queue=os.environ["GITHUB_EVENT_NAME"] == "merge_group")
