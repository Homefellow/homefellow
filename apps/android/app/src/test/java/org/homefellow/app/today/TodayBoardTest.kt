package org.homefellow.app.today

import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.personalApps
import org.homefellow.app.core.BuiltInApp
import java.time.LocalDate
import org.homefellow.app.HomeState
import org.homefellow.app.PersonSummary
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class TodayBoardTest {
    private val family = listOf(
        TodayPlacement("schedule", true, "timeline", "6x2"),
        TodayPlacement("todos", true, "list", "3x1"),
        TodayPlacement("chores", true, "dots", "3x1"),
        TodayPlacement("groceries", true, "list", "3x1"),
        TodayPlacement("photo", true, "frame", "3x1"),
    )

    @Test fun onlyAnUnchangedPersonalBoardCanReopenWithoutARead() {
        val day = LocalDate.of(2026, 12, 12)
        val state = HomeState(
            phase = HomeState.Phase.Member, householdId = "riveras", thisDeviceId = "phone",
            thisPersonId = "sam", role = "grown_up", coreRevision = 7, appAccess = personalApps(BuiltInApp.Chores),
        )
        val key = PersonalBoardKey.of(state, day)
        assertNotNull(key)
        assertEquals(key, PersonalBoardKey.of(state.copy(selectedTab = org.homefellow.app.AppTab.Planner), day))
        assertNotEquals(key, PersonalBoardKey.of(state.copy(coreRevision = 8), day))
        assertNotEquals(key, PersonalBoardKey.of(state.copy(thisDeviceId = "tablet"), day))
        assertNotEquals(key, PersonalBoardKey.of(state.copy(thisPersonId = "jo"), day))
        assertNotEquals(key, PersonalBoardKey.of(state.copy(appAccess = personalApps()), day))
        assertNotEquals(key, PersonalBoardKey.of(state.copy(role = "child"), day))
        assertNotEquals(key, PersonalBoardKey.of(state, day.plusDays(1)))
        assertNull(PersonalBoardKey.of(state.copy(shared = true), day))
        assertNull(PersonalBoardKey.of(state.copy(familyScreen = true), day))
        assertNull(PersonalBoardKey.of(state.copy(phase = HomeState.Phase.Removed), day))
    }

    @Test fun phoneStacksPortraitPairsLandscapeSplits() {
        val phone = BentoPlan.arrange(family, 384, 720)
        assertTrue(phone.stack)
        assertEquals(family, phone.rows.flatten())
        val upright = BentoPlan.arrange(family, 794, 990)
        assertNull(upright.leading)
        assertEquals(listOf(1, 2, 2), upright.rows.map { it.size })
        val landscape = BentoPlan.arrange(family, 1140, 655)
        assertEquals(family.first(), landscape.leading)
        assertEquals(listOf(2, 2), landscape.rows.map { it.size })
        assertTrue(BentoPlan.arrange(family, 1140, 655, largeText = true).stack)
    }

    @Test fun everySubsetStaysReachableWhenTheInspectorOpensOrTheWindowRotates() {
        val all = family + TodayPlacement("note", true, "sticky", "4x1")
        for (mask in 0..63) {
            val active = all.filterIndexed { i, _ -> (mask and (1 shl i)) != 0 }
            for (width in listOf(340, 620, 720, 820, 944, 1140, 1500)) {
                for (height in listOf(282, 480, 636, 1152)) {
                    val p = BentoPlan.arrange(active, width, height)
                    assertEquals(active, listOfNotNull(p.leading) + p.rows.flatten())
                    assertTrue(p.rows.none { it.isEmpty() })
                }
            }
        }
    }

    @Test fun wideScheduleLeavesAllFourLowerCardsAndCompactCalendarKeepsItsOrder() {
        val wide = listOf(family.first().copy(variant = "person", size = "12x1")) + family.drop(1)
        assertEquals(listOf(1, 4), BentoPlan.arrange(wide, 1100, 640).rows.map { it.size })
        assertEquals(wide.reversed(), BentoPlan.arrange(wide.reversed(), 400, 780).rows.flatten())
    }

    @Test fun boardContractRetainsUnknownPlacementsAndKeepsCodesOutOfTheBoard() {
        val payload = JSONObject("""{"board":{
            "device":"riveras-tablet","customized":true,"preset":"minimal",
            "widgets":[{"id":"schedule","on":true,"variant":"person","size":"12x1"},
                       {"id":"future","on":true,"variant":"art","size":"3x1"},
                       {"id":"note","on":false,"variant":"sticky","size":"4x1"}],
            "presets":[{"id":"minimal","label":"Calm","description":"A quiet day"}],
            "catalog":[{"id":"schedule","name":"Calendar","app":null,
                        "variants":[{"id":"person","label":"By person"}],"sizes":[{"size":"12x1","label":"Top wide"}]}]
            }}""")
        val board = TodayBoard.parse(payload)
        assertEquals(board, BoardRequests.read("riveras-tablet").decode(payload))
        assertThrows(CoreRefusal::class.java) { BoardRequests.read("other").decode(payload) }
        val save = BoardRequests.save(TodayEdit(board.widgets), device = board.device)
        val receipt = JSONObject("""{"ok":true,"id":"other","entry":null}""")
        assertThrows(CoreRefusal::class.java) { save.decode(receipt) }
        assertEquals(board.device, save.decode(receipt.put("id", board.device)).id)
        val broken = JSONObject(payload.toString())
        broken.getJSONObject("board").getJSONArray("widgets").getJSONObject(0).put("on", "true")
        assertThrows(CoreRefusal::class.java) { TodayBoard.parse(broken) }
        assertEquals("minimal", board.preset)
        assertEquals(listOf("schedule"), board.active.map { it.id })
        assertEquals("12x1", board.catalog.single().sizes.single().id)
        val custom = TodayEdit(board.widgets).fields(code = "1234")
        assertEquals("1234", custom["code"])
        val saved = JSONObject(custom).getJSONObject("board").getJSONArray("widgets")
        assertEquals(3, saved.length())
        assertEquals("future", saved.getJSONObject(1).getString("id"))
        assertFalse(saved.getJSONObject(2).getBoolean("on"))
        assertFalse(custom.containsKey("preset"))
        assertFalse(JSONObject(custom).getJSONObject("board").has("code"))
        assertEquals(mapOf("preset" to "family"), TodayEdit(preset = "family").fields())
        assertTrue(TodayEdit().fields().isEmpty())
    }

    @Test fun agendaAdapterPreservesBusyOnlyAndNeverPromotesOtherPeoplesTasks() {
        val day = LocalDate.of(2026, 12, 12)
        val home = HomeState(people = listOf(PersonSummary("jo", "Jo")))
        val item = AgendaItem("call", starts = "2026-12-12T10:00", ends = "2026-12-12T10:30",
            title = "Private title", place = "Private address",
            calendar = AgendaCalendar("work", busyOnly = true, busyOwner = Whom("jo")))
        val ui = TodayUiState(byDay = mapOf(day to listOf(item)), allTodos = listOf(DueTodo("jo-task", "For Jo", "jo")))
        val snapshot = personalSnapshot(home, ui, day, null, null)
        val event = snapshot.todayEvents.single()
        assertNull(event.title)
        assertNull(event.place)
        assertEquals("jo", event.busy)
        assertEquals(600, event.start)
        assertTrue(snapshot.todos.isEmpty())
    }
}
