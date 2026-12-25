package org.homefellow.app.home

import java.time.LocalDate
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.today.completeTodo
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class HomeEditsTest {
    private val day = LocalDate.of(2026, 11, 25)
    private fun edit(request: CoreSave<*>) = request.fields.getValue("edit") as Map<*, *>

    @Test fun selectingTheAutomaticRingIsAnExplicitChangeAndClearingItIsDifferent() {
        fun answer(picked: String?, selected: String?): Map<*, *> {
            val page = HomeEntityPageData(
                "biscuit", HomeEntityType.Animal, "Biscuit", null, null,
                listOf(HomeDetail("colour", "Colour", picked, picked, null, "colour")),
                emptyList(), emptyList(), emptyList(), emptyList(), emptyList(),
                emptyList(), emptyList(), emptyList(), emptyList(), editRevision = "reviewed",
            )
            return edit(HomeEdits.page(page, page.name, EntityEditDraft(emptyList()), null, selected, emptyList(), emptySet()))
        }
        assertFalse(answer(null, null).containsKey("colour"))
        assertEquals("rose", answer(null, "rose")["colour"])
        assertFalse(answer("rose", "rose").containsKey("colour"))
        val clear = answer("rose", null)
        assertTrue(clear.containsKey("colour"))
        assertNull(clear["colour"])
        assertEquals("reviewed", clear["revision"])
    }

    @Test fun aClearANoAndAnUnansweredQuestionHaveDifferentEffects() {
        val lives = HomeDetail("lives_here", "Lives here", true, "Yes", null, "yes_no")
        fun change(answer: Boolean?, clear: Boolean): Map<*, *> {
            val request = HomeEdits.detail("sam", "revision", HomeEntityType.Person, lives, "", answer, clear)
            val edit = edit(request)
            assertEquals("revision", edit["revision"])
            return (edit["change"] as Map<*, *>)["fields"] as Map<*, *>
        }
        assertEquals(mapOf("type" to "person", "lives_here" to false), change(false, false))
        assertEquals(mapOf("type" to "person", "lives_here" to null), change(null, true))
        assertThrows(IllegalArgumentException::class.java) { change(null, false) }
    }

    @Test fun unsupportedNumbersCannotBecomeAClearOrAnImpreciseSave() {
        val panels = HomeDetail("panel_count", "Panels", 12, "12", null, "number", isColumn = false)
        for (text in listOf("1.5", "9007199254740992", "999999999999999999999")) {
            assertThrows(IllegalArgumentException::class.java) {
                HomeEdits.detail("roof", "revision", HomeEntityType.Appliance, panels, text, null, false)
            }
            assertTrue(EnergyField.invalidCount(text))
            assertNull(EnergyField.detailsFor("solar_panels", mapOf(EnergyField.Panels to text)))
        }
    }

    @Test fun incompleteNumbersStayInTheDraftUntilCorrectedOrDeliberatelyCleared() {
        val appliance = HomeEntityType.Appliance
        val values = EntityEditDraft(listOf(
            HomeDetail("panel_count", "Panels", 12, "12", null, "number", isColumn = false),
            HomeDetail("alarm_count", "Alarms", 5L, "5", null, "number", isColumn = false),
        ))
        assertFalse(values.changed)
        for (number in listOf("1.", "9007199254740992", "not a number", "0")) {
            values["panel_count"] = number
            assertEquals(number, values["panel_count"])
            assertTrue(values.changed)
            assertTrue(values.incomplete)
            assertThrows(IllegalArgumentException::class.java) { values.plan(appliance) }
        }
        values["panel_count"] = "12"
        assertFalse(values.changed)
        values["panel_count"] = " 18 "
        values["alarm_count"] = "-"
        assertThrows(IllegalArgumentException::class.java) { values.plan(appliance) }
        values["alarm_count"] = ""
        assertFalse(values.incomplete)
        val plan = values.plan(appliance)
        assertEquals(mapOf("panel_count" to 18L), plan.setTyped)
        assertEquals(listOf("alarm_count"), plan.removeTyped)
    }

    @Test fun editingAFlagDoesNotTurnNoIntoNotSaid() {
        val values = EntityEditDraft(listOf(HomeDetail("lives_here", "Lives here", null, null, null, "yes_no")))
        assertNull(values.flag("lives_here"))
        values.answer("lives_here", false)
        assertEquals(false, values.flag("lives_here"))
        assertEquals(mapOf("lives_here" to false), values.plan(HomeEntityType.Person).fields)
        values.answer("lives_here", null)
        assertFalse(values.changed)
        assertThrows(IllegalArgumentException::class.java) { values["lives_here"] = "false" }
    }

    @Test fun datesAreSentOnlyWhenOfferedAndCustomLabelsKeepTheirOriginalKey() {
        assertEquals(mapOf("entity" to "car"), HomeEdits.markGone("car", " ", null).fields)
        assertEquals(day.toString(), HomeEdits.markGone("car", " $day ", "sold").fields["on"])
        val previous = HomeFreeDetail("parking", "Outside", "Parking place")
        val renamed = edit(HomeEdits.custom("car", "rev", previous, "Where", "Garage"))
        assertEquals(mapOf("name" to "Where", "previous_name" to "parking", "value" to "Garage"), renamed["custom"])
        val cleared = edit(HomeEdits.custom("car", "rev", previous, "Where", null))
        assertEquals(mapOf("name" to "parking", "value" to null), cleared["custom"])
    }

    @Test fun linksKeepTheHouseholdAndTheOriginalSelectionWhenTheSheetChanges() {
        val targets = mutableListOf("car", null)
        val request = HomeEdits.linkAll("garage", targets, "service")
        targets.clear()
        assertEquals(CoreOperation.AddUses, request.operation)
        assertEquals(listOf("car", null), request.fields["entities"])
    }

    @Test fun bothNotePrivacyAndRemovalRequireTheRevisionThatWasRead() {
        val note = HomeNote("n", null, "New school hours", "sam", true, "read-version")
        val change = HomeEdits.notePrivacy(note, false)
        assertFalse(change.fields["private"] as Boolean)
        for (request in listOf(change, HomeEdits.removeNote(note))) {
            assertEquals("read-version", request.fields["revision"])
            assertEquals("n", request.fields["note"])
        }
    }

    @Test fun onlyTheSavedTickCanBeUsedForTakingBackDone() {
        val request = completeTodo("todo", day, "sam")
        assertEquals("sam", request.fields["done_by"])
        assertFalse(completeTodo("todo", day).fields.containsKey("done_by"))
        val reply = JSONObject().put("ok", true).put("tick", "a").put("id", "a")
            .put("entry", "undo").put("next", JSONObject.NULL)
        val done = request.decode(reply)
        assertTrue(done.tick == "a" && done.entry == "undo")
        assertNull(done.next)
        val other = JSONObject().put("id", "different").put("title", "Buy stamps")
        assertThrows(CoreRefusal::class.java) { request.decode(reply.put("next", other)) }
        assertThrows(CoreRefusal::class.java) { request.decode(reply.put("next", "bad")) }
        assertThrows(CoreRefusal::class.java) { request.decode(reply.put("next", JSONObject.NULL).put("tick", "b")) }
    }
}
