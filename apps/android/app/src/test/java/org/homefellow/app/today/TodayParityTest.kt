package org.homefellow.app.today

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The rules Today, the event form and the to-do form and sheet follow, as the iPhone's (TodayRules.kt). */
class TodayParityTest {
    private val today = LocalDate.of(2026, 11, 30)

    private fun item(
        event: String,
        starts: String,
        ends: String,
        title: String? = "Dentist",
        allDay: Boolean = false,
        repeats: Boolean = false,
        busy: Boolean = false,
        occurrence: String? = null,
    ) = AgendaItem(
        event = event,
        occurrence = occurrence,
        starts = starts,
        ends = ends,
        allDay = allDay,
        title = title,
        repeats = repeats,
        calendar = if (busy) AgendaCalendar(id = "c", name = "Work", busyOnly = true) else null,
    )

    private fun todo(id: String, title: String = "Buy stamps", due: LocalDate? = null, repeats: Boolean = false, done: Boolean = false) =
        DueTodo(id = id, title = title, due = due, repeats = repeats, done = done)

    // ---- New to-do's When? ----

    @Test
    fun whenForm_startsOnNoParticularDay_andSaysTheIphonesWords() {
        val f = TodoWhenForm(due = today, firstDue = today)
        assertEquals(listOf("No particular day", "By a day", "Before something on the calendar", "Before another to-do", "Again and again"),
            WhenKind.entries.map { f.reading(it) })
        assertEquals(TodoTiming.None to null, f.timing())
        assertFalse(f.hasDay())
        assertNull(f.missing("Buy stamps"))
        assertEquals("Give it a title", f.missing("  "))
    }

    @Test
    fun whenForm_byADay_readsBackTheDay() {
        val f = TodoWhenForm(kind = WhenKind.ByDay, due = LocalDate.of(2027, 3, 31), firstDue = today)
        assertEquals("By March 31", f.reading(WhenKind.ByDay))
        assertEquals(TodoTiming.On(LocalDate.of(2027, 3, 31)) to null, f.timing())
        assertTrue(f.hasDay())
    }

    @Test
    fun whenForm_beforeAnEvent_needsOne_thenSaysHowLongBefore_andARepeatingEventIsChosenOnce() {
        val party = item("ev1", "2026-12-05T15:00", "2026-12-05T17:00", title = "Alex's birthday party", repeats = true, occurrence = "2026-12-05T15:00")
        val empty = TodoWhenForm(kind = WhenKind.BeforeEvent, due = today, firstDue = today)
        assertEquals("Choose something on the calendar", empty.missing("Card"))
        assertNull(empty.timing())
        val f = empty.copy(event = party, daysBefore = 2)
        assertEquals("2 days before Alex's birthday party", f.reading(WhenKind.BeforeEvent))
        assertEquals(TodoTiming.BeforeEvent("ev1", null, 2) to null, f.timing())
        assertNull(f.missing("Card"))
    }

    @Test
    fun whenForm_beforeAnotherTodo_needsOne() {
        val f = TodoWhenForm(kind = WhenKind.BeforeTodo, due = today, firstDue = today)
        assertEquals("Choose a to-do", f.missing("x"))
        val g = f.copy(otherTodo = todo("t2", "Book the vet"), daysBefore = 0)
        assertEquals("The same day as Book the vet", g.reading(WhenKind.BeforeTodo))
        assertEquals(TodoTiming.BeforeTodo("t2", 0) to null, g.timing())
    }

    @Test
    fun whenForm_againAndAgain_needsHowOften_thenALastTimeOrNotSure() {
        val f = TodoWhenForm(kind = WhenKind.Repeats, due = today, firstDue = today)
        assertEquals("Choose how often", f.missing("Haircut"))
        val every8 = f.copy(anotherEvery = true, everyCount = 8, everyUnit = TodoLength.Unit.Weeks)
        assertEquals("Say when it was last done, or Not sure", every8.missing("Haircut"))
        assertNull(every8.timing())
        assertFalse(every8.hasDay())

        val last = every8.copy(lastDone = LocalDate.of(2026, 10, 3))
        assertEquals("Every 8 weeks, last done October 3", last.reading(WhenKind.Repeats))
        assertEquals(TodoTiming.Repeats(TodoLength(8, TodoLength.Unit.Weeks), null) to LocalDate.of(2026, 10, 3), last.timing())
        assertTrue(last.hasDay())

        val notSure = every8.copy(notSure = true, firstDue = LocalDate.of(2026, 12, 7))
        assertEquals("Every 8 weeks, first on December 7", notSure.reading(WhenKind.Repeats))
        assertEquals(TodoTiming.Repeats(TodoLength(8, TodoLength.Unit.Weeks), LocalDate.of(2026, 12, 7)) to null, notSure.timing())
    }

    @Test
    fun howOften_hasEverySixMonths_andNeverDaily() {
        assertTrue(TodoLength(6, TodoLength.Unit.Months) in HowOften.presets)
        assertTrue(HowOften.presets.none { it.unit == TodoLength.Unit.Days })
        assertEquals(listOf("Every week", "Every 2 weeks", "Every month", "Every 3 months", "Every 6 months", "Every year"),
            HowOften.presets.map { TodoWords.every(it) })
        assertEquals(listOf("The same day", "The day before", "2 days before", "A week before"), HowOften.beforeChoices.map { HowOften.beforeWords(it) })
        assertEquals(1..365, HowOften.anotherBefore)
        assertEquals(1..52, HowOften.anotherCounts)
    }

    @Test
    fun whenForm_editingARepeatingOne_keepsItsTicks_andIsntAskedTheLastTimeAgain() {
        val sheet = TodoSheet(id = "t", title = "Haircut", timing = TodoTiming.Repeats(TodoLength(8, TodoLength.Unit.Weeks), null))
        val f = TodoWhenForm.from(sheet, today, null, null)
        assertTrue(f.keepsItsTicks)
        assertTrue(f.anotherEvery)
        assertEquals(TodoTiming.Repeats(TodoLength(8, TodoLength.Unit.Weeks), null) to null, f.timing())
        assertNull(f.missing("Haircut"))
    }

    @Test
    fun comingEvents_listARepeatingOneOnce_leaveOutBusy_andStopAtThreeMonths() {
        val list = listOf(
            item("a", "2026-12-01T09:00", "2026-12-01T10:00", repeats = true),
            item("a", "2026-12-08T09:00", "2026-12-08T10:00", repeats = true),
            item("b", "2026-12-02T09:00", "2026-12-02T10:00", busy = true),
            item("c", "2027-04-01T09:00", "2027-04-01T10:00"),
        )
        assertEquals(listOf("a"), TodoWhenForm.comingEvents(list, today).map { it.event })
    }

    // ---- A to-do's sheet ----

    @Test
    fun doneLine_namesEveryoneWhoTickedIt_andAnEditThatMovesItAsks() {
        val sheet = TodoSheet(
            id = "t",
            title = "Stamps",
            timing = TodoTiming.On(today),
            due = todo("t", done = true),
            ticks = listOf(TodoTick("k2", LocalDate.of(2026, 11, 23), "tom"), TodoTick("k1", LocalDate.of(2026, 11, 22), "bea")),
        )
        val names = mapOf("tom" to "Tom", "bea" to "Bea")
        val line = DoneLine.line(sheet) { names[it] }
        assertEquals("Done November 23, by Bea and Tom", line)
        assertTrue(DoneLine.editUndoes(sheet, TodoTiming.On(today.plusDays(3))))
        assertFalse(DoneLine.editUndoes(sheet, TodoTiming.On(today)))
        assertEquals("It was done November 23, by Bea and Tom. Its new day makes it due again. Mark it not done?", DoneLine.stillDoneQuestion(line))
    }

    @Test
    fun doneBy_putsThisPhonesPersonFirst() {
        assertEquals(listOf("jo", "sam", "bea"), DoneLine.people(listOf("sam", "jo", "bea"), "jo") { it })
    }

    @Test
    fun booking_offersThatWeeksOwnEvents_notRepeatingOrBusy_andSaysTheDayAndTime() {
        val due = DueTodo(id = "t", title = "Grooming", target = true, weekOf = LocalDate.of(2026, 11, 30), repeats = true)
        val items = listOf(
            item("a", "2026-12-02T10:00", "2026-12-02T11:00", title = "Biscuit's grooming"),
            item("b", "2026-12-03T10:00", "2026-12-03T11:00", repeats = true),
            item("c", "2026-12-04T10:00", "2026-12-04T11:00", busy = true),
            item("d", "2026-12-12T10:00", "2026-12-12T11:00"),
        )
        val start = Booking.week(due, today, "monday")
        val week = Booking.weekEvents(items, start, today)
        assertEquals(listOf("d"), Booking.weekEvents(items, start.plusWeeks(1), today).map { it.event })
        assertEquals(LocalDate.of(2026, 12, 27), Booking.week(due.copy(weekOf = LocalDate.of(2026, 12, 29)), today, "sunday"))
        assertEquals(LocalDate.of(2026, 12, 28), Booking.week(due.copy(weekOf = LocalDate.of(2026, 12, 29)), today, "monday"))
        assertEquals(listOf("a"), week.map { it.event })
        assertEquals("Booked: Wednesday, December 2, 10 am", Booking.booked(week.first()))
        assertEquals(today, Booking.appointmentDay(due.copy(weekOf = LocalDate.of(2026, 11, 23)), today))
        val later = items.last().copy(status = "confirmed")
        val day = later.startTime!!.day
        assertEquals(Booking.booked(later), Booking.summary(later, day))
        assertNull(Booking.summary(later, day.plusDays(1)))
        assertNull(Booking.summary(later.copy(gone = true), day))
        assertNull(Booking.summary(items[2].copy(status = "confirmed"), items[2].startTime!!.day))
        assertNull(Booking.summary(null, day))
    }

    // ---- New event ----

    @Test
    fun whereItGoes_saysWhichCalendarOrThatItStays() {
        assertEquals("Kept in Homefellow", WhereItGoes.line(true, null, "phone"))
        assertEquals("Stays in Homefellow.", WhereItGoes.line(false, null, "phone"))
        assertEquals("Goes on Family.", WhereItGoes.line(false, CalendarInfo(id = "c", name = "Family", key = "k"), "phone"))
        assertEquals("Stays in Homefellow. This tablet doesn't have Family.", WhereItGoes.line(false, CalendarInfo(id = "c", name = "Family"), "tablet"))
    }

    @Test
    fun timesArePickedInFiveMinuteSteps() {
        assertEquals(9 to 5, TimeSteps.five(9, 7))
        assertEquals(9 to 10, TimeSteps.five(9, 8))
        assertEquals(10 to 0, TimeSteps.five(9, 58))
        assertEquals(0 to 0, TimeSteps.five(23, 59))
    }

    // ---- Today ----

    @Test
    fun theStripNeverGoesBeforeThisWeek() {
        assertNull(StripWeek.move(today, -1, today, "monday"))
        assertEquals(LocalDate.of(2026, 12, 7), StripWeek.move(today, 1, today, "monday"))
        assertEquals(LocalDate.of(2026, 11, 30), StripWeek.move(LocalDate.of(2026, 12, 9), -3, today, "monday"))
    }

    @Test
    fun weeksHeadingIsItsMonthOrItsSpan() {
        // A week across two months says its span, never one month over the other's days (T47).
        assertEquals("November 30 – December 6", WeekHeading.title(TodayDays.week(LocalDate.of(2026, 11, 30), "monday")))
        assertEquals(
            "December 28, 2026 – January 3, 2027",
            WeekHeading.title(TodayDays.week(LocalDate.of(2026, 12, 28), "monday")),
        )
        assertEquals("November 2026", WeekHeading.title(TodayDays.week(LocalDate.of(2026, 11, 26), "monday")))
        assertEquals("December 2026", WeekHeading.title(TodayDays.week(LocalDate.of(2026, 12, 9), "monday")))
    }

    @Test
    fun anEventOfSeveralDaysIsListedOnceOnItsFirstDay() {
        val trip = item("trip", "2026-12-02", "2026-12-05", allDay = true, title = "Trip")
        val placed = AgendaPlacing.byDay(listOf(trip), today).toMap()
        assertEquals(setOf(LocalDate.of(2026, 12, 2)), placed.keys)
        val started = item("conf", "2026-11-28", "2026-12-02", allDay = true)
        assertEquals(setOf(today), AgendaPlacing.byDay(listOf(started), today).toMap().keys)
    }

    @Test
    fun offers_oneAtATime_calendarsThenInvite_andARefusalOffersSettings() {
        fun pick(refused: Boolean = false, nothing: Boolean = false, invitation: Boolean = false, hidden: Boolean = false, who: String? = "Jo", child: Boolean = false) =
            TodayOffers.pick(true, true, refused, nothing, invitation, hidden, who, child, false, accessHidden = hidden)
        assertEquals(TodayOffers.Offer.Calendars, pick())
        assertEquals(TodayOffers.Offer.CalendarAccess, pick(refused = true))
        assertEquals(TodayOffers.Offer.Invite, pick(nothing = true))
        assertEquals(TodayOffers.Offer.Invite, pick(invitation = true))
        assertEquals(TodayOffers.Offer.Invite, pick(hidden = true))
        // A child's device is offered the calendars, never the invite.
        assertEquals(TodayOffers.Offer.Calendars, pick(child = true))
        assertNull(pick(nothing = true, child = true))
        assertNull(TodayOffers.pick(false, true, false, false, false, false, "Jo", false, false))
    }

    @Test
    fun theAgendasInvitation_onlyWhileTheHouseholdHasNoCalendar() {
        assertTrue(TodayOffers.showsInvitation(true, true, false, true, false, false))
        assertFalse(TodayOffers.showsInvitation(true, true, true, true, false, false))
        assertFalse(TodayOffers.showsInvitation(false, true, false, true, false, false))
        assertFalse(TodayOffers.showsInvitation(true, true, false, true, true, false))
    }

    @Test
    fun monthGivesAToDoOnlyDayAnInkDot() {
        assertEquals(1, TodayColours.monthDots(emptyList(), hasTodos = true).size)
        assertEquals(0, TodayColours.monthDots(emptyList(), hasTodos = false).size)
    }

    // ---- Search ----

    @Test
    fun searchFindsOpenTodosAndEventsByTitle() {
        val todos = listOf(todo("a", "Renew passport"), todo("b", "Passport photos", done = true), todo("c", "Stamps"))
        assertEquals(listOf("a"), TodaySearch.todos(todos, "pass").map { it.id })
        val items = listOf(
            item("e1", "2026-12-01T09:00", "2026-12-01T10:00", title = "Passport office"),
            item("e1", "2026-12-08T09:00", "2026-12-08T10:00", title = "Passport office"),
            item("e2", "2026-12-02T09:00", "2026-12-02T10:00", title = "Passport", busy = true),
        )
        assertEquals(listOf("e1"), TodaySearch.events(items, "passport").map { it.event })
        assertEquals("Tomorrow, 9 am", TodaySearch.whenLine(items.first(), today))
        assertEquals("Search the Riveras' home", TodaySearch.prompt("The Riveras"))
        assertEquals("Search Jo's home", TodaySearch.prompt("Jo"))
        assertEquals("Nothing matches “Dr Lee”.", TodaySearch.nothing(" Dr Lee "))
    }

    // ---- Reminders ----

    @Test
    fun remindersAsk_onlyBeforeAndroidWasAsked_andNotNowWaitsAWeek() {
        val now = 1_000_000L
        assertTrue(RemindersAsk.shouldAsk(true, false, false, null, now))
        assertFalse(RemindersAsk.shouldAsk(false, true, false, null, now))
        assertFalse(RemindersAsk.shouldAsk(true, true, false, null, now))
        assertFalse(RemindersAsk.shouldAsk(true, false, true, null, now))
        assertFalse(RemindersAsk.shouldAsk(true, false, false, now + 1, now))
        assertTrue(RemindersAsk.shouldAsk(true, false, false, now, now + RemindersAsk.WEEK_MS))
        assertEquals("Homefellow can remind you the morning something is due.", RemindersAsk.WORDS)
    }

    @Test
    fun aRewardNoticeSaysWhatTheIphoneSays() {
        assertEquals("Nora reached movie night: 15 stars. Mark it given once it's happened.", RewardNotice.body("Nora", "Movie night", 15))
        assertEquals("Movie night, together: 30 stars. Mark it given once it's happened.", RewardNotice.body(null, "Movie night", 30))
        assertEquals("Homefellow", RewardNotice.TITLE)
    }

    @Test
    fun remindersAreOnFromTheStart() {
        val prefs = org.homefellow.app.notify.ReminderPreferences()
        assertTrue(prefs.dailySummaryEnabled)
        assertTrue(prefs.anyEnabled)
    }

    // ---- Second pass: painting, arrivals, tablet card, reminder alarms ----

    @Test
    fun theLitWindowSitsOnTheHousesWindowWhereverThePaintingIsCropped() {
        // A 2:1 painting in a 1080 × 780 frame: cropped to cover, aligned 0.53 across and 0.3 down.
        val (centre, size) = org.homefellow.app.design.LitWindow.place(org.homefellow.app.screen.Painting.Evening, 1080f, 780f, 2048f, 1024f)
        val scale = 780f / 1024f
        val w = 2048f * scale
        val x = (1080f - w) * 1.53f / 2
        assertEquals(x + w * 0.771f, centre.x, 0.5f)
        assertEquals(780f * 0.643f, centre.y, 0.5f)
        assertEquals(w * 0.14f, size.width, 0.5f)
    }

    @Test
    fun whatArrivesFromAnotherPhoneFlashes_butNotWhatThisPhoneAdded_norTheFirstRead() {
        assertEquals(emptySet<String>(), ArrivalFlash.fresh(null, setOf("a", "b"), emptySet()))
        assertEquals(setOf("c"), ArrivalFlash.fresh(setOf("a"), setOf("a", "c", "d"), setOf("d")))
        assertEquals(emptySet<String>(), ArrivalFlash.fresh(setOf("a"), setOf("a") + (1..6).map { "n$it" }, emptySet()))
    }

    @Test
    fun aPullStretchesThePaintingWithIt_upToALimit() {
        assertEquals(0f, TodayPull.stretch(0f).value, 0.01f)
        assertEquals(40f, TodayPull.stretch(0.5f).value, 0.01f)
        assertEquals(120f, TodayPull.stretch(3f).value, 0.01f)
    }

    @Test
    fun aTabletDrawsTodaysSheetsAsACentredCard() {
        assertTrue(TabletCard.isCard(800))
        assertTrue(TabletCard.isCard(600))
        assertFalse(TabletCard.isCard(411))
    }

    @Test
    fun remindersRingExactlyOnlyWhenAndroidAllowsWithoutAsking() {
        assertTrue(org.homefellow.app.notify.ReminderAlarms.exactAllowed(30, canScheduleExact = false))
        assertTrue(org.homefellow.app.notify.ReminderAlarms.exactAllowed(36, canScheduleExact = true))
        assertFalse(org.homefellow.app.notify.ReminderAlarms.exactAllowed(36, canScheduleExact = false))
        val ra = org.homefellow.app.notify.ReminderAlarms
        // USE_EXACT_ALARM: exact from Android 13 (33) on, and below 12 (31); 12 and 12L are inexact, up to an hour late.
        assertTrue(ra.exactGranted(30))
        assertFalse(ra.exactGranted(31))
        assertFalse(ra.exactGranted(32))
        assertTrue(ra.exactGranted(33))
        assertTrue(ra.exactGranted(36))
        assertEquals(0, ra.maxLateMinutes(36))
        assertEquals(60, ra.maxLateMinutes(32))
        val id = "plan-1"
        assertEquals(org.homefellow.app.notify.ReminderAlarms.requestCode(id), org.homefellow.app.notify.ReminderAlarms.requestCode(id))
    }

    // ---- Third pass (rechecks) ----

    @Test
    fun theManifestDeclaresUseExactAlarm_neverScheduleExactAlarm_andKeepsBootRearm() {
        val manifest = java.io.File("src/main/AndroidManifest.xml").readText()
        assertTrue(manifest.contains("android.permission.USE_EXACT_ALARM"))
        assertFalse(manifest.contains("android.permission.SCHEDULE_EXACT_ALARM"))
        assertTrue(manifest.contains("android.permission.RECEIVE_BOOT_COMPLETED"))
        assertTrue(manifest.contains(".notify.ReminderBootReceiver"))
    }

    @Test
    fun aDeviceJoinedNoticeIsOneSentence_andEveryMemberDeviceIsTold() {
        assertNull(org.homefellow.app.notify.JoinedDevicesTracker.joinedBody)
        assertTrue(org.homefellow.app.notify.JoinedDevicesTracker.isTold("shared"))
        assertTrue(org.homefellow.app.notify.JoinedDevicesTracker.isTold("child"))
        assertTrue(org.homefellow.app.notify.JoinedDevicesTracker.isTold("grown_up"))
        assertEquals("Jo's phone joined the Riveras.", org.homefellow.app.setup.SetupWords.joined("Jo's phone", "The Riveras"))
    }

    @Test
    fun theSkipNoteSaysTheNextIsCountedFromToday() {
        val next = DueTodo(id = "g", title = "Grooming", target = true, weekOf = LocalDate.of(2026, 12, 20), repeats = true)
        assertEquals("Skipped. Next: the week of December 20, a month from today.", TodoWords.skippedNote(next, TodoLength(1, TodoLength.Unit.Months)))
        assertEquals("Skipped. Next: the week of December 20, 2 weeks from today.", TodoWords.skippedNote(next, TodoLength(2, TodoLength.Unit.Weeks)))
        val booked = DueTodo(id = "g", title = "Grooming", due = LocalDate.of(2026, 12, 2), repeats = true)
        assertEquals("Skipped. Next: December 2.", TodoWords.skippedNote(booked, TodoLength(1, TodoLength.Unit.Months)))
    }

    @Test
    fun aHomeAddWithDatedToDosAsksForReminders() {
        val repeating = mapOf("title" to "Change the filter", "timing" to TodoTiming.Repeats(TodoLength(3, TodoLength.Unit.Months), today).toCoreMap())
        val undated = mapOf("title" to "Look at it", "timing" to TodoTiming.None.toCoreMap())
        assertTrue(RemindersAsk.anyDated(listOf(undated, repeating)))
        assertFalse(RemindersAsk.anyDated(listOf(undated)))
        assertFalse(RemindersAsk.anyDated(emptyList()))
    }

    @Test
    fun timesAreChosenInFiveMinuteSteps() {
        assertEquals((0..55 step 5).toList(), TimeSteps.minutes)
        assertEquals(12, TimeSteps.hour12(0))
        assertEquals(3, TimeSteps.hour12(15))
        assertEquals(0, TimeSteps.hour24(12, pm = false))
        assertEquals(12, TimeSteps.hour24(12, pm = true))
        assertEquals(15, TimeSteps.hour24(3, pm = true))
    }

    @Test
    fun movingMonthChoosesTodayBackInThisMonth_elseTheFirst() {
        assertEquals(today, MonthChoice.day(2026, 11, today))
        assertEquals(LocalDate.of(2026, 12, 1), MonthChoice.day(2026, 12, today))
    }

    @Test
    fun theTwoCalendarOffersArePutOffEachOnItsOwn() {
        assertTrue(TodayPrefs.offerKey(TodayOffers.Offer.CalendarAccess) != TodayPrefs.offerKey(TodayOffers.Offer.Calendars))
        // Refused, its own Not now hides only the access offer (the invite comes next).
        assertEquals(TodayOffers.Offer.Invite, TodayOffers.pick(true, true, true, false, false, false, "Jo", false, false, accessHidden = true))
        // Putting off Connect leaves Can't-see standing when refused.
        assertEquals(TodayOffers.Offer.CalendarAccess, TodayOffers.pick(true, true, true, false, false, true, "Jo", false, false, accessHidden = false))
    }
}
