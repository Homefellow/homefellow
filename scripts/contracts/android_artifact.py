"""Bind ARM inputs and emulator APKs to the job that built them in this attempt."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/harness"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixtures import ci_run
from receipts import APKS
from native_cache import copy_outputs, outputs

ARM = {"android": "ARM64", "android-arm32": "ARM32"}


def manifest(folder, revision, context, ndk, rust, names=APKS):
    if not context or not all((revision, ndk, rust)):
        raise ValueError("Missing build identity")
    builds = {}
    for name in sorted(names):
        path = folder / name
        if not path.stat().st_size or path.resolve() != folder.resolve() / name:
            raise ValueError(f"Invalid Android build output: {name}")
        with path.open("rb") as stream:
            builds[str(name)] = hashlib.file_digest(stream, "sha256").hexdigest()
    data = dict(revision=revision, run=context, ndk=ndk, rust=rust, builds=builds)
    return hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest()


def install(root, destination, identity, expected):
    folders = {job: root / f"arm-{identity[1]['attempt']}-{job}" for job in ARM}
    for job, source in folders.items():
        if manifest(source, *identity, outputs(job)) != expected[job]:
            raise ValueError(f"Android build or run identity changed for {job}")
    # Only ARM64 supplies the Kotlin bindings, as in the combined build.
    for job, source in folders.items():
        copy_outputs(source, destination, outputs(job))


if __name__ == "__main__":
    folder = Path("apps/android/app/build/outputs/apk")
    revision = os.environ["GITHUB_SHA"]
    identity = (revision, ci_run(revision), os.environ["ANDROID_NDK_VERSION"],
                subprocess.check_output(["rustc", "-Vv"], text=True))
    temp = Path(os.environ["RUNNER_TEMP"])
    if sys.argv[1:] == ["verify"]:
        if manifest(folder, *identity) != os.environ["EXPECTED"]:
            sys.exit("Android build or run identity changed")
    elif sys.argv[1:] == ["install"]:
        install(temp / "libraries", Path.cwd(), identity, {job: os.environ[key] for job, key in ARM.items()})
    elif sys.argv[1:] == ["collect"]:
        job = os.environ["GITHUB_JOB"]
        if job in ARM:
            folder, names, dest = Path.cwd(), outputs(job), temp / "arm"
        elif job == "android-test-apks":
            names, dest = APKS, temp / "apks"
        else:
            sys.exit("Unexpected Android producer")
        digest = manifest(folder, *identity, names)
        copy_outputs(folder, dest, names)
        with open(os.environ["GITHUB_OUTPUT"], "a") as out:
            print("manifest=" + digest, file=out)
    else:
        sys.exit("Expected collect, install or verify")
