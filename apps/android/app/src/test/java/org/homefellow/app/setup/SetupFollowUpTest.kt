package org.homefellow.app.setup

import org.homefellow.app.settings.SettingsParser
import java.time.LocalDate
import java.time.ZoneOffset
import org.homefellow.app.NearArrival
import org.homefellow.app.NearInviteInfo
import org.homefellow.app.NearRequests
import org.homefellow.app.app.NotConnected
import org.homefellow.app.app.NotConnectedTiming
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.NOT_A_SCREEN_WORDS
import org.homefellow.app.core.wordsForDeviceSettings
import org.homefellow.app.settings.AutoBackup
import org.homefellow.app.today.AgendaItem
import org.homefellow.app.today.CalendarSetupOrder
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The recheck's follow-ups: each behaviour itself, not the words beside it. */
class SetupFollowUpTest {
    private val code = "hf1-0123456789abcdef0123456789abcdef-abcdefghijklmnopqrstuvwxyz234567-6d61696c"

    // 011: a link opened from Messages opens joining and joins by itself, with no Join button.
    @Test
    fun anOpenedLinkJoinsByItself() {
        val link = InviteLink.url(code)
        assertTrue(JoinEntry.opensOnJoining(link))
        assertTrue(JoinEntry.joinsByItself(link))
        assertEquals(JoinEntry.Action.Join(code), JoinEntry.take(link))
        assertFalse(JoinEntry.joinsByItself(null))
        assertEquals(
            JoinEntry.Action.Fail(JoinFailure("That isn't a Homefellow invite.", retry = false)),
            JoinEntry.take("hello"),
        )
    }

    // 038: reopened mid-way, the same beat with everyone on the page and "Welcome back." until the next answer.
    @Test
    fun welcomeBackOnceWhenOpenedAgainMidWay() {
        val kept = CastDraft().nameHousehold("The Riveras").addMe("Sam")
        SetupSession.restoreFrom(CastDraft.fromJson(kept.toJson()))
        assertTrue(SetupSession.welcomeBack)
        assertEquals(kept.beat, SetupSession.draft.beat)
        assertEquals("Sam", SetupSession.draft.me?.name)
        SetupSession.answered()
        assertFalse(SetupSession.welcomeBack)
        SetupSession.restoreFrom(null)
        assertFalse(SetupSession.welcomeBack)
        assertEquals(Beat.Household, SetupSession.draft.beat)
    }

    // 184/185/186: what a refused recovery says, by the refusal.
    @Test
    fun aRefusedRecoverySaysOneHonestSentence() {
        val d06 = "These words don't open a household. If someone made a new code, ask them for an invite."
        assertEquals(d06, RecoveringWords.forRefusal(CoreRefusal("recovery_refused", "", null)))
        assertEquals(d06, RecoveringWords.forRefusal(CoreRefusal("bad_recovery_code", "", null)))
        assertEquals(RecoveringWords.NEEDS_CONNECTION, RecoveringWords.forRefusal(CoreRefusal("offline", "", null)))
    }

    // 193: a child's device's invite says what they'll be able to do.
    @Test
    fun aChildsInviteSaysWhatTheyCanDo() {
        val (heading, line) = SetupWords.invite(listOf("Jo"), child = true)
        assertEquals("Invite a child's device", heading)
        assertEquals(
            "They'll see the family's week, to-dos and home, and can add and tick things. They can't invite or remove phones. The link works once, for a day.",
            line,
        )
        assertEquals("Scan this with the camera on the child's phone or tablet.", SetupWords.scanLine(listOf("Jo"), child = true))
    }

    // 134: "The Riveras' home is here." for every phone, then the family screen, Which one are you?, Today or calendars.
    @Test
    fun afterTheArrivalEachKindOfPhoneGoesOn() {
        assertEquals(NearArrival.Next.WhichOne, NearArrival.next(screenOrShared = false, personNeeded = true, isChild = true))
        assertEquals(NearArrival.Next.Today, NearArrival.next(screenOrShared = false, personNeeded = false, isChild = true))
        assertEquals(NearArrival.Next.Calendars, NearArrival.next(screenOrShared = false, personNeeded = false, isChild = false))
        assertEquals(NearArrival.Next.FamilyScreen, NearArrival.next(screenOrShared = true, personNeeded = false, isChild = false))
        assertEquals(3, NearArrival.photosOwed(asked = 8, taken = 5))
        assertEquals(0, NearArrival.photosOwed(asked = 2, taken = 2))
        assertEquals("The Riveras' home is here.", NearWords.arrived("The Riveras"))
        assertEquals("3 photos didn't come across. Bring them from Settings, Devices, when you're ready.", NearWords.photosLeft(3))
    }

    // 079: "Where should new events go?" is its own step only when something on this phone can take them.
    @Test
    fun whereNewEventsGoIsItsOwnStep() {
        assertTrue(CalendarSetupOrder.asksWhere(asksWhereNewEventsGo = true, anyWritableOn = true))
        assertFalse(CalendarSetupOrder.asksWhere(asksWhereNewEventsGo = true, anyWritableOn = false))
        assertFalse(CalendarSetupOrder.asksWhere(asksWhereNewEventsGo = false, anyWritableOn = true))
    }

    // 243: "Not connected" only once a change has waited unsent for 30 seconds; gone when nothing waits.
    @Test
    fun notConnectedOnlyWhileAChangeWaits() {
        assertNull(NotConnectedTiming.since(previous = null, unsent = 0, nowMs = 1_000))
        val since = NotConnectedTiming.since(previous = null, unsent = 2, nowMs = 1_000)
        assertEquals(1_000L, since)
        assertEquals(1_000L, NotConnectedTiming.since(previous = since, unsent = 1, nowMs = 50_000))
        assertFalse(NotConnected.shows(since, 20_000))
        assertTrue(NotConnected.shows(since, 31_000))
        assertNull(NotConnectedTiming.since(previous = since, unsent = 0, nowMs = 60_000))
    }

    // 028: the cast's layouts by how many and by text size.
    @Test
    fun theCastFitsByCountAndTextSize() {
        assertEquals(CastLayout.ROOMY, CastLayout.style(circles = 4, fontScale = 1f))
        assertEquals(CastLayout.COMPACT, CastLayout.style(circles = 5, fontScale = 1f))
        assertEquals(CastLayout.NAMES_ONLY, CastLayout.style(circles = 9, fontScale = 1f))
        assertEquals(CastLayout.LARGEST, CastLayout.style(circles = 9, fontScale = 2f))
        assertEquals(2, CastLayout.LARGEST.columns)
    }

    // 069/075/081/103: the week behind the calendars, its steps and how it fills in.
    @Test
    fun theWeekFillsInDayByDayAndEndsAfterTheInvite() {
        assertEquals(WeekStep.Week, SetupWeek.after(WeekStep.Calendars, joining = false))
        assertEquals(WeekStep.Invite, SetupWeek.after(WeekStep.Week, joining = false))
        assertEquals(WeekStep.Ending, SetupWeek.after(WeekStep.Week, joining = true))
        assertEquals(WeekStep.Invite, SetupWeek.after(WeekStep.Apps, joining = false))
        assertEquals(WeekStep.Ending, SetupWeek.after(WeekStep.Invite, joining = false))
        assertEquals("The Riveras' week", SetupWeek.heading("The Riveras"))
        val today = LocalDate.of(2026, 11, 30)
        assertEquals(7, SetupWeek.days(today).size)
        val dentist = AgendaItem(event = "e1", starts = "2026-12-02T09:00", ends = "2026-12-02T10:00", title = "Dentist")
        val trip = AgendaItem(event = "e2", starts = "2026-11-28", ends = "2026-12-01", allDay = true, title = "Trip")
        val byDay = SetupWeek.byDay(listOf(dentist, trip), today)
        assertEquals(listOf(trip), byDay[today])
        assertEquals(listOf(dentist), byDay[today.plusDays(2)])
        assertEquals(listOf(today, today.plusDays(2)), SetupWeek.changedDays(SetupWeek.days(today), emptyMap(), byDay))
        assertEquals("Turn on anything else your family wants. You can change these anytime in Settings.", SetupAppsWords.LINE)
    }

    // 195: Not now on Today's invite hides it for a week, then it's offered again.
    @Test
    fun notNowHidesTheInviteForAWeek() {
        val today = LocalDate.of(2026, 11, 30)
        val until = OfferHiding.until(today).toString()
        assertTrue(OfferHiding.hidden(until, today.plusDays(6)))
        assertFalse(OfferHiding.hidden(until, today.plusDays(7)))
        assertFalse(OfferHiding.hidden(null, today))
    }

    // 208: a backup by itself about once a day, and the page says when the last one was.
    @Test
    fun automaticBackupAboutOnceADay() {
        val now = 100L * 60 * 60 * 1000
        assertTrue(AutoBackup.isDue(null, now))
        assertFalse(AutoBackup.isDue(now - 19L * 60 * 60 * 1000, now))
        assertTrue(AutoBackup.isDue(now - 21L * 60 * 60 * 1000, now))
        assertEquals("The Riveras backup.hfbackup", AutoBackup.fileName("The Riveras"))
        val today = LocalDate.of(2026, 11, 30)
        val yesterday = today.minusDays(1).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli() + 3_600_000
        assertEquals("Last backup yesterday, in Drive.", AutoBackup.line(yesterday, "Drive", today, ZoneOffset.UTC))
        assertEquals("No backup yet.", AutoBackup.line(null, "Drive", today, ZoneOffset.UTC))
    }

    @Test
    fun onlyAnExplicitRosterRequestsHouseholdDefaults() {
        fun start(children: Boolean?) = SetupRequests.start("m", "The Riveras", "Sam", "Phone", "UTC", "monday", null, children).fields
        assertFalse(start(null).containsKey("setup_children"))
        assertEquals(false, start(false)["setup_children"])
        assertEquals(true, start(true)["setup_children"])
        assertFalse(SetupRequests.join(code, "Phone", null, null, false, true, "phone").fields.containsKey("setup_children"))
    }

    // device_type: sent on start, join, recover and join_near; recorded once when the row says unknown; no family
    // screen or shared for a phone or a computer, whose refusal has its words.
    @Test
    fun theDevicesKindIsSentAndKept() {
        assertEquals("tablet", DeviceKind.typeFor(600))
        assertEquals("phone", DeviceKind.typeFor(411))
        assertEquals("tablet", SetupRequests.start("m", "The Riveras", "Sam", "Sam's tablet", "UTC", "monday", "tablet").fields["device_type"])
        assertEquals("phone", SetupRequests.join(code, "Pixel", null, null, shared = false, personLater = true, deviceType = "phone").fields["device_type"])
        assertEquals("phone", SetupRequests.join(code, "Pixel", null, null, shared = true, personLater = false, deviceType = "phone").fields["device_type"])
        assertEquals("phone", SetupRequests.recover("m", "w", "Pixel", null, null, personLater = true, deviceType = "phone").fields["device_type"])
        val near = NearRequests.load(NearInviteInfo("sealed", isShared = false, assignedName = "Jo's phone", assignedPerson = "p1"), "/tmp/c", "phone").fields
        assertEquals("phone", near["device_type"])
        assertEquals("p1", near["person"])
        val unknown = JSONObject("""{"devices":[{"device":"a","this_device":false,"device_type":"unknown"},{"device":"b","this_device":true,"device_type":"unknown"}]}""")
        val known = JSONObject("""{"devices":[{"device":"b","this_device":true,"device_type":"phone"}]}""")
        assertTrue(DeviceKind.needsRecording(SettingsParser.parseDevices(unknown)))
        assertFalse(DeviceKind.needsRecording(SettingsParser.parseDevices(known)))
        assertFalse(DeviceKind.canBeFamilyScreen("phone"))
        assertFalse(DeviceKind.canBeFamilyScreen("computer"))
        assertTrue(DeviceKind.canBeFamilyScreen("tablet"))
        assertTrue(DeviceKind.canBeFamilyScreen("unknown"))
        assertEquals(NOT_A_SCREEN_WORDS, CoreRefusal("not_a", "", null).wordsForDeviceSettings())
        assertEquals("Only a tablet or a frame can be a family screen.", NOT_A_SCREEN_WORDS)
    }

    // 234/235/241 on a tablet: the device named rightly.
    @Test
    fun theWaitNamesTheTablet() {
        assertTrue(NearWords.waitingLine("tablet").endsWith("and on this tablet."))
        assertTrue(NearWords.carryOnLine("tablet").startsWith("You keep everything this tablet has."))
        assertTrue(NearWords.twoOf("Nell", "tablet").contains("the one added on this tablet"))
        assertEquals("Add this tablet to the Riveras?", NearWords.addQuestion("", "The Riveras", "tablet"))
    }
}
