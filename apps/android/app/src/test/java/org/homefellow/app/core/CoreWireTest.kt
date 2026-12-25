package org.homefellow.app.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class CoreWireTest {
    @Test fun aPhotoPathIsOnlyForTheRequestedFileAndNullMeansPending() {
        val read = filePathRequest("asked")
        assertEquals(CoreOperation.FilePath, read.operation)
        assertEquals(mapOf("file" to "asked"), read.fields)
        val reply = JSONObject().put("file", "asked").put("path", JSONObject.NULL)
        assertNull(read.decode(reply))
        assertEquals("/photos/example", read.decode(reply.put("path", "/photos/example")))
        assertThrows(CoreRefusal::class.java) { read.decode(reply.put("file", "other")) }
        reply.put("file", "asked")
        for (value in listOf(null, 2, true, "", " ", JSONObject())) {
            assertThrows(CoreRefusal::class.java) { read.decode(reply.put("path", value)) }
        }
    }

    @Test fun fieldsCannotReplaceAnOperationOrItsDeliveryId() {
        for (field in listOf("do", "id", "if_access")) {
            val error = assertThrows(CoreRefusal::class.java) {
                CoreWire.command(CoreOperation.AddList, mapOf(field to "undo"), true, "original")
            }
            assertEquals(RefusalCode.BadArgument.wire, error.code)
        }
        assertThrows(CoreRefusal::class.java) { CoreWire.command(CoreOperation.Status, emptyMap(), false, "id") }
        assertThrows(CoreRefusal::class.java) { Core.wrap(mapOf(2 to "bad")) }
        val lookup = CoreWire.command(CoreOperation.Label, mapOf("id" to "age"), false, null)
        assertEquals("age", lookup.getString("id"))
        assertFalse(CoreWire.command(CoreOperation.Status, emptyMap(), false, null).has("id"))
        val args = mapOf("entity" to mapOf("id" to "nested", "middle" to null))
        val sent = CoreWire.command(CoreOperation.AddEntity, args, true, "setup-add-person", "current")
        assertEquals("current", sent.getString("if_access"))
        assertEquals("add_entity", sent.getString("do"))
        assertEquals("setup-add-person", sent.getString("id"))
        assertEquals("nested", sent.getJSONObject("entity").getString("id"))
        assertTrue(sent.getJSONObject("entity").has("middle"))
        assertTrue(sent.getJSONObject("entity").isNull("middle"))
    }

    @Test fun successIsABooleanAndAnAbsentEntryIsNotANoOp() {
        for (ok in listOf(null, 1, "true", JSONObject.NULL)) {
            val error = assertThrows(CoreRefusal::class.java) { CoreWire.checked(JSONObject().put("ok", ok)) }
            assertEquals(RefusalCode.Unreadable.wire, error.code)
        }
        val refused = assertThrows(CoreRefusal::class.java) {
            CoreWire.checked(JSONObject("""{"ok":false,"error":"new_refusal","message":"stop"}"""))
        }
        assertEquals(RefusalCode.Unknown("new_refusal"), RefusalCode.fromWire(refused.code))
        val reply = CoreWire.checked(JSONObject("""{"ok":true,"id":"a","entry":null,"future":1}"""))
        assertNull(SavedRow.decode(reply).entry)
        reply.remove("entry")
        assertThrows(CoreRefusal::class.java) { SavedRow.decode(reply) }
    }

    @Test fun generatedChecksRunBeforeIgnoringOrProjectingAnyFields() {
        val install = WireModels.shape(CoreOperation.NotificationsScheduled)
        val fields = JSONObject("""{"ids":["pump"],"plan_version":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}""")
        install.requireRequest(fields)
        fields.put("plan_version", "broken")
        assertThrows(CoreRefusal::class.java) { install.requireRequest(fields) }
        assertFalse(install.acceptsSuccess(JSONObject("""{"ok":true}""")))
        assertFalse(install.acceptsSuccess(JSONObject("""{"ok":true,"recorded":"1"}""")))
        assertTrue(install.acceptsSuccess(JSONObject("""{"ok":true,"recorded":0,"extra":"next"}""")))
        val invite = WireModels.shape(CoreOperation.Invite)
        val replay = JSONObject("""{"ok":true,"household":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","copy_left":false}""")
        assertFalse(invite.acceptsSuccess(replay))
        replay.put("secret_withheld", true).put("repeated", true)
        assertTrue(invite.acceptsSuccess(replay))
        assertFalse(invite.acceptsSuccess(replay.put("invite", "invented")))
        val join = WireModels.shape(CoreOperation.Join)
        val shared = JSONObject("""{"invite":"invented","shared":true,"device_type":"tablet"}""")
        join.requireRequest(shared)
        assertThrows(CoreRefusal::class.java) { join.requireRequest(shared.put("device_type", "future")) }
        assertThrows(CoreRefusal::class.java) { join.requireRequest(shared.put("device_type", "phone").put("shared", 0)) }
    }
}
