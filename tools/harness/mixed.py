#!/usr/bin/env python3
"""Rehearse one disposable Rivera household with independent CLI processes on loopback."""
import argparse
from contextlib import ExitStack
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import tempfile
import time
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixtures import held_mailbox
from mixed_extra import Node, guided, review_calendar
from recovery import Phone, digest, settle, version_changes
from upgrade import PHOTO


PICK = PHOTO.with_name("thing-03.jpg")
ROOT = Path(__file__).resolve().parents[2]
FIRST = "Return the library card"
SECOND = "Pick up the red book"


def step(label):
    print("STEP", label, flush=True)


class Client(Phone):
    """Keep a real session open until the scenario explicitly stops or replaces it."""

    process = None

    def start(self, binary):
        assert self.process is None
        self.install(binary)
        self.refused = False
        self.process = subprocess.Popen(
            [binary, self.folder], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL, env={"HOME": str(self.folder.parent), "TMPDIR": str(self.folder.parent)},
        )

    def stop(self, crash=False):
        process = self.process
        if process is None:
            return
        self.process = None
        with process:
            if crash:
                assert process.poll() is None, "client already exited before interruption"
                process.kill()
            process.stdin.close()
            try:
                code = process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                raise
            # A CLI that returned an expected refusal exits 1 at EOF.
            if not crash and code != int(self.refused):
                raise RuntimeError(f"{self.folder.name} exited {code}")

    def send(self, op, **fields):
        raw = json.dumps({"do": op, "id": uuid.uuid4().hex, **fields}).encode()
        self.process.stdin.write(raw + b"\n")
        self.process.stdin.flush()

    def reply(self, op, **fields):
        self.send(op, **fields)
        # One request at a time. Bound partial lines as well as missing replies.
        deadline = time.monotonic() + 30
        pipe = self.process.stdout
        raw = bytearray()
        while not raw.endswith(b"\n"):
            if not select.select([pipe], [], [], max(0, deadline - time.monotonic()))[0]:
                raise TimeoutError(f"{self.folder.name} {op}")
            chunk = os.read(pipe.fileno(), 65536)
            if not chunk or len(raw) + len(chunk) > 4 * 1024 * 1024:
                raise RuntimeError(f"{self.folder.name} invalid reply to {op}")
            raw.extend(chunk)
        result = json.loads(raw)
        if result.get("ok") is False:
            self.refused = True
        return result

    def __call__(self, op, **fields):
        result = self.reply(op, **fields)
        if result.get("ok") is not True:
            raise RuntimeError(f"{self.folder.name} {op} refused ({result.get('error')})")
        return result

    def restart(self, binary):
        before = self("status")
        self.stop()
        self.start(binary)
        after = self("status")
        assert before["process"] != after["process"], "driver did not restart the application"
        for key in ("household", "device", "person", "offline", "unsent", "family_screen"):
            assert before[key] == after[key], f"{self.folder.name} changed {key} on restart"

    def check_tasks(self, *expected):
        actual = sorted((row["id"], row["title"]) for row in self("todos")["todos"])
        assert actual == sorted(expected), f"{self.folder.name} unexpected, missing or duplicated tasks"

    def check_origin(self, receipt, status, standing="winning"):
        history = self("history", row=receipt["id"], column="title")["history"]
        assert len(history) == 1, f"{self.folder.name} expected one title entry"
        entry = history[0]
        assert entry["entry"] == receipt["entry"] and entry["standing"] == standing, self.folder.name
        assert entry["by"] == status["person"] and entry["device"] == status["device"], self.folder.name


def gate(url, action):
    conn = HTTPConnection("127.0.0.1", int(url.rsplit(":", 1)[1]), timeout=15)
    try:
        conn.request("POST", "/" + action, b"")
        assert conn.getresponse().status == 200, f"mailbox did not acknowledge {action}"
    finally:
        conn.close()


def check_interrupted(db, sam, task, versions):
    """No ack reached Sam. Require the exact task and only the expected device edit."""
    rows = db.execute('SELECT l.id, l.kind, l."by", l.device FROM unsent s JOIN log l ON s.log=l.id')
    pending = {key: (kind, person, device) for key, kind, person, device in rows}
    author = sam["person"], sam["device"]
    assert pending.pop(task["entry"], None) == ("add", *author), "missing original task after interruption"
    assert len(pending) == int(bool(versions)), "unexpected pending edits after interruption"
    if versions:
        entry, = pending
        assert pending[entry] == ("edit", *author), "wrong version announcement author"
        changes = db.execute('SELECT "table", "row", "column", value FROM "change" WHERE log=?', (entry,))
        actual = sorted((table, row, name, json.loads(value)) for table, row, name, value in changes)
        assert actual == sorted(("device", sam["device"], name, value) for name, value in versions.items()), \
            "unexpected device version announcement"
    return 1 + len(pending)


def interrupt(phone, url):
    gate(url, "arm")
    phone.send("sync")
    gate(url, "held")  # The mailbox has accepted /v1/send. The phone has no reply yet.
    phone.stop(crash=True)
    gate(url, "release")


def check_screen(tablet, private):
    assert tablet("status")["family_screen"]
    assert private not in {row["id"] for row in tablet("lists")["lists"]}
    for op, code, fields in (("list", "not_there", {"list": private}),
                             ("devices", "not_on_a_screen", {})):
        result = tablet.reply(op, **fields)
        assert result["ok"] is False and result["error"] == code, f"shared tablet allowed {op}"


def convergence(clients):
    hashes = set()
    for client in clients:
        status = client("status")
        assert status["state"] == "member" and not status["offline"]
        assert status["unsent"] == status["held"] == status["files_owed"] == 0, client.folder.name
        assert not status["waiting_for_copy"] and status["copy_state"] == "filled", client.folder.name
        assert not client("missing_files")["files"], client.folder.name
        hashes.add(client("snapshot", tables=False)["hash"])
    assert len(hashes) == 1 and all(hashes), "household or membership diverged"


def exercise(clients, url, candidate, node, ask):
    phone, tablet, replacement = clients
    step("Sam phone invites Jo tablet and Sam replacement")
    sam = phone("start", mailbox=url, household="The Riveras", name="Sam", device_name="Sam phone",
                time_zone="America/Chicago", week_starts="sunday", device_type="phone")
    for name in ("Jo", "Nora", "Eli"):
        phone("add_entity", entity={"name": name, "fields": {
            "type": "person", "role": "adult" if name == "Jo" else "child", "lives_here": True}})
    dog = phone("add_entity", entity={"name": "Biscuit", "fields": {"type": "animal", "kind": "dog"}})["id"]
    for app in ("lists", "photos"):
        phone("set_household_app", app=app, enabled=True)
    settle(phone)
    joined = tablet("join", invite=phone("invite", adult=True)["invite"], person_later=True,
                    device_name="Jo tablet", device_type="tablet")
    assert joined["person"] is None
    refused = tablet.reply("add_todo", title="Must not exist")
    assert refused["ok"] is False and refused["error"] == "no_person"
    assert tablet("set_device_person", name="Jo")["existing"]
    jo = tablet("status")
    assert jo["person"] and jo["person"] != sam["person"]
    other = replacement("join", invite=tablet("invite", adult=True)["invite"], person=sam["person"],
                        device_name="Sam replacement", device_type="phone")
    assert other["person"] == sam["person"] and len({s["device"] for s in (sam, jo, other)}) == 3
    private = replacement("save_list", form=dict(action="create", name="Birthday gifts", private=True))["id"]
    replacement("add_list_items", list=private, text="Watercolors")
    settle(*clients)
    assert tablet.items(list=private) == ["Watercolors"]

    step("offline phone and tablet save independent tasks and two photos")
    phone.offline(True)
    tablet.offline(True)
    one = phone("add_todo", title=FIRST, id="sam-title")
    request = dict(id="jo-title", title=SECOND)
    two = tablet("add_todo", **request)
    tablet("set_photo", entity=dog, path=tablet.upload())
    album = tablet("add_photo_collection", collection={"title": "The park", "kind": "collection"})["id"]
    tablet("add_photo_pick", collection=album, path=str(PICK), caption="A walk", taken_on="2026-12")

    def photos(client):
        animal, = client("home_lists")["lists"]["animals"]
        assert animal["id"] == dog
        pick, = client("photo_collection", collection=album)["picks"]
        return animal["picture"], pick["file"]

    proof = photos(tablet)
    assert proof[0] != proof[1] and all(proof)
    assert phone("sync")["offline"] and phone("status")["unsent"] == 1
    assert tablet("sync")["offline"] and tablet("status")["unsent"] >= 4
    replacement("add_list_items", text="Sourdough bread")
    settle(replacement)
    replacement.check_tasks()
    first, second = (one["id"], FIRST), (two["id"], SECOND)

    step("reopen Sam phone offline on candidate, interrupt an accepted send")
    with phone.database() as db:
        versions = version_changes(db, sam["device"], other["device"])
    phone.restart(candidate)
    phone.check_tasks(first)
    phone.check_origin(one, sam)
    phone.offline(False)
    interrupt(phone, url)
    with phone.database() as db:
        pending = check_interrupted(db, sam, one, versions)
    settle(replacement)
    replacement.check_tasks(first)
    replacement.check_origin(one, sam)
    phone.start(candidate)
    restarted = phone("status")
    assert restarted["device"] == sam["device"] and restarted["unsent"] == pending
    settle(phone, replacement)

    step("reconnect Jo tablet last, reopen on candidate and replay the same delivery ID")
    tablet.offline(False)
    settle(tablet, phone)
    tablet.check_tasks(first, second)
    tablet.restart(candidate)
    repeated = tablet("add_todo", **request)
    assert repeated["repeated"] and repeated["id"] == two["id"] and repeated["entry"] == two["entry"]
    assert not tablet("send_files")["failed"]
    settle(*clients)
    for client in clients:
        assert not client("fetch_files")["failed"]
        client.check_tasks(first, second)
        client.check_origin(one, sam)
        client.check_origin(two, jo)
        assert photos(client) == proof
        for file, source in zip(proof, (PHOTO, PICK)):
            assert client.read(client("file_path", file=file)["path"]) == source.read_bytes()

    step("Family Screen hides a known private list and refuses device access across restart")
    replacement("set_device_settings", device=jo["device"], change=dict(family_screen=True))
    settle(*clients)
    check_screen(tablet, private)
    tablet.restart(candidate)
    check_screen(tablet, private)
    assert replacement.items(list=private) == ["Watercolors"]
    replacement("set_device_settings", device=jo["device"], change=dict(family_screen=False))
    settle(*clients)
    assert tablet("status")["person"] == jo["person"] and tablet.items(list=private) == ["Watercolors"]

    if ask:
        step("Sam reviews a scripted calendar card, retries confirmation after restart and undoes it")
        review_calendar(clients)
    if node:
        step("invite a hub without write permissions")
        node.join(clients)

    step("Jo completes Sam's task and undoes the completion")
    mark = tablet("tick", todo=one["id"], on="2026-12-22")
    settle(*clients)
    for client in clients:
        client.check_task(one["id"], [dict(id=mark["tick"], on="2026-12-22", by=jo["person"], skipped=False)])
    if node:
        step("hub checks authors and Jo's completion before going offline")
        node.catch_up(phone)
    assert tablet("undo", entry=mark["entry"])["undoes"] == mark["entry"]
    settle(*clients)
    for client in clients:
        client.check_task(one["id"], [])

    if node:
        step("restart hub after Jo's Undo")
        node.catch_up(phone)

    step("Sam replacement undoes original task, restart and compare all three copies")
    assert replacement("undo", entry=one["entry"])["undoes"] == one["entry"]
    settle(*clients)
    for client in clients:
        client.restart(candidate)
        client.check_tasks(second)
        client.check_origin(one, sam, standing="taken_back")
        client.check_origin(two, jo)
        assert client.items() == ["Sourdough bread"] and photos(client) == proof
    convergence(clients)
    if node:
        step("restart hub after Sam's Undo")
        node.catch_up(phone)


def arguments(argv):
    debug = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target") / "debug"
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path, default=debug / "homefellow-cli")
    parser.add_argument("--mailbox", type=Path, default=debug / "homefellow-mailbox")
    parser.add_argument("--previous", type=Path, help="compatible earlier CLI for the phone and tablet")
    parser.add_argument("--previous-sha256", help="required with --previous, from the retained release record")
    parser.add_argument("--node", type=Path, help="also join this homefellow-node executable")
    parser.add_argument("--ask", action="store_true", help="scripted calendar review (requires ask-agent CLI)")
    parser.add_argument("--guided", action="store_true",
                        help="interactive handoff to isolated iOS, Android and Mac apps")
    args = parser.parse_args(argv)
    if args.guided and not sys.stdin.isatty():
        parser.error("--guided requires an interactive terminal")
    if not __debug__:
        parser.error("enable assertions")
    if (args.previous is None) != (args.previous_sha256 is None):
        parser.error("provide both --previous and --previous-sha256")
    if args.previous:
        pinned = digest(args.previous)
        if pinned != args.previous_sha256 or pinned == digest(args.candidate):
            parser.error("previous CLI must match its pinned SHA-256 and differ from the candidate")
    return args


def main():
    args = arguments(sys.argv[1:])
    candidate = args.candidate.resolve()
    previous = (args.previous or candidate).resolve()
    for role, path in (("candidate", candidate), ("mailbox", args.mailbox), ("portrait", PHOTO), ("pick", PICK)):
        print(role, digest(path))
    print("phone and tablet start on", args.previous_sha256 or "candidate", flush=True)
    with tempfile.TemporaryDirectory(prefix="rivera-mixed-") as tmp, ExitStack() as stack:
        root = Path(tmp)
        url = stack.enter_context(held_mailbox(args.mailbox.resolve(), root / "mail.sqlite", drop_reply=True))
        clients = []
        for name, binary in (("phone", previous), ("tablet", previous), ("replacement", candidate)):
            client = Client(binary, root / name)
            stack.callback(client.stop)
            client.start(binary)
            clients.append(client)
        if args.node:
            print("node", digest(args.node))
        node = Node(args.node, root) if args.node else None
        exercise(clients, url, candidate, node, args.ask)
        if args.guided:
            step("guided native handoff")
            guided(clients, url)
            convergence(clients)
            if node:
                node.catch_up(clients[0])
            print("PASS guided peer edits and operator checks")
    print("PASS three CLI copies converged with no pending changes")


if __name__ == "__main__":
    # Unwind the temporary stores and child processes on cancellation as well as Ctrl-C.
    def cancelled(signum, frame):
        raise SystemExit(128 + signum)

    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, cancelled)
    main()
