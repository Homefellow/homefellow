#!/usr/bin/env python3
"""Install over a fictional V1 copy. Uses only the supplied binaries and a loopback mailbox."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import tempfile
import time
import uuid


PHOTO = Path(__file__).resolve().parents[2] / "assets/faces/thing-02.jpg"
PACKAGE = "org.homefellow.app"


def run(*args, data=None, timeout=60, check=True):
    proc = subprocess.run(args, input=data, capture_output=True, timeout=timeout)
    if check and proc.returncode:
        # Never echo commands or file contents (invitation and recovery secrets).
        raise RuntimeError(f"{Path(args[0]).name} exited {proc.returncode}")
    return proc.stdout


class Device:
    def __init__(self, binary, folder):
        self.binary = binary
        self.folder = folder

    def install(self, binary):
        self.binary = binary

    def request(self, raw):
        return run(self.binary, self.folder, data=raw + b"\n")

    def __call__(self, op, **fields):
        body = {"do": op, "id": uuid.uuid4().hex, **fields}
        reply = json.loads(self.request(json.dumps(body).encode()))
        if reply.get("ok") is not True:
            raise RuntimeError(f"{op}: {reply.get('error')}")
        return reply

    def offline(self, value):
        self("set_offline", offline=value)

    def upload(self):
        return str(PHOTO)

    def read(self, path):
        return Path(path).read_bytes()


class Emulator(Device):
    def __init__(self, serial, avd, port):
        if not re.fullmatch("emulator-[0-9]+", serial) or not avd.startswith("hf_"):
            raise ValueError("Specify a dedicated hf_ test emulator")
        self.serial = serial
        self.forward = f"tcp:{port}"
        if self.adb("emu", "avd", "name").decode().splitlines()[0] != avd:
            raise ValueError("Emulator name mismatch")
        if self.adb("shell", "pm", "path", PACKAGE, check=False).strip():
            raise ValueError("Use a fresh emulator with no existing installation")
        self.offline(False)

    def adb(self, *args, **kwargs):
        return run("adb", "-s", self.serial, *args, **kwargs)

    def install(self, binary):
        if b"Success" not in self.adb("install", "-r", binary, timeout=180):
            raise RuntimeError("Install failed")

    def request(self, raw):
        name = uuid.uuid4().hex
        self.adb("shell", "am", "broadcast", "--include-stopped-packages",
                 "-n", PACKAGE + "/.DebugCommands", "--es", "json",
                 base64.b64encode(raw).decode(), "--es", "reply", name)
        end = time.monotonic() + 30
        while time.monotonic() < end:
            reply = self.adb("exec-out", "run-as", PACKAGE, "cat",
                             f"files/debug-replies/{name}.json", check=False)
            if reply.startswith(b"{"):
                return reply
            time.sleep(0.1)
        raise TimeoutError("Missing debug reply")

    def offline(self, value):
        if value:
            self.adb("reverse", "--remove", self.forward)
        else:
            self.adb("reverse", self.forward, self.forward)

    def upload(self):
        self.adb("shell", "-T", "run-as", PACKAGE, "tee", "files/input.jpg", data=PHOTO.read_bytes())
        return self.adb("shell", "run-as", PACKAGE, "pwd").decode().strip() + "/files/input.jpg"

    def read(self, path):
        return self.adb("exec-out", "run-as", PACKAGE, "cat", path)


def exercise(sam, jo, url, args):
    sam.install(args.previous)
    person = sam("start", mailbox=url, household="The Riveras", name="Sam",
                 device_name="Sam test", time_zone="America/Chicago", week_starts="sunday")["person"]
    for app in ("photos", "lists"):
        sam("set_household_app", app=app, enabled=True)
    if args.personal_ask:
        chat = sam("ask", question="When is the vet visit?")["chat"]
        sam("ask_stop", chat=chat)
        sam("set_ask_changes_policy", mode="auto_add")
        interrupted = sam("ask", question="What is still on my list?")["chat"]
        sam("set_ask_model", model={"kind": "address", "url": url, "model": "scripted"})
    sam("sync")
    other = jo("join", invite=sam("invite", adult=True)["invite"], name="Jo", device_name="Jo test")["person"]

    def settle():
        for client in (sam, jo, sam, jo):
            report = client("sync")
            assert not report["offline"] and not report["stopped"], report.get("stopped")

    album = sam("add_photo_collection", collection={"title": "Family walks", "kind": "collection"})["id"]
    car = sam("add_entity", entity={"name": "The Honda", "fields": {"type": "vehicle", "kind": "car"}})["id"]
    settle()
    sam.offline(True)
    sam("add_photo_pick", collection=album, path=sam.upload(), caption="At the lake", taken_on="2024-07")
    proof = sam("photo_collection", collection=album)["picks"][0]["file"]
    visit = dict(id="offline-visit", entity=car, service=dict(work=["oil_change"], on="2024-06",
                                                            unit="km", odometer=0))
    record = sam("save_service", **visit)
    items = sam("add_list_items", texts=["Blueberries", "Pears"])
    pending = sam("status")["unsent"]
    assert pending >= 3
    assert not jo("photo_collection", collection=album)["picks"]
    jo("add_list_items", text="Dried pears")

    def history(device):
        return device("entity_page", entity=car, today="2026-12-20")["page"]["service"]["records"]

    def verify(device):
        assert device.read(device("file_path", file=proof)["path"]) == PHOTO.read_bytes()
        assert device("photo_collection", collection=album)["picks"][0]["file"] == proof
        assert [row["id"] for row in history(device)] == [record["id"]]

    for build in [args.candidate, args.candidate]:
        sam.install(build)
        assert sam("status")["person"] == person and sam("status")["unsent"] == pending
        verify(sam)
        replay = sam("save_service", **visit)
        assert replay["repeated"] and replay["id"] == record["id"] and replay["entry"] == record["entry"]
        if args.personal_ask:
            assert {c["id"] for c in sam("ask_chats")["chats"]} == {chat, interrupted}
            stopped = sam("ask_chat", chat=interrupted)
            assert not stopped["waiting"] and stopped["lines"][-1]["ending"] == "stopped"
            assert sam("ask_chat", chat=chat)["lines"][0]["text"] == "When is the vet visit?"
            assert sam("ask_changes_policy")["policy"]["mode"] == "auto_add"
            assert sam("ask_model")["model"]["model"] == "scripted"
    if args.personal_ask:
        print("PASS known owner retains earlier personal chats, model and Auto Add through two opens")
    if args.refuse_downgrade:
        db = sam.folder / "household.sqlite"
        prior = db.read_bytes()
        result = subprocess.run([args.previous, sam.folder, '{"do":"ask_chats"}'],
                                timeout=30, capture_output=True)
        assert result.returncode == 2 and b"schema_too_new" in result.stderr and not result.stdout
        assert db.read_bytes() == prior
        print("PASS old unscoped reader refused before touching household.sqlite")
    print("PASS offline upgrade and reopen, identity, JPEG, one service receipt and pending", pending)
    sam.offline(False)
    settle()
    assert not sam("send_files")["failed"]
    settle()
    assert not jo("fetch_files")["failed"]
    verify(jo)
    assert jo("status")["person"] == other != person
    assert {r["text"] for r in sam("list")["list"]["to_get"]} == {"Pears", "Blueberries", "Dried pears"}
    tick = jo("tick_list_item", item=items["id"])
    settle()
    assert sam("list")["list"]["ticked"][0]["id"] == items["id"]
    if args.compatible_rollback:
        sam.install(args.previous)
        verify(sam)
        sam.install(args.candidate)
        verify(sam)
        print("PASS previous compatible reader and return")
    jo("undo", entry=tick["entry"])
    sam("undo", entry=record["entry"])
    settle()
    for device in (sam, jo):
        assert not device("list")["list"]["ticked"]
        assert not history(device)
        assert device("status")["unsent"] == 0
    print("PASS mixed peers, attachment transfer, replay, two authors and Undo")
    if args.personal_ask and not args.avd:
        jo.install(args.previous)
        question = jo("ask", question="What tasks are mine?")["chat"]
        jo("set_ask_changes_policy", mode="auto_add")
        jo("set_device_person", person=person, change=True)
        jo.install(args.candidate)
        for active in [person, other]:
            if active != person:
                jo("set_device_person", person=other, change=True)
            assert jo("ask_chats")["chats"] == []
            assert jo("ask_changes_policy")["policy"]["mode"] == "confirm_all"
        with sqlite3.connect(jo.folder / "household.sqlite") as conn:
            assert conn.execute("SELECT count(*) FROM chat_message WHERE chat=?", (question,)).fetchone()[0] == 1
        print("PASS ambiguous assignment preserves earlier bytes without exposing the chat or opt-in")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous", "candidate", "peer", "mailbox"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--personal-ask", action="store_true",
                        help="Both prior installations have local chats, person switches and Auto Add")
    rollback = parser.add_mutually_exclusive_group()
    rollback.add_argument("--compatible-rollback", action="store_true")
    rollback.add_argument("--refuse-downgrade", action="store_true",
                          help="Prove the earlier CLI refuses the new schema and reads no personal chats")
    parser.add_argument("--avd", help="Name of an empty, dedicated emulator for two debug APKs")
    args = parser.parse_args()
    if args.avd and args.refuse_downgrade:
        parser.error("The downgrade probe needs two CLI binaries")
    if not __debug__:
        parser.error("Enable assertions")
    for name in ("previous", "candidate", "peer", "mailbox"):
        print(name, hashlib.sha256(getattr(args, name).read_bytes()).hexdigest())
    with tempfile.TemporaryDirectory(prefix="rivera-upgrade-") as tmp:
        folder = Path(tmp)
        box = subprocess.Popen([args.mailbox, "127.0.0.1:0", folder / "box.sqlite"],
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        try:
            address = box.stdout.readline().split()[-1]
            assert re.fullmatch(r"127\.0\.0\.1:\d+", address)
            if args.avd:
                sam = Emulator(os.environ["ANDROID_SERIAL"], args.avd, address.split(":")[1])
            else:
                sam = Device(args.previous, folder / "sam")
            try:
                exercise(sam, Device(args.peer, folder / "jo"), "http://" + address, args)
            finally:
                if args.avd:
                    sam.offline(True)
        finally:
            box.terminate()
            box.wait(timeout=10)


if __name__ == "__main__":
    main()
