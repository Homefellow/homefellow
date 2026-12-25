"""Exercise spent stars on two CLI copies or one fresh Android emulator and a CLI."""
import argparse
import json
import os
from pathlib import Path
import sys
import tempfile
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixtures import mailbox
from recovery import Phone, settle
from upgrade import Emulator


def exercise(sam, jo, url, candidate, legacy):
    spec = json.loads(Path(__file__).with_suffix(".json").read_text())
    day, amount = spec["date"], spec["earned"]

    def child():
        entity = dict(name=spec["child"], fields=dict(type="person", role="child"))
        return sam("add_entity", entity=entity)["id"]

    def chart(d):
        return d("chores", on=day)["chores"]

    def row(board, person):
        return next(r for r in board["children"] if r["child"] == person)

    def check(d, person, entry, spent, family):
        board = chart(d)
        current = row(board, person)
        assert current["stars"] == current["goal"]["have"] == spent, "spent stars reappeared"
        assert current["chores"][0]["done"]["entry"] == entry, "wrong earning provenance"
        assert board["family"]["have"] == family, "wrong family balance"

    owner = sam("start", mailbox=url, household="The Riveras", name="Sam",
                time_zone="America/Chicago", device_name="Phone", setup_children=True)["person"]
    assert (sam("status")["rules_version"] == 1) == legacy, "unexpected previous reader"
    sam("set_household_app", app="chores", enabled=True)
    first, kept = child(), child()
    chore = sam("add_chore", chore=dict(title=spec["chore"], days=127, stars=amount,
                                        for_whom=[first]))["id"]
    reward = sam("add_reward", reward=dict(title=spec["reward"], stars=amount, child=first))["id"]
    sam("add_reward", reward=dict(title="Family walk", stars=amount * 2))
    tick = sam("tick_chore", chore=chore, child=first, on=day)["entry"]
    earned = row(chart(sam), first)
    assert earned["stars"] == amount and earned["goal"]["reached"]
    review = dict(reward=reward, on=day, revision=earned["goal"]["edit_revision"])
    sam("give_reward", **review)
    check(sam, first, tick, spec["after_spending"], amount)
    settle(sam)
    jo("join", invite=sam("invite", adult=True)["invite"], name="Jo", device_name="Tablet")
    settle(sam, jo)
    check(jo, first, tick, spec["after_spending"], amount)
    sam.offline(True)
    local = sam("add_todo", title="Pick up the book")["id"]
    request = {"from": first, "into": kept, "id": "merge-nora"}
    move = jo("merge_people", **request)["entry"]
    replay = jo("merge_people", **request)
    assert replay["repeated"] and replay["entry"] == move, "duplicate delivery"
    later = jo("add_todo", title="Buy stamps")["id"]
    settle(jo)
    check(jo, kept, move, spec["after_merge"], spec["family_after_merge"])
    check(sam, first, tick, spec["after_spending"], amount)
    sam.offline(False)
    settle(sam, jo)
    assert sam("status")["held"] == int(legacy)
    if legacy:
        check(sam, first, tick, spec["after_spending"], amount)
    assert any(t["id"] == later for t in sam("todos")["todos"])
    assert any(t["id"] == local for t in jo("todos")["todos"])
    sam.offline(True)
    pending = sam("add_todo", title="Return the library card")["id"]
    for _ in range(2):
        sam.install(candidate)
        status = sam("status")
        assert status["person"] == owner and status["held"] == 0
        check(sam, kept, move, spec["after_merge"], spec["family_after_merge"])
        assert any(t["id"] == pending for t in sam("todos")["todos"])
    before = chart(sam)
    attempt = dict(review, id=uuid.uuid4().hex)
    if isinstance(sam, Emulator):
        reply = json.loads(sam.request(json.dumps(dict(attempt, do="give_reward")).encode()))
    else:
        reply = sam.reply("give_reward", **attempt)
    assert not reply["ok"] and reply["error"] == spec["stale_approval"]
    assert chart(sam) == before
    sam.offline(False)
    settle(sam, jo)
    assert any(t["id"] == pending for t in jo("todos")["todos"])
    jo("undo", entry=move)
    settle(jo, sam)
    for d in (sam, jo):
        check(d, first, tick, spec["after_spending"], amount)
    assert chart(sam) == chart(jo), "post-Undo chart disagreement"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("candidate", "peer", "mailbox"):
        parser.add_argument("--"+name, type=Path, required=True)
    parser.add_argument("--previous", type=Path, help="optional retained rules-1 reader")
    parser.add_argument("--avd", help="dedicated empty hf_ emulator for debug APKs")
    args = parser.parse_args()
    if not __debug__:
        parser.error("Assertions required")
    previous = args.previous or args.candidate
    with tempfile.TemporaryDirectory(prefix="stars-") as temp:
        path = Path(temp)
        with mailbox(args.mailbox, path / "mail.sqlite") as addr:
            url = addr.replace("localhost", "127.0.0.1")
            if args.avd:
                sam = Emulator(os.environ["ANDROID_SERIAL"], args.avd, url.rsplit(":", 1)[1])
            else:
                sam = Phone(previous, path / "sam")
            try:
                sam.install(previous)
                exercise(sam, Phone(args.peer, path / "jo"), url, args.candidate, bool(args.previous))
            finally:
                if args.avd:
                    sam.offline(True)
    print("PASS spent stars, offline edits, retry, stale reward and Undo",
          "Android + CLI" if args.avd else "two CLI copies",
          "rules-1 upgrade" if args.previous else "current reader")


if __name__ == "__main__":
    main()
