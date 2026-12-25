package org.homefellow.app.notify

import org.homefellow.app.HomeSnapshot
import org.homefellow.app.personalApps
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.DeviceAccess
import org.homefellow.app.HomeState
import org.homefellow.app.access
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.assertNull
import org.junit.Test

class ReminderAccessTest {
    private val phone = HomeState(
        phase = HomeState.Phase.Member, householdId = "riveras", thisDeviceId = "phone",
        thisPersonId = "sam", cannotChange = false, accessRevision = "first", appAccess = personalApps(BuiltInApp.Chores),
    )

    @Test fun onlyAnIdentifiedPersonalMemberPlansReminders() {
        val status = JSONObject().put("state", "member").put("household", "riveras")
            .put("device", "phone").put("person", "sam").put("access_revision", "first")
        for (role in listOf("grown_up", "child")) {
            assertEquals("first", DeviceAccess.from(status.put("role", role)).reminderOwner)
        }
        assertNull(DeviceAccess.from(status.put("role", "other")).reminderOwner)
        assertNull(DeviceAccess.from(status.put("role", "shared")).reminderOwner)
        assertNull(DeviceAccess.from(status.put("role", "grown_up").put("family_screen", true)).reminderOwner)
        assertNull(DeviceAccess.from(status.put("family_screen", false).put("person_needed", true)).reminderOwner)
        assertNull(phone.copy(thisDeviceId = null).access.reminderOwner)
        assertNull(phone.copy(thisPersonId = null).access.reminderOwner)
        assertNull(phone.copy(householdId = null).access.reminderOwner)
        assertNull(phone.copy(accessRevision = null).access.reminderOwner)
    }

    @Test fun aMissingOrMalformedRoleCannotStartWorkForAPersonalDevice() {
        fun member() = JSONObject().put("state", "member").put("household", "riveras")
            .put("device", "phone").put("person", "sam").put("access_revision", "first")
        fun grownUp() = member().put("role", "grown_up")
        for (broken in listOf(
            member(), member().put("adult", "yes"), member().put("role", "").put("adult", true),
            member().put("role", 12).put("adult", true), grownUp().put("family_screen", 0),
            grownUp().put("person_needed", "no"), grownUp().put("person", 14),
            grownUp().put("device", true), grownUp().put("access_revision", 12),
            grownUp().put("household", JSONObject()),
            grownUp().put("adult", false), grownUp().put("adult", "yes"),
            member().put("role", "child").put("adult", true),
            member().put("role", "shared").put("adult", true),
            grownUp().put("family_screen", JSONObject.NULL),
            grownUp().put("person_needed", JSONObject.NULL),
            grownUp().put("state", "future"), grownUp().put("role", "future"),
        )) {
            val access = DeviceAccess.from(broken)
            assertNull(broken.toString(), access.reminderOwner)
            assertFalse(access.personal)
            val closed = HomeSnapshot(access).project(phone, null)
            assertEquals(HomeState.Phase.Closed, closed.phase)
            assertTrue(closed.statusUnavailable)
            assertTrue(closed.cannotChange)
            assertFalse(closed.choresEnabled)
        }
        assertEquals("first", DeviceAccess.from(member().put("adult", true)).reminderOwner)
        assertEquals("first", DeviceAccess.from(member().put("adult", false)).reminderOwner)
    }

    @Test fun notificationMayReopenTheSamePlaceOnlyForItsOriginalOwner() {
        for (destination in listOf(ReminderDestination.Todo("mow"), ReminderDestination.Chores(true), ReminderDestination.Devices)) {
            val link = ReminderLink("first", destination)
            assertEquals(destination, link.resolve(phone.copy(coreRevision = 9)))
            for (changed in listOf(
                phone.copy(familyScreen = true), phone.copy(shared = true), phone.copy(phase = HomeState.Phase.Removed),
                phone.copy(cannotChange = true), phone.copy(accessRevision = "restored"),
                phone.copy(role = "child", accessRevision = "different-role"),
            )) assertNull(link.resolve(changed))
        }
        assertNull(ReminderLink("first", ReminderDestination.Chores(true)).resolve(phone.copy(appAccess = personalApps())))
    }
}
