package org.homefellow.app.family

import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.EntityPageEdit
import org.homefellow.app.home.HomeRequests
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class UndoTest {
    @Test fun replyMustReverseTheRequestedChange() {
        val request = FamilyRequests.undo("first")
        val reply = JSONObject("""{"ok":true,"entry":"next","undoes":"first","extra":true}""")
        assertEquals("undo", request.operation.wire)
        assertEquals(Undone("next", "first"), request.decode(reply))
        for (other in listOf("wrong", "next", "", 7, JSONObject.NULL)) {
            assertThrows(CoreRefusal::class.java) { request.decode(reply.put("undoes", other)) }
        }
        reply.put("undoes", "first")
        for (bad in listOf("first", " ", JSONObject.NULL, 4)) {
            assertThrows(CoreRefusal::class.java) { request.decode(reply.put("entry", bad)) }
        }
        val shared = FamilyRequests.undoOnScreen("first")
        assertEquals("undo_on_screen", shared.operation.wire)
        assertEquals(request.fields, shared.fields)
        assertNotEquals(request.token, shared.token)
        assertThrows(CoreRefusal::class.java) { shared.decode(JSONObject("""{"ok":true}""")) }
    }

    @Test fun editedPageMustBeTheOneInTheResponse() {
        val edits = mutableMapOf<String, Any?>("has_water_filter" to false)
        val request = HomeRequests.editEntity("fridge", EntityPageEdit("opened", details = edits))
        edits.clear()
        val sent = request.fields["edit"] as Map<*, *>
        assertEquals(mapOf("has_water_filter" to false), sent["details"])
        val reply = JSONObject("""{"ok":true,"id":"oven","entry":null}""")
        assertThrows(CoreRefusal::class.java) { request.decode(reply) }
        assertEquals("fridge", request.decode(reply.put("id", "fridge")).id)
    }
}
