"""Keyless Rivera copies for migration tests. The CLI never opens the archive."""
from contextlib import closing
import hashlib
import json
from pathlib import Path
import re
import sqlite3
import tempfile

from fixtures import mailbox
from mixed import Client
from recovery import Phone, digest, settle
from upgrade import PHOTO

CASES = ("empty", "lived-in", "interrupted")
DATABASES = {"household.sqlite", "commands.sqlite"}
ALLOWED = {db + suffix for db in DATABASES for suffix in ("", "-wal", "-shm", "-journal")}
TASK = "Call Biscuit's vet"


class MissingReceipt(ValueError):
    """The saved household edit has no corresponding command reply."""


def sha(data):
    return hashlib.sha256(data).hexdigest()


def put(store, data):
    """Immutable content-addressed objects. Never repair a corrupt original in place."""
    key = sha(data)
    path = store / key
    try:
        with path.open("xb") as out:
            out.write(data)
        path.chmod(0o400)
    except FileExistsError:
        get(store, key)
    return key


def get(store, key):
    if not re.fullmatch("[0-9a-f]{64}", key):
        raise ValueError("Expected a complete SHA-256 object ID")
    path = store / key
    if path.is_symlink() or not path.is_file():
        raise ValueError(f"Missing or linked object {key}")
    data = path.read_bytes()
    if sha(data) != key:
        raise ValueError(f"Changed object {key}")
    return data


def identity(status):
    return sha(json.dumps([status[k] for k in ("household", "device", "person")]).encode())


def freeze(store, folder, status):
    # Only our own stopped processes. Never ingest a supplied device directory.
    files = {name: put(store, (folder / name).read_bytes())
             for name in ALLOWED if (folder / name).exists()}
    for photo in (folder / "household.files").glob("*"):
        if digest(photo) != digest(PHOTO):
            raise ValueError("Unexpected test attachment")
        files["household.files/" + photo.name] = put(store, photo.read_bytes())
    return dict(files=files, identity=identity(status))


def capture(store, writer, server):
    with tempfile.TemporaryDirectory(prefix="rivera-writer-") as tmp:
        root = Path(tmp)
        phone = Phone(writer, root / "phone")
        with mailbox(server, root / "box.sqlite") as url:
            empty = freeze(store, phone.folder, phone("status"))
            phone("start", mailbox=url, household="The Riveras", name="Sam",
                  device_name="Sam phone", time_zone="America/Chicago")
            for app in ("lists", "photos"):
                phone("set_household_app", app=app, enabled=True)
            pet = phone("add_entity", entity=dict(name="Biscuit", fields=dict(type="animal", kind="dog")))["id"]
            vet = phone("add_entity", entity=dict(name="Paws", fields=dict(type="provider", does="vet")))["id"]
            phone("add_use", entity=pet, provider=vet, job="vet")
            private = phone("save_list", form=dict(action="create", name="Birthday gifts", private=True))["id"]
            phone("add_list_items", list=private, text="Watercolors")
            album = phone("add_photo_collection", collection=dict(title="Walks", kind="collection"))["id"]
            phone("add_photo_pick", collection=album, path=phone.upload(), caption="At the park", taken_on="2026-12")
            settle(phone)
            assert not phone("send_files")["failed"]
            settle(phone)
            status = phone("status")
            assert status["state"] == "member" and status["unsent"] == 0
            lived = freeze(store, phone.folder, status)
            live = Client(writer, phone.folder)
            live.start(writer)
            try:
                live.offline(True)
                live("add_todo", id="pending", title=TASK, about=[pet])
                pending = live("status")
                assert pending["offline"] and pending["unsent"] == 1
            finally:
                live.stop(crash=True)
            interrupted = freeze(store, phone.folder, pending)
            return dict(zip(CASES, (empty, lived, interrupted)))


def validate(case, record):
    files = record["files"]
    if not DATABASES.issubset(files):
        raise ValueError(f"{case}: incomplete database pair")
    if case == "interrupted" and not all(db + "-wal" in files for db in DATABASES):
        raise ValueError("interrupted: missing write-ahead log")
    for name in files:
        if name not in ALLOWED and not re.fullmatch(r"household\.files/[0-9a-f]{32}", name):
            raise ValueError("Unexpected fixture filename")
    if (not re.fullmatch("[0-9a-f]{64}", record["identity"])
            or sum(name.startswith("household.files/") for name in files) != int(case != "empty")):
        raise ValueError(f"{case}: wrong identity or attachment inventory")


def restore(store, case, record, folder):
    validate(case, record)
    for name, key in record["files"].items():
        path = folder / name
        path.parent.mkdir(exist_ok=True)
        with path.open("xb") as out:
            out.write(get(store, key))


def expect(actual, expected, label):
    if actual != expected:
        raise ValueError(f"{label}: expected {expected!r}, saw {actual!r}")


def inspect(phone, case, status, schema, files):
    """Check active, visible data even if the two migration paths agree."""
    pending = case == "interrupted"
    expected = {
        "schema": schema, "state": "not_set_up" if case == "empty" else "needs_invite",
        "pending": int(pending), "offline": pending, "tasks": [(TASK, False)] if pending else [],
    }
    with closing(sqlite3.connect(phone.folder / "household.sqlite")) as db:
        actual = dict(schema=db.execute("PRAGMA user_version").fetchone()[0], state=status["state"],
                      pending=status["unsent"], offline=status["offline"], tasks=[])
        if case != "empty":
            (family,), = db.execute("SELECT name FROM household")
            pet, = phone("home_lists")["lists"]["animals"]
            page = phone("entity_page", entity=pet["id"], today="2026-12-22")["page"]
            private, = (row for row in phone("lists")["lists"] if row["private"])
            album, = phone("photo_collections")["collections"]
            picks = phone("photo_collection", collection=album["id"])["picks"]
            photo, = [name for name in files if name.startswith("household.files/")]
            expected.update(family="The Riveras", pet="Biscuit", providers=[("Paws", "vet")],
                            private=("Birthday gifts", ["Watercolors"]), album="Walks",
                            photo=[("At the park", photo.split("/")[1])])
            expect(digest(phone.folder / photo), files[photo], "JPEG bytes")
            todos = phone("todos")["todos"]
            actual.update(family=family, pet=page["name"],
                          providers=[(job["other_name"], job["job"]) for job in page["providers"]],
                          private=(private["name"], phone.items(list=private["id"])), album=album["title"],
                          photo=[(pick["caption"], pick["file"]) for pick in picks],
                          tasks=[(todo["title"], todo["done"]) for todo in todos])
        else:
            expect(db.execute("SELECT count(*) FROM household").fetchone(), (0,), "empty household")
            expect(db.execute("SELECT count(*) FROM todo").fetchone(), (0,), "empty tasks")
        if pending:
            with closing(sqlite3.connect(phone.folder / "commands.sqlite")) as journal:
                row = journal.execute("SELECT reply FROM command WHERE id='pending'").fetchone()
            if not row or not row[0]:
                raise MissingReceipt("interrupted: missing pending command receipt")
            receipt = json.loads(row[0])
            rows = db.execute("""SELECT l.id, l."by", l.device FROM unsent s JOIN log l ON s.log=l.id""").fetchall()
            if (rows != [(receipt["entry"], status["person"], status["device"])]
                    or [todo["id"] for todo in todos] != [receipt["id"]]
                    or [todo["id"] for todo in page["todos"]] != [receipt["id"]]):
                raise ValueError("interrupted: wrong author, subject or delivery receipt")
    expect(actual, expected, case)
    return actual


def check(folder, case, record, binary, schema):
    phone = Phone(binary, folder)
    status = phone("status")
    if identity(status) != record["identity"]:
        raise ValueError(f"{case}: changed household, device or person")
    if case != "empty":
        denied = phone.reply("add_todo", title="Forbidden")
        expect((denied["ok"], denied.get("error")), (False, "device_needs_invite"), case + " keyless write")
    return inspect(phone, case, status, schema, record["files"])


def reject_mismatched_journal(store, cases, binary, schema):
    # Valid hashes and a matching identity. This journal predates the offline edit.
    interrupted = cases["interrupted"]
    journal = cases["lived-in"]["files"]["commands.sqlite"]
    with tempfile.TemporaryDirectory(prefix="rivera-control-") as tmp:
        folder = Path(tmp)
        restore(store, "interrupted", interrupted, folder)
        for path in folder.glob("commands.sqlite*"):
            path.unlink()
        (folder / "commands.sqlite").write_bytes(get(store, journal))
        try:
            check(folder, "interrupted", interrupted, binary, schema)
        except MissingReceipt as error:
            print("PASS rejected inconsistent databases:", error)
            return
    raise AssertionError("Accepted a journal missing the pending command")


def finish_setup(phone, server):
    device = phone("status")["device"]
    with mailbox(server, phone.folder / "box.sqlite") as url:
        request = dict(mailbox=url, household="The Riveras", name="Sam", device_name="Sam phone",
                       time_zone="America/Chicago", id="setup")
        start = phone("start", **request)
        retry = phone("start", **request)
        status = phone("status")
        assert status["device"] == device and status["state"] == "member"
        assert retry["repeated"] and identity(start) == identity(retry) == identity(status)
        assert len(phone("devices")["devices"]) == 1


def compare(populate, check_step, readers, setup_server=None):
    paths = {"direct": readers[-1:]}
    if len(readers) > 1:
        paths["sequential"] = readers
    results = {}
    for name, steps in paths.items():
        with tempfile.TemporaryDirectory(prefix="rivera-reader-") as tmp:
            folder = Path(tmp)
            populate(folder)
            for binary, schema in steps:
                check_step(folder, binary, schema)
            observed = check_step(folder, *steps[-1])  # reopen
            phone = Phone(steps[-1][0], folder)
            snapshot = phone("snapshot", tables=False)["hash"]
            if setup_server:
                finish_setup(phone, setup_server)
                observed["members_after_setup_retry"] = 1
            results[name] = dict(**observed, snapshot=snapshot)
    if results.get("sequential", results["direct"]) != results["direct"]:
        raise ValueError("Skip and sequential upgrade differ")
    return results


def schema_one(source, readers):
    def populate(folder):
        (folder / "household.sqlite").write_bytes(source.read_bytes())

    def verify(folder, binary, schema):
        status = Phone(binary, folder)("status")
        with closing(sqlite3.connect(folder / "household.sqlite")) as db:
            actual = dict(schema=db.execute("PRAGMA user_version").fetchone()[0],
                          tasks=db.execute("SELECT title FROM todo").fetchall(),
                          items=db.execute("SELECT text FROM list_item ORDER BY text").fetchall(),
                          held=status["held"], unsent=status["unsent"])
        expect(actual, dict(schema=schema, tasks=[("Renew library card",)],
                            items=[("Apples",), ("Oat milk",)], held=1, unsent=11), "schema one")
        return actual

    return compare(populate, verify, readers)
