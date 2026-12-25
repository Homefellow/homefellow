"""Check package direction without starting Gradle or needing an Android SDK."""
import io
import re
import runpy
import struct
import unittest
import zipfile

from clients import APP

ROOT = APP / "android/app/src/main/java/org/homefellow/app"
STATE = {
    "HomeState.kt", "DeviceAccess.kt", "home/VisitEditor.kt",
    "screen/ScreenData.kt", "screen/ScreenFeed.kt", "notify/ReminderAccess.kt",
    "notify/BackgroundStep.kt", "notify/ReminderDelivery.kt",
}


def violation(path, source):
    code = re.sub(r"/\*.*?\*/|//[^\n]*", "", source, flags=re.S)
    if path.startswith("core/"):
        imports = re.findall(r"import\s+org\.homefellow\.app\.(\w+|\*)", code)
        if set(imports) - {"core", "ThisDevice", "BuildConfig", "LocalReset"}:
            return "core depending on a feature"
    if path.startswith("core/") or path in STATE or path.endswith("Worker.kt"):
        if re.search(r"androidx\.(compose|activity|lifecycle)\b|android\.app\.Activity\b|"
                     r"\b(Composable|HomePresentation|HomeModel|ViewModel|MainActivity)\b", code):
            return "screen or worker data tied to UI lifetime"
    if path != "core/Household.kt" and re.search(r"(?<!class )\b(?:CopyOwner|AndroidCopy)\s*(?:<[^>]+>)?\s*\(", code):
        return "second owner"
    if path != "core/Core.kt" and re.search(r"\bCoreSession\s*(?:\.\s*open|::\s*open)\b", code):
        return "second session"
    if path not in {"core/Core.kt", "core/AndroidCopy.kt"}:
        # The guided question has a distinct HomeQuestionCardModel.Core variant.
        if re.search(r"(?<!class )(?<!\.)\bCore\s*\(|\bapp\.core\.Core\s*\(|::Core\b|"
                     r"\bimport\s+\S+\.core\.Core\s+as\b", code):
            return "direct handle construction"
    return None


class AndroidLayers(unittest.TestCase):
    def test_one_owner_and_no_ui_in_state_or_workers(self):
        files = {path.relative_to(ROOT).as_posix(): path for path in ROOT.rglob("*.kt")}
        self.assertFalse((STATE | {"core/Household.kt", "notify/SyncWorker.kt",
                                   "notify/ReminderWorker.kt"}) - files.keys())
        for name, path in files.items():
            with self.subTest(file=name):
                self.assertIsNone(violation(name, path.read_text()))

    def test_reject_dependency_changes(self):
        for name, text in [
            ("core/Helpers.kt", "import org.homefellow.app.home.HomeRequests as Requests"),
            ("screen/ScreenData.kt", "import androidx.compose.ui.graphics.Color"),
            ("home/VisitEditor.kt", "val phone: HomeModel"),
            ("notify/NewWorker.kt", "val owner: org.homefellow.app.HomePresentation"),
            ("MainActivity.kt", "CopyOwner<Core>(driver)"),
            ("core/Helpers.kt", "CoreSession.open { handle }"),
            ("screen/New.kt", "Core (dir, keys, http, true)"),
            ("settings/Reset.kt", "import org.homefellow.app.core.Core as Transport"),
        ]:
            with self.subTest(file=name):
                self.assertIsNotNone(violation(name, text))


class PackagedAssets(unittest.TestCase):
    def test_no_tools_stale_catalogs_or_missing_font_notices(self):
        verify = runpy.run_path(str(APP / "android/scripts/verify-assets.py"))
        files = {"assets/" + path.relative_to(verify["ROOT"]).as_posix(): path.read_bytes()
                 for path in verify["runtime_files"]()}

        def expect_failure(reason, name, data):
            changed = dict(files)
            if data is None:
                del changed[name]
            else:
                changed[name] = data
            apk = io.BytesIO()
            with zipfile.ZipFile(apk, "w") as package:
                for path, content in changed.items():
                    package.writestr(path, content)
            with self.assertRaisesRegex(SystemExit, reason):
                verify["check"](apk)

        expect_failure("Missing .*OFL-onest", "assets/fonts/OFL-onest.txt", None)
        expect_failure("unexpected .*vpic_check", "assets/lists/vpic_check.py", b"# example")
        expect_failure("differs from source", "assets/lists/models.json", b"{}")


class ReleasePackage(unittest.TestCase):
    def test_packaged_identity_version_and_flags(self):
        verify = runpy.run_path(str(APP / "android/scripts/verify-release.py"))["metadata"]
        header = "package: name='org.homefellow.app' versionCode='22' versionName='1.0.0'"
        manifest = 'A: android:allowBackup(0x01010280)=false'
        verify(header, manifest, "1.0.0", "22")
        verify(header, manifest.replace("false", "(type 0x12)0x0"), "1.0.0")
        for badging, flags in [
            (header.replace("app'", "other'"), manifest),
            (header.replace("1.0.0", "1.0.1"), manifest),
            (header.replace("22", "23"), manifest),
            (header, ""),
            (header, manifest.replace("false", "true")),
            (header, manifest + "\nA: android:debuggable(0x0101000f)=true"),
            (header, manifest + "\nA: android:testOnly(0x0)=(type 0x12)0xffffffff"),
            (header, manifest + "\norg.homefellow.app.DebugCommands"),
        ]:
            with self.subTest(badging=badging, flags=flags), self.assertRaises(SystemExit):
                verify(badging, flags, "1.0.0", "22")

    def test_native_contents(self):
        verify = runpy.run_path(str(APP / "android/scripts/verify-release.py"))["libraries"]
        core = "lib/arm64-v8a/libhomefellow_ffi.so"
        small = "lib/armeabi-v7a/libhomefellow_ffi.so"
        runtime = "lib/arm64-v8a/libc++_shared.so"

        def library(machine, align=16384):
            data = bytearray(120)
            data[:6] = b"\x7fELF" + bytes([2 if machine == 183 else 1, 1])
            struct.pack_into("<H", data, 18, machine)
            struct.pack_into("<Q", data, 32, 64)
            struct.pack_into("<HH", data, 54, 56, 1)
            struct.pack_into("<I", data, 64, 1)
            struct.pack_into("<Q", data, 112, align)
            return data

        def check(changes):
            members = {core: library(183), small: library(40), runtime: library(183),
                       "classes.dex": b"dex\n"}
            buf = io.BytesIO()
            with zipfile.ZipFile(buf, "w") as apk:
                for path, data in (members | changes).items():
                    if data is not None:
                        apk.writestr(path, data)
            with zipfile.ZipFile(buf) as apk:
                verify(apk)

        check({})
        for change in [{small: None}, {core: None}, {runtime: None},
                       {small: library(183)}, {core: library(40)}, {runtime: library(183, 4096)},
                       {"lib/x86_64/other.so": b""}, {"classes.dex": None},
                       {"classes2.dex": b"dex\nLorg/homefellow/app/DebugCommands;"}]:
            with self.subTest(member=next(iter(change))), self.assertRaises(SystemExit):
                check(change)
