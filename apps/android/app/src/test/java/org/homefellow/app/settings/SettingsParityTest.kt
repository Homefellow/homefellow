package org.homefellow.app.settings

import java.time.LocalDate
import java.time.ZoneId
import java.util.Locale
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.notify.ReminderPreferences
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Settings in the iPhone's rows, options, rules and words (docs/app.md section 20; parity audit, area settings). */
class SettingsParityTest {
    private val chicago = ZoneId.of("America/Chicago")
    private val today = LocalDate.of(2026, 11, 30)

    @Test
    fun timeZoneIsTheGenericNameAllYear() {
        assertEquals("Central Time", SettingsWords.zoneName("America/Chicago", Locale.US))
        assertEquals("Chicago", SettingsWords.zoneCity("America/Chicago"))
        assertEquals("New York", SettingsWords.zoneCity("America/New_York"))
    }

    @Test
    fun timeZoneListIsTheRegionsSearchedByNameOrCity() {
        val ids = listOf("America/Chicago", "America/New_York", "Etc/GMT+5", "US/Central", "SystemV/CST6", "Europe/London", "GMT")
        val all = SettingsWords.zones(ids, "", Locale.US).map { it.id }
        assertEquals(setOf("America/Chicago", "America/New_York", "Europe/London", "GMT"), all.toSet())
        assertEquals(listOf("America/Chicago"), SettingsWords.zones(ids, "chicago", Locale.US).map { it.id })
        assertEquals(listOf("America/Chicago"), SettingsWords.zones(ids, "Central", Locale.US).map { it.id })
        // The raw id is never searched.
        assertTrue(SettingsWords.zones(ids, "America/", Locale.US).isEmpty())
    }

    @Test
    fun oldPhoneIsNamedAfterARecoveryOrMove() {
        assertEquals("Sam's old phone", SettingsWords.deviceName("Sam's phone", thisDevice = false, mine = true, oldPhoneOffered = true, myName = "Sam"))
        assertEquals("Sam's phone", SettingsWords.deviceName("Sam's phone", thisDevice = false, mine = true, oldPhoneOffered = false, myName = "Sam"))
        assertEquals("Jo's phone", SettingsWords.deviceName("Jo's phone", thisDevice = false, mine = false, oldPhoneOffered = true, myName = "Sam"))
    }

    @Test
    fun calendarsReadAtAndWhatCanBeAdded() {
        assertEquals("Read at 7:02 am", SettingsWords.readAt("2026-11-30T13:02:00Z", today, chicago))
        assertEquals("Read November 20", SettingsWords.readAt("2026-11-20T13:02:00Z", today, chicago))
        assertEquals(listOf("c"), SettingsWords.calendarsOff(listOf("a", "b", "c"), sentHereKeys = setOf("a"), theirKeys = setOf("b")))
        assertTrue(SettingsWords.canTakeOver("k1", setOf("k1")))
        // Never by a matching name: only the same calendar.
        assertFalse(SettingsWords.canTakeOver("k2", setOf("k1")))
        assertFalse(SettingsWords.canTakeOver(null, setOf("k1")))
        assertEquals("another phone", SettingsWords.otherDevice(null))
    }

    @Test
    fun remindersFooterAndSwitch() {
        assertEquals("This phone asks first, the first time a to-do has a day.", SettingsWords.remindersFooter(true, SettingsWords.Allowed.NotAsked))
        assertEquals("Notifications are off for Homefellow in Settings.", SettingsWords.remindersFooter(true, SettingsWords.Allowed.No))
        assertNull(SettingsWords.remindersFooter(true, SettingsWords.Allowed.Yes))
        assertEquals("Some reminders may be missing or out of date. Homefellow will check again.",
            SettingsWords.remindersFooter(true, SettingsWords.Allowed.Yes, unconfirmed = true))
        assertEquals("Android may delay reminders on this device, especially while it’s asleep.",
            SettingsWords.remindersFooter(true, SettingsWords.Allowed.Yes, exact = false))
        assertEquals("Notifications are off for Homefellow in Settings.",
            SettingsWords.remindersFooter(true, SettingsWords.Allowed.No, unconfirmed = true, exact = false))
        assertNull(SettingsWords.remindersFooter(false, SettingsWords.Allowed.Yes, unconfirmed = true))
        assertNull(SettingsWords.remindersFooter(false, SettingsWords.Allowed.No))
        assertEquals(SettingsWords.Allowed.NotAsked, ReminderPermission.state(granted = false, refusedOnce = false, asked = false))
        assertEquals(SettingsWords.Allowed.No, ReminderPermission.state(granted = false, refusedOnce = false, asked = true))
        // One switch: reward-reached notices follow reminders.
        val on = ReminderPermission.switched(ReminderPreferences(), true)
        assertTrue(on.dailySummaryEnabled && on.choreRewardsEnabled)
        val off = ReminderPermission.switched(on, false)
        assertFalse(off.dailySummaryEnabled || off.choreRewardsEnabled)
    }

    @Test
    fun backupMakerIsTheDeviceByName() {
        val devices = listOf(
            DeviceInfoItem("d1", true, "Sam's phone", "p1", true, false, false, null, null, null),
            DeviceInfoItem("d2", false, "Jo's phone", "p2", true, false, false, null, null, null),
        )
        assertEquals("this phone", SettingsWords.backupMaker("d1", devices))
        assertEquals("Jo's phone", SettingsWords.backupMaker("d2", devices))
        assertEquals("a phone of your household's", SettingsWords.backupMaker("gone", devices))
    }

    @Test
    fun recoveryMadeComesFromTheCore() {
        val byName = JSONObject("""{"made": {"device": "d2", "device_name": "Jo's phone", "by": {"entity": "p2", "name": "Jo"}, "at": "2026-11-23T15:00:00Z", "on": "2026-11-23"}}""")
        assertEquals("Jo made it on November 23.", RecoveryMade.coreLine(RecoveryRequests.origin.decode(byName)))
        val byPhone = JSONObject("""{"made": {"device": "d2", "device_name": "Jo's phone", "by": null, "at": "2026-11-23T15:00:00Z", "on": "2026-11-23"}}""")
        assertEquals("It was made on Jo's phone on November 23.", RecoveryMade.coreLine(RecoveryRequests.origin.decode(byPhone)))
        assertNull(RecoveryMade.coreLine(RecoveryRequests.origin.decode(JSONObject("""{"made": null}"""))))
    }

    @Test
    fun anOfflineSaveSaysNothing() {
        assertNull(CoreRefusal("offline", "no connection", null).savingWords())
        assertEquals("Only a tablet or a frame can be a family screen.", CoreRefusal("not_a", "not a tablet", null).deviceSettingsWords())
    }

    @Test
    fun frameMeterCountsDroppedFrames() {
        val s = FrameMeter.summarise(listOf(16.7, 16.7, 50.0, 16.7), periodMs = 16.7)
        assertEquals(4, s.frames)
        assertEquals(2, s.dropped)
        assertEquals(50.0, s.maxMs, 0.01)
        assertEquals(0, FrameMeter.summarise(emptyList(), 16.7).frames)
    }

    private val now = java.time.ZonedDateTime.of(2026, 11, 30, 9, 30, 0, 0, chicago)

    @Test
    fun lastCaughtUpIsTheRealLastSuccessfulRound() {
        val today = AboutWords.successfulRound("07:02:41: sent 1, received 3", now)!!
        assertEquals("Today at 7:02 am", AboutWords.lastCaughtUp(today, offline = false, now = now))
        // A time not yet come today was yesterday's round.
        val late = AboutWords.successfulRound("23:15:00: sent 0, received 0", now)!!
        assertEquals("Yesterday at 11:15 pm", AboutWords.lastCaughtUp(late, offline = false, now = now))
        assertEquals("November 28 at 7:02 am", AboutWords.lastCaughtUp(today.minusDays(2), offline = false, now = now))
        // Refused, maintenance and update-required rounds don't count.
        assertNull(AboutWords.successfulRound("07:02:41: recovery refused", now))
        assertNull(AboutWords.successfulRound("07:02:41: maintenance", now))
        assertNull(AboutWords.successfulRound("07:02:41: update required", now))
        assertEquals("Not yet", AboutWords.lastCaughtUp(null, offline = false, now = now))
        assertEquals("Not connected. Your changes will go out when you're back.", AboutWords.lastCaughtUp(today, offline = true, now = now))
    }

    @Test
    fun offlineWordingOnHubAndRecovery() {
        // The hub's switches use the saving words: nothing for a wait.
        assertNull(CoreRefusal("no_answer", "no answer", null).savingWords())
        // Loading a backup offline says the iPhone's sentence, never "Not connected…".
        assertEquals("That backup couldn't be loaded.", RecoveryPageWords.loadFailure(CoreRefusal("offline", "x", null)))
        assertEquals("This backup is from before the recovery words changed.", RecoveryPageWords.loadFailure(CoreRefusal("backup_from_earlier_key", "x", null)))
    }

    @Test
    fun keyLineFollowsAPendingKey() {
        assertEquals("Its key is kept: on this phone only.", RecoveryPageWords.kept(pending = false))
        assertEquals("Its key is kept: not on this phone", RecoveryPageWords.kept(pending = true))
    }

    @Test
    fun copyStateBlockShowsForWaitingGapOrTwoOfAName() {
        assertTrue(CopyStateShown.shows("waiting", null))
        assertTrue(CopyStateShown.shows("gap", null))
        assertTrue(CopyStateShown.shows(null, "Sam"))
        assertFalse(CopyStateShown.shows(null, null))
        assertEquals("Sam", org.homefellow.app.setup.SetupParityLogic.duplicatePersonName(listOf("Sam", "Jo", "Sam"), "Sam"))
    }
}
