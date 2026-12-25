package org.homefellow.app

import org.homefellow.app.core.SyncRequests
import org.homefellow.app.home.HomeReads
import org.homefellow.app.home.summary
import androidx.compose.ui.graphics.Color
import java.time.LocalDate
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.SyncSummary
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.setup.InvitationLinks
import org.homefellow.app.setup.parseRecoveryWords
import org.homefellow.app.core.nonBlankString
import org.homefellow.app.core.nullableString
import org.homefellow.app.core.optIntOrNull
import org.homefellow.app.core.stringList
import org.homefellow.app.design.Palette
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Unit tests for HomeModel state/sync/role/deep-link/backoff parsing, CoreJson, Palette, and NearJoin null handling. */
class HomeModelAndNearJoinTest {
    @Test
    fun nearJoinParseInviteHandlesJsonNullsWithoutBecomingLiteralNull() {
        val msg = JSONObject("""{"kind":"invite","invite_sealed":null,"shared":true,"name":null,"person":null}""")
        val parsed = NearJoiner.parseInvite(msg, fallbackDeviceName = "Kitchen Tablet")
        assertNull(parsed.inviteSealed)
        assertTrue(parsed.isShared)
        assertEquals("Kitchen Tablet", parsed.assignedName)
        assertNull(parsed.assignedPerson)

        val personal = JSONObject("""{"kind":"invite","invite_sealed":"abc123","shared":false,"name":"Sam's Tablet","person":"p-sam"}""")
        val parsedPersonal = NearJoiner.parseInvite(personal, fallbackDeviceName = "Fallback")
        assertEquals("abc123", parsedPersonal.inviteSealed)
        assertFalse(parsedPersonal.isShared)
        assertEquals("Sam's Tablet", parsedPersonal.assignedName)
        assertEquals("p-sam", parsedPersonal.assignedPerson)

        val withPersonName = JSONObject("""{"kind":"invite","invite_sealed":"def456","shared":false,"name":null,"person":"p-jo","person_name":"Jo"}""")
        val parsedPersonName = NearJoiner.parseInvite(withPersonName, fallbackDeviceName = "Pixel 9")
        assertEquals("Jo's Pixel 9", parsedPersonName.assignedName)
        assertEquals("p-jo", parsedPersonName.assignedPerson)

        val endsWithS = JSONObject("""{"kind":"invite","invite_sealed":"ghi789","shared":false,"person":"p-chris","person_name":"Chris"}""")
        assertEquals("Chris' Tablet", NearJoiner.parseInvite(endsWithS, fallbackDeviceName = "Tablet").assignedName)
    }

    @Test
    fun homeModelPhaseMappingCoversAllLifecycleStates() {
        assertEquals(HomeState.Phase.NotSetUp, DeviceAccess.phaseForStatus(JSONObject("""{"state":"not_set_up"}""")))
        assertEquals(HomeState.Phase.Removed, DeviceAccess.phaseForStatus(JSONObject("""{"state":"removed"}""")))
        assertEquals(HomeState.Phase.NeedsInvite, DeviceAccess.phaseForStatus(JSONObject("""{"state":"needs_invite"}""")))
        assertEquals(HomeState.Phase.Recovering, DeviceAccess.phaseForStatus(JSONObject("""{"state":"recovering"}""")))
        assertEquals(
            HomeState.Phase.PersonNeeded,
            DeviceAccess.phaseForStatus(JSONObject("""{"state":"member","person_needed":true}""")),
        )
        assertEquals(
            HomeState.Phase.Member,
            DeviceAccess.phaseForStatus(JSONObject("""{"state":"member","person_needed":false}""")),
        )
        assertEquals(
            HomeState.Phase.Member,
            DeviceAccess.phaseForStatus(JSONObject("""{"state":"member"}""")),
        )
    }

    @Test
    fun homeModelParseSyncCountsReadsJsonArrays() {
        val reply = JSONObject("""{"ok":true,"sent":["e1","e2"],"received":["e3","e4","e5"]}""")
        assertEquals(2 to 3, SyncRequests.sync.decode(reply).let { it.sent to it.received })

        val empty = JSONObject("""{"ok":true,"sent":[],"received":[]}""")
        assertEquals(0 to 0, SyncRequests.sync.decode(empty).let { it.sent to it.received })
    }

    @Test
    fun normalizeRoleMapsCoreWordsToAppRoles() {
        assertEquals("adult", DeviceAccess.normalizeRole("grown_up", true))
        assertEquals("adult", DeviceAccess.normalizeRole("adult", null))
        assertEquals("child", DeviceAccess.normalizeRole("child", false))
        assertEquals("shared", DeviceAccess.normalizeRole("shared", null))
        assertEquals("child", DeviceAccess.normalizeRole(null, false))
        assertEquals("adult", DeviceAccess.normalizeRole(null, true))
    }

    @Test
    fun syncBackoffDoublesAndCapsAtFiveMinutes() {
        assertEquals(20_000L, SyncBackoff.delayMs(0))
        assertEquals(40_000L, SyncBackoff.delayMs(1))
        assertEquals(80_000L, SyncBackoff.delayMs(2))
        assertEquals(160_000L, SyncBackoff.delayMs(3))
        assertEquals(300_000L, SyncBackoff.delayMs(4))
        assertEquals(300_000L, SyncBackoff.delayMs(12))
    }

    @Test
    fun parsePeopleAndColoursHandlesNestedAndNullFields() {
        val coloursObj = JSONObject(
            """{"p1":{"colour":"teal","picked":true},"p2":{"colour":"orange","picked":false}}""",
        )
        val colours = HomeReads.colours.decode(JSONObject().put("colours", coloursObj).put("choices", org.json.JSONArray())).words
        assertEquals(mapOf("p1" to "teal", "p2" to "orange"), colours)

        val peopleRaw = listOf(
            JSONObject("""{"id":"p1","name":"Sam","kind":"adult","kind_label":"Grown-up","picture":null,"colour":null,"gone":false}"""),
            JSONObject("""{"id":"p2","name":"Nora","kind":"child","kind_label":"Child","picture":"person-02","left":"2026-01-01"}"""),
        )
        val lists = JSONObject("""{"people":[],"animals":[],"vehicles":[],"appliances":[],"providers":[],"gone":[]}""")
            .put("people", org.json.JSONArray(peopleRaw))
        val people = HomeReads.lists(colours).decode(JSONObject().put("lists", lists)).people.map { it.summary() }
        assertEquals(2, people.size)
        assertEquals("teal", people[0].colour)
        assertNull(people[0].picture)
        assertFalse(people[0].gone)
        assertEquals("orange", people[1].colour)
        assertEquals("person-02", people[1].picture)
        assertTrue(people[1].gone)
    }

    @Test
    fun inviteLinkExtractionHandlesDeepLinksAndRawCodes() {
        val publicLinks = InvitationLinks("homefellow")
        assertEquals("xyz987", publicLinks.extract("homefellow://join?invite=xyz987&from=sam"))
        assertEquals(
            "hf1-abc-def",
            publicLinks.extract("Join the Riveras on Homefellow\nhomefellow://join?invite=hf1-abc-def\nSee you there!"),
        )
        assertEquals("plain-code", publicLinks.extract("  plain-code  "))
        assertEquals("abc123", publicLinks.fromURL("homefellow://join?invite=abc123"))
        assertEquals("hf1-a-b-c", publicLinks.fromURL("https://homefellow.org/join#hf1-a-b-c"))
        assertEquals("hf1-a-b-c", publicLinks.fromURL("https://homefellow.org/join?invite=hf1-a-b-c"))
        assertNull(publicLinks.fromURL("https://example.com/?invite=abc123"))
        assertNull(publicLinks.fromURL("homefellow://join"))
    }

    @Test
    fun coreJsonAndPaletteHelpersBehaveSafely() {
        val obj = JSONObject("""{"a":"hello","b":null,"c":"  ","n":42}""")
        assertEquals("hello", obj.nullableString("a"))
        assertNull(obj.nullableString("b"))
        assertNull(obj.nonBlankString("c"))
        assertEquals(42, obj.optIntOrNull("n"))
        assertNull(obj.optIntOrNull("missing"))
        assertEquals(listOf("teal", "orange"), JSONArray("""["teal",null,"orange"]""").stringList())

        val offline = CoreRefusal("offline", "raw", null)
        assertTrue(offline.friendlyMessage().contains("Not connected"))

        assertEquals(Palette.fillFor("p-sam"), Palette.fillFor("p-sam"))
        assertEquals(Palette.Ink2, Palette.calendarColor("not-hex"))
        assertEquals(0xFF3A7BD5.toInt(), Palette.calendarColor("#3A7BD5").hashCode().let { Palette.calendarColor("#3A7BD5").value.shr(32).toInt() })
    }

    @Test
    fun paletteSwitchesBetweenLightAndDarkSchemesReactively() {
        try {
            Palette.isDark = false
            assertEquals(Color(0xFFF5F0E4), Palette.Cream)
            assertEquals(Color(0xFFFFFDF7), Palette.Sheet)
            assertEquals(Color(0xFFFFFFFF), Palette.White)
            assertEquals(Color(0xFF14203A), Palette.Ink)
            assertEquals(Color(0xFF5A6275), Palette.Ink2)
            assertEquals(Color(0xFF8C92A1), Palette.Ink3)
            assertEquals(Color(0x2114203A), Palette.Line)
            assertEquals(Color(0xFFFFF1C2), Palette.SunPale)
            assertEquals(Color(0xFFC99700), Palette.Gold)
            assertEquals(Color(0xFFA8322A), Palette.Error)
            val lightTeal = Palette.personColor("teal")

            Palette.isDark = true
            assertEquals(Color(0xFF10173A), Palette.Cream)
            assertEquals(Color(0xFF14203A), Palette.Sheet)
            assertEquals(Color(0xFF1C2A4A), Palette.White)
            assertEquals(Color(0xFFFFF6E5), Palette.Ink)
            assertEquals(Color(0xADFFF6E5), Palette.Ink2)
            assertEquals(Color(0x73FFF6E5), Palette.Ink3)
            assertEquals(Color(0x24FFF6E5), Palette.Line)
            assertEquals(Color(0xFF3D3620), Palette.SunPale)
            assertEquals(Color(0xFFE0B42A), Palette.Gold)
            assertEquals(Color(0xFFF08A80), Palette.Error)
            assertEquals(Palette.SkyCream, Palette.Accent)
            val darkTeal = Palette.personColor("teal")
            assertFalse(lightTeal == darkTeal)
        } finally {
            Palette.isDark = false
        }
    }

    @Test
    fun copyStateBannerAndReadOnlyBrowseParsingWorkPredictably() {
        val status = JSONObject(
            """
            {
              "state": "member",
              "recovery_words_changed": true,
              "recovery_words_change": {"removed": true, "device": "d1", "name": "Sam's old phone"},
              "files_owed": 3,
              "backup_wanted": true,
              "copy_state": "gap",
              "gap_before": "2026-11-03"
            }
            """.trimIndent(),
        )
        val info = HomeSnapshot.parseCopyState(status)
        assertTrue(info.recoveryWordsChanged)
        assertEquals("Sam's old phone", info.recoveryWordsChangedBy)
        assertEquals(3, info.filesOwed)
        assertTrue(info.backupWanted)
        assertEquals("gap", info.copyState)
        assertEquals("2026-11-03", info.gapBefore)

        val stateWithBanner = HomeState(
            phase = HomeState.Phase.Member,
            cannotChange = false,
            recoveryWordsChanged = info.recoveryWordsChanged,
            filesOwed = info.filesOwed,
            backupWanted = info.backupWanted,
            copyState = info.copyState,
        )
        assertTrue(stateWithBanner.hasCopyBanner)

        val cleanState = HomeState(phase = HomeState.Phase.Member, cannotChange = false)
        assertFalse(cleanState.hasCopyBanner)

        val removedBrowse = HomeState(
            phase = HomeState.Phase.Removed,
            cannotChange = true,
            readOnlyBrowse = true,
        )
        assertTrue(removedBrowse.readOnlyBrowse)
        assertTrue(removedBrowse.cannotChange)

        assertEquals(LocalDate.of(2026, 11, 26), org.homefellow.app.app.NavigationActions.parseOpenDay("2026-11-26"))
        assertNull(org.homefellow.app.app.NavigationActions.parseOpenDay("not-a-date"))
        assertNull(org.homefellow.app.app.NavigationActions.parseOpenDay(" "))
    }

    @Test
    fun parseRecoveryWordsStripsNumbersAndPunctuation() {
        val numbered = "1. abandon\n2. Ability\n3) able, 4. about; 5. above"
        assertEquals(
            listOf("abandon", "ability", "able", "about", "above"),
            parseRecoveryWords(numbered),
        )
        assertEquals(
            listOf("alpha", "beta", "gamma"),
            parseRecoveryWords("  alpha   beta\tgamma "),
        )
        assertEquals(emptyList<String>(), parseRecoveryWords("1. 2. 3."))
    }

    @Test
    fun syncSummaryDetectsOfflineStopsAndRecoveryRefused() {
        assertTrue(SyncSummary(0, 0, 0, false, stoppedReason = "no_answer").isOfflineStop)
        assertTrue(SyncSummary(0, 0, 0, false, stoppedReason = "offline").isOfflineStop)
        assertTrue(SyncSummary(0, 0, 0, false, stoppedReason = "wait_until").isOfflineStop)
        assertFalse(SyncSummary(0, 0, 0, false, stoppedReason = null).isOfflineStop)
        assertFalse(SyncSummary(0, 0, 0, false, stoppedReason = "more_to_do").isOfflineStop)
        assertFalse(SyncSummary(0, 0, 0, false, stoppedReason = "recovery_refused").isOfflineStop)

        val offlineSummary = SyncSummary(0, 0, 0, false, stoppedReason = "no_answer")
        assertTrue(offlineSummary.isOfflineStop)
        assertFalse(offlineSummary.isRecoveryRefused)

        val refusedSummary = SyncSummary(0, 0, 0, false, stoppedReason = "recovery_refused")
        assertFalse(refusedSummary.isOfflineStop)
        assertTrue(refusedSummary.isRecoveryRefused)
    }

    @Test
    fun parseCopyStateExtractsWaitingTooLargeRefusedAndHoldingBack() {
        val status = JSONObject(
            """
            {
              "recovery_words_changed": true,
              "recovery_words_change": { "name": "Jo's iPhone", "removed": false },
              "copy_state": "waiting",
              "waiting_since": "2026-11-26T10:00:00Z",
              "copy_too_large": true,
              "copies_refused": 3,
              "holding_back": [
                { "device": "dev-old", "since": "2026-11-10T00:00:00Z" }
              ]
            }
            """.trimIndent(),
        )
        val info = HomeSnapshot.parseCopyState(status)
        assertTrue(info.recoveryWordsChanged)
        assertEquals("Jo's iPhone", info.recoveryWordsChangedBy)
        assertFalse(info.recoveryWordsChangedRemoved)
        assertEquals("waiting", info.copyState)
        assertEquals("2026-11-26T10:00:00Z", info.waitingSince)
        assertTrue(info.copyTooLarge)
        assertEquals(3, info.copiesRefused)
        assertEquals(mapOf("dev-old" to "2026-11-10T00:00:00Z"), info.holdingBack)
    }
}
