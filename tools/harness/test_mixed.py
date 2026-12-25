#!/usr/bin/env python3
"""Regression checks for the mixed rehearsal. No installed clients or Rust build needed."""
from contextlib import closing, nullcontext, redirect_stderr
from http.client import HTTPConnection, RemoteDisconnected
from http.server import BaseHTTPRequestHandler, HTTPServer
import io
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
from threading import Thread
import time
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fixtures
import mixed


class Admission(unittest.TestCase):
    def test_previous_requires_an_independent_pin(self):
        previous = ["--previous", str(mixed.PHOTO)]
        pin = ["--previous-sha256", mixed.digest(mixed.PHOTO)]
        candidate = ["--candidate", str(mixed.PICK)]
        for args in (pin, previous, previous + ["--previous-sha256", "0" * 64],
                     previous + pin + ["--candidate", str(mixed.PHOTO)]):
            with self.subTest(args=args), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                mixed.arguments(candidate + args)
        self.assertIsNone(mixed.arguments(candidate).previous)
        self.assertEqual(mixed.arguments(candidate + previous + pin).previous, mixed.PHOTO)

    def test_guided_run_requires_operator_and_cleans_aborted_invite(self):
        with patch("sys.stdin.isatty", return_value=False), redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit):
                mixed.arguments(["--guided"])
        with tempfile.TemporaryDirectory() as tmp:
            phone = Mock(return_value=dict(devices=[], person="Sam", invite="test-only-code"))
            phone.folder = Path(tmp) / "phone"
            path = Path(tmp) / "phone-invite.txt"

            def decline(prompt):
                self.assertNotIn("test-only-code", prompt)
                if path.exists():
                    self.assertEqual(path.stat().st_mode & 0o777, 0o600)
                    self.assertEqual(path.read_text(), "test-only-code")
                    return "stop"
                return "ok"

            with patch("builtins.input", decline), self.assertRaisesRegex(RuntimeError, "not confirmed"):
                mixed.guided([phone, Mock(return_value=dict(person="Jo")), Mock()], "http://localhost")
            self.assertFalse(path.exists())


class Observations(unittest.TestCase):
    def test_interrupted_task_and_version_announcement_are_distinct(self):
        with closing(sqlite3.connect(":memory:")) as db:
            db.executescript("""
                CREATE TABLE device (id, rules_version, app_version);
                INSERT INTO device VALUES ('old', 1, '0.1'), ('new', 1001, '0.1');
                CREATE TABLE log (id, kind, "by", device);
                CREATE TABLE unsent (log);
                CREATE TABLE "change" (log, "table", "row", "column", value);
                INSERT INTO log VALUES ('task', 'add', 'Sam', 'old'), ('ad', 'edit', 'Sam', 'old');
                INSERT INTO unsent VALUES ('task');
            """)
            sam, task = dict(person="Sam", device="old"), dict(entry="task")
            versions = mixed.version_changes(db, "old", "new")
            self.assertEqual(versions, {"rules_version": 1001})
            self.assertEqual(mixed.check_interrupted(db, sam, task, {}), 1)
            with self.assertRaises(AssertionError):
                mixed.check_interrupted(db, sam, task, versions)
            db.execute("INSERT INTO unsent VALUES ('ad')")
            db.execute("""INSERT INTO "change" VALUES ('ad', 'device', 'old', 'rules_version', '1001')""")
            self.assertEqual(mixed.check_interrupted(db, sam, task, versions), 2)
            for mutation in (
                "UPDATE unsent SET log='ad' WHERE log='task'",
                "UPDATE log SET device='new' WHERE id='ad'",
                """UPDATE "change" SET value='1'""",
                """INSERT INTO "change" VALUES ('ad', 'device', 'old', 'name', '"Other"')""",
            ):
                with self.subTest(mutation=mutation):
                    db.execute("SAVEPOINT variant")
                    db.execute(mutation)
                    with self.assertRaises(AssertionError):
                        mixed.check_interrupted(db, sam, task, versions)
                    db.execute("ROLLBACK TO variant")
                    db.execute("RELEASE variant")

    def test_equal_hashes_cannot_hide_pending_changes(self):
        status = dict(state="member", offline=False, unsent=0, held=0, files_owed=0,
                      waiting_for_copy=False, copy_state="filled", files=[])
        first = Mock(return_value={**status, "hash": "same"})
        second = Mock(return_value={**status, "hash": "same"})
        mixed.convergence([first, second])
        for difference in (dict(unsent=1), dict(held=1), dict(files_owed=1), dict(waiting_for_copy=True),
                           dict(hash="different"), dict(offline=True), dict(copy_state="gap"), dict(files=["missing"])):
            with self.subTest(difference=difference), self.assertRaises(AssertionError):
                second.return_value = {**first.return_value, **difference}
                mixed.convergence([first, second])

    def test_hidden_list_must_also_refuse_direct_reads_and_the_roster(self):
        tablet = Mock(return_value={"family_screen": True, "lists": []})
        for failure in ("list", "devices", None):
            def reply(op, **fields):
                if op == failure:
                    return {"ok": True}
                return {"ok": False, "error": "not_there" if op == "list" else "not_on_a_screen"}

            tablet.reply.side_effect = reply
            with self.subTest(failure=failure):
                if failure:
                    with self.assertRaises(AssertionError):
                        mixed.check_screen(tablet, "private")
                else:
                    mixed.check_screen(tablet, "private")

    def test_duplicate_task_and_wrong_author_fail(self):
        client = Mock(return_value={"todos": [{"id": "one", "title": "Task"}] * 2})
        with self.assertRaises(AssertionError):
            mixed.Client.check_tasks(client, ("one", "Task"))
        client.return_value = {"history": [dict(entry="add", standing="winning", by="Jo", device="phone")]}
        with self.assertRaises(AssertionError):
            mixed.Client.check_origin(client, dict(id="one", entry="add"), dict(person="Sam", device="phone"))


class Mailbox(unittest.TestCase):
    def test_verbose_server_cannot_fill_its_pipe_and_block_sync(self):
        # Supply the same process interface as the server, with more output than a pipe can hold.
        script = """
import pathlib, sys, time
print("mailbox listening on 127.0.0.1:1234", flush=True)
sys.stderr.write("x" * 2**21)
sys.stderr.flush()
pathlib.Path(sys.argv[1]).touch()
time.sleep(30)
"""
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "drained"
            child = subprocess.Popen([sys.executable, "-IB", "-c", script, marker],
                                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            with patch("fixtures.subprocess.Popen", return_value=child):
                with fixtures.mailbox(None, None) as address:
                    self.assertEqual(address, "http://localhost:1234")
                    deadline = time.monotonic() + 5
                    while not marker.exists() and time.monotonic() < deadline:
                        time.sleep(0.01)
                    self.assertTrue(marker.exists())
            self.assertIsNotNone(child.poll())
            self.assertTrue(child.stdout.closed)

    def test_mailbox_forces_exit_and_reports_teardown_timeout(self):
        child = Mock(stdout=io.BytesIO(b"mailbox listening on 127.0.0.1:1234"))
        child.wait.side_effect = [subprocess.TimeoutExpired("mailbox", 10), -9]
        with patch("fixtures.subprocess.Popen", return_value=child):
            with self.assertRaises(subprocess.TimeoutExpired), fixtures.mailbox(None, None):
                pass
        child.terminate.assert_called_once()
        child.kill.assert_called_once()
        self.assertEqual(child.wait.call_count, 2)
        self.assertTrue(child.stdout.closed)

    def test_only_the_first_accepted_send_can_lose_its_reply(self):
        class Upstream(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_POST(self):
                self.send_response(503 if self.headers.get("Fail") else 200)
                self.end_headers()
                self.wfile.write(b"reply")

        with HTTPServer(("127.0.0.1", 0), Upstream) as upstream:
            thread = Thread(target=upstream.serve_forever, daemon=True)
            thread.start()
            try:
                address = f"http://localhost:{upstream.server_port}"
                for drop in (False, True):
                    with self.subTest(drop=drop), patch("fixtures.mailbox", return_value=nullcontext(address)):
                        with mixed.held_mailbox(None, None, drop_reply=drop) as url:
                            self.exercise(url, drop)
            finally:
                upstream.shutdown()
                thread.join()

    def exercise(self, url, drop):
        def send(fail=False):
            conn = HTTPConnection("127.0.0.1", int(url.rsplit(":", 1)[1]), timeout=5)
            conn.request("POST", "/v1/send", b"", {"Fail": "yes"} if fail else {})
            return conn

        mixed.gate(url, "arm")
        with closing(send(fail=True)) as failed:
            self.assertEqual(failed.getresponse().status, 503)
        with closing(send()) as pending:
            mixed.gate(url, "held")
            mixed.gate(url, "release")
            if drop:
                with self.assertRaises(RemoteDisconnected):
                    pending.getresponse()
            else:
                self.assertEqual(pending.getresponse().read(), b"reply")
        with closing(send()) as retry:
            self.assertEqual(retry.getresponse().read(), b"reply")


if __name__ == "__main__":
    unittest.main()
