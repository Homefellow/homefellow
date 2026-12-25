#!/usr/bin/env python3
"""Compare the audited V1 CLI with a candidate using two temporary Rivera stores."""

import argparse
import json
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixtures import mailbox
from upgrade import Device


def settle(sam, jo):
    for client in (sam, jo, sam, jo):
        report = client("sync")
        assert not report["offline"] and not report["stopped"]


def lookup(client, tool, **args):
    reply = client("lookup", name=tool, args=args, today="2026-11-24")
    return json.dumps(reply)


def contact(sam, jo, updated_writer):
    def add(name):
        return sam("add_entity", entity=dict(name=name, fields=dict(type="person", role="child")))["id"]

    source, dest = add("Nora Rivera"), add("Nora")
    sam("set_household_app", app="contacts", enabled=True)
    key = sam("add_contact", contact=dict(label="Riveras", person=source))["contact"]
    settle(sam, jo)
    sam("set_household_app", app="contacts", enabled=False)
    receipt = sam("merge_people", **{"from": source, "into": dest})
    sam("set_household_app", app="contacts", enabled=True)
    settle(sam, jo)
    for client in (sam, jo):
        row = client("contact_get", contact=key)["contact"]
        assert row["label"] == "Riveras"
        assert row["person"] == (dest if updated_writer else source)
    sam("undo", entry=receipt["entry"])
    settle(sam, jo)
    for client in (sam, jo):
        assert client("contact_get", contact=key)["contact"]["person"] == source


def links(sam, jo, pet, updated_writer):
    clinic = sam("add_entity", entity=dict(name="Paws", fields=dict(type="provider", does="vet")))["id"]
    settle(sam, jo)
    fields = dict(entity=pet, provider=clinic, job="vet")
    row = sam("add_use", **fields)["id"]
    assert jo("add_use", **fields)["id"] != row
    settle(sam, jo)

    def linked(client):
        return "Paws" in lookup(client, "entity_page", name="Biscuit")

    assert all(linked(client) for client in (sam, jo))
    receipt = sam("remove_use", row=row, id="unlink")
    settle(sam, jo)
    assert all(linked(client) != updated_writer for client in (sam, jo))
    sam("undo", entry=receipt["entry"])
    assert sam("remove_use", row=row, id="unlink")["entry"] == receipt["entry"]
    settle(sam, jo)
    assert all(linked(client) for client in (sam, jo))


def late_rows(sam, jo, pet, candidate):
    # Jo has not heard of the deletion when writing these four references.
    receipt = sam("delete_entity", entity=pet)
    jo("add_note", entity=pet, on="2026-11-03", text="Waterproof green collar")
    jo("save_service", entity=pet, service=dict(work=["grooming"], on="2026-11-03"))
    jo("add_event", title="Visit", starts="2026-11-28T15:00", ends="2026-11-28T17:00", **{"for": [pet]})
    jo("add_todo", title="Brush coat", about=[pet])
    settle(sam, jo)
    for restored in (False, True):
        if restored:
            sam("undo", entry=receipt["entry"])
            settle(sam, jo)
        for client in (sam, jo):
            updated = client.binary == candidate
            task = "Brush coat" in lookup(client, "todos")
            visit = "2026-11-03" in lookup(client, "last_done", what="Biscuit grooming")
            assert task == (restored or not updated)
            assert visit == (restored and updated)
            note = "Waterproof green collar" in lookup(client, "last_done", what="Waterproof collar")
            bounds = {"from": "2026-11-28T00:00:00.000Z", "to": "2026-11-29T00:00:00.000Z"}
            items = client("agenda", **bounds)["agenda"]["items"]
            event = next(i for i in items if i.get("title") == "Visit")
            tags = event["for_whom"]
            if restored:
                assert note and any(tag.get("name") == "Biscuit" for tag in tags)
            else:
                # Characterize the separate defects without requiring that they persist.
                print("  After deletion", "updated" if updated else "previous",
                      "note visible", note, "tag retained", pet in json.dumps(tags))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous", "candidate", "mailbox"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    if not __debug__ or args.previous.samefile(args.candidate):
        parser.error("Enable assertions and provide separate builds")
    for writer in (args.previous, args.candidate):
        for peer in (args.previous, args.candidate):
            with tempfile.TemporaryDirectory(prefix="rivera-links-") as folder:
                root = Path(folder)
                with mailbox(args.mailbox, root / "box.sqlite") as url:
                    sam, jo = Device(writer, root / "sam"), Device(peer, root / "jo")
                    sam("start", mailbox=url, household="The Riveras", name="Sam", time_zone="America/Chicago")
                    sam("sync")
                    jo("join", invite=sam("invite", adult=True)["invite"], name="Jo")
                    contact(sam, jo, writer == args.candidate)
                    pet = sam("add_entity", entity=dict(name="Biscuit", fields=dict(type="animal", kind="dog")))["id"]
                    links(sam, jo, pet, writer == args.candidate)
                    late_rows(sam, jo, pet, args.candidate)
                    print("PASS contacts, provider jobs, late tasks, service history and Undo",
                          "updated writer", writer == args.candidate, "updated peer", peer == args.candidate)


if __name__ == "__main__":
    main()
