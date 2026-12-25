package org.homefellow.app

import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.notify.reminderOwner
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.assertThrows
import org.junit.Test

class DeviceReadingTest {
    private fun phone() = JSONObject()
        .put("state", "member").put("person", "sam").put("role", "grown_up")
        .put("access_revision", "opened").put("device", "phone").put("household", "riveras")
        .put("held", 2).put("unsent", 3).put("files_owed", 4).put("has_recovery_code", false)

    @Test fun openingAndWorkersUseTheSameAccessBeforeReadingAnyRecords() {
        val status = phone()
        val direct = DeviceAccess.reading.decode(status)
        val opening = HomeSnapshot.opening.decode(status)
        assertEquals(direct, opening.access)
        assertEquals("opened", direct.reminderOwner)
        assertTrue(opening.recoveryNudge)
        assertEquals(2, opening.held)
        assertEquals(3, opening.unsent)
        assertEquals(4, opening.copyInfo.filesOwed)
        status.put("role", "child").put("person", "eli")
        assertEquals("sam", opening.access.personId)
        assertFalse(HomeSnapshot.opening.decode(status).recoveryNudge)
        assertFalse(HomeSnapshot.opening.decode(phone().put("family_screen", true)).recoveryNudge)
    }

    @Test fun hubSwitchOnlyChangesTheChosenSettingAndChecksItsDevice() {
        val change = DeviceRequests.node("hub", writeHome = false)
        assertEquals(mapOf("write_home" to false), change.fields["change"])
        val receipt = JSONObject("""{"ok":true,"id":"other","entry":null}""")
        assertThrows(CoreRefusal::class.java) { change.decode(receipt) }
        assertEquals("hub", change.decode(receipt.put("id", "hub")).id)
    }

    @Test fun carryingOnNeedsARecognizedDeviceReading() {
        val action = DeviceRequests.continueWithoutCopy()
        assertThrows(CoreRefusal::class.java) { action.decode(JSONObject()) }
        assertThrows(CoreRefusal::class.java) { action.decode(phone().put("role", "other")) }
        assertEquals("sam", action.decode(phone()).personId)
    }

    @Test fun onlyIdentifiedGrownUpsCanContinueToCalendarsAfterArrival() {
        fun step(value: JSONObject) = NearArrival.next(DeviceAccess.reading.decode(value))
        assertEquals(NearArrival.Next.Calendars, step(phone()))
        assertEquals(NearArrival.Next.Today, step(phone().put("role", "child").put("person", "eli")))
        assertEquals(NearArrival.Next.FamilyScreen, step(phone().put("family_screen", true)))
        assertEquals(NearArrival.Next.FamilyScreen, step(phone().put("role", "shared").put("person", JSONObject.NULL)))
        val choosing = phone().put("person", JSONObject.NULL).put("person_needed", true)
        assertTrue(DeviceAccess.reading.decode(choosing).member)
        assertEquals(NearArrival.Next.WhichOne, step(choosing))
        assertNull(NearArrival.next(null))
        for (bad in listOf(
            phone().put("role", "new_role"), phone().put("family_screen", "false"),
            phone().put("person", JSONObject.NULL), phone().put("state", "recovering"),
            phone().put("state", "removed"), phone().put("state", "needs_invite"),
        )) {
            val snapshot = HomeSnapshot.opening.decode(bad)
            assertFalse(snapshot.access.member)
            assertNull(snapshot.access.reminderOwner)
            assertNull(step(bad))
        }
    }
}
