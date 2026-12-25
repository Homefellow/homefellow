package org.homefellow.app.today

import java.time.LocalDate
import org.homefellow.app.core.CoreRefusal
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class TodoFormsTest {
    private val revision = "b".repeat(64)
    private val day = LocalDate.parse("2026-12-14")

    @Test
    fun completionCorrectionDistinguishesLeaveCreditReassignAndClear() {
        val task = TodoSheet("t", "Books", editRevision = revision)
        val keep = TodoChange.assign(task, "jo").fields()
        assertFalse(keep.containsKey("done_by"))
        val credit = TodoChange.correctCompletion(task, "jo").fields()
        assertEquals(mapOf("revision" to revision, "done_by" to "jo"), credit)
        val back = TodoChange.correctCompletion(task, null).fields()
        assertEquals(mapOf("revision" to revision, "done_by" to null), back)
        val skip = skipRound(task.id, day)
        val result = JSONObject("""{"ok":true,"id":"tick","entry":"log","next":null}""")
        assertEquals("log", skip.decode(result).entry)
        assertThrows(CoreRefusal::class.java) { notNeeded(task.id).decode(result) }
        assertThrows(CoreRefusal::class.java) { skip.decode(result.put("next", JSONObject().put("id", "other"))) }
    }

    @Test
    fun oneFormHasOneTokenAndExplicitClears() {
        val delivery = TodoDelivery()
        val draft = NewTodo(" Plan a surprise ", note = " Cake ", about = listOf("sam"), isPrivate = true)
        val add = delivery.request(draft)
        assertEquals(add.token, delivery.request(draft).token)
        assertEquals(true, add.fields["private"])
        assertEquals("Cake", add.fields["note"])
        assertThrows(CoreRefusal::class.java) {
            add.decode(JSONObject("""{"ok":true,"id":"a","todo":"b","entry":"log"}"""))
        }
        val sheet = TodoSheet("a", "Plan a surprise", note = "Cake", about = listOf("sam"), isPrivate = true, editRevision = revision)
        val update = draft.copy(note = null, about = emptyList(), timing = TodoTiming.On(day))
        val edit = delivery.request(update, sheet, keepDone = true)
        assertNotEquals(add.token, edit.token)
        assertEquals(edit.token, delivery.request(update, sheet, keepDone = true).token)
        val change = edit.fields["change"] as Map<*, *>
        assertTrue("note" in change && change["note"] == null)
        assertEquals(emptyList<String>(), change["about"])
        assertEquals(true, change["keep_done"])
        assertEquals(revision, change["revision"])
        assertFalse("private" in change || "title" in change)
        assertNotEquals(edit.token, delivery.request(update, sheet, keepDone = false).token)
        assertNotEquals(edit.token, delivery.request(update, sheet.copy(editRevision = "d".repeat(64)), true).token)
    }

    @Test
    fun missingVisibilityAndUnknownTimingCannotBecomeEditableDefaults() {
        val read = TodoReads.sheet("a", day)
        val t = JSONObject(
            """{"id":"a","title":"Dessert","timing":{"way":"none"},"private":true,"edit_revision":"$revision",
                "gone":false,"ticks":[],"about":[]}""",
        )
        fun sheet() = read.decode(JSONObject().put("todo", t))
        assertTrue(sheet().isPrivate)
        for (key in listOf("private", "edit_revision", "timing", "ticks", "about", "gone", "id", "title")) {
            val value = t.remove(key)
            assertThrows(CoreRefusal::class.java) { sheet() }
            t.put(key, value)
        }
        t.put("id", "other")
        assertThrows(CoreRefusal::class.java) { sheet() }
        t.put("id", "a")
        t.put("timing", JSONObject("""{"way":"future"}"""))
        assertThrows(CoreRefusal::class.java) { sheet() }
        t.put("timing", JSONObject("""{"way":"on","due":"2026-02-29"}"""))
        assertThrows(CoreRefusal::class.java) { sheet() }
    }
}
