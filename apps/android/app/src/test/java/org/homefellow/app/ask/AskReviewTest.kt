package org.homefellow.app.ask

import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreWire
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class AskReviewTest {
    private val target = AskReview("sam", "line", "p")
    private val today = "2026-11-24"
    private fun task() = JSONObject(
        """{"id":"p","domain":"todo","op":"update","is_additive":false,"confirm_label":"Save",
           "title":"Book grooming","details":[],"payload":{"title":"Book grooming","todo_id":"t","due":null},
           "edit_fields":[{"key":"title","kind":"text","label":"Title"},{"key":"due","kind":"day","label":"Due"}],
           "status":{"state":"pending"}}""",
    )

    @Test
    fun allDayReviewEditsTheLastVisibleDay() {
        val card = JSONObject(
            """{"id":"p","domain":"calendar","op":"add","is_additive":true,"confirm_label":"Add",
               "title":"Break","details":[],"payload":{"starts":"2026-12-16","ends":"2026-12-19"},
               "edit_fields":[{"key":"ends","kind":"event_time","label":"Ends","last_day":"2026-12-18"}],
               "status":{"state":"pending"}}""",
        )
        val fields = AskParser.parseProposal(card)!!.fields
        val end = fields.single()
        assertEquals("2026-12-18", end.initial)
        assertTrue(AskCardEdit.from(fields, mapOf(end to end.initial))!!.fields.isEmpty())
        val change = AskCardEdit.from(fields, mapOf(end to "2026-12-19"))!!
        assertEquals(mapOf("last_day" to "2026-12-19"), change.fields)
        val save = target.confirm(today, change)
        val request = CoreWire.command(save.operation, save.fields, true, save.token, "personal")
        assertEquals("2026-12-19", request.getJSONObject("payload").getString("last_day"))
    }

    @Test
    fun reviewSendsOnlyChangesAndKeepsAccessAndToken() {
        val card = AskParser.parseProposal(task())!!
        val title = card.fields[0]
        val due = card.fields[1]
        assertTrue(card.canEdit)
        assertEquals("Book grooming", title.initial)
        assertNull(AskCardEdit.from(card.fields, mapOf(title to " ")))
        assertNull(AskCardEdit.from(card.fields, mapOf(due to "2026-02-30")))
        val edit = AskCardEdit.from(card.fields, mapOf(title to title.initial, due to "2026-02-28"))!!
        assertEquals(mapOf("due" to "2026-02-28"), edit.fields)
        val save = target.confirm(today, edit)
        val request = CoreWire.command(save.operation, save.fields, true, save.token, "personal")
        assertEquals("ask_confirm_proposal", request.getString("do"))
        assertEquals("personal", request.getString("if_access"))
        assertEquals(save.token, request.getString("id"))
        assertEquals(1, request.getJSONObject("payload").length())
        assertEquals("2026-02-28", request.getJSONObject("payload").getString("due"))
        assertFalse(target.confirm(today).fields.containsKey("payload"))
    }

    @Test
    fun theOriginalItemsStayWholeAndEditedItemsUseAnArray() {
        val card = JSONObject(
            """{"id":"l","domain":"list","op":"add_items","is_additive":true,"confirm_label":"Add item",
               "title":"Groceries","details":[],"payload":{"items":["Pears, ripe"]},
               "edit_fields":[{"key":"items","kind":"items","label":"Items"}],"status":{"state":"pending"}}""",
        )
        val fields = AskParser.parseProposal(card)!!.fields
        val item = fields.single()
        assertEquals("Pears, ripe", item.initial)
        assertTrue(AskCardEdit.from(fields, mapOf(item to item.initial))!!.fields.isEmpty())
        val edit = AskCardEdit.from(fields, mapOf(item to "Oat milk, Pears\n Apples"))!!
        assertEquals(listOf("Oat milk", "Pears", "Apples"), edit.fields["items"])
        card.getJSONObject("payload").put("items", JSONArray().put("Pears").put(7))
        assertFalse(AskParser.parseProposal(card)!!.canEdit)
    }

    @Test
    fun unknownStatusAndMissingFieldsCannotOfferAnEditor() {
        val other = task().put("status", JSONObject().put("state", "future"))
        assertFalse(AskParser.parseProposal(other)!!.status.isPending)
        assertFalse(AskParser.parseProposal(other)!!.canEdit)
        val older = task().apply { remove("edit_fields") }
        assertTrue(AskParser.parseProposal(older)!!.status.isPending)
        assertFalse(AskParser.parseProposal(older)!!.canEdit)
        val duplicate = task()
        duplicate.getJSONArray("edit_fields").apply { put(getJSONObject(0)) }
        assertFalse(AskParser.parseProposal(duplicate)!!.canEdit)
        val invalid = task()
        invalid.getJSONObject("payload").put("due", true)
        assertFalse(AskParser.parseProposal(invalid)!!.canEdit)
    }

    @Test
    fun aReceiptMatchesOneActionAndOneCard() {
        val saved = task().put("status", JSONObject("""{"state":"applied","entry_id":"saved","auto":false}"""))
        val done = JSONObject("""{"id":"item","entry":"saved","repeated":false}""")
        val reply = JSONObject().put("ok", true).put("proposal", saved).put("done", done)
        val save = target.confirm(today)
        assertEquals(AskProposalStatus.Applied("saved", false), save.decode(reply).status)
        assertThrows(CoreRefusal::class.java) { target.dismiss().decode(reply) }
        assertThrows(CoreRefusal::class.java) { target.undo().decode(reply) }
        assertThrows(CoreRefusal::class.java) { target.copy(proposal = "other").confirm(today).decode(reply) }
        done.put("entry", "another")
        assertThrows(CoreRefusal::class.java) { save.decode(reply) }
        done.remove("entry")
        assertThrows(CoreRefusal::class.java) { save.decode(reply) }
        saved.put("status", JSONObject().put("state", "undone"))
        assertEquals(AskProposalStatus.Undone, target.undo().decode(reply.put("undoes", "undo")).status)
    }
}
