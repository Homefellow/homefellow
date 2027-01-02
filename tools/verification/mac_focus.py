"""Run portable macOS XCTest methods on the same offline Swift image as test-apple-linux.sh."""
import os
from pathlib import Path
import re
import subprocess
import sys

# Keep this small enough to compile as one module on every edit. An empty tuple
# means the entire file. Some files mix framework views and plain Swift rules.
RULES = {
    "App/MacFront": (),
    "App/MacPreviewSeed": (),
    "App/MacRouter": ("MacWidthTier", "MacToastTiming"),
    "App/MacSafeguards": ("MacChildRules", "MacEditDiff"),
    "App/MacSettingsRules": ("MacSettingsTabs", "MacScreenCode"),
    "App/MacSetupRules": ("FirstDay",),
    "Design/MacAssets": ("MacCalendarMath",),
    "Design/MacControls": ("MacSearchWidth",),
    "Design/MacTypography": ("MacColumnsWidth",),
    "Screens/MacCalendarView": ("MacMonthCell", "MacMonthColumn", "MacWeekend"),
    "Screens/MacEntityPage": ("MacPageLayout",),
}
TESTS = {
    "MacAppTests": ("testWeekStartRespectsSundayAndMonday", "testMonthGridCoversWholeMonthAndAlignsToWeekStart"),
    "MacContactsPhotosShellTests": ("testCatchingUpWhenTheMacComesBackToTheFront",
                                   "testTheNoteAtTheFootStaysEightSecondsOrTwentyWithVoiceOver"),
    "MacLargeLayoutTests": ("testTheWindowsWidthTiers", "testTheSettingsWindowsSectionGroups"),
    "MacPolishLayoutTests": ("testAListColumnGivesWayBeforeTheDetailRunsOffTheWindow", "testAPageIsTwoColumnsFrom760"),
    "MacRoundFourLayoutTests": ("testTheMonthsCellsDropToDotsBelowAWordsWidth",),
    "MacRoundThreeLayoutTests": ("testTheMonthsColumnReadsOnThroughTheWeek", "testTheSearchFoldsBesideTheInspector"),
    "MacRoundTwoLayoutTests": ("testThePreviewColoursEveryoneTheAgendaNames",),
    "MacSafeguardsTests": ("testAChildsMacManagesNoOne", "testEditKeepsWhatWasntTouched"),
    "MacSettingsTests": ("testTheTabsFollowTheIPhonesSectionsAndWhoIsHere", "testTheGrownUpsCodeIsTypedTwice"),
    "MacSetupTests": ("testTheFirstDayCardShowsForAWeekOnAGrownUpsOwnMacAndCanBePutAway",
                      "testTheFirstDayCardOffersOnlyPeopleAndDevicesAndNeverMoreThanTwo",
                      "testTheFirstDayCardIsKeptOnThisMacOnlyAndForgottenWithTheHousehold"),
    "MacShellGeometryTests": ("testSaturdayAndSundayAreTheWeekend",),
    "MacToolbarCrashTests": ("testTheSearchFoldsWhereTheToolbarIsFull",),
}
INPUTS = {f"apps/macos/{key}.swift": names for key, names in RULES.items()}
INPUTS.update({f"apps/macos/Tests/{key}.swift": names for key, names in TESTS.items()})
SHARED = {
    "apps/apple/Sources/Values/Dates.swift": (),
    "apps/ios/Core/CoreRunner.swift": ("CoreRunner",),
    "apps/ios/Core/Models/Home.swift": ("EntityType",),
    "apps/ios/Core/Models/Values.swift": ("Field",),
    "apps/ios/Core/Wording.swift": ("Formatters",),
    "apps/ios/Screens/Setup/SetupDraft.swift": ("String",),
}


def read(path):
    p = Path(path)
    if not p.is_file() or p.resolve() != p.absolute():
        raise ValueError(f"Missing or linked Mac check input {path}")
    return p.read_bytes().decode()


def parts(source, names):
    """Keep exact, uniquely named declarations at the app's usual indentation."""
    if not names:
        return [source], []
    spans = []
    for name in names:
        pattern = (rf"^    func {name}\(\)(?: throws)? \{{\n.*?^    \}}$" if name.startswith("test")
                   else rf"^(?:enum|extension|protocol|final class) {name}\b[^\n]*\{{\n.*?^\}}$")
        matches = list(re.finditer(pattern, source, re.M | re.S))
        if len(matches) != 1:
            raise ValueError(f"Expected one portable Swift declaration for {name}")
        spans.append(matches[0].span())
    included, remainder = [], []
    start = 0
    for a, b in sorted(spans):
        remainder.append(source[start:a])
        included.append(source[a:b])
        start = b
    return included, remainder + [source[start:]]


def scope(path, base=None):
    """Report whether a test applies and whether the edit is confined to its inputs."""
    if path not in INPUTS:
        return False, False
    names = INPUTS[path]
    try:
        current = parts(read(path), names)
        if not names or not base:
            return True, not names
        earlier = subprocess.run(["git", "show", f"{base}:{path}"], capture_output=True)
        if earlier.returncode:
            return True, False
        old = parts(earlier.stdout.decode(), names)
    except (OSError, ValueError):
        return False, False
    changed = current[0] != old[0]
    return changed, changed and current[1] == old[1]


def program():
    lines = ["import Foundation", "import XCTest"]
    methods = []
    body = []
    for path, names in {**SHARED, **INPUTS}.items():
        source = read(path)
        blocks, _ = parts(source, names)
        for block in blocks:
            # A Linux-only result must not stand in for a different Mac branch.
            conditions = re.findall(r"^[ \t]*#(?:if|else|elseif)\b.*$", block, re.M)
            if conditions and conditions != ["#if DEBUG"]:
                raise ValueError(f"Platform-specific code needs native verification in {path}")
            target = lines
            if "/Tests/" in path:
                name = block.split("func ", 1)[1].split("(")[0]
                if not re.search(r"^ +XCTAssert\w*\(", block, re.M) or name in methods:
                    raise ValueError(f"Empty or duplicate portable test {name}")
                methods.append(name)
                target = body
            line = source.count("\n", 0, source.index(block)) + 1
            target.extend([f'#sourceLocation(file: "{path}", line: {line})', block, "#sourceLocation()"])
    # Linux XCTest uses an explicit registry. Keep actor-isolated Mac methods
    # on the main thread and preserve throwing tests.
    lines += ["@MainActor final class Portable: XCTestCase {", *body, "}", """
func test(_ name: String, _ method: @escaping @MainActor (Portable) -> () throws -> Void)
    -> (String, (Portable) -> () throws -> Void) {
    (name, { t in { try MainActor.assumeIsolated { try method(t)() } } })
}
XCTMain([testCase([
"""]
    lines += [f'test("{name}", Portable.{name}),' for name in methods]
    lines += ["])])"]
    return "\n".join(lines), methods


def passed(output, methods):
    hits = re.findall(r"^Test Case 'Portable\.(\w+)' (\w+) \(", output, re.M)
    summaries = re.findall(r"^Test Suite 'All tests' (\w+) at .*\n[ \t]+Executed (.*) in ", output, re.M)
    return (bool(methods) and sorted(hits) == sorted((name, "passed") for name in methods)
            and summaries == [("passed", f"{len(methods)} tests, with 0 failures (0 unexpected)")])


def run(paths):
    if not paths or not all(p in INPUTS for p in paths):
        raise ValueError("No supported Mac rule or test selected")
    source, methods = program()
    # Only Swift source enters the disposable container. No mounted checkout,
    # shared directory, secrets, network or image downloads.
    cmd = ["docker", "run", "-i", "--rm", "--pull=never", "--network=none", "--read-only",
           "--tmpfs", "/tmp:rw,exec,size=512m", "--cpus=2", "--memory=2g", "--pids-limit=128",
           "--user", f"{os.getuid()}:{os.getgid()}", "--cap-drop=ALL", "--security-opt=no-new-privileges",
           "-e", "HOME=/tmp", "-w", "/tmp", "swift:6.2-noble", "timeout", "45", "bash", "-ec",
           "cat > main.swift; swiftc -swift-version 5 -DDEBUG main.swift -o check; ./check"]
    result = subprocess.run(cmd, env={"PATH": os.defpath}, input=source, text=True, stdout=subprocess.PIPE)
    print(result.stdout, end="")
    if result.returncode:
        return 2 if result.returncode in (124, 125, 126, 127) else 1
    if not passed(result.stdout, methods):
        raise ValueError("Missing or incomplete portable XCTest results")
    print(f"Verified {len(methods)} portable Mac tests. Full macOS CI still required.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(run(sys.argv[1:]))
    except (ValueError, OSError) as error:
        print("Portable macOS verification unavailable:", error, file=sys.stderr)
        sys.exit(2)
