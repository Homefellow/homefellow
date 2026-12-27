"""Observe XCTest output for one serial simulator bookmark test. Only Xcode decides its outcome."""
from concurrent.futures import ThreadPoolExecutor
import json
import re
import selectors
import subprocess
import sys
import time


START = ("Test Case '-[HomefellowUITests.HouseholdEntryUITests "
         "testSavedVehicleReturnsToItsAreaAndKeepsBookmark]' started.")
ACTIVITY = re.compile(r"t =\s*([0-9]{1,6}\.\d{1,3})s\s+(.+)")
UDID = r"[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}"
QUIET = (8, 28)  # Seconds without XCTest activity. Never a deadline for the test.


def emit(event, **fields):
    # Only fixed categories and numeric timings. Never include the line, command or probe output.
    sys.stderr.write(json.dumps(dict(bookmark=event, **fields)) + "\n")
    sys.stderr.flush()


def main_thread(report):
    """Classify a macOS sample call graph conservatively. A wait alone needn't mean idle."""
    graph = report.partition("Call graph:")[2].partition("Total number in stack")[0]
    main = re.search(r"^ +([0-9]{1,6}) Thread_.*?com\.apple\.main-thread\b.*$", graph, re.M)
    if not main or int(main[1]) < 2:
        return "unknown"
    tree = re.split(r"^ +\d+ Thread_|\n\n", graph[main.end():], 1, re.M)[0]
    frames = re.findall(r"^([ +!:|]+)([0-9]{1,6}) (.+)$", tree, re.M)
    if len(frames) < 2:
        return "unknown"
    total = int(main[1])
    # Count leaf samples only. Calling a framework or spending CPU on a worker
    # doesn't establish that the main thread was busy.
    in_loop = False
    busy = 0
    for i, (indent, number, name) in enumerate(frames):
        count = int(number)
        if count == total and name.startswith("__CFRunLoopServiceMachPort "):
            in_loop = True
        if i + 1 < len(frames) and len(frames[i + 1][0]) > len(indent):
            continue
        if in_loop and count == total and re.match(r"mach_msg2?_trap ", name):
            return "idle"
        if re.search(r"\(in (Homefellow(?:\.debug\.dylib)?|SwiftUI(?:Core)?|AttributeGraph)\)", name):
            busy += count
    return "busy" if busy > total / 2 else "unknown"


def probe(*command):
    try:
        result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                timeout=5, text=True, errors="replace")
    except subprocess.TimeoutExpired:
        return "timeout", ""
    except OSError:
        return "unavailable", ""
    return ("ok", result.stdout) if result.returncode == 0 else ("error", "")


def process(rows, device, name):
    # A name alone could select the app on a second simulator. Reject ambiguity.
    path = rf".*/Devices/{device}/data/Containers/Bundle/Application/{UDID}/{name}\.app/{name}"
    matches = re.findall(rf"^ *([1-9]\d*) +{path}$", rows, re.M)
    return matches[0] if len(matches) == 1 else None


def sample(pid, quiet):
    if not pid or not quiet():  # Discovery may finish after a new activity or case.
        return "unknown"
    status, report = probe("sample", str(pid), "1", "5", "-file", "/dev/stdout")
    return main_thread(report) if status == "ok" else status


def simulator(device, quiet):
    start = time.monotonic()
    status, rows = probe("xcrun", "simctl", "spawn", device, "launchctl", "list")
    elapsed = round(time.monotonic() - start, 3)
    # The control plane can answer even when the simulator's UI is stuck.
    pids = re.findall(r"^([1-9]\d*)[ \t]+-?\d+[ \t]+com\.apple\.SpringBoard$", rows, re.M)
    board = sample(pids[0], quiet) if len(pids) == 1 else "unknown"
    return status, elapsed, board


def snapshot(device, driver, quiet, **when):
    if not quiet():
        return
    if not isinstance(device, str) or not re.fullmatch(UDID, device):
        emit("sample", **when, simulator="unknown", springboard="unknown",
             driver="unknown", app="unknown", runner="unknown")
        return
    # The simulator request may itself hang. Discover the two processes from
    # host executable paths independently, without reading process arguments.
    with ThreadPoolExecutor(max_workers=4) as pool:
        sim = pool.submit(simulator, device, quiet)
        host = pool.submit(sample, driver, quiet)
        status, rows = probe("ps", "-Aww", "-o", "pid=,comm=")
        app = pool.submit(sample, process(rows, device, "Homefellow"), quiet)
        runner = pool.submit(sample, process(rows, device, "HomefellowUITests-Runner"), quiet)
        response, elapsed, board = sim.result()
        emit("sample", **when, simulator=response, simulator_s=elapsed, springboard=board, driver=host.result(),
             discovery=status, app=app.result(), runner=runner.result(), still_quiet=quiet())


class Watch:
    def __init__(self, capture):
        self.capture = capture
        self.last = None

    def context(self, now):
        return dict(case_s=round(now - self.start, 3), xctest_s=self.seconds, stage=self.stage)

    def tick(self, now):
        """Called independently of lines arriving, including during unrelated chatter."""
        if self.last is None or self.index == len(QUIET):
            return None
        remaining = self.last + QUIET[self.index] - now
        if remaining > 0:
            return remaining
        self.index += 1
        when = dict(**self.context(now), quiet_s=round(now - self.last, 3),
                    last_progress_s=round(self.last - self.start, 3))
        emit("silence", **when)
        self.capture(**when)
        return 0

    def line(self, line, now):
        line = re.sub(r"\x1b\[[\d;]*m", "", line).strip()
        if line.startswith(("Test Case ", "Test Suite ")):
            self.last = None
            if line == START:
                self.start = self.last = now
                self.stage = "start"
                self.index = self.backs = 0
                self.tap = self.synthesis = self.seconds = None
            return
        if self.last is None or not (step := ACTIVITY.fullmatch(line)):
            return
        if self.index:
            emit("output_resumed", **self.context(now), quiet_s=round(now - self.last, 3))
        self.last, self.index, self.seconds = now, 0, float(step[1])
        action = step[2]
        if action.startswith("Tap "):
            self.tap, self.synthesis = self.seconds, None
            self.stage = "tap"
            if action == 'Tap "household.later" Button':
                self.stage = "later"
                emit("tap", **self.context(now), tap_s=self.tap)
        elif action == 'Check for interrupting elements affecting "BackButton" Button':
            self.backs += 1
            self.stage = f"back{self.backs}"
            emit("tap", **self.context(now), tap_s=self.tap)
        elif action.startswith("Synthesize event"):
            self.synthesis = self.seconds
        elif action == "Wait for org.homefellow.app to idle" and self.synthesis is not None:
            if self.stage.startswith("back") or self.stage == "later":
                self.stage += "_idle"
                emit("idle_wait", **self.context(now), tap_s=self.tap, synthesis_s=self.synthesis)
            self.tap = self.synthesis = None
        elif action.startswith("Waiting "):
            self.stage = "lookup"
            if action.endswith('for "household.later" Button to exist'):
                self.stage = "later_lookup"
                emit("lookup", **self.context(now))
        elif action.startswith("App event loop idle notification not received"):
            emit("idle_missing", **self.context(now))
        elif action.startswith("App animations complete notification not received"):
            emit("animations_missing", **self.context(now))
        elif action.startswith("Tear Down"):
            self.last = None


def run(command, *, cwd, env, device):
    """Relay each byte to its original stream, including partial lines and non-UTF-8."""
    with (subprocess.Popen(command, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child,
          selectors.DefaultSelector() as streams, ThreadPoolExecutor(max_workers=1) as worker):
        def capture(**when):
            last = watch.last

            def quiet():
                return watch.last == last and child.poll() is None

            worker.submit(snapshot, device, child.pid, quiet, **when)

        watch = Watch(capture)
        pending = {}
        for pipe, output in ((child.stdout, sys.stdout), (child.stderr, sys.stderr)):
            streams.register(pipe, selectors.EVENT_READ, output.buffer)
            pending[pipe] = b""
        while streams.get_map():
            for key, _ in streams.select(watch.tick(time.monotonic())):
                pipe = key.fileobj
                chunk = pipe.read1(65536)
                if not chunk:
                    streams.unregister(pipe)
                    continue
                key.data.write(chunk)
                key.data.flush()
                lines = (pending[pipe] + chunk).split(b"\n")
                pending[pipe] = lines.pop()[:4096]
                for line in lines:
                    watch.line(line.decode(errors="replace"), time.monotonic())
        return subprocess.CompletedProcess(child.args, child.wait())
