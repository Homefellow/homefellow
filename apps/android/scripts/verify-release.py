"""Inspect the packaged Android client, independent of the last Gradle output."""
import argparse
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import zipfile


CHANNELS = {
    "development": ("org.homefellow.app.dev", "Homefellow Dev", "homefellow-dev", "dev"),
    "staging": ("org.homefellow.app.staging", "Homefellow Nightly", "homefellow-staging", "staging"),
    "production": ("org.homefellow.app", "Homefellow", "homefellow", ""),
}
PRODUCTION = "https://mailbox.homefellow.org"


def metadata(badging, manifest, expected_version, expected_code=None, channel="production"):
    app_id = CHANNELS[channel][0]
    debug = channel == "development"
    package = re.search(r"^package: (.*)$", badging, re.MULTILINE)
    if not package:
        raise SystemExit("Missing APK package metadata")
    fields = dict(re.findall(r"(\w+)='([^']*)'", package[1]))
    if fields.get("name") != app_id:
        raise SystemExit("Wrong Android application ID")
    if fields.get("versionName") != expected_version:
        raise SystemExit("APK versionName differs from the requested version")
    code = fields.get("versionCode", "")
    if (not re.fullmatch("[1-9][0-9]{0,9}", code) or int(code) > 2100000000
            or (expected_code is not None and code != expected_code)):
        raise SystemExit("Missing or mismatched APK versionCode")
    if (("DebugCommands" in manifest) != debug or ("application-debuggable" in badging) != debug
            or "application-testOnly" in badging):
        raise SystemExit("Unexpected test or debug settings in APK")
    # An explicit flag must be false, including older aapt2 hex output.
    flags = re.findall(
        r"android:(debuggable|allowBackup|testOnly)\([^)]*\)=((?:\(type 0x12\))?\S+)", manifest
    )
    if debug:
        flags = [(key, value) for key, value in flags if key != "debuggable"]
    if [k for k, _ in flags].count("allowBackup") != 1 or any(
        value not in {"false", "(type 0x12)0x0", "0x0"} for _, value in flags
    ):
        raise SystemExit("Unsafe or missing APK application flags")
    print(f"  Verified {app_id} {expected_version} ({code}) and application flags")


def links_and_providers(badging, manifest, channel):
    app_id, name, scheme, _ = CHANNELS[channel]
    if f"application-label:'{name}'" not in badging.splitlines():
        raise SystemExit("Unexpected application label")

    def attributes(key):
        return sorted(re.findall(rf'android:{key}\([^)]*\)="([^"]*)"', manifest))

    authorities = [app_id + suffix for suffix in (".androidx-startup", ".fileprovider", ".mlkitinitprovider")]
    if attributes("authorities") != authorities:
        raise SystemExit("Missing or unexpected provider authority")
    public = channel == "production"
    verified = re.findall(r"android:autoVerify\([^)]*\)=((?:\(type 0x12\))?\S+)", manifest)
    if (attributes("scheme") != sorted([scheme] + (["https"] if public else []))
            or attributes("host") != (["homefellow.org", "join"] if public else ["join"])
            or attributes("pathPrefix") != (["/join"] if public else [])
            or (public and verified not in (["true"], ["0xffffffff"], ["(type 0x12)0xffffffff"]))
            or (not public and verified)):
        raise SystemExit("Unexpected invitation links")
    print(f"  Verified {name}, invite links and provider authorities")


def build_config(apk, aapt2, channel, explicit):
    """Read the APK's actual field values, even after building another channel."""
    app_id, _, scheme, label = CHANNELS[channel]
    mailbox = PRODUCTION if channel == "production" else os.getenv("HF_MAILBOX_ADDRESS", "")
    wake = os.getenv("HF_WAKE_RELAY", "") if channel == "staging" else ""
    if channel == "staging" and not (mailbox.startswith("https://") and wake.startswith("https://")):
        raise SystemExit("Set HF_MAILBOX_ADDRESS and HF_WAKE_RELAY to the expected staging HTTPS origins")
    expected = dict(APPLICATION_ID=app_id, BUILD_TYPE="debug" if channel == "development" else "release",
                    INVITE_SCHEME=scheme, ISOLATED=channel != "production", MAILBOX=mailbox,
                    HTTPS_ONLY=not mailbox.startswith("http://"), WAKE_RELAY=wake)
    if explicit:
        expected.update(BUILD_LABEL=label, MODEL_BASE_URL=os.getenv(
            "HF_MODEL_BASE_URL", "https://releases.homefellow.org/models"))
    # The SDK dumps one class at a time. Keep only BuildConfig's static fields.
    dexdump = Path(aapt2).with_name("dexdump")
    fields = {}
    reading = False
    count = 0
    with subprocess.Popen([dexdump, "-e", "-n", apk], stdout=subprocess.PIPE) as dump:
        for line in dump.stdout:
            if line.startswith(b"  Class descriptor"):
                reading = line.rstrip().endswith(b"'Lorg/homefellow/app/BuildConfig;'")
                count += int(reading)
            elif reading:
                field, _, value = line.strip().partition(b": ")
                if field.rstrip() == b"name":
                    key = value.decode().strip("'")
                elif field.rstrip() == b"value":
                    fields[key] = value.decode()
                elif line.startswith(b"  Instance fields"):
                    reading = False
        if dump.wait() or count != 1:
            raise SystemExit("Cannot identify packaged BuildConfig")
    for key, value in expected.items():
        if fields.get(key) != json.dumps(value):
            raise SystemExit(f"Wrong packaged {key} for {channel}")
    print(f"  Verified {channel} BuildConfig and service endpoints")


def libraries(zf, channel="production"):
    debug = channel == "development"
    names = set(zf.namelist())
    if len(names) != len(zf.infolist()):
        raise SystemExit("Duplicate APK entries")
    if debug and not any(re.fullmatch(r"lib/(arm64-v8a|armeabi-v7a|x86_64)/libhomefellow_ffi\.so", name)
                         for name in names):
        raise SystemExit("Missing Debug native core")
    required = [] if debug else [
        "lib/arm64-v8a/libhomefellow_ffi.so",
        "lib/arm64-v8a/libc++_shared.so",
        "lib/armeabi-v7a/libhomefellow_ffi.so",
    ]
    missing = [r for r in required if r not in names]
    if missing:
        raise SystemExit(f"Release APK missing required native library entries: {missing}")

    # Inspect the actual header, even for a library filed under the right ABI.
    for info in zf.infolist():
        if debug or not info.filename.startswith("lib/") or info.is_dir():
            continue
        abi = info.filename.split("/")[1]
        if abi not in {"arm64-v8a", "armeabi-v7a"} or not info.filename.endswith(".so"):
            raise SystemExit("Unexpected native APK entry: " + info.filename)
        data = zf.read(info)
        arm64 = abi == "arm64-v8a"
        elf_class, machine = (2, 183) if arm64 else (1, 40)
        if (len(data) < 64 or data[:4] != b"\x7fELF" or data[4] != elf_class
                or data[5] != 1 or struct.unpack_from("<H", data, 18)[0] != machine):
            raise SystemExit(f"Wrong ELF ABI for {info.filename}")
        if not arm64:
            continue
        if info.compress_type != zipfile.ZIP_STORED:
            raise SystemExit(f"Release APK {info.filename} must be uncompressed for 16 KB alignment")
        e_phoff = struct.unpack_from("<Q", data, 32)[0]
        e_phentsize, e_phnum = struct.unpack_from("<HH", data, 54)
        if e_phentsize < 56 or e_phoff + e_phnum * e_phentsize > len(data):
            raise SystemExit(f"Invalid ELF headers in {info.filename}")
        load_aligns = []
        for idx in range(e_phnum):
            off = e_phoff + idx * e_phentsize
            p_type = struct.unpack_from("<I", data, off)[0]
            if p_type == 1:  # PT_LOAD
                load_aligns.append(struct.unpack_from("<Q", data, off + 48)[0])
        if not load_aligns or any(a < 16384 or a % 16384 != 0 for a in load_aligns):
            raise SystemExit(f"Release APK {info.filename} fails 16 KB ELF LOAD alignment: {load_aligns}")

    dex_files = [n for n in names if n.endswith(".dex")]
    if "classes.dex" not in dex_files:
        raise SystemExit("Release APK contains no .dex files")
    if channel == "production":
        # Follow the checked-in worker routes without copying their hostnames into app sources.
        services = Path(__file__).resolve().parents[3] / "services"
        forbidden = []
        for worker in ("mailbox", "wake"):
            config = (services / worker / "wrangler.staging.toml").read_text()
            route = re.search(r'pattern\s*=\s*"([^"]+)"', config)
            if not route:
                raise SystemExit(f"Missing staging route for {worker}")
            forbidden.append(route[1].encode())
    else:
        forbidden = [b"mailbox.homefellow.org", b"wake.homefellow.org"]
    for dex in dex_files:
        data = zf.read(dex)
        if not data.startswith(b"dex\n"):
            raise SystemExit(f"Missing DEX header in {dex}")
        if not debug and b"Lorg/homefellow/app/DebugCommands;" in data:
            raise SystemExit(f"Debug receiver code in {dex}")
        lower = data.lower()
        if any(host in lower for host in forbidden):
            raise SystemExit(f"Unexpected cross-channel endpoint in {dex}")

    print("  Verified native core and DEX exclusions" if debug else
          "  Verified ARM ABIs, 16 KB ELF LOAD alignment and DEX exclusions")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("apk")
    parser.add_argument("aapt2")
    parser.add_argument("version")
    parser.add_argument("code", nargs="?")
    parser.add_argument("--channel", choices=CHANNELS)
    args = parser.parse_args()
    channel = args.channel or "production"
    badging = subprocess.check_output([args.aapt2, "dump", "badging", args.apk], text=True)
    manifest = subprocess.check_output(
        [args.aapt2, "dump", "xmltree", args.apk, "--file", "AndroidManifest.xml"], text=True
    )
    metadata(badging, manifest, args.version, args.code, channel)
    links_and_providers(badging, manifest, channel)
    with zipfile.ZipFile(args.apk) as package:
        libraries(package, channel)
    build_config(args.apk, args.aapt2, channel, args.channel is not None)
