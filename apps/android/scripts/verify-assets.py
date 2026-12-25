"""Check APK contents against the shared runtime inputs, including notices."""
import argparse
from pathlib import Path
from zipfile import ZipFile


ROOT = Path(__file__).resolve().parents[3] / "assets"
CATALOGS = ("brands", "models", "providers", "vehicles", "voice_models")


def runtime_files():
    for name in CATALOGS:
        yield ROOT / "lists" / f"{name}.json"
    yield ROOT / "faces/avatars.json"
    for name in ("OFL-gloock.txt", "OFL-onest.txt"):
        yield ROOT / "fonts" / name
    for pattern in ("faces/*.jpg", "paintings/*.jpg", "fonts/*.ttf"):
        files = sorted(ROOT.glob(pattern))
        if not files:
            raise SystemExit(f"Missing shared sources for {pattern}")
        yield from files


def check(apk):
    expected = {"assets/" + path.relative_to(ROOT).as_posix(): path for path in runtime_files()}
    # OCR data and generated ART profiles come from Android dependencies.
    with ZipFile(apk) as package:
        actual = [p for p in package.namelist() if p.startswith("assets/")
                  and not p.startswith(("assets/mlkit-google-ocr-models/", "assets/dexopt/"))
                  and not p.endswith("/")]
        if len(actual) != len(set(actual)):
            raise SystemExit("Duplicate APK asset")
        if set(actual) != set(expected):
            missing = sorted(set(expected) - set(actual))
            extra = sorted(set(actual) - set(expected))
            raise SystemExit(f"APK asset mismatch. Missing {missing}, unexpected {extra}")
        for name, path in expected.items():
            if package.read(name) != path.read_bytes():
                raise SystemExit(f"APK asset differs from source at {name}")
    print(f"Verified {len(expected)} runtime assets including both font notices.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("apk", type=Path)
    check(parser.parse_args().apk)
