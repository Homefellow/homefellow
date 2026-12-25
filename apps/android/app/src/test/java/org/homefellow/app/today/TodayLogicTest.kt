package org.homefellow.app.today

import java.time.LocalDate
import java.time.ZoneId
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.Palette
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TodayLogicTest {

    @Test
    fun parseAgenda_handlesBusyOnlyAllDayForWhomAndFiltersCancelledGone() {
        val raw = JSONObject(
            """
            {
              "agenda": {
                "zone": "America/Chicago",
                "week_starts": "sunday",
                "cut_short": false,
                "not_worked_out": [],
                "items": [
                  {
                    "event": "ev1",
                    "occurrence": null,
                    "starts_at": "2026-11-26T15:00:00.000Z",
                    "ends_at": "2026-11-26T16:30:00.000Z",
                    "starts": "2026-11-26T09:00",
                    "ends": "2026-11-26T10:30",
                    "all_day": false,
                    "title": "Dentist",
                    "place": "Oak Dental",
                    "calendar": {
                      "id": "cal1",
                      "name": "Family",
                      "colour": "#3A7BD5",
                      "busy_only": false
                    },
                    "for_whom": [
                      {"entity": "p_eli", "name": "Eli", "colour": "teal"},
                      {"entity": "p_sam", "name": "Sam", "colour": "orange"}
                    ],
                    "note": "Bring insurance card",
                    "status": "confirmed",
                    "gone": false,
                    "repeats": false,
                    "moved": false
                  },
                  {
                    "event": "ev2",
                    "starts_at": "2026-11-26T19:00:00.000Z",
                    "ends_at": "2026-11-26T20:00:00.000Z",
                    "starts": "2026-11-26T13:00",
                    "ends": "2026-11-26T14:00",
                    "all_day": false,
                    "title": null,
                    "place": null,
                    "calendar": {
                      "id": "cal_work",
                      "name": "Work",
                      "colour": "#999999",
                      "busy_only": true,
                      "busy_owner": {"entity": "p_jo", "name": "Jo", "colour": "plum"}
                    },
                    "for_whom": [],
                    "gone": false,
                    "repeats": false,
                    "moved": false
                  },
                  {
                    "event": "ev3",
                    "starts_at": "2026-11-27T06:00:00.000Z",
                    "ends_at": "2026-11-29T06:00:00.000Z",
                    "starts": "2026-11-27",
                    "ends": "2026-11-29",
                    "all_day": true,
                    "title": "Thanksgiving trip",
                    "calendar": null,
                    "for_whom": [],
                    "gone": false,
                    "repeats": false,
                    "moved": false
                  },
                  {
                    "event": "ev_cancelled",
                    "starts": "2026-11-26T11:00",
                    "ends": "2026-11-26T12:00",
                    "all_day": false,
                    "title": "Cancelled meeting",
                    "status": "cancelled",
                    "gone": false
                  },
                  {
                    "event": "ev_gone",
                    "starts": "2026-11-26T12:00",
                    "ends": "2026-11-26T13:00",
                    "all_day": false,
                    "title": "Removed event",
                    "gone": true
                  }
                ]
              }
            }
            """.trimIndent(),
        )

        val agenda = TodayJson.parseAgenda(raw)
        assertEquals("sunday", agenda.weekStarts)
        assertEquals(3, agenda.items.size)

        val dentist = agenda.items[0]
        assertEquals("Dentist", TodayWords.title(dentist))
        assertEquals("Oak Dental", dentist.place)
        assertEquals(2, dentist.forWhom.size)
        assertEquals("teal", dentist.forWhom[0].colour)
        assertEquals("9 to 10:30 am", TodayWords.time(dentist))
        assertFalse(dentist.isBusyOnly)
        assertFalse(dentist.isHomefellows)

        val busy = agenda.items[1]
        assertTrue(busy.isBusyOnly)
        assertEquals("Jo is busy", TodayWords.title(busy))
        assertEquals("plum", busy.calendar?.busyOwner?.colour)

        val trip = agenda.items[2]
        assertTrue(trip.allDay)
        assertTrue(trip.isHomefellows)
        assertEquals("All day", TodayWords.time(trip))
        val span = AgendaPlacing.daysRange(trip)
        assertEquals(LocalDate.of(2026, 11, 27)..LocalDate.of(2026, 11, 28), span)
        assertEquals("Friday, November 27 to Saturday, November 28", TodayWords.whenText(trip))
    }

    @Test
    fun parseDueTodosAndTodoSheet_preservesPrivateFlagAndTiming() {
        val dueJson = JSONObject(
            """
            {
              "todos": [
                {
                  "id": "t1",
                  "title": "Buy anniversary gift",
                  "who": "p_sam",
                  "due": "2026-11-28",
                  "target": false,
                  "showing": true,
                  "overdue": false,
                  "done": false,
                  "repeats": false,
                  "open": true,
                  "about": ["p_jo"],
                  "private": true
                },
                {
                  "id": "t2",
                  "title": "Change air filter",
                  "due": "2026-12-01",
                  "target": true,
                  "week_of": "2026-11-30",
                  "showing": true,
                  "overdue": false,
                  "done": false,
                  "repeats": true,
                  "repeats_every": "P8W",
                  "open": true,
                  "about": [],
                  "private": false
                },
                {
                  "id": "t_gone_about",
                  "showing": false, "done": false, "private": false,
                  "title": "Wash sold car",
                  "about_gone": true,
                  "open": true
                }
              ]
            }
            """.trimIndent(),
        )
        val todos = TodayJson.parseDueTodos(dueJson)
        assertEquals(2, todos.size)
        assertTrue(todos[0].isPrivate)
        assertEquals("p_sam", todos[0].who)
        assertEquals(LocalDate.of(2026, 11, 28), todos[0].due)

        assertFalse(todos[1].isPrivate)
        assertTrue(todos[1].repeats)
        assertEquals(TodoLength(8, TodoLength.Unit.Weeks), todos[1].repeatsEvery)
        assertEquals(
            "Every 8 weeks, next the week of November 30",
            TodoWords.line(todos[1], timing = null, today = LocalDate.of(2026, 11, 26)),
        )

        val sheetJson = JSONObject(
            """
            {
              "todo": {
                "edit_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "id": "t1",
                "title": "Buy anniversary gift",
                "note": "Check the little shop on Main",
                "who": "p_sam",
                "status": "open",
                "shows_before": "P1W",
                "private": true,
                "gone": false,
                "timing": {"way": "on", "due": "2026-11-28"},
                "about": ["p_jo"],
                "added_by": "p_sam",
                "ticks": [
                  {"id": "tk1", "on": "2026-11-25", "by": "p_sam", "skipped": false}
                ]
              }
            }
            """.trimIndent(),
        )
        val sheet = TodayJson.parseTodoSheet(sheetJson)
        assertNotNull(sheet)
        assertTrue(sheet!!.isPrivate)
        assertEquals(TodoTiming.On(LocalDate.of(2026, 11, 28)), sheet.timing)
        assertEquals(TodoLength(1, TodoLength.Unit.Weeks), sheet.showsBefore)
        assertEquals(1, sheet.ticks.size)
        assertEquals("By\u00A0Saturday, November 28.", TodoWords.sentence(sheet))
        // Once its day has passed and it's still open: as its row says it.
        assertEquals("Was\u00A0due\u00A0Saturday.", TodoWords.sentence(sheet, today = LocalDate.of(2026, 12, 2)))
    }

    @Test
    fun weekAndMonthGridGeneration_respectsWeekStart() {
        val nov26 = LocalDate.of(2026, 11, 26) // Thursday

        val mondayWeek = TodayDays.week(nov26, "monday")
        assertEquals(7, mondayWeek.size)
        assertEquals(LocalDate.of(2026, 11, 23), mondayWeek.first()) // Monday
        assertEquals(LocalDate.of(2026, 11, 29), mondayWeek.last()) // Sunday

        val sundayWeek = TodayDays.week(nov26, "sunday")
        assertEquals(LocalDate.of(2026, 11, 22), sundayWeek.first()) // Sunday
        assertEquals(LocalDate.of(2026, 11, 28), sundayWeek.last()) // Saturday

        // November 2026 starts on Sunday Nov 1 and ends on Monday Nov 30.
        val gridMonday = TodayDays.monthGrid(2026, 11, "monday")
        assertEquals(6, gridMonday.size)
        assertNull(gridMonday[0][0]) // Mon
        assertEquals(LocalDate.of(2026, 11, 1), gridMonday[0][6]) // Sun
        assertEquals(LocalDate.of(2026, 11, 30), gridMonday[5][0]) // Mon
        assertNull(gridMonday[5][1])

        val gridSunday = TodayDays.monthGrid(2026, 11, "sunday")
        assertEquals(5, gridSunday.size)
        assertEquals(LocalDate.of(2026, 11, 1), gridSunday[0][0]) // Sun
        assertEquals(LocalDate.of(2026, 11, 30), gridSunday[4][1]) // Mon
    }

    @Test
    fun overlapColumnPlacing_placesOverlapsSideBySideAndReusesFreedColumns() {
        val spans = listOf(
            TimelineSpan("a", 9 * 60, 10 * 60),     // 9:00-10:00
            TimelineSpan("b", 9 * 60 + 30, 11 * 60), // 9:30-11:00 (overlaps a)
            TimelineSpan("c", 10 * 60, 10 * 60 + 45), // 10:00-10:45 (reuses col 0 after a ends, overlaps b)
            TimelineSpan("d", 14 * 60, 15 * 60),     // 14:00-15:00 (separate cluster -> 1 col)
        )
        val cols = AgendaPlacing.columns(spans)

        assertEquals(ColumnPlacement(0, 2), cols["a"])
        assertEquals(ColumnPlacement(1, 2), cols["b"])
        assertEquals(ColumnPlacement(0, 2), cols["c"])
        assertEquals(ColumnPlacement(0, 1), cols["d"])

        // 3-way simultaneous overlap
        val triple = listOf(
            TimelineSpan("x", 600, 660),
            TimelineSpan("y", 615, 675),
            TimelineSpan("z", 630, 690),
        )
        val tripleCols = AgendaPlacing.columns(triple)
        assertEquals(ColumnPlacement(0, 3), tripleCols["x"])
        assertEquals(ColumnPlacement(1, 3), tripleCols["y"])
        assertEquals(ColumnPlacement(2, 3), tripleCols["z"])
    }

    @Test
    fun repeatWordingAndTodoGrouping_formatsAccurately() {
        assertEquals(
            "Every Tuesday",
            RepeatWords.words(RepeatRule(frequency = "weekly", interval = 1, weekdays = listOf("tuesday"))),
        )
        assertEquals(
            "Every 2 weeks on Monday and Thursday",
            RepeatWords.words(RepeatRule(frequency = "weekly", interval = 2, weekdays = listOf("thursday", "monday")), "monday"),
        )
        assertEquals(
            "The second Tuesday of every month",
            RepeatWords.words(RepeatRule(frequency = "monthly", interval = 1, weekdays = listOf("tuesday"), position = 2)),
        )
        assertEquals(
            "Every month on the 9th until March 9",
            RepeatWords.words(
                RepeatRule(
                    frequency = "monthly",
                    interval = 1,
                    daysOfMonth = listOf(9),
                    until = LocalDate.of(2027, 3, 9),
                ),
            ),
        )
        assertEquals("Repeats", RepeatWords.words(RepeatRule(frequency = "weekly", complicated = true)))
        assertEquals(
            EventRepeatChoice.Fortnightly,
            RepeatWords.choiceFor(RepeatRule(frequency = "weekly", interval = 2), LocalDate.of(2026, 11, 26)),
        )

        val today = LocalDate.of(2026, 11, 26)
        val todos = listOf(
            DueTodo(id = "1", title = "Pay water bill", due = today.minusDays(2), overdue = true, open = true),
            DueTodo(id = "2", title = "Pack lunches", due = today, open = true),
            DueTodo(id = "3", title = "Book flight", due = today.plusDays(20), open = true),
            DueTodo(id = "4", title = "Organize closet", due = null, open = true),
            DueTodo(id = "5", title = "Done task", due = today, done = true, open = true),
            DueTodo(id = "6", title = "Return library books", due = today.plusDays(2), open = true),
        )
        // The iPhone's groups: "Today" is due today or before, "This week" the rest of the week.
        val grouped = TodoGroups.group(todos, today, "monday").toMap()
        assertEquals(listOf("1", "2"), grouped[TodoGroup.Today]?.map { it.id })
        assertEquals(listOf("6"), grouped[TodoGroup.ThisWeek]?.map { it.id })
        assertEquals(listOf("3"), grouped[TodoGroup.Later]?.map { it.id })
        assertEquals(listOf("4"), grouped[TodoGroup.Anytime]?.map { it.id })
    }

    @Test
    fun dateHelpersAndCalendarReadingBuilder_behavePredictably() {
        val day = LocalDate.of(2026, 11, 26)

        // Timed event crossing midnight
        val (s, e) = EventTimes.buildTimes(day, allDay = false, startHour = 22, startMinute = 0, endHour = 1, endMinute = 0)
        assertEquals("2026-11-26T22:00", s.toCoreText())
        assertEquals("2026-11-27T01:00", e.toCoreText())
        assertEquals("10 pm to 1 am", TodayWords.range(s as EventWallTime.Timed, e as EventWallTime.Timed))
        assertFalse(TodayWords.crossesMoreThanMidnight(s, e))

        // All-day event ends next day (exclusive)
        val (asStart, asEnd) = EventTimes.buildTimes(day, allDay = true, startHour = 9, startMinute = 0, endHour = 10, endMinute = 0)
        assertEquals("2026-11-26", asStart.toCoreText())
        assertEquals("2026-11-27", asEnd.toCoreText())

        // CalendarReading notes trimming & busy_only stripping
        assertEquals("", CalendarReadingBuilder.trimNotes("Secret notes", busyOnly = true))
        val longText = "a".repeat(5000)
        assertEquals(CalendarReadingBuilder.MAX_NOTES_CODEPOINTS, CalendarReadingBuilder.trimNotes(longText, busyOnly = false).length)
        assertEquals("#3A7BD5", CalendarReadingBuilder.formatColorHex(0xFF3A7BD5.toInt()))

        val payload = CalendarReadingBuilder.buildReading(
            calendarKey = "android-cal-1",
            calendarName = "Family",
            calendarColourHex = "#3A7BD5",
            accountName = "sam@example.com",
            fromDay = LocalDate.of(2026, 11, 1),
            toDay = LocalDate.of(2026, 12, 31),
            zone = ZoneId.of("UTC"),
            events = emptyList(),
        )
        assertEquals("2026-11-01", payload["from"])
        assertEquals("2026-12-31", payload["to"])
        assertEquals("2026-11-01T00:00:00.000Z", payload["from_at"])
        assertEquals("2027-01-01T00:00:00.000Z", payload["to_at"])
        assertEquals(true, payload["permission"])
        assertEquals(true, payload["finished"])
    }

    @Test
    fun agendaBreaksGroupsFull365DayWindowWithLaterAndMonthHeaders() {
        val today = LocalDate.of(2026, 11, 26)
        val yesterday = today.minusDays(1)
        val inTwoDays = today.plusDays(2) // Nov 28 (near)
        val inTwentyDays = today.plusDays(20) // Dec 16 (near, < 35 days)
        val inFortyDays = today.plusDays(40) // Jan 5, 2027 (later -> Later + January 2027)
        val inFiftyDays = today.plusDays(50) // Jan 15, 2027 (same month, no repeat month header)
        val inHundredDays = today.plusDays(100) // Mar 6, 2027 (new month -> March 2027)
        val beyondWindow = today.plusDays(400) // outside 365-day window

        val dummyEvent = AgendaItem(
            event = "ev1",
            starts = "2026-11-28T09:00",
            ends = "2026-11-28T10:00",
            title = "Test",
        )
        val byDay = mapOf(
            yesterday to listOf(dummyEvent),
            inTwoDays to listOf(dummyEvent),
            inFortyDays to listOf(dummyEvent),
            inFiftyDays to listOf(dummyEvent),
            inHundredDays to listOf(dummyEvent),
            beyondWindow to listOf(dummyEvent),
        )
        val todosOnDay = mapOf(
            inTwentyDays to listOf(DueTodo(id = "t1", title = "Mail cards", due = inTwentyDays)),
        )

        val days = AgendaBreaks.agendaDays(today, byDay, todosOnDay)
        assertEquals(listOf(inTwoDays, inTwentyDays, inFortyDays, inFiftyDays, inHundredDays), days)

        val layout = AgendaBreaks.layout(days, today)
        assertEquals(
            listOf(
                AgendaBreakEntry.Day(inTwoDays),
                AgendaBreakEntry.Day(inTwentyDays),
                AgendaBreakEntry.Later,
                AgendaBreakEntry.Month(2027, 1, "January 2027"),
                AgendaBreakEntry.Day(inFortyDays),
                AgendaBreakEntry.Day(inFiftyDays),
                AgendaBreakEntry.Month(2027, 3, "March 2027"),
                AgendaBreakEntry.Day(inHundredDays),
            ),
            layout,
        )
    }

    @Test
    fun weekStripDayDotsDeduplicatesPersonColoursAndCapsAtThree() {
        try {
            Palette.isDark = false
            val items = listOf(
                AgendaItem(
                    event = "e1",
                    starts = "2026-11-26T09:00",
                    ends = "2026-11-26T10:00",
                    title = "Dentist",
                    forWhom = listOf(Whom("p1", "Eli", "teal"), Whom("p2", "Sam", "orange")),
                ),
                AgendaItem(
                    event = "e2",
                    starts = "2026-11-26T11:00",
                    ends = "2026-11-26T12:00",
                    title = "Duplicate teal + Homefellow",
                    forWhom = listOf(Whom("p1", "Eli", "teal")),
                ),
                AgendaItem(
                    event = "e3",
                    starts = "2026-11-26T14:00",
                    ends = "2026-11-26T15:00",
                    title = "Family dinner",
                    calendar = null, // Homefellow gold
                ),
                AgendaItem(
                    event = "e4",
                    starts = "2026-11-26T16:00",
                    ends = "2026-11-26T17:00",
                    title = "Extra person beyond 3 cap",
                    forWhom = listOf(Whom("p3", "Jo", "plum")),
                ),
            )
            val dots = TodayColours.dayDots(items)
            assertEquals(3, dots.size)
            assertEquals(listOf(Palette.personColor("teal"), Palette.personColor("orange"), Palette.Gold), dots)

            // Busy-only calendar uses owner's colour
            val busyItem = AgendaItem(
                event = "e_busy",
                starts = "2026-11-26T13:00",
                ends = "2026-11-26T14:00",
                calendar = AgendaCalendar(
                    id = "c1",
                    busyOnly = true,
                    busyOwner = Whom("p_jo", "Jo", "plum"),
                ),
            )
            assertEquals(listOf(Palette.personColor("plum")), TodayColours.dayDots(listOf(busyItem)))

            val imported = busyItem.copy(calendar = AgendaCalendar(id = "c2", colour = "#3F8A4E"))
            val expected = listOf(Palette.calendarColor("#3F8A4E"))
            assertEquals(expected, TodayColours.ruleColours(imported))
            assertEquals(expected, TodayColours.dayDots(listOf(imported, imported)))

            // Empty day has no dots
            assertTrue(TodayColours.dayDots(emptyList()).isEmpty())
        } finally {
            Palette.isDark = false
        }
    }

    @Test
    fun looksLikeCalendarAndLocalEventIdParsingHandleEdgeCases() {
        val refusal = CoreRefusal(
            code = "looks_like_calendar",
            message = "looks like existing calendar",
            detail = JSONObject("""{"calendar":"cal_family_1"}"""),
        )
        assertEquals("cal_family_1", AndroidCalendarProvider.extractLooksLikeCalendarId(refusal))

        val other = CoreRefusal(code = "offline", message = "offline", detail = null)
        assertNull(AndroidCalendarProvider.extractLooksLikeCalendarId(other))

        assertEquals(42L, AndroidCalendarProvider.parseLocalEventId("android-ev-42"))
        assertEquals(99L, AndroidCalendarProvider.parseLocalEventId("99"))
        assertNull(AndroidCalendarProvider.parseLocalEventId("opaque-google-sync-id"))
        assertNull(AndroidCalendarProvider.parseLocalEventId(""))
    }

    @Test
    fun withoutBirthdayTwinsMatchesWholeWordAllDayExternalEventsOnly() {
        // The native integration test runs these same three cases against Rust.
        // Every caller must opt in to the display projection and keep its row IDs.
        val day = LocalDate.parse("2026-12-09")
        val query = CalendarRequests.agenda(day, day, ZoneId.of("UTC"))
        assertEquals(true, query.fields["for_display"])
        assertEquals(false, query.fields["include_cancelled"])
        assertEquals(false, query.fields["include_gone"])
        val birthday = """{"event":"ann","title":"Ann's birthday","starts":"2026-12-09","ends":"2026-12-10",
            "all_day":true,"made_by":"person.birthday_event","for_whom":[{"entity":"p","name":"Ann"}]}"""
        fun calendar(title: String, timed: Boolean = false): String {
            val starts = if (timed) "2026-12-09T15:00" else "2026-12-09"
            val ends = if (timed) "2026-12-09T16:00" else "2026-12-10"
            return """{"event":"party","title":"$title","starts":"$starts","ends":"$ends",
                "all_day":${!timed},"calendar":{"id":"family","busy_only":false}}"""
        }
        fun read(vararg rows: String) = query.decode(JSONObject(
            """{"agenda":{"items":[${rows.joinToString(",")}]}}"""
        )).items
        val anniversary = read(birthday, calendar("Anniversary dinner"))
        assertEquals(listOf("ann", "party"), anniversary.map { it.event })
        val timed = read(birthday, calendar("Ann's party", true))
        assertEquals(listOf("ann", "party"), timed.map { it.event })
        assertFalse(timed.last().allDay)
        val allDayAnn = read(calendar("Ann turns 9!")).single()
        assertEquals("party", allDayAnn.event)
        assertEquals("family", allDayAnn.calendar?.id)
    }

    @Test
    fun chunkEventsByBytesSplitsNoteHeavyReadingsUnderLimit() {
        val bigNote = "x".repeat(4000)
        val events = (1..20).map { i ->
            mapOf("source_id" to "e$i", "title" to "Event $i", "notes" to bigNote)
        }
        val chunks = AndroidCalendarProvider.chunkEventsByBytes(events, maxBytes = 12_000)
        assertTrue("Expected multiple chunks, got ${chunks.size}", chunks.size > 1)
        assertEquals(20, chunks.sumOf { it.size })
    }

    @Test
    fun aToDoPastItsDaySaysSoCalmly() {
        // Wednesday, December 2, 2026 (docs/app.md, screen 8 item 4): never "overdue", no count.
        val today = LocalDate.of(2026, 12, 2)
        fun late(due: LocalDate, repeats: Boolean = false) =
            DueTodo(id = "t", title = "Book Biscuit's grooming", due = due, overdue = true, repeats = repeats)
        assertEquals("Was due yesterday", TodoWords.line(late(today.minusDays(1)), today = today))
        assertEquals("Was due Sunday", TodoWords.line(late(LocalDate.of(2026, 11, 29)), today = today))
        assertEquals("Was due Thursday", TodoWords.line(late(today.minusDays(6)), today = today))
        assertEquals("Was due November 25", TodoWords.line(late(today.minusDays(7)), today = today))
        assertEquals("Was due November 29", TodoWords.wasDue(LocalDate.of(2026, 11, 29), LocalDate.of(2026, 12, 9)))
        // A repeating one late too, rather than its rhythm.
        assertEquals("Was due Monday", TodoWords.line(late(LocalDate.of(2026, 11, 30), repeats = true), today = today))
        // On its day, as ever; a done one isn't scolded either.
        assertEquals("Due today", TodoWords.line(late(today).copy(overdue = false), today = today))
        assertEquals("By November 29", TodoWords.line(late(LocalDate.of(2026, 11, 29)).copy(overdue = false, done = true), today = today))
    }
}
