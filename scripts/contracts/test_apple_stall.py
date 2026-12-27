"""Offline XCTest streams and synthetic macOS probes. No Apple tools required."""
import io
from itertools import product
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import threading
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/harness"))
import apple_stall as stall


DEVICE = "01234567-1234-1234-1234-123456789ABC"
OTHER = "FEDCBA98-1234-1234-1234-123456789ABC"
APP = "Homefellow"
RUNNER = "HomefellowUITests-Runner"
START = ("Test Case '-[HomefellowUITests.HouseholdEntryUITests "
         "testSavedVehicleReturnsToItsAreaAndKeepsBookmark]' started.")
END = START.replace("started.", "passed (28.234 seconds).")
BACK = 'Check for interrupting elements affecting "BackButton" Button'
IDLE = "Wait for org.homefellow.app to idle"
LOOKUP = 'Waiting 5.0s for "household.later" Button to exist'
LATER = 'Tap "household.later" Button'
GRAPH = """Private header
Call graph:
    12 Thread_1234   DispatchQueue_1: com.apple.main-thread  (serial)
    + 12 main (in Homefellow)
"""
WAIT = """    +   12 __CFRunLoopServiceMachPort (in CoreFoundation)
    +     12 mach_msg2_trap (in libsystem_kernel.dylib)
"""


def row(pid, name, device=DEVICE):
    return f"  {pid} /Private/Devices/{device}/data/Containers/Bundle/Application/{OTHER}/{name}.app/{name}"


class Capture(unittest.TestCase):
    def setUp(self):
        self.log = self.enterContext(patch.object(sys, "stderr", io.StringIO()))
        self.samples = []
        self.watch = stall.Watch(lambda **fields: self.samples.append(fields))

    def events(self, kind):
        return [e for e in map(json.loads, self.log.getvalue().splitlines()) if e["bookmark"] == kind]

    def activity(self, seconds, action):
        self.watch.line(f"    t =    {seconds:.2f}s   {action}", 100 + seconds)

    def test_clean_back_and_later_use_request_times_and_only_post_synthesis_waits(self):
        self.watch.line(START, 100)
        for n in (1, 2):
            self.activity(n, "Tap Button (First Match)")
            self.activity(n + .01, IDLE)
            self.activity(n + .1, BACK)
            self.activity(n + .2, "Synthesize event")
            self.activity(n + .5, IDLE)
        self.activity(3, LOOKUP)
        self.activity(4, LATER)
        self.activity(4.1, "Synthesize event")
        self.activity(4.4, IDLE)
        self.watch.line(END, 105)
        self.watch.tick(150)
        self.assertEqual(self.samples, [])
        self.assertEqual([(e["stage"], e["tap_s"], e["synthesis_s"], e["xctest_s"])
                          for e in self.events("idle_wait")],
                         [("back1_idle", 1, 1.2, 1.5), ("back2_idle", 2, 2.2, 2.5), ("later_idle", 4, 4.1, 4.4)])
        self.assertEqual(self.events("lookup")[0]["xctest_s"], 3)

    def test_sustained_silence_despite_noise_and_delayed_progress(self):
        self.watch.line(START, 100)
        self.activity(24.77, LATER)
        self.activity(25.05, "Synthesize event")
        self.activity(25.35, IDLE)
        self.watch.line("Private chatter", 132)
        self.assertGreater(self.watch.tick(133), 0)
        self.assertFalse(self.samples)
        for now in (133.35, 139, 153.35, 170):
            self.watch.tick(now)
        self.assertEqual([(e["stage"], e["xctest_s"], e["quiet_s"]) for e in self.samples],
                         [("later_idle", 25.35, 8), ("later_idle", 25.35, 28)])
        self.activity(85.39, "App event loop idle notification not received, will attempt to continue.")
        self.assertEqual(self.events("output_resumed")[0]["quiet_s"], 60.04)
        self.assertEqual(self.samples[0]["last_progress_s"], 25.35)
        self.assertEqual(self.events("idle_missing")[0]["xctest_s"], 85.39)
        self.activity(86, 'Waiting 5.0s for "Private" Button to exist')
        self.watch.tick(194)
        self.assertEqual(self.samples[-1]["stage"], "lookup")
        self.assertNotIn("Private", self.log.getvalue())

    def test_disarm_on_case_boundaries_or_teardown_even_if_summary_missing(self):
        other = START.replace("HouseholdEntry", "Different")
        for boundary in (END, other, "Test Suite 'Private' started.", "t = 1.00s Tear Down"):
            self.watch.line(START, 100)
            self.watch.line(boundary, 101)
            self.watch.tick(180)
        self.watch.line(START.replace("Bookmark", "BookmarkExtra"), 181)
        self.activity(82, LATER)
        self.watch.tick(200)
        self.assertFalse(self.samples)
        self.assertEqual(self.log.getvalue(), "")

    def test_main_thread_wait_busy_blocked_and_absent(self):
        self.assertEqual(stall.main_thread(GRAPH + WAIT), "idle")
        self.assertEqual(stall.main_thread(GRAPH + "    +   12 work (in Homefellow.debug.dylib)"), "busy")
        blocked = GRAPH + "    +   12 update (in SwiftUI)\n    +     12 __ulock_wait (in libsystem_kernel)"
        worker = "\n    12 Thread_2   DispatchQueue_2: Private\n" + WAIT
        for report in ("", WAIT, GRAPH, blocked + worker, (GRAPH + WAIT).replace("main-thread", "other"),
                       GRAPH + WAIT.replace("12", "6")):
            self.assertEqual(stall.main_thread(report), "unknown")

    def test_scoped_independent_probes_discard_paths_ids_and_traces(self):
        ready = threading.Barrier(4, timeout=3)
        seen = []

        def fake(*args):
            if args[0] == "ps":
                return "ok", "\n".join((row(111, APP), row(222, RUNNER), row(333, APP, OTHER)))
            seen.append(args)
            ready.wait()  # All three samples must start even if simctl hangs.
            if args[0] == "xcrun":
                return "timeout", "Private"
            return "ok", GRAPH + WAIT

        with patch.object(stall, "probe", fake):
            stall.snapshot(DEVICE, 444, lambda: True)
        self.assertIn(("xcrun", "simctl", "spawn", DEVICE, "launchctl", "list"), seen)
        self.assertCountEqual([a[1] for a in seen if a[0] == "sample"], ["111", "222", "444"])
        event, = self.events("sample")
        self.assertIsInstance(event.pop("simulator_s"), float)
        self.assertEqual(event, dict(bookmark="sample", app="idle", runner="idle", driver="idle",
                                     simulator="timeout", springboard="unknown", discovery="ok", still_quiet=True))

    def test_simulator_reply_and_scoped_ui_sample_are_separate(self):
        rows = "10\t0\tcom.apple.SpringBoard\n11\t0\tcom.apple.SpringBoard.Other\n12\t0\tPrivate"
        with patch.object(stall, "probe", side_effect=[("ok", rows), ("ok", GRAPH + WAIT)]) as probe:
            status, _, board = stall.simulator(DEVICE, lambda: True)
        self.assertEqual((status, board), ("ok", "idle"))
        self.assertEqual(probe.call_args.args, ("sample", "10", "1", "5", "-file", "/dev/stdout"))
        with patch.object(stall, "probe", return_value=("ok", rows + "\n" + rows)) as probe:
            status, _, board = stall.simulator(DEVICE, lambda: True)
        self.assertEqual((status, board), ("ok", "unknown"))
        self.assertEqual(probe.call_count, 1)

    def test_progress_during_discovery_does_not_sample_the_next_case(self):
        progress = threading.Event()
        pids = []

        def fake(*args):
            if args[0] == "ps":
                progress.set()
                return "ok", row(111, APP) + "\n" + row(222, RUNNER)
            if args[0] == "sample":
                pids.append(args[1])
            return "ok", ""

        with patch.object(stall, "probe", fake):
            stall.snapshot(DEVICE, 444, lambda: not progress.is_set())
            stall.snapshot(DEVICE, 555, lambda: False)
        self.assertTrue(set(pids) <= {"444"})
        event, = self.events("sample")
        self.assertFalse(event["still_quiet"])
        self.assertEqual((event["app"], event["runner"]), ("unknown", "unknown"))

    def test_missing_or_ambiguous_targets_do_not_broaden_scope(self):
        with patch.object(stall, "probe") as probe:
            for device in (None, "", "booted", ".*", DEVICE + "/bad"):
                stall.snapshot(device, 444, lambda: True)
            probe.assert_not_called()
        for rows in ("", row(111, APP, OTHER), row(111, APP) + "\n" + row(222, APP), row(111, APP) + "Extra"):
            self.assertIsNone(stall.process(rows, DEVICE, APP))
        self.assertTrue(all(e["app"] == "unknown" for e in self.events("sample")))

    def test_tool_errors_are_advisory_and_private(self):
        for error, result in ((FileNotFoundError("Private"), "unavailable"),
                              (subprocess.TimeoutExpired("Private", 5), "timeout")):
            with patch.object(subprocess, "run", side_effect=error):
                stall.snapshot(DEVICE, 444, lambda: True)
            event = self.events("sample")[-1]
            self.assertEqual((event["app"], event["driver"], event["simulator"]), ("unknown", result, result))
        self.assertNotIn("Private", self.log.getvalue())

    def test_discovery_without_a_unique_match_differs_from_an_unclassified_stack(self):
        def fake(*args):
            if args[0] == "ps":
                return "ok", rows
            return "ok", GRAPH + "    +   12 sleep (in Private)"

        for rows in (row(111, APP), row(111, APP) + "\n" + row(222, RUNNER) + "\n" + row(333, RUNNER)):
            with patch.object(stall, "probe", fake):
                stall.snapshot(DEVICE, 444, lambda: True)
            event = self.events("sample")[-1]
            self.assertEqual((event["discovery"], event["app"], event["runner"]), ("ok", "unknown", "no_unique_match"))
        self.assertNotIn("Private", self.log.getvalue())


class Streaming(unittest.TestCase):
    def relay(self, program, device=None):
        with (io.TextIOWrapper(io.BytesIO()) as out, io.TextIOWrapper(io.BytesIO()) as err,
              patch.object(sys, "stdout", out), patch.object(sys, "stderr", err)):
            result = stall.run([sys.executable, "-IB", "-c", program], cwd=".", env={}, device=device)
            return result.returncode, out.buffer.getvalue(), err.buffer.getvalue()

    def test_retained_writer_neither_holds_the_result_nor_loses_the_tail(self):
        # Own the extra writer here so the test never needs to orphan a grandchild.
        launch = subprocess.Popen
        for stream, status in product(("stdout", "stderr"), (0, 65)):
            read, write = os.pipe()
            with (self.subTest(stream=stream, status=status), os.fdopen(read, "rb") as reader,
                  os.fdopen(write, "wb") as writer):
                def start(*args, **kwargs):
                    kwargs[stream] = writer
                    driver = launch(*args, **kwargs)
                    setattr(driver, stream, reader)
                    if status:
                        driver.wait(timeout=5)  # Both tails are already queued at the first poll.
                    return driver

                out = ((START + "\n").encode() if status else b"") + b"final\xff"
                program = f"import os; os.write(1, {out!r}); os.write(2, b'warning'); os._exit({status})"
                limit = threading.Timer(3, writer.close)
                limit.start()
                try:
                    with patch.object(subprocess, "Popen", start), patch.object(stall, "QUIET", (.01,)):
                        self.assertEqual(self.relay(program), (status, out, b"warning"))
                    self.assertFalse(writer.closed)
                finally:
                    limit.cancel()
                    limit.join()

    def test_interrupt_and_broken_output_stop_and_reap_the_driver(self):
        class Disconnected(io.BytesIO):
            def write(self, data):
                raise BrokenPipeError

        command = [sys.executable, "-IB", "-c", "import os, time; os.write(1, b'output'); time.sleep(1)"]
        selector = stall.selectors.DefaultSelector
        for error, failure in (
            (KeyboardInterrupt, patch.object(selector, "select", side_effect=KeyboardInterrupt)),
            (BrokenPipeError, patch.object(sys, "stdout", io.TextIOWrapper(Disconnected()))),
        ):
            with (self.subTest(error=error),
                  subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as driver,
                  patch.object(subprocess, "Popen", return_value=driver), failure):
                try:
                    with self.assertRaises(error):
                        stall.run(command, cwd=".", env={}, device=None)
                    self.assertEqual(driver.returncode, -signal.SIGKILL)
                finally:
                    driver.kill()
                    driver.wait()

    def paused(self, prefix, suffix, status, observe, device=None):
        # The driver waits for the observer while stderr may be mid-line.
        program = f"""
import os, select
os.write(2, {prefix!r})
assert select.select([0], [], [], 5)[0] and os.read(0, 1) == b'x'
os.write(2, {suffix!r})
os._exit({status})
"""
        launch = subprocess.Popen
        read, write = os.pipe()
        with (os.fdopen(read, "rb") as control, os.fdopen(write, "wb", buffering=0) as resume,
              patch.object(subprocess, "Popen", lambda *a, **kw: launch(*a, stdin=control, **kw)),
              patch.object(stall, "QUIET", (.01,)), observe(resume)):
            return self.relay(program, device)

    def test_stderr_fragments_survive_taps_and_asynchronous_samples(self):
        prefix = (START + "\nt = 1.00s " + LATER + "\n").encode() + b"warning\xff"
        snapshot = stall.snapshot
        seen = []

        def observe(resume):
            def capture(*args, **kwargs):
                snapshot(*args, **kwargs)
                seen.append(sys.stderr.buffer.getvalue())
                resume.write(b"x")
            return patch.object(stall, "snapshot", capture)

        for suffix in (b" continued\n", b" continued\nnext", b""):
            with self.subTest(suffix=suffix):
                status, out, err = self.paused(prefix, suffix, 65, observe)
                self.assertEqual((status, out), (65, b""))
                self.assertEqual(seen.pop(), prefix)  # Already relayed before the driver resumed.
                raw = b"".join(line for line in err.splitlines(keepends=True) if not line.startswith(b"{"))
                self.assertEqual(raw, prefix + (suffix or b"\n"))
                events = [json.loads(line)["bookmark"] for line in err.splitlines() if line.startswith(b"{")]
                self.assertEqual(events, ["tap", "silence", "sample"])

    def test_worker_start_and_observer_errors_are_private_and_preserve_the_result(self):
        suffix = (END + "\n" + START + "\nt = 2.00s " + LATER + "\n" + END + "\n").encode()
        emit = stall.emit

        def observe(resume):
            def release(event, **fields):
                emit(event, **fields)
                if event == "sample":
                    resume.write(b"x")
            return patch.object(stall, "emit", release)

        for target, name, status in ((threading.Thread, "start", 0), (stall, "ThreadPoolExecutor", 65),
                                      (stall, "snapshot", 65), (stall, "probe", 0)):
            with self.subTest(name=name), patch.object(target, name, side_effect=RuntimeError("Private")):
                result, out, err = self.paused((START + "\n").encode(), suffix, status, observe,
                                               DEVICE if name == "probe" else None)
                self.assertEqual((result, out), (status, b""))
                self.assertNotIn(b"Private", err)
                self.assertIn(suffix, err)
                events = [json.loads(line) for line in err.splitlines() if line.startswith(b"{")]
                self.assertEqual([e["bookmark"] for e in events], ["silence", "sample", "tap"])
                self.assertEqual(events[1]["discovery"], "unavailable")

    def test_watch_failure_does_not_stop_the_raw_relay(self):
        out = (START + "\n").encode() + b"final"
        program = f"import os; os.write(1, {out!r}); os.write(2, b'warning'); os._exit(65)"
        for target, name in ((stall, "Watch"), (stall.Watch, "line"), (stall.Watch, "tick")):
            with self.subTest(name=name), patch.object(target, name, side_effect=RuntimeError("Private")):
                self.assertEqual(self.relay(program), (65, out, b"warning"))

    def test_unrelated_output_is_byte_exact_on_both_streams(self):
        command = [sys.executable, "-IB", "-c",
                   r"import os; os.write(1, b'x' * 100000 + b'\xff'); os.write(2, b'\r\nerror\x80')"]
        with (io.TextIOWrapper(io.BytesIO()) as out, io.TextIOWrapper(io.BytesIO()) as err,
              patch.object(sys, "stdout", out), patch.object(sys, "stderr", err),
              patch.object(stall, "probe") as probe):
            result = stall.run(command, cwd=".", env={}, device=DEVICE)
            self.assertEqual(result.returncode, 0)
            self.assertEqual(out.buffer.getvalue(), b"x" * 100000 + b"\xff")
            self.assertEqual(err.buffer.getvalue(), b"\r\nerror\x80")
            probe.assert_not_called()

    def test_delayed_progress(self):
        # The fake driver cannot resume until the parent sees a sample. No timers in the child.
        before = (START + "\nt = 2.00s " + LATER + "\n").encode() + b"partial\xff"
        after = b"\n" + ("t = 12.00s Synthesize event\n" + END + "\n").encode()
        driver = f"""
import os, sys
assert os.environ["CONTROL"] == "1"
os.write(1, {before!r})
sys.stdin.buffer.read(1)
os.write(1, {after!r})
os.write(2, b'original stderr\\n')
sys.exit(65)
"""
        wrapper = f"""
import sys
sys.path.insert(0, {str(Path(stall.__file__).parent)!r})
import apple_stall
apple_stall.QUIET = (0.05,)
command = [sys.executable, "-IB", "-c", {driver!r}]
result = apple_stall.run(command, cwd=".", env={{"CONTROL":"1"}}, device=None)
assert result.args == command and result.stdout is None and result.stderr is None
sys.exit(result.returncode)
"""
        with subprocess.Popen([sys.executable, "-IB", "-c", wrapper], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0) as child:
            try:
                for kind in ("tap", "silence", "sample"):
                    self.assertTrue(select.select([child.stderr], [], [], 5)[0])
                    self.assertEqual(json.loads(child.stderr.readline())["bookmark"], kind)
                self.assertTrue(select.select([child.stdout], [], [], 5)[0])
                self.assertEqual(child.stdout.read(len(before)), before)
            finally:
                out, err = child.communicate(b"x", timeout=5)
            self.assertEqual(child.returncode, 65)
            self.assertEqual(out, after)
            self.assertIn(b'"bookmark": "output_resumed"', err)
            original = [line for line in err.splitlines() if not line.startswith(b"{")]
            self.assertEqual(original, [b"original stderr"])


if __name__ == "__main__":
    unittest.main()
