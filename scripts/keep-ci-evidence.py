"""Assemble the portable review inputs from one verified workflow attempt."""
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent / "lib"))
import release_evidence as evidence
from fixtures import ci_run


def collect(base, source, run, workspace, temp, client):
    """Move a complete, checked copy into view. Never replace an earlier attempt."""
    attempt = run["attempt"]
    dest = base / run["id"] / attempt
    dest.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    if dest.exists():
        raise FileExistsError(dest)
    with tempfile.TemporaryDirectory(dir=dest.parent) as work:
        output = Path(work) / "candidate"
        hosted = output / "hosted"
        status = hosted / f"verified-jobs-{attempt}"
        status.mkdir(parents=True)
        shutil.copyfile(temp / "verified-jobs.json", status / "verified-jobs.json")
        shutil.copytree(temp / "first-release", hosted / f"first-release-{attempt}", symlinks=True)
        shutil.copytree(temp / "histories", hosted / f"histories-{attempt}", symlinks=True)
        shutil.copytree(workspace / "receipts", hosted / "receipts", symlinks=True)
        shutil.copytree(client, hosted / f"tested-web-{attempt}", symlinks=True)
        shutil.copytree(workspace / "staging", output / "staging", symlinks=True)
        files = evidence.hosted_files(hosted)
        evidence.hosted(hosted, source, run)
        (output / "inputs.json").write_text(json.dumps(
            dict(source=source, run=run, hosted=files), indent=2, sort_keys=True) + "\n")
        output.rename(dest)
    return dest


if __name__ == "__main__":
    env = os.environ
    if env["GITHUB_EVENT_NAME"] not in ("workflow_dispatch", "schedule"):
        sys.exit("Expected a full workflow attempt.")
    context = ci_run(env["GITHUB_SHA"])
    run = {key: context[key] for key in ("id", "attempt")}
    if not all(value.isdecimal() for value in run.values()):
        sys.exit("Invalid run identity")
    source = dict(revision=env["GITHUB_SHA"], tree=context["tree"],
                  version=Path("VERSION").read_text().strip())
    os.umask(0o077)
    temp = Path(env["RUNNER_TEMP"])
    collect(temp / "evidence", source, run, Path.cwd(), temp, temp / "tested-web")
    print("Checked the browser bundle, first release, histories and test receipts.")
