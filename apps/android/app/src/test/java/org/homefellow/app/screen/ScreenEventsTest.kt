package org.homefellow.app.screen

import java.time.LocalDate
import java.time.ZoneId
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.today.EventRequests
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class ScreenEventsTest {
    private val day = LocalDate.of(2026, 12, 2)
    private val zone = ZoneId.of("America/Chicago")

    @Test
    fun exclusiveBoundsIncludeTheWholeDayAndLateEvening() {
        val draft = ScreenEventDraft("Camp", day, true, 23 * 60 + 51, 7, " ", listOf("eli"))
        val all = draft.event(zone, null)
        assertEquals("2026-12-02", all.starts)
        assertEquals("2026-12-03", all.ends)
        assertNull(all.place)
        assertEquals(day, draft.lastDay(null))
        val timed = draft.copy(allDay = false)
        assertEquals("2026-12-03T00:07", timed.event(zone, null).ends)
        assertEquals(day.plusDays(1), timed.lastDay(null))
        assertEquals("2026-12-03T23:51", timed.copy(end = timed.start).event(zone, null).ends)
    }

    @Test
    fun aRenameKeepsAllPeopleAndAMoveCarriesTheExactRuleAndReview() {
        val version = "1".repeat(64)
        val rule = "FREQ=WEEKLY;BYDAY=WE,FR;COUNT=8"
        val item = JSONObject(
            """{"event":"e","title":"Camp","starts":"2026-12-02T23:51","ends":"2026-12-04T09:07",
                "all_day":false,"gone":false,"repeats":true,"for_whom":[{"entity":"eli"},{"entity":"van"}]}""",
        )
        val event = JSONObject("""{"edit_revision":"$version","own":true,"skipped":false,"can_change":true}""")
            .put("item", item).put("own_repeat", rule)
        val reply = JSONObject().put("event", event)
        val read = EventRequests.read("e", null)
        val view = read.decode(reply)
        val review = requireNotNull(ScreenEventReview.open(view))
        val draft = review.original
        assertEquals(9 * 60 + 7, draft.end)
        assertEquals(listOf("eli", "van"), draft.whom)
        assertEquals(day.plusDays(2), draft.lastDay(review))
        val rename = review.edit(draft.copy(title = "Family camp"), zone, "2468")
        assertEquals(
            mapOf("event" to "e", "revision" to version, "code" to "2468", "change" to mapOf("title" to "Family camp")),
            rename.fields,
        )
        val moved = review.edit(draft.copy(start = draft.start - 30), zone, null)
        val time = (moved.fields["change"] as Map<*, *>)["time"] as Map<*, *>
        assertEquals("2026-12-04T09:07", time["ends"])
        assertEquals(rule, time["repeats"])
        assertEquals(version, EventRequests.remove(view, "2468").fields["revision"])
        assertNull(ScreenEventReview.open(view.copy(ownRepeat = null)))
        assertNull(ScreenEventReview.open(view.copy(canChange = false)))
        assertNull(ScreenEventReview.open(view.copy(skipped = true)))
        item.put("repeats", false)
        assertThrows(CoreRefusal::class.java) { read.decode(reply) }
    }
}
