package org.homefellow.app.settings

import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.ShownAs
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class DeviceRequestsTest {
    @Test fun settingsKeepTheTargetAndOnlyTheFieldsThePersonChose() {
        val request = DeviceRequests.change("kitchen", DeviceChange(lists = false, events = EventAccess.Code))
        assertEquals(mapOf("device" to "kitchen", "change" to mapOf("lists" to false, "events_edit" to "code")), request.fields)
        assertEquals(mapOf("family_screen" to false), DeviceChange(familyScreen = false).fields)
        assertEquals("busy_only", DeviceRequests.calendar("kitchen", "work", ShownAs.BusyOnly).fields["shown_as"])
        val removed = DeviceRequests.remove("old")
        assertThrows(CoreRefusal::class.java) { removed.decode(JSONObject().put("removed", "other")) }
        removed.decode(JSONObject().put("removed", "old"))
        val check = DeviceRequests.checkCode("3841")
        for (invalid in listOf(false, "true", JSONObject.NULL)) {
            assertThrows(CoreRefusal::class.java) { check.decode(JSONObject().put("right", invalid)) }
        }
        check.decode(JSONObject().put("right", true))
        assertThrows(CoreRefusal::class.java) { DeviceRequests.invite(true).decode(JSONObject().put("invite", 23)) }
    }

    @Test fun failClosedOnTheWrongDeviceAMissingGrantOrAnInvalidRestTime() {
        fun record() = JSONObject(
            """{"device":"kitchen","shared":true,"code_set":true,"family_screen":true,"lists":false,
                "todos":true,"chores":true,"rests_after":5,"night_from":null,"night_to":null,
                "events_edit":"code","hub_devices":["hub"]}""",
        )
        val read = DeviceRequests.settings("kitchen")
        val valid = read.decode(JSONObject().put("settings", record()))
        assertTrue(valid.shared && valid.familyScreen && valid.codeSet)
        assertFalse(valid.lists || valid.nightModeEnabled)
        assertEquals(listOf("hub"), valid.hubDevices)
        assertNull(valid.times.nightFrom)
        for ((key, value) in listOf("device" to "phone", "todos" to JSONObject.NULL, "code_set" to 1, "lists" to "true",
            "rests_after" to 0, "events_edit" to "yes", "night_from" to 1440)) {
            assertThrows(CoreRefusal::class.java) { read.decode(JSONObject().put("settings", record().put(key, value))) }
        }
    }

    @Test fun aMissingOrCorruptRemovalMarkerCannotReviveADevice() {
        fun decode(rows: JSONArray) = DeviceRequests.devices.decode(JSONObject().put("devices", rows))
        val device = JSONObject("""{"device":"old","this_device":false,"adult":true,"person":"sam"}""")
        val rows = JSONArray().put(device)
        assertThrows(CoreRefusal::class.java) { decode(rows) }
        device.put("removed_at", "2")
        assertThrows(CoreRefusal::class.java) { decode(rows) }
        device.put("removed_at", 2)
        assertFalse(decode(rows).single().isActive)
        device.put("removed_at", JSONObject.NULL)
        assertTrue(decode(rows).single().isActive)
        assertThrows(CoreRefusal::class.java) { decode(rows.put(device)) }
    }
}
