#!/usr/bin/env python3
"""Compare encrypted V1 generations to a replacement's actual offline household."""
import argparse
from contextlib import closing
import hashlib
import json
from pathlib import Path
import sqlite3
import sys
import tempfile

# Also works with python -I, without relying on the caller's module search path.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixtures import mailbox
from upgrade import Device, PHOTO, run


def digest(path):
    checksum = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            checksum.update(block)
    return checksum.hexdigest()


def version_changes(db, original, candidate):
    """The replacement already runs the new build. Compare before the first upgraded sync."""
    def versions(device):
        row, = db.execute("SELECT rules_version, app_version FROM device WHERE id=?", (device,))
        return dict(zip(("rules_version", "app_version"), row))

    before = versions(original)
    after = versions(candidate)
    return {name: value for name, value in after.items() if before[name] != value}


class Phone(Device):
    def database(self):
        uri = (self.folder / "household.sqlite").as_uri() + "?mode=ro"
        return closing(sqlite3.connect(uri, uri=True))

    def reply(self, op, **fields):
        # A versioned plan belongs to the native reconciler. It takes no delivery ID.
        raw = json.dumps({"do": op, **fields}).encode() + b"\n"
        return json.loads(run(self.binary, self.folder, data=raw, check=False))

    def alarms(self):
        result = self.reply("notification_plan", versioned=True, now="2026-12-22T19:00", hour=8, minute=30)
        assert result["ok"] and result["plan"]["schedule"]
        return result["plan"]["schedule"]

    def items(self, **fields):
        rows = self("list", **fields)["list"]["to_get"]
        return sorted(row["text"] for row in rows)

    def history(self, car):
        page = self("entity_page", entity=car, today="2026-12-22")["page"]
        return [record["id"] for record in page["service"]["records"]]

    def check_task(self, task, ticks):
        row, = (t for t in self("todos")["todos"] if t["id"] == task)
        assert row["done"] == bool(ticks) and row["ticks"] == ticks

    def export(self, path, omitted):
        receipt = self("write_backup", path=str(path))
        assert receipt["length"] == path.stat().st_size and receipt["sha256"] == digest(path)
        coverage = receipt.get("coverage")
        assert isinstance(coverage, dict), "Candidate export lacks a coverage receipt"
        assert coverage["complete"] is (omitted == 0) and coverage["refresh"] is (omitted != 0)
        assert coverage["unconfirmed"] == coverage["omitted"] == omitted
        assert not any(coverage[k] for k in ("gaps", "waiting_for_copy", "photos", "device_data"))
        assert all(coverage[k] for k in ("current_key", "maker_belongs", "recovery_signed"))
        print(path.name, receipt["sha256"], receipt["records"], "records,", omitted, "omitted")
        return receipt

    def restore(self, path, words, receipt, added):
        assert receipt["sha256"] == digest(path)
        info = self("backup_info", path=str(path))
        assert info["this_household"] and info["current_key"] and info["maker_belongs"]
        result = self("load_backup", path=str(path), words=words)
        assert result["added"] == added
        assert info["position"] == receipt["position"]
        print(path.name, "added", added)


def settle(*phones):
    for phone in (*phones, *reversed(phones)):
        for _ in range(10):
            reply = phone("sync")
            assert not reply["stopped"] and not reply["offline"]
            if not reply["sent"] and not reply["received"]:
                break
        else:
            raise AssertionError("Catch-up did not finish")


def exercise(folder, url, previous, candidate):
    old, partial, latest = (folder / (name + ".hfbackup") for name in ("old", "partial", "latest"))
    jo = Phone(previous, folder / "jo")
    new = Phone(candidate, folder / "replacement")
    isolated = Phone(candidate, folder / "partial-only")
    with tempfile.TemporaryDirectory(dir=folder) as source:
        sam = Phone(previous, Path(source) / "home")
        start = sam("start", mailbox=url, household="The Riveras", name="Sam", device_name="Original phone",
                    time_zone="America/Chicago", week_starts="sunday", device_type="phone")
        author = start["person"]
        for app in ("photos", "lists"):
            sam("set_household_app", app=app, enabled=True)
        car = sam("add_entity", entity={"name": "The Honda", "fields": {"type": "vehicle", "kind": "car"}})["id"]
        album = sam("add_photo_collection", collection={"title": "Family walks", "kind": "collection"})["id"]
        settle(sam)
        other = jo("join", invite=sam("invite", adult=True)["invite"], name="Jo",
                   device_name="Jo's tablet", device_type="tablet")["person"]
        settle(sam, jo)
        words = sam("recovery_words")["words"]
        assert words and other != author

        # Enrol before even the first generation. No mailbox delivery can
        # supply the edits we later require from these three files.
        new("recover", mailbox=url, words=words, person=author, device_name="Replacement", device_type="phone")
        isolated("recover", mailbox=url, words=words, person=author, device_name="Spare", device_type="phone")
        settle(new, sam, jo, isolated)
        isolated.offline(True)
        replacement = new("status")
        assert replacement["person"] == author and replacement["device"] != start["device"]
        pair = start["device"], replacement["device"]
        with sam.database() as db:
            versions = version_changes(db, *pair)
        new.offline(True)
        sam("add_list_items", text="Pears")
        settle(sam, jo)
        before = sam("write_backup", path=str(old))

        sam.offline(True)
        request = dict(id="rivera-visit", entity=car,
                       service=dict(work=["oil_change"], on="2026-12", unit="km", odometer=20000))
        record = sam("save_service", **request)
        sam("add_photo_pick", collection=album, path=sam.upload(), caption="At the park", taken_on="2026-12")
        photo = sam("photo_collection", collection=album)["picks"][0]["file"]
        sam.install(candidate)
        retry = sam("save_service", **request)
        assert retry["repeated"] and retry["entry"] == record["entry"] and retry["id"] == record["id"]
        private = sam("save_list", form=dict(action="create", name="Birthday gifts", private=True))["id"]
        sam("add_list_items", list=private, text="Watercolors")
        task = sam("add_todo", title="Check the tires", about=[car], timing=dict(way="on", due="2026-12-24"))["id"]
        schedule = sam.alarms()
        assert sam("status")["unsent"] == 5 and sam.history(car) == [record["id"]]
        early = sam.export(partial, 5)
        assert before["records"] == early["records"] and not jo.history(car)

        jo("add_list_items", text="Olive oil")
        settle(jo)
        sam.offline(False)
        settle(sam, jo)
        assert not sam("send_files")["failed"]
        settle(sam, jo)
        assert sam("status")["unsent"] == 0 and jo.history(car) == [record["id"]]
        full = sam.export(latest, 0)
        # Five offline changes, Jo's addition and, only on a version change,
        # one edit advertising Sam's update. Check it again on the offline restore.
        added = 5 + 1 + int(bool(versions))
        assert full["records"] == early["records"] + added

    assert not Path(source).exists() and not new.history(car) and not new.items()
    # An earlier import must not conceal an incomplete partial generation.
    for phone, path, receipt in ((isolated, partial, early), (new, old, before)):
        phone.restore(path, words, receipt, 1)
        assert phone.items() == ["Pears"] and not phone.history(car)
        assert private not in {row["id"] for row in phone("lists")["lists"]}
        assert not phone("photo_collection", collection=album)["picks"]
    new.restore(partial, words, early, 0)
    with new.database() as db:
        assert version_changes(db, *pair) == versions
    new.restore(latest, words, full, added)
    with new.database() as db:
        assert version_changes(db, *pair) == {}
    new.restore(latest, words, full, 0)
    new.restore(old, words, before, 0)
    assert new.items() == ["Olive oil", "Pears"] and new.items(list=private) == ["Watercolors"]
    assert new.history(car) == [record["id"]] and new.alarms() == schedule
    origin = new("who_set", table="service", row=record["id"], column="work")["set_by"]
    assert origin["by"]["entity"] == author and origin["entry"] == record["entry"] and origin["how"] == "person"
    assert new("photo_collection", collection=album)["picks"][0]["file"] == photo
    assert new("file_path", file=photo)["path"] is None
    print("PASS offline generations, attribution, reminder plan and absent photo bytes")

    new.offline(False)
    settle(jo, new)
    assert not new("fetch_files")["failed"]
    assert digest(Path(new("file_path", file=photo)["path"])) == digest(PHOTO)
    mark = jo("tick", todo=task, on="2026-12-24")
    settle(jo, new)
    for phone in (jo, new):
        phone.check_task(task, [dict(id=mark["tick"], on="2026-12-24", by=other, skipped=False)])
    jo("undo", entry=mark["entry"])
    new("undo", entry=record["entry"])
    settle(new, jo)
    for phone in (new, jo):
        assert not phone.history(car) and not phone("status")["unsent"]
        phone.check_task(task, [])
    print("PASS exact photo bytes and both authors' delivered reversals")

    jo.install(candidate)
    tablet = jo("status")["device"]
    new("set_device_settings", device=tablet, change=dict(family_screen=True))
    settle(new, jo)
    assert private not in {row["id"] for row in jo("lists")["lists"]}
    assert jo.reply("list", list=private)["error"] == "not_there"
    new("set_device_settings", device=tablet, change=dict(family_screen=False))
    settle(new, jo)
    assert jo("status")["person"] == other and jo.items(list=private) == ["Watercolors"]

    # Separately exercise admission after the original device is gone.
    fresh = Phone(candidate, folder / "fresh")
    fresh("recover", mailbox=url, words=words, person=author, device_name="New phone")
    settle(fresh, new, jo)
    assert fresh("status")["person"] == author and fresh.items(list=private) == ["Watercolors"]
    assert not fresh.history(car)
    fresh.restore(latest, words, full, 0)
    assert not fresh.history(car)
    fresh.check_task(task, [])
    print("PASS display recall, fresh recovery and older file after Undo")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous", "candidate", "mailbox"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    if not __debug__:
        parser.error("Enable assertions")
    for path in (args.previous, args.candidate, args.mailbox, PHOTO):
        print(path.name, digest(path))
    with tempfile.TemporaryDirectory(prefix="rivera-recovery-") as tmp:
        folder = Path(tmp)
        with mailbox(args.mailbox, folder / "mail.sqlite") as url:
            exercise(folder, url, args.previous, args.candidate)


if __name__ == "__main__":
    main()
