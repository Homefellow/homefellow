"""Replay groceries.json through two native CLI sessions and a loopback mailbox."""
from copy import deepcopy
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools/harness"))
from fixtures import held_mailbox
from mixed import Client, convergence, interrupt
from recovery import settle

BIN = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve() / "debug"
CLI = BIN / "homefellow-cli"


def observe(phone, authors):
    view = phone("list")["list"]
    assert view["groceries"] and view["made"] and view["ticked"] == []
    rows = []
    for row in view["to_get"]:
        assert not row["ticked"] and row["added"]["screen"] is None
        rows.append([row["text"], authors[row["added"]["person"]]])
    return {"unsent": phone("status")["unsent"], "to_get": sorted(rows)}


class Groceries(unittest.TestCase):
    def setUp(self):
        self.steps = json.loads(Path(__file__).with_suffix(".json").read_text())
        self.assertEqual(self.steps[-1]["checkpoint"], "retry after Undo")

    def start_clients(self):
        root = Path(self.enterContext(tempfile.TemporaryDirectory(prefix="rivera-groceries-")))
        self.url = self.enterContext(held_mailbox(
            BIN / "homefellow-mailbox", root / "mail.sqlite", drop_reply=True))
        self.phones = {name: Client(CLI, root / name) for name in ("Sam", "Jo")}
        for phone in self.phones.values():
            self.addCleanup(phone.stop)
            phone.start(CLI)
        sam, jo = self.phones.values()
        first = sam("start", mailbox=self.url, household="The Riveras", name="Sam",
                    device_name="Sam phone", time_zone="America/Chicago", week_starts="sunday",
                    setup_children=False)
        settle(sam)
        second = jo("join", invite=sam("invite", adult=True)["invite"], name="Jo",
                    device_name="Jo phone", device_type="phone")
        settle(sam, jo)
        self.assertNotEqual(first["device"], second["device"])
        self.authors = {first["person"]: "Sam", second["person"]: "Jo"}
        self.assertEqual(len(self.authors), 2)
        self.assertNotIn(None, self.authors)
        self.adds = {}

    def act(self, action):
        actor = action[1]
        phone = self.phones[actor]
        match action:
            case ["offline", _]:
                phone.offline(True)
            case ["try_offline_sync", _]:
                self.assertTrue(phone("sync")["offline"])
            case ["add", _, text]:
                self.assertNotIn(actor, self.adds)
                request = dict(id=f"groceries-{actor}", text=text)
                saved = phone("add_list_items", **request)
                self.assertTrue(saved["id"] and saved["entry"] and not saved.get("repeated"))
                self.adds[actor] = request, saved
            case ["retry_add", _]:
                request, saved = self.adds[actor]
                again = phone("add_list_items", **request)
                self.assertIs(again["repeated"], True)
                self.assertEqual((again["id"], again["entry"]), (saved["id"], saved["entry"]))
            case ["undo", _, target]:
                entry = self.adds[target][1]["entry"]
                self.assertEqual(phone("undo", entry=entry)["undoes"], entry)
            case ["lose_reply_and_reopen", _]:
                phone.offline(False)
                interrupt(phone, self.url)
                phone.start(CLI)
            case ["sync", _]:
                phone.offline(False)
                settle(phone)
            case _:
                self.fail(f"Unknown grocery action {action}")

    def require_actions(self, steps):
        # Retries and Jo's Undo leave the same rows as skipping the actions.
        # Require a separate observation for each, in order.
        checkpoints = iter(steps)
        for required in (["retry_add", "Sam"], ["undo", "Jo", "Sam"],
                         ["undo", "Sam", "Sam"], ["retry_add", "Sam"]):
            self.assertTrue(any(required in step["actions"] for step in checkpoints),
                            "missing or reordered retry and Undo checkpoints")
        self.assertEqual(len(steps), 7)
        self.assertEqual(steps[1]["actions"], [["lose_reply_and_reopen", "Sam"]])

    def test_shared_scenario(self):
        self.require_actions(self.steps)
        self.start_clients()
        for index, step in enumerate(self.steps):
            self.assertTrue(step["actions"])
            for action in step["actions"]:
                self.act(action)
            actual = {name: observe(phone, self.authors) for name, phone in self.phones.items()}

            def check(expected):
                self.assertEqual(actual, expected, f"grocery mismatch at {step['checkpoint']}")

            check(step["expect"])
            # Only the expectation changes. Reuse both real observations
            # instead of restarting the clients and mailbox for each fault.
            if index in (1, 6):
                wrong = deepcopy(step["expect"])
                if index == 1:
                    wrong["Sam"]["unsent"] = 0
                else:
                    wrong["Jo"]["to_get"][0][1] = "Sam"
                with self.assertRaisesRegex(AssertionError, "grocery mismatch at"):
                    check(wrong)
        convergence(self.phones.values())

    def test_missing_actions_are_rejected(self):
        rejection = "missing or reordered retry and Undo"
        for omissions in ([3], [6], [3, 6]):
            with self.subTest(missing_retries=omissions):
                steps = deepcopy(self.steps)
                for index in omissions:
                    actions = steps[index]["actions"]
                    actions[:] = [a for a in actions if a[0] != "retry_add"]
                with self.assertRaisesRegex(AssertionError, rejection):
                    self.require_actions(steps)
        del self.steps[4]  # Drop the entire checkpoint for Jo's Undo.
        with self.assertRaisesRegex(AssertionError, rejection):
            self.require_actions(self.steps)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Assertions required")
    unittest.main(defaultTest=["Groceries.test_shared_scenario", "Groceries.test_missing_actions_are_rejected"])
