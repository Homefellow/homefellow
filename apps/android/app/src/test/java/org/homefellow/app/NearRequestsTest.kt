package org.homefellow.app

import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class NearRequestsTest {
    @Test fun aRefillOnlySuppliesTheCopyAndAJoinPreservesTheAssignedRole() {
        val info = NearInviteInfo(null, false, "Kitchen", null)
        val refill = NearRequests.load(info, "copy", "tablet")
        assertEquals(CoreOperation.LoadNear, refill.operation)
        assertEquals(mapOf("path" to "copy"), refill.fields)
        val joining = NearRequests.load(info.copy(inviteSealed = "fixture", isShared = true), "copy", "tablet")
        assertEquals(CoreOperation.JoinNear, joining.operation)
        assertEquals(true, joining.fields["shared"])
        assertFalse(joining.fields.containsKey("person"))
        val status = JSONObject("""{"state":"member","device":"kitchen","household":"riveras","role":"shared"}""")
        assertTrue(joining.decode(status).shared)
        assertThrows(CoreRefusal::class.java) { joining.decode(status.put("role", "future")) }
        assertThrows(CoreRefusal::class.java) {
            NearJoiner.parseInvite(JSONObject("""{"shared":"false"}"""), "Kitchen")
        }
    }

    @Test fun membershipFlagsAndPhotoCountsDoNotCoerceWordsToValues() {
        assertFalse(NearRequests.amMember.decode(JSONObject("""{"joined":false}""")))
        assertThrows(CoreRefusal::class.java) { NearRequests.amMember.decode(JSONObject("""{"joined":"true"}""")) }
        val request = NearRequests.takePhoto("photo")
        assertThrows(CoreRefusal::class.java) { request.decode(JSONObject("""{"file":"a","files_owed":"1"}""")) }
        assertThrows(CoreRefusal::class.java) { request.decode(JSONObject("""{"file":"a","files_owed":-1}""")) }
        assertEquals("a", request.decode(JSONObject("""{"file":"a","files_owed":1}""")))
        assertThrows(CoreRefusal::class.java) { NearRequests.owed(true).decode(JSONObject("""{"files":[1]}""")) }
    }

    @Test fun copyReplyIdentifiesTheRequestedFileAndAnExplicitRefill() {
        val request = NearRequests.admit("fixture", "fixture", adult = false, path = "copy")
        val reply = JSONObject("""{"path":"copy","length":1024,"sha256":"fixture","invite_sealed":null}""")
        assertNull(request.decode(reply).invite)
        assertThrows(CoreRefusal::class.java) { request.decode(reply.put("path", "other")) }
        reply.put("path", "copy").remove("invite_sealed")
        assertThrows(CoreRefusal::class.java) { request.decode(reply) }
    }

    @Test fun onlyRequestedPhotosCanBePreparedAndNoReceiptCanCountTwice() {
        val asked = listOf("one", "two")
        val request = NearRequests.preparePhotos(asked, "photos")
        val reply = JSONObject("""{
            "files":[{"file":"one","length":1234,"path":"first","sha256":"fixture"}],
            "not_held":["two"]
        }""")
        assertEquals("first", request.decode(reply).files.single().path)
        reply.getJSONArray("not_held").put(0, "one")
        assertThrows(CoreRefusal::class.java) { request.decode(reply) }
        reply.getJSONArray("not_held").put(0, "other")
        assertThrows(CoreRefusal::class.java) { request.decode(reply) }

        val progress = NearPhotos(asked)
        progress.received("one")
        progress.received("one")
        progress.received("unknown")
        assertEquals(1, progress.owed)
        progress.received("two")
        assertEquals(0, progress.owed)
    }
}
