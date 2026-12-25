import unittest

from clients import catalog, swift_view_bypass
from wire import load, verify
from inventory import check_names, operations, render


class InventoryTest(unittest.TestCase):
    def test_unclassified_addition(self):
        doc = load()
        doc["operations"]["new_feature"] = {"route": "Read"}
        with self.assertRaisesRegex(ValueError, "Invalid native operation order"):
            catalog(doc)
        with self.assertRaisesRegex(ValueError, "Unclassified"):
            check_names(["status"], ["open"], ["status", "open", "new_feature"])

    def test_new_signature_generates_inventory_and_browser_validator_together(self):
        from clients import APP
        from wire_clients import outputs
        web = APP / "web/ui/contracts/generated.ts"
        apple = APP / "ios/Core/CoreOperation.swift"
        android = APP / "android/app/src/main/java/org/homefellow/app/home/HomeRequests.kt"
        files = {path: path.read_text() for path in (web, apple, android)}
        before = {path: "" for path in files}
        name = "plan_appliance"
        self.assertEqual(operations(before)[name]["scope"], "legacy-cli")
        index = operations(files)
        self.assertEqual(set(index[name]["clients"]), {"browser", "apple", "android"})
        doc = load()
        verify(doc, index)
        self.assertIn(name, outputs(doc, files)[web.parent / "wire.ts"])

    def test_screen_boundary(self):
        for raw in ("call(Command(.devices))", "CoreOperation.status", "JSONSerialization.jsonObject",
                    "CoreRequest(command: value)", "runner.rawCommand(data)"):
            self.assertTrue(swift_view_bypass(raw))
        self.assertFalse(swift_view_bypass("case reviewed(CoreRequest<Done>)"))

    def test_policy_and_coverage(self):
        rows = operations()
        self.assertEqual(render(rows), render(dict(reversed(list(rows.items())))))
        self.assertEqual(rows["ask_step"]["effect"], "Turn")
        self.assertEqual(rows["set_voice_settings"]["effect"], "Local")
        self.assertEqual(rows["household"]["app"], "Global")
        self.assertEqual(rows["lookup"]["app"], "Lookup")
        self.assertEqual(rows["set_private"]["app"], "Privacy")
        self.assertEqual(rows["save_service"]["effect"], "Household")
        self.assertTrue(rows["save_service"]["browserRetry"])
        self.assertFalse(rows["undo_on_screen"]["browserRetry"])
        self.assertEqual(rows["set_clock_offset"]["scope"], "file-keys")
        self.assertEqual(rows["apply_edits"]["scope"], "browser")
        self.assertGreaterEqual(sum("fields" in r for r in rows.values()), 49)
