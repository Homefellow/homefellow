"""Independent expectations. Do not generate this file from the declaration."""
import json
import unittest

from clients import catalog, web_commands
from wire import FIXTURE, load, verify
from wire_clients import outputs


class Wire(unittest.TestCase):
    def setUp(self):
        self.doc = load()
        self.cases = json.loads(FIXTURE.read_text())

    def test_compiled_order_keeps_native_arguments_and_browser_scope(self):
        order = self.doc["native_order"]
        self.assertEqual(order[:3], ["ping", "status", "snapshot"])
        self.assertIn("set_offline", order)
        self.assertNotIn("apply_edits", order)
        fields = self.doc["operations"]["save_service"]["signature"]["order"]
        self.assertEqual(fields, ["entity", "service", "revision", "track_delivery"])
        self.assertEqual([key for key, _ in next(op for op in catalog(self.doc)
                                                  if op.name == "save_service").fields], fields)
        fields[0] = fields[1]
        with self.assertRaisesRegex(ValueError, "signature"):
            verify(self.doc)

    def test_compiled_signature_must_be_complete_and_owned_once(self):
        ops = self.doc["operations"]
        save = ops["save_service"]
        plan = ops["plan_appliance"]
        for change in ({"signature": {}}, {"route": "Unknown"},
                       {"signature": dict(save["signature"], input=plan["signature"]["input"])}):
            with self.subTest(change=list(change)), self.assertRaises(ValueError):
                ops["save_service"] = dict(save, **change)
                catalog(self.doc)

    def test_browser_only_and_native_retries_remain_separate(self):
        ops = self.doc["operations"]
        self.assertEqual(ops["undo_on_screen"]["signature"]["delivery"], "native_retry")
        ops["undo_on_screen"]["signature"]["delivery"] = "retry"
        with self.assertRaisesRegex(ValueError, "signature"):
            verify(self.doc)
        ops["undo_on_screen"]["signature"]["delivery"] = "native_retry"
        ops["apply_edits"]["access"] = "Screen"
        with self.assertRaisesRegex(ValueError, "policy"):
            verify(self.doc)

    def test_visit_is_not_a_shared_screen_action(self):
        row = self.doc["operations"]["save_service"]
        self.assertEqual(row["boundary"]["role"], "PersonalAdultForCompletion")
        self.assertEqual(row["boundary"]["retry"], "ActorAndPayload")
        self.assertEqual(row["access"], "Personal")
        self.assertEqual(row["effect"], "Household")
        row["access"] = "Screen"
        with self.assertRaisesRegex(ValueError, "Wrong policy"):
            verify(self.doc)

    def test_compiler_and_client_agree_on_the_receipt(self):
        row = self.doc["operations"]["save_service"]
        row["signature"]["reply"] = "Done"
        with self.assertRaisesRegex(ValueError, "signature"):
            verify(self.doc)

    def test_unknown_variant(self):
        self.doc["records"]["ServiceDraft"]["unit"]["type"] = "Imperial"
        with self.assertRaisesRegex(ValueError, "Unsupported type"):
            verify(self.doc)

    def test_receipt_fields_from_the_authored_visits(self):
        fields = self.doc["records"]["ServiceReceipt"]
        self.assertEqual(fields["entry"]["presence"], "Nullable")
        self.assertEqual(fields["edit_revision"]["presence"], "Optional")
        self.assertEqual(fields["repeated"]["presence"], "Optional")
        self.assertEqual(set(fields), (set(self.cases["wire"]["present"]) |
                                       set(self.cases["05"]["replay"])) - {"ok"})

    def test_one_optional_visit_field_reaches_all_three_built_in_clients(self):
        current = outputs(self.doc)
        # Simulate the earlier manifest in memory. The approved fixture and
        # shipping files on disk are untouched. Compare the general validators
        # and each platform's projected receipt, including the browser runtime.
        del self.doc["records"]["ServiceReceipt"]["edit_revision"]
        earlier = outputs(self.doc)
        changed = {p.name for p, text in current.items() if earlier[p] != text}
        self.assertEqual(changed, {
            "WireModels.swift", "WireModels.kt", "wire.ts",
            "WireServiceReceipt.swift", "WireServiceReceipt.kt", "serviceReceipt.ts",
        })
        for path, code in current.items():
            if path.name not in changed:
                continue
            self.assertEqual(path.read_text(), code)
            self.assertIn("edit_revision", code)

    def test_a_nested_plan_reply_needs_only_the_compiled_record(self):
        # Introduce a nested type in memory, without a source scanner entry.
        self.doc["records"]["ExtraDetail"] = {
            "value": {"type": "Text", "list": False, "presence": "Required"},
        }
        self.doc["records"]["PlannedReminder"]["detail"] = {
            "type": "ExtraDetail", "list": False, "presence": "Optional",
        }
        verify(self.doc)
        generated = web_commands(catalog(self.doc))
        self.assertIn("    reply: wire.plan_appliance.reply,", generated.splitlines())
        self.assertIn("    reply: wire.plan_registration.reply,", generated.splitlines())
        files = {p.name: code for p, code in outputs(self.doc).items()}
        self.assertIn("detail: d.optional(vExtraDetail)", files["wire.ts"])
        for name in ("WireModels.swift", "WireModels.kt"):
            self.assertIn('check("detail", ', files[name])
            self.assertIn("readExtraDetail", files[name])

    def test_backup_writers_match_the_independent_file_and_export(self):
        cases = json.loads((FIXTURE.parent / "backup.json").read_text())
        for key, expected in {"BackupReceipt": cases["native"], "BackupCoverage": cases["native"]["coverage"],
                              "PreparedBackup": cases["prepared"]}.items():
            self.assertEqual(set(self.doc["records"][key]), set(expected))
        self.assertEqual(set(self.doc["records"]["ExportedBackup"]), set(cases["prepared"]) | {"backup"})
        coverage = self.doc["records"]["BackupCoverage"]
        self.assertEqual(coverage["unconfirmed"]["automatic"], "Zero")
        self.assertEqual(coverage["maker_belongs"]["automatic"], "Yes")
        self.assertEqual(coverage["refresh"]["automatic"], "No")
        coverage["gaps"]["automatic"] = "Zero"
        with self.assertRaisesRegex(ValueError, "coverage test"):
            verify(self.doc)

    def test_removed_request_field(self):
        self.doc["records"]["RemoveService"].pop("revision")
        with self.assertRaisesRegex(ValueError, "shape differs"):
            verify(self.doc)

    def test_all_copy_commands_name_their_handler(self):
        backup = self.doc["operations"]["backup_info"]
        backup["boundary"]["owner"] = "ffi/commands"
        with self.assertRaisesRegex(ValueError, "Missing handler"):
            verify(self.doc)
        backup.pop("boundary")
        with self.assertRaisesRegex(ValueError, "Missing boundary"):
            verify(self.doc)

    def test_every_sync_event_has_a_real_payload(self):
        self.doc["choices"]["SyncNotice"]["cases"]["joined"] = "NoSuchDevice"
        with self.assertRaisesRegex(ValueError, "tagged choice"):
            verify(self.doc)

    def test_nested_choices_cannot_become_unchecked_cycles(self):
        self.doc["aliases"]["MetricMap"]["members"] = ["MetricMap"]
        with self.assertRaisesRegex(ValueError, "Recursive"):
            verify(self.doc)

    def test_every_native_dispatch_including_dormant_commands_is_classified(self):
        operations = self.doc["operations"]
        for name, op in operations.items():
            if op["route"] != "Browser":
                with self.subTest(name=name):
                    self.assertIn("boundary", op)
        self.assertEqual(operations["set_offline"]["scope"], "file-keys")
        self.assertEqual(operations["set_note"]["scope"], "legacy-cli")
        self.assertEqual(operations["hub_ask_start"]["scope"], "shipping")
        operations["snapshot"]["scope"] = "shipping"
        with self.assertRaisesRegex(ValueError, "scope"):
            verify(self.doc)

    def test_a_web_override_cannot_be_an_unchecked_projection(self):
        ops = self.doc["operations"]
        self.assertEqual(ops["set_photo"]["browser"]["request"], "WebPhoto")
        self.assertIn("path", self.doc["records"][ops["set_photo"]["boundary"]["request"]])
        self.assertIn("jpeg", self.doc["records"]["WebPhoto"])
        ops["set_photo"]["browser"]["success"] = "Unverified"
        with self.assertRaisesRegex(ValueError, "web override"):
            verify(self.doc)
        ops["set_photo"]["browser"]["success"] = "Done"
        del ops["hub_ask_demo"]["boundary"]
        with self.assertRaisesRegex(ValueError, "Missing boundary"):
            verify(self.doc)

    def test_one_grocery_form_or_a_board_reset(self):
        rules = self.doc["alternatives"]
        self.assertEqual(rules["ListAddition"], {"keys": ["text", "texts"], "reset": False})
        self.assertTrue(rules["SetTodayBoardInput"]["reset"])
        rules["ListAddition"]["keys"][0] = "words"
        with self.assertRaisesRegex(ValueError, "alternatives"):
            verify(self.doc)

    def test_model_settings_still_require_their_discriminator(self):
        choice = self.doc["choices"]["ModelSetting"]
        self.assertEqual(choice["tag"], "kind")
        self.assertEqual(set(choice["cases"]), {"on_device", "address"})
        self.assertEqual(self.doc["aliases"]["ModeMap"]["members"], ["ChangeMode"])
