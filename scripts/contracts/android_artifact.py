"""Fingerprint only the two APKs installed together on the disposable emulator."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/harness"))
from fixtures import ci_run
from receipts import APKS


def manifest(folder, revision, context, ndk, rust):
    if not context or not all((revision, ndk, rust)):
        raise ValueError("Missing build identity")
    builds = {}
    for name in sorted(APKS):
        with (folder / name).open("rb") as stream:
            builds[name] = hashlib.file_digest(stream, "sha256").hexdigest()
    data = dict(revision=revision, run=context, ndk=ndk, rust=rust, builds=builds)
    return hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest()


if __name__ == "__main__":
    folder = Path("apps/android/app/build/outputs/apk")
    revision = os.environ["GITHUB_SHA"]
    digest = manifest(folder, revision, ci_run(revision), os.environ["ANDROID_NDK_VERSION"],
                      subprocess.check_output(["rustc", "-Vv"], text=True))
    if sys.argv[1:] == ["verify"]:
        if digest != os.environ["EXPECTED"]:
            sys.exit("Android build or run identity changed")
    elif sys.argv[1:] == ["collect"]:
        for name in APKS:
            target = Path(os.environ["RUNNER_TEMP"]) / "apks" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(folder / name, target)
        with open(os.environ["GITHUB_OUTPUT"], "a") as out:
            print("manifest=" + digest, file=out)
    else:
        sys.exit("Expected collect or verify")
