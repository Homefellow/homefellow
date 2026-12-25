"""Negative fixtures for the offline source checks."""

import unittest

from pathlib import Path

from clients import compose_bypass, coordinator_bypass, raw_kotlin_call, unchecked_web_cast, unchecked_web_view


class BrowserBoundary(unittest.TestCase):
    def test_views_accept_checked_projection_types(self):
        for source in ("import type { Fields as Values } from './core'", "item: Fields",
                       "rows: any[]", "state: Record<string, any>", "useState<any>()",
                       "type Draft = Record<string,any>", "const cache = new Map<string, Fields>()"):
            with self.subTest(source=source):
                self.assertTrue(unchecked_web_view(source))
        for source in ("item: AgendaItem", "type Rows = Reply<'due'>['todos']",
                       "const draft = readFields()", "Tap any detail", "type Reply = Record<string, unknown>"):
            self.assertFalse(unchecked_web_view(source))

    def test_do_not_drop_checked_reply_types(self):
        for cast in ("Fields[]", "any", "unknown as Member", "Record<string, boolean>"):
            with self.subTest(cast=cast):
                self.assertTrue(unchecked_web_cast("const rows = read('devices').devices as\n " + cast))
        self.assertFalse(unchecked_web_cast("const rows = read('devices').devices"))
        self.assertFalse(unchecked_web_cast("const keys = ['name', 'id'] as const"))
        self.assertFalse(unchecked_web_cast("const names: Record<string, string> = {}"))


class CoordinatorBoundary(unittest.TestCase):
    def test_feature_adapters_cannot_skip_the_request_decoder(self):
        for file in ("NearJoin.kt", "home/EditorReading.kt", "ask/HubAskController.kt", "core/CoreCalls.kt", "core/Household.kt"):
            for source in ("model.core().call(name, fields)", "call(CoreOperation.Find)",
                           "suspend fun Core.find() = call (name, args)"):
                with self.subTest(file=file, source=source):
                    self.assertTrue(raw_kotlin_call(Path(file), source))
                    self.assertFalse(raw_kotlin_call(Path("core/CoreRequest.kt"), source))
            self.assertTrue(raw_kotlin_call(Path(file), "@OptIn(RawCoreTransport::class)"))
            self.assertFalse(raw_kotlin_call(Path(file), "model.core().read(request)"))
            self.assertFalse(raw_kotlin_call(Path(file), "phone.call(number)"))

    def test_actions_are_supplied_by_adapters(self):
        for file in ("HomeModel.kt", "screen/ScreenModel.kt", "notify/SyncWorker.kt", "MainActivity.kt"):
            for raw in ("core.call(op, args)", "val reply: JSONObject", "val arg: Map<String, Any?>",
                        "CoreOperation.Status"):
                with self.subTest(file=file, raw=raw):
                    self.assertTrue(coordinator_bypass(Path(file), raw))
                    self.assertFalse(coordinator_bypass(Path("core/Core.kt"), raw))
            self.assertFalse(coordinator_bypass(Path(file), "core.save(request)"))


class ComposeBoundary(unittest.TestCase):
    def test_raw_operations_and_json_are_kept_out_of_compose_files(self):
        for call in (
            "core.call(CoreOperation.FilePath, fields)",
            'JSONObject(reply).getString("path")',
            "org.json.JSONArray()",
            "CoreRead<User>(operation, fields, decode)",
            "CoreEffect(operation, fields, decode)",
            "CoreSave(operation, fields, decode)",
        ):
            with self.subTest(call=call):
                self.assertTrue(compose_bypass("@Composable fun Sheet() {}\nfun helper() = " + call))
                self.assertFalse(compose_bypass("fun adapter() = " + call))

    def test_displaying_typed_results_and_refusals_is_allowed(self):
        self.assertFalse(compose_bypass("@Composable fun Row() { viewModel.photoPath(file) }"))
        self.assertFalse(compose_bypass("@Composable fun Message(error: CoreRefusal) {}"))
