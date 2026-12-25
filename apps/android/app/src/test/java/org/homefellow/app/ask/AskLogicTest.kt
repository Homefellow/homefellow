package org.homefellow.app.ask

import java.time.LocalDate
import java.time.ZoneId
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AskLogicTest {

    @Test
    fun stoppedAnswerWithNoTextKeepsTheAutomaticAdditionForUndo() {
        val stopped = JSONObject(
            """{"line":{"id":"reply","speaker":"homefellow","text":"","ending":"stopped",
               "proposals":[{"id":"prop_1","domain":"list","op":"add_items",
               "status":{"state":"applied","entry_id":"change","auto":true}}]}}""",
        )
        val line = AskParser.parseLine(stopped.optJSONObject("line"))!!
        assertTrue(line.hasAutoAdd)
        assertEquals(AskProposalStatus.Applied("change", true), line.proposals.single().status)
    }

    @Test
    fun parsesChatsMessagesAndCitationChips() {
        val chatsReply = JSONObject(
            """
            {
              "chats": [
                {
                  "id": "ch1",
                  "title": "Who is Biscuit's vet?",
                  "started_at": "2026-11-26T10:00:00Z",
                  "last_at": "2026-11-26T10:01:00Z",
                  "about": [{ "entity": "a1", "name": "Biscuit" }],
                  "days": false,
                  "questions": ["Who is Biscuit's vet?"]
                }
              ]
            }
            """.trimIndent(),
        )

        val chats = AskParser.parseChats(chatsReply)
        assertEquals(1, chats.size)
        assertEquals("ch1", chats[0].id)
        assertEquals("Biscuit", chats[0].about[0].name)

        val chatReply = JSONObject(
            """
            {
              "waiting": false,
              "working": false,
              "lines": [
                {
                  "id": "m1",
                  "speaker": "person",
                  "text": "Who is Biscuit's vet?",
                  "at": "2026-11-26T10:00:00Z",
                  "looked_up": [],
                  "ending": null
                },
                {
                  "id": "m2",
                  "speaker": "homefellow",
                  "text": "Biscuit's vet is Oak Street Vet (555-0142).",
                  "at": "2026-11-26T10:01:00Z",
                  "timings": "prompt 420ms · gen 1.8s · 38 tok",
                  "looked_up": [
                    {
                      "lookup": "entity_page",
                      "asked": "Biscuit",
                      "matched": "Biscuit",
                      "entity": "a1",
                      "name": "Biscuit",
                      "found": true,
                      "args": "name=Biscuit",
                      "ms": 4,
                      "rows": 1
                    },
                    {
                      "lookup": "whats_on",
                      "asked": "this weekend",
                      "from": "2026-11-28",
                      "to": "2026-11-29",
                      "found": true,
                      "args": "from=2026-11-28 to=2026-11-29",
                      "ms": 6,
                      "rows": 3
                    },
                    {
                      "lookup": "todos",
                      "asked": "Biscuit",
                      "found": true,
                      "ms": 2,
                      "rows": 2
                    },
                    {
                      "lookup": "entity_page",
                      "asked": "Oak Street Vet",
                      "entity": "pr1",
                      "name": "Oak Street Vet",
                      "found": true
                    }
                  ],
                  "ending": "answered"
                }
              ]
            }
            """.trimIndent(),
        )

        val state = AskParser.parseChatState(chatReply)
        assertEquals(2, state.lines.size)
        assertEquals(AskSpeaker.Person, state.lines[0].speaker)
        assertEquals(AskSpeaker.Homefellow, state.lines[1].speaker)
        assertEquals("answered", state.lines[1].ending)
        assertEquals("prompt 420ms · gen 1.8s · 38 tok", state.lines[1].timings)
        assertEquals(4, state.lines[1].lookedUp.size)
        assertEquals("a1", state.lines[1].lookedUp[0].entity)
        assertEquals("name=Biscuit", state.lines[1].lookedUp[0].args)
        assertEquals(4, state.lines[1].lookedUp[0].ms)
        assertEquals(1, state.lines[1].lookedUp[0].rows)
        assertEquals("2026-11-28", state.lines[1].lookedUp[1].from)
        assertEquals("2026-11-29", state.lines[1].lookedUp[1].to)
        assertEquals("todos", state.lines[1].lookedUp[2].lookup)
        assertEquals("Oak Street Vet", state.lines[1].lookedUp[3].chipLabel)
    }

    @Test
    fun parsesAllAskStagesAndStepProgress() {
        val addrReply = JSONObject(
            """
            {
              "model": {
                "kind": "address",
                "url": "http://192.0.2.10:11434/v1",
                "model": "qwen3:4b"
              }
            }
            """.trimIndent(),
        )
        val cfg = AskParser.parseModelConfig(addrReply)
        assertTrue(cfg is AskModelConfig.Address)
        assertEquals("http://192.0.2.10:11434/v1", (cfg as AskModelConfig.Address).url)
        assertEquals("qwen3:4b", cfg.model)

        assertNull(AskParser.parseModelConfig(JSONObject("""{"model": null}""")))

        val loading = AskParser.parseStepProgress(
            JSONObject("""{"state": "working", "stage": {"doing": "loading"}}"""),
        ) as AskStepProgress.Working
        assertEquals(AskStage.Loading, loading.stage)
        assertEquals("Getting ready…", loading.stageLabel)

        val reading = AskParser.parseStepProgress(
            JSONObject("""{"state": "working", "stage": {"doing": "reading", "done": 60, "total": 100}}"""),
        ) as AskStepProgress.Working
        assertEquals(AskStage.Reading(60, 100), reading.stage)
        assertEquals("Reading… 60%", reading.stageLabel)

        val thinking = AskParser.parseStepProgress(
            JSONObject("""{"state": "working", "stage": {"doing": "thinking", "tokens": 42}}"""),
        ) as AskStepProgress.Working
        assertEquals(AskStage.Thinking(42), thinking.stage)
        assertEquals("Thinking… 42", thinking.stageLabel)

        val writing = AskParser.parseStepProgress(
            JSONObject(
                """
                {
                  "state": "working",
                  "partial": "Biscuit's vet is ",
                  "looked_up": [],
                  "running": [{ "lookup": "entity_page", "asked": "Biscuit", "entity": "a1", "name": "Biscuit", "found": true }],
                  "stage": { "doing": "writing", "tokens": 12 }
                }
                """.trimIndent(),
            ),
        ) as AskStepProgress.Working
        assertEquals(AskStage.Writing(12), writing.stage)
        assertEquals("Biscuit's vet is ", writing.partial)
        assertEquals("Choosing what to look up…", writing.stageLabel)
        assertEquals(1, writing.running.size)
    }

    @Test
    fun normalizesModelAddressesAndFormatsAboutQuestions() {
        assertEquals(
            "http://192.0.2.10:11434/v1",
            AskAddressHelper.normalizeModelUrl("http://192.0.2.10:11434"),
        )
        assertEquals(
            "http://192.0.2.10:11434/v1",
            AskAddressHelper.normalizeModelUrl("  HTTP://192.0.2.10:11434/  "),
        )
        assertEquals(
            "https://ai.example.org/custom/v1",
            AskAddressHelper.normalizeModelUrl("https://ai.example.org/custom/v1/"),
        )
        assertNull(AskAddressHelper.normalizeModelUrl("ftp://192.0.2.10:8080"))
        assertNull(AskAddressHelper.normalizeModelUrl("http://192.0.2.10 :8080"))
        assertNull(AskAddressHelper.normalizeModelUrl(""))

        assertEquals(
            "About Biscuit: When is the next rabies shot?",
            AskAddressHelper.formatAboutQuestion("When is the next rabies shot?", "Biscuit"),
        )
        assertEquals(
            "About Biscuit: When is the next rabies shot?",
            AskAddressHelper.formatAboutQuestion("About Biscuit: When is the next rabies shot?", "Biscuit"),
        )
    }

    @Test
    fun smallModelCatalogAndDeviceFittingThresholds() {
        val gb = 1_000_000_000L

        // 64-bit 12 GB: recommended 4B Q5_K_M first, then 4B Compact, 2B, 0.8B
        assertEquals(SmallModel.pro4b, SmallModel.forDevice(12 * gb, is64Bit = true))
        assertEquals(
            listOf(SmallModel.pro4b, SmallModel.compact4b, SmallModel.standard, SmallModel.lookups),
            SmallModel.fitting(12 * gb, is64Bit = true),
        )

        // 64-bit 8 GB (including 6.8 GB reported after Android kernel/DSP carveout):
        // recommended 4B Compact first, then 2B and 0.8B (excludes 4B Q5_K_M needing 8.5 GB)
        assertEquals(SmallModel.compact4b, SmallModel.forDevice(8 * gb, is64Bit = true))
        assertEquals(SmallModel.compact4b, SmallModel.forDevice(6_800_000_000L, is64Bit = true))
        val fit8 = SmallModel.fitting(8 * gb, is64Bit = true)
        assertEquals(listOf(SmallModel.compact4b, SmallModel.standard, SmallModel.lookups), fit8)
        assertFalse(SmallModel.lookups!!.canThink)
        assertTrue(SmallModel.standard!!.canThink)
        assertTrue(SmallModel.compact4b!!.canThink)
        assertTrue(SmallModel.pro4b!!.canThink)

        // "For testing" override appends models above this device's RAM / platform tier for benchmarking
        val testOff = SmallModel.forTesting(8 * gb, is64Bit = true, includeAboveTier = false)
        assertEquals(fit8, testOff)
        val testOn = SmallModel.forTesting(8 * gb, is64Bit = true, includeAboveTier = true)
        assertEquals(SmallModel.catalogAll.size, testOn.size)
        assertEquals(fit8, testOn.take(3))
        assertEquals(SmallModel.pro4b, testOn[3])
        assertFalse(SmallModel.exceedsTier(SmallModel.compact4b!!, 8 * gb, is64Bit = true))
        assertTrue(SmallModel.exceedsTier(SmallModel.pro4b!!, 8 * gb, is64Bit = true))
        assertEquals(
            SmallModel.pro4b,
            SmallModel.chosen(SmallModel.pro4b!!.file, 8 * gb, is64Bit = true, allowAnyModel = true),
        )
        assertEquals(
            SmallModel.compact4b,
            SmallModel.chosen(SmallModel.pro4b!!.file, 8 * gb, is64Bit = true, allowAnyModel = false),
        )
        assertTrue(SmallModel.formattedMemory(8_042_971_136L).contains("7.49 GiB"))

        // 64-bit 6 GB: recommended 2B first, then 0.8B
        assertEquals(SmallModel.standard, SmallModel.forDevice(6 * gb, is64Bit = true))
        assertEquals(listOf(SmallModel.standard, SmallModel.lookups), SmallModel.fitting(6 * gb, is64Bit = true))

        // 64-bit 3 GB: fits 0.8B only, excludes 2B (needs 5 GB)
        assertEquals(SmallModel.lookups, SmallModel.forDevice(3 * gb, is64Bit = true))
        assertEquals(listOf(SmallModel.lookups), SmallModel.fitting(3 * gb, is64Bit = true))

        // 64-bit 2 GB: too little RAM -> empty
        assertNull(SmallModel.forDevice(2 * gb, is64Bit = true))
        assertTrue(SmallModel.fitting(2 * gb, is64Bit = true).isEmpty())

        // 32-bit 4 GB (armeabi-v7a): never offers on-device local model
        assertNull(SmallModel.forDevice(4 * gb, is64Bit = false))
        assertTrue(SmallModel.fitting(4 * gb, is64Bit = false).isEmpty())

        // Verify exact V1 checksums & byte sizes match assets/lists/models.json
        assertEquals(534_704_128L, SmallModel.lookups!!.bytes)
        assertEquals("a4452fefe99601e4479734667301504b353a72f569da6c8a6aa18360bcf156ce", SmallModel.lookups!!.sha256)
        assertEquals(1_285_210_016L, SmallModel.standard!!.bytes)
        assertEquals("915bc99753058b264a82da422a6ce8a88f6eb049bf86a1fa7aabd01e1c634f0b", SmallModel.standard!!.sha256)
        assertEquals(2_111_003_424L, SmallModel.compact4b!!.bytes)
        assertEquals("badc3100935e6f04794097cb11b25dcf3431d6ae7a2ab641159cd8589039b1c6", SmallModel.compact4b!!.sha256)
        assertEquals(3_091_698_624L, SmallModel.pro4b!!.bytes)
        assertEquals("3e155da5df42e30352a45c208da6d7e3950ee89f62ca09d09abc29b172872383", SmallModel.pro4b!!.sha256)
    }

    @Test
    fun askReadyDecisionTableCoversAllBranches() {
        val file = SmallModel.lookups!!.file
        val needed = SmallModel.lookups!!.bytes + AskModelDownloader.SPARE_BYTES

        // No household -> Nothing
        assertEquals(
            AskReadyStep.Nothing,
            AskReady.next(false, true, null, true, file, DownloadState.NotStarted, AskNetwork.Wifi, needed + 1, needed),
        )
        // Device can't run local model -> Nothing
        assertEquals(
            AskReadyStep.Nothing,
            AskReady.next(true, true, null, false, file, DownloadState.NotStarted, AskNetwork.Wifi, needed + 1, needed),
        )
        // Remote address configured -> Nothing
        assertEquals(
            AskReadyStep.Nothing,
            AskReady.next(
                true, true, AskModelConfig.Address("http://192.0.2.10:11434/v1", "qwen3:4b"),
                true, file, DownloadState.NotStarted, AskNetwork.Wifi, needed + 1, needed,
            ),
        )
        // Already configured & ready -> Nothing
        assertEquals(
            AskReadyStep.Nothing,
            AskReady.next(true, true, AskModelConfig.OnDevice(file), true, file, DownloadState.Ready, AskNetwork.Wifi, needed + 1, needed),
        )
        // Ready on disk, not yet set in core -> Use (even if keep=false!)
        assertEquals(
            AskReadyStep.Use,
            AskReady.next(true, false, null, true, file, DownloadState.Ready, AskNetwork.MobileOnly, null, needed),
        )
        // keep=false and not ready -> Nothing
        assertEquals(
            AskReadyStep.Nothing,
            AskReady.next(true, false, null, true, file, DownloadState.NotStarted, AskNetwork.Wifi, needed + 1, needed),
        )
        // Downloading or Checking -> Wait(Working)
        assertEquals(
            AskReadyStep.Wait(AskReadyWait.Working),
            AskReady.next(true, true, null, true, file, DownloadState.Downloading(100, 1000), AskNetwork.Wifi, needed + 1, needed),
        )
        assertEquals(
            AskReadyStep.Wait(AskReadyWait.Working),
            AskReady.next(true, true, null, true, file, DownloadState.Checking, AskNetwork.Wifi, needed + 1, needed),
        )
        // Mobile data only -> Wait(ForWiFi)
        assertEquals(
            AskReadyStep.Wait(AskReadyWait.ForWiFi),
            AskReady.next(true, true, null, true, file, DownloadState.NotStarted, AskNetwork.MobileOnly, needed + 1, needed),
        )
        // Low data / Data Saver -> Wait(LowDataMode)
        assertEquals(
            AskReadyStep.Wait(AskReadyWait.LowDataMode),
            AskReady.next(true, true, null, true, file, DownloadState.NotStarted, AskNetwork.LowData, needed + 1, needed),
        )
        // Low disk space -> Wait(Room(deficit))
        assertEquals(
            AskReadyStep.Wait(AskReadyWait.Room(500_000_000L)),
            AskReady.next(true, true, null, true, file, DownloadState.NotStarted, AskNetwork.Wifi, needed - 500_000_000L, needed),
        )
        // Wi-Fi with enough space -> Download
        assertEquals(
            AskReadyStep.Download,
            AskReady.next(true, true, null, true, file, DownloadState.NotStarted, AskNetwork.Wifi, needed + 1_000_000L, needed),
        )
    }

    @Test
    fun groupsDrawerChatsByRecencyAndSearchesCaseAndAccentInsensitively() {
        val zone = ZoneId.of("UTC")
        val today = LocalDate.of(2026, 11, 26)
        val chats = listOf(
            AskChatSummary(id = "c1", title = "Today's dentist", startedAt = "", lastAt = "2026-11-26T09:15:00Z", questions = listOf("When is Eli's dentist?")),
            AskChatSummary(id = "c2", title = "Yesterday's café list", startedAt = "", lastAt = "2026-11-25T18:00:00Z", questions = listOf("Café supplies")),
            AskChatSummary(id = "c3", title = "Earlier this week vet", startedAt = "", lastAt = "2026-11-22T14:00:00Z"),
            AskChatSummary(id = "c4", title = "Old appliance note", startedAt = "", lastAt = "2026-11-10T10:00:00Z"),
        )

        val groups = AskDrawerList.groups(chats, today, zone)
        assertEquals(listOf("Today", "Yesterday", "Earlier this week", "Earlier"), groups.map { it.name })
        assertEquals(listOf("c1"), groups[0].chats.map { it.id })
        assertEquals(listOf("c2"), groups[1].chats.map { it.id })
        assertEquals(listOf("c3"), groups[2].chats.map { it.id })
        assertEquals(listOf("c4"), groups[3].chats.map { it.id })

        // Accent- and case-insensitive search matches title and questions
        assertEquals(listOf("c2"), AskDrawerList.matching(chats, "CAFE").map { it.id })
        assertEquals(listOf("c1"), AskDrawerList.matching(chats, "eli's dentist").map { it.id })
        assertEquals(4, AskDrawerList.matching(chats, "   ").size)
    }

    @Test
    fun askTrailBuildsChipsFoldsOverFiveAndFormatsWorkings() {
        val today = LocalDate.of(2026, 11, 26)
        val done = listOf(
            AskLookedUp("entity_page", "Biscuit", "Biscuit", "a1", "Biscuit", null, null, true, "name=Biscuit", 4, 1),
            AskLookedUp("whats_on", "this weekend", null, null, null, "2026-11-28", "2026-11-29", true, null, 5, 2),
            AskLookedUp("todos", null, null, null, null, null, null, true, null, 3, 4),
            AskLookedUp("search", "flu jab", null, null, null, null, null, false, "q=flu jab", 2, 0),
            AskLookedUp("entity_page", "Eli", "Eli", "p2", "Eli", null, null, true),
            AskLookedUp("entity_page", "Nora", "Nora", "p3", "Nora", null, null, true),
        )

        val chips = AskTrail.chips(done = done, showNothing = true, today = today)
        assertEquals(6, chips.size)
        assertTrue(chips[0].opens) // entity
        assertTrue(chips[1].opens) // calendar day
        assertTrue(chips[2].opens) // todos
        assertFalse(chips[3].opens) // found nothing -> dashed, non-clickable
        assertEquals(TrailChip.State.Nothing, chips[3].state)

        val (shown, more) = AskTrail.folded(chips, unfolded = false)
        assertEquals(4, shown.size)
        assertEquals(2, more)

        val line = AskChatLine("l1", AskSpeaker.Homefellow, "Answer text", "2026-11-26T10:00:00Z", done, "answered", "1.2s")
        val dump = AskTrail.workings("When is Biscuit's vet?", line, "Homefellow Ask 0.8B")
        assertTrue(dump.contains("Question: When is Biscuit's vet?"))
        assertTrue(dump.contains("Model: Homefellow Ask 0.8B"))
        assertTrue(dump.contains("entity_page name=Biscuit; found; matched: Biscuit; 4 ms; 1 rows"))
        assertTrue(dump.contains("Timings: 1.2s"))
    }

    @Test
    fun aRecordAndWhenItsWorkWasDoneStayTwoChipsInEitherOrder() {
        val today = LocalDate.of(2026, 11, 26)
        val page = AskLookedUp("entity_page", "Biscuit", "Biscuit", "a1", "Biscuit", null, null, true)
        val done = AskLookedUp("last_done", "Biscuit grooming", "Biscuit grooming → a note about Biscuit", "a1", "Biscuit", null, null, true)
        for (order in listOf(listOf(page, done, done), listOf(done, page, done, page))) {
            val chips = AskTrail.chips(done = order, showNothing = true, today = today)
            assertEquals(2, chips.size)
            assertEquals(setOf("entity_page", "last_done"), chips.map { it.lookup.lookup }.toSet())
            assertTrue(chips.all { it.opens })
        }
    }

    @Test
    fun theAddressBookLookupHasItsOwnWords() {
        val today = LocalDate.of(2026, 11, 26)
        val found = AskLookedUp("address_book", "Millers", null, null, null, null, null, true)
        val none = AskLookedUp("address_book", "Zhang", null, null, null, null, null, false)
        assertEquals("The address book", AskWording.chip(found, today))
        assertEquals("Nothing in the address book", AskTrail.nothingWords(none, today))
    }

    @Test
    fun parsesWriteProposalsAndChangesPolicy() {
        val raw = org.json.JSONObject(
            """
            {
              "id": "m1",
              "speaker": "homefellow",
              "text": "Ready to add oat milk and apples.",
              "at": "2026-11-26T10:00:00Z",
              "looked_up": [],
              "ending": "answered",
              "proposals": [
                {
                  "id": "prop_1",
                  "domain": "list",
                  "op": "add_items",
                  "is_additive": true,
                  "confirm_label": "Add 2 items",
                  "title": "Add to Groceries",
                  "details": [
                    {"label": "List", "value": "Groceries"},
                    {"label": "Items", "value": "Oat milk, Apples"}
                  ],
                  "payload": {"items": ["Oat milk", "Apples"]},
                  "edit_fields": [{"key":"items","kind":"items","label":"Items"}],
                  "status": {"state": "pending"}
                },
                {
                  "id": "prop_2",
                  "domain": "calendar",
                  "op": "remove",
                  "is_additive": false,
                  "confirm_label": "Remove event",
                  "title": "Piano lesson",
                  "details": [],
                  "payload": {"event_id": "e1"},
                  "status": {"state": "applied", "entry_id": "ent_9", "auto": false}
                }
              ]
            }
            """.trimIndent(),
        )
        val line = AskParser.parseLine(raw)!!
        assertFalse(line.hasAutoAdd)
        assertEquals(2, line.proposals.size)
        assertEquals("Lists", line.proposals[0].domainLabel)
        assertEquals("Oat milk, Apples", line.proposals[0].fields.single().initial)
        assertTrue(line.proposals[0].status.isPending)
        assertTrue(line.proposals[0].canEdit)
        assertFalse(line.proposals[1].canEdit)
        assertEquals(AskProposalStatus.Applied("ent_9", false), line.proposals[1].status)

        assertEquals(
            AskChangesMode.AutoAdd,
            AskParser.parseChangesMode(org.json.JSONObject("""{"policy":{"mode":"auto_add"}}""")),
        )
        assertEquals(
            AskChangesMode.ConfirmAll,
            AskParser.parseChangesMode(org.json.JSONObject("""{}""")),
        )
    }
}
