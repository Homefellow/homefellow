package org.homefellow.app.setup

import java.io.File
import org.homefellow.app.HomeState
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.home.HomeEdits
import org.homefellow.app.home.HomeRequests
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SetupRequestsTest {
    private fun member() = JSONObject()
        .put("state", "member").put("household", "riveras").put("device", "phone")
        .put("role", "grown_up").put("person", "jo")

    private fun receipt(id: String) = JSONObject().put("ok", true).put("id", id).put("entry", "entry")

    private fun rejected(block: () -> Unit) {
        assertTrue(runCatching(block).exceptionOrNull() is CoreRefusal)
    }

    @Test fun admissionAndExitRequireTheExpectedState() {
        val join = SetupRequests.join("invite", "Phone", personLater = true)
        val recover = SetupRequests.recover("mailbox", "sample", "Tablet", personLater = true)
        val leave = SetupRequests.forget()
        assertNotEquals(leave.token, SetupRequests.forget().token)
        for (request in listOf(join, recover)) {
            assertEquals(true, request.fields["person_later"])
            assertFalse("setup_children" in request.fields)
            assertEquals(HomeState.Phase.Member, request.decode(member()).phase)
            assertEquals(HomeState.Phase.PersonNeeded, request.decode(
                member().put("person", JSONObject.NULL).put("person_needed", true),
            ).phase)
            rejected { request.decode(member().put("role", "unknown")) }
            rejected { request.decode(JSONObject().put("state", "removed")) }
            rejected { request.decode(member().put("state", "recovering")) }
        }
        val empty = JSONObject().put("state", "not_set_up")
        rejected { leave.decode(member()) }
        leave.decode(empty)
        rejected { SetupRequests.abandon.decode(empty) }
        SetupRequests.abandon.decode(empty.put("abandoned_household", "riveras").put("still_listed", "phone"))
    }

    @Test fun thePersonAndTheDeviceMustAgreeAfterJoining() {
        val pick = SetupRequests.setPerson("jo", null, change = true)
        assertEquals(mapOf("person" to "jo", "change" to true, "device_kind" to "Android"), pick.fields)
        val reply = receipt("jo").put("existing", true).put("status", member())
        assertEquals("entry", pick.decode(reply).entry)
        rejected { pick.decode(reply.put("id", "sam")) }
        rejected { pick.decode(reply.put("id", "jo").put("status", member().put("person", "sam"))) }
        val add = SetupRequests.setPerson(null, "Jo", change = false)
        assertFalse("person" in add.fields || "change" in add.fields)
        assertEquals("Jo", add.fields["name"])
        rejected { add.decode(reply.put("status", member()).put("existing", "false")) }
    }

    @Test fun picturesAndMergesNeverAcknowledgeSomebodyElse() {
        val clear = HomeEdits.picture("jo", null)
        val fields = clear.fields.getValue("change") as Map<*, *>
        assertTrue("picture" in fields && fields["picture"] == null)
        for (save in listOf(clear, HomeEdits.photo("jo", File("jo.jpg")), HomeEdits.colour("jo", "ink"))) {
            assertEquals("entry", save.decode(receipt("jo")).entry)
            rejected { save.decode(receipt("other")) }
        }
        val merge = HomeRequests.mergePeople("other", "jo")
        assertEquals("entry", merge.decode(receipt("jo")).entry)
        rejected { merge.decode(receipt("other")) }
        rejected { merge.decode(receipt("jo").put("entry", JSONObject.NULL)) }
    }
}
