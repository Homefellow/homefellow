package org.homefellow.app.screen

import org.homefellow.app.family.ListsJson
import org.homefellow.app.today.TodoReads
import org.homefellow.app.today.CalendarRequests
import org.homefellow.app.core.ScreenTimes
import java.time.Instant
import java.time.LocalDate
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The family screen's rules, readings, and DayByPerson layout helpers, apart from the core and device. */
class ScreenRulesTest {
    private fun agenda(items: JSONArray) = CalendarRequests.agenda(
        LocalDate.parse("2026-11-26"), LocalDate.parse("2026-12-02"), java.time.ZoneOffset.UTC,
    ).decode(JSONObject().put("agenda", JSONObject().put("items", items))).items

    private val t0 = Instant.parse("2026-11-26T13:00:00Z")

    @Test
    fun nightWrapsPastMidnight() {
        val times = ScreenTimes()
        assertTrue(times.isNight(21 * 60))
        assertTrue(times.isNight(2 * 60))
        assertFalse(times.isNight(6 * 60 + 30))
        assertFalse(times.isNight(12 * 60))
        assertFalse(ScreenTimes(nightFrom = null).isNight(23 * 60))
    }

    @Test
    fun timesRespectsExplicitNullToDisableNightMode() {
        // Explicit JSON null must disable night mode instead of falling back to 21:00 / 6:30.
        val disabled = ScreenTimes.decode(JSONObject("""{"rests_after": 10, "night_from": null, "night_to": null}"""))
        assertEquals(10, disabled.restsAfterMinutes)
        assertNull(disabled.nightFrom)
        assertNull(disabled.nightTo)
        assertFalse(disabled.isNight(23 * 60))
        assertFalse(disabled.isNight(2 * 60))

        // Omitted fields keep defaults.
        val defaults = ScreenTimes.decode(JSONObject("""{}"""))
        assertEquals(5, defaults.restsAfterMinutes)
        assertEquals(21 * 60, defaults.nightFrom)
        assertEquals(6 * 60 + 30, defaults.nightTo)

        // Explicit custom minutes are preserved.
        val custom = ScreenTimes.decode(JSONObject("""{"rests_after": 3, "night_from": 1320, "night_to": 360}"""))
        assertEquals(3, custom.restsAfterMinutes)
        assertEquals(1320, custom.nightFrom)
        assertEquals(360, custom.nightTo)
        assertTrue(custom.isNight(22 * 60))
    }

    @Test
    fun restsAfterFiveMinutesAndGoesDarkAtNight() {
        val times = ScreenTimes()
        assertEquals(Rest.Awake, ScreenRules.rest(t0.plusSeconds(299), t0, times, 12 * 60))
        assertEquals(Rest.Resting, ScreenRules.rest(t0.plusSeconds(300), t0, times, 12 * 60))
        assertEquals(Rest.Night, ScreenRules.rest(t0.plusSeconds(300), t0, times, 22 * 60))
        // Touched a moment ago at night: awake (Today, dimmed).
        assertEquals(Rest.Awake, ScreenRules.rest(t0.plusSeconds(10), t0, times, 22 * 60))
    }

    @Test
    fun restingWordsMoveAndNeverStayPut() {
        val spots = (0..5).map { ScreenRules.driftSpot(t0, t0.plusSeconds(it * 180L), Rest.Resting) }
        assertEquals(2, spots[0])
        spots.zipWithNext().forEach { (a, b) -> assertTrue(a != b) }
        assertEquals(4, ScreenRules.driftSpot(t0, t0.plusSeconds(300), Rest.Night))
    }

    @Test
    fun aGoalIsReachedOnce() {
        assertTrue(ScreenRules.reachedNow(19, 20, 20))
        assertFalse(ScreenRules.reachedNow(20, 21, 20))
        assertFalse(ScreenRules.reachedNow(0, 3, 0))
    }

    @Test
    fun busyOnlyEventsHaveNoTitleAndAllDayOnesSpanTheirDays() {
        val today = LocalDate.parse("2026-11-26")
        val items = JSONArray()
            .put(
                JSONObject(
                    """{"event":"a","occurrence":null,"starts":"2026-11-26T14:00","ends":"2026-11-26T15:30","all_day":false,"title":"Personal","place":"Private",
                    "calendar":{"id":"work","busy_only":true,"busy_owner":{"entity":"sam"},"colour":"#1273DA"},"for_whom":[],"gone":false,"status":"confirmed"}""",
                ),
            )
            .put(JSONObject("""{"event":"b","starts":"2026-11-27","ends":"2026-11-29","all_day":true,"title":"School holiday","for_whom":[{"entity":"eli"}],"gone":false,"status":"confirmed"}"""))
            .put(JSONObject("""{"event":"c","starts":"2026-11-26T09:00","ends":"2026-11-26T10:00","all_day":false,"title":"Cancelled thing","for_whom":[],"gone":false,"status":"cancelled"}"""))
        val people = listOf(
            ScreenPerson("sam", "Sam", null, PersonColour.Teal, PersonKind.Adult),
            ScreenPerson("eli", "Eli", null, PersonColour.Orange, PersonKind.Child),
        )
        val days = ScreenReading.events(agenda(items), (0L until 4L).map { today.plusDays(it) }, people)
        val first = days[0].second.single()
        assertNull(first.title)
        assertNull(first.place)
        assertEquals("sam", first.busy)
        assertNull(first.calendarColour)
        assertEquals(14 * 60, first.start)
        assertEquals(15 * 60 + 30, first.end)
        assertEquals(listOf(1, 1, 1, 0), days.map { it.second.size })
        assertEquals(listOf("eli"), days[1].second.single().whom)

        // Coming up covers the next two days after today.
        val snap = ScreenSnapshot(today = today, people = people, days = days)
        assertEquals(listOf(today.plusDays(1), today.plusDays(2)), snap.comingUpDays.map { it.first })
        assertEquals("School holiday", snap.comingUpDays[0].second.single().title)
    }

    @Test
    fun todosFilterOpenShowingNotDoneAndFormatRepeats() {
        val today = LocalDate.parse("2026-11-26")
        val items = JSONArray()
            .put(JSONObject("""{"id":"1","title":"Take the bins out","who":null,"due":"2026-11-26","open":true,"showing":true,"done":false}"""))
            .put(JSONObject("""{"id":"2","title":"Book the grooming","who":"jo","due":"2026-11-24","overdue":true,"open":true,"showing":true,"done":false}"""))
            .put(JSONObject("""{"id":"3","title":"Change air filter","who":null,"due":"2026-11-28","repeats":true,"repeats_every":"P8W","open":true,"showing":true,"done":false}"""))
            .put(JSONObject("""{"id":"4","title":"Water plants","who":null,"due":"2026-11-27","repeats":true,"repeats_every":"P1D","open":true,"showing":true,"done":false}"""))
            .put(JSONObject("""{"id":"5","title":"Already done","who":null,"due":"2026-11-26","open":true,"showing":true,"done":true}"""))
            .put(JSONObject("""{"id":"6","title":"Not showing yet","who":null,"due":"2026-12-20","open":true,"showing":false,"done":false}"""))
            .put(JSONObject("""{"id":"7","title":"Closed task","who":null,"due":"2026-11-26","open":false,"showing":true,"done":false}"""))
            // A public errand is visible on a family screen.
            .put(JSONObject("""{"id":"8","title":"Pick up the cake","who":"sam","due":"2026-11-26","open":true,"showing":true,"done":false}"""))
            .put(JSONObject("""{"id":"9","title":"Renew registration","who":null,"due":"2026-11-27","open":true,"showing":true,"done":false}"""))
            .put(JSONObject("""{"id":"10","title":"Clean gutters","who":null,"due":"2026-11-30","target":true,"week_of":"2026-11-23","open":true,"showing":true,"done":false}"""))
        for (i in 0 until items.length()) items.getJSONObject(i).put("private", false)
        items.put(JSONObject("""{"id":"11","title":"Surprise","open":true,"showing":true,"done":false,"private":true}"""))
        val read = TodoReads.today(today, everyone = true)
        val todos = ScreenReading.todos(read.decode(JSONObject().put("todos", items)), today)
        assertFalse(todos.any { it.id == "11" })
        assertEquals(listOf("1", "2", "3", "4", "8", "9", "10"), todos.map { it.id })
        assertEquals(
            listOf("Due today", "Was due Tuesday", "Every 8 weeks", "Every day", "Due today", "Due tomorrow", "The week of November 23"),
            todos.map { it.line },
        )
    }

    @Test
    fun filterScreenListsKeepsMadeListsAndGroceries() {
        val raw = JSONArray()
            .put(JSONObject("""{"id":"g","name":"Groceries","groceries":true,"made":false}"""))
            .put(JSONObject("""{"id":"p","name":"Camping","groceries":false,"made":true,"private":false}"""))
            .put(JSONObject("""{"id":"s","name":"Packing","groceries":false,"made":true}"""))
            .put(JSONObject("""{"id":"u","name":"Unused","groceries":false,"made":false}"""))
            .put(JSONObject("""{"id":"a","name":"Surprises","groceries":false,"made":true,"private":true}"""))
        repeat(raw.length()) { raw.getJSONObject(it).put("to_get", 0).put("added_by", JSONArray()) }
        val summaries = ListsJson.parseSummaries(JSONObject().put("lists", raw))
        val filtered = ScreenReading.filterScreenLists(summaries)
        assertEquals(listOf("g", "p", "s"), filtered.map { it.id })
    }

    @Test
    fun orderChildrenByChartKeepsAdultsFirstThenChartChildrenThenAnimals() {
        val people = listOf(
            ScreenPerson("sam", "Sam", null, PersonColour.Teal, PersonKind.Adult),
            ScreenPerson("eli", "Eli", null, PersonColour.Orange, PersonKind.Child),
            ScreenPerson("nora", "Nora", null, PersonColour.Violet, PersonKind.Child),
            ScreenPerson("dog", "Biscuit", null, PersonColour.Brown, PersonKind.Animal),
        )
        val ordered = ScreenReading.orderChildrenByChart(people, listOf("nora", "eli"))
        assertEquals(listOf("sam", "nora", "eli", "dog"), ordered.map { it.id })
    }

    @Test
    fun dayColumnsSplitsNonContiguousRunsAndExpandsHours() {
        assertEquals(emptyList<IntRange>(), DayColumns.columnRuns(emptyList()))
        assertEquals(listOf(0..0, 2..2), DayColumns.columnRuns(listOf(0, 2)))
        assertEquals(listOf(0..1, 3..4), DayColumns.columnRuns(listOf(4, 1, 3, 0, 1)))
        assertEquals(listOf(0..3), DayColumns.columnRuns(listOf(0, 1, 2, 3)))

        val today = LocalDate.parse("2026-11-26")
        assertEquals(7..21, DayColumns.hours(emptyList()))
        val earlyLate = listOf(
            ScreenEvent("1", today, 5 * 60 + 30, 6 * 60 + 30, "Early run", null, emptyList(), null),
            ScreenEvent("2", today, 21 * 60 + 15, 22 * 60 + 30, "Late flight", null, emptyList(), null),
        )
        assertEquals(5..23, DayColumns.hours(earlyLate))
    }

    @Test
    fun pictureFileIdAndDownsamplingCalculations() {
        assertTrue(Pictures.isFileId("0123456789abcdef0123456789abcdef"))
        assertFalse(Pictures.isFileId("person-07"))
        assertFalse(Pictures.isFileId("0123456789ABCDEF0123456789ABCDEF"))
        assertFalse(Pictures.isFileId("too-short"))
        assertFalse(Pictures.isFileId(null))

        assertEquals(1, Pictures.calculateInSampleSize(200, 200, 200))
        assertEquals(4, Pictures.calculateInSampleSize(1200, 900, 200))
        assertEquals(8, Pictures.calculateInSampleSize(4000, 3000, 250))
    }

    @Test
    fun allDayEventsKeepSingleDayInclusiveAndMultiDayExclusiveSpans() {
        val startDay = LocalDate.parse("2026-11-28")
        val items = JSONArray()
            // Inclusive single-day all-day event where starts == ends (must NOT vanish).
            .put(JSONObject("""{"event":"same-day","starts":"2026-11-29","ends":"2026-11-29","all_day":true,"title":"Grandma's birthday","for_whom":[{"entity":"sam"}],"gone":false,"status":"confirmed"}"""))
            // Exclusive single-day all-day event (starts + 1 day).
            .put(JSONObject("""{"event":"excl-one","starts":"2026-11-28","ends":"2026-11-29","all_day":true,"title":"Trash day","for_whom":[],"gone":false,"status":"confirmed"}"""))
            // Exclusive two-day all-day event (Nov 29..Dec 01 -> Nov 29 & Nov 30).
            .put(JSONObject("""{"event":"multi","starts":"2026-11-29","ends":"2026-12-01","all_day":true,"title":"Fall break","for_whom":[{"entity":"eli"}],"gone":false,"status":"confirmed"}"""))
        val people = listOf(
            ScreenPerson("sam", "Sam", null, PersonColour.Teal, PersonKind.Adult),
            ScreenPerson("eli", "Eli", null, PersonColour.Orange, PersonKind.Child),
        )
        val week = (0L until 4L).map { startDay.plusDays(it) } // Nov 28, Nov 29, Nov 30, Dec 1
        val days = ScreenReading.events(agenda(items), week, people)

        assertEquals(listOf("Trash day"), days[0].second.map { it.title })
        assertEquals(listOf("Fall break", "Grandma's birthday"), days[1].second.map { it.title })
        assertEquals(listOf("Fall break"), days[2].second.map { it.title })
        assertEquals(emptyList<String?>(), days[3].second.map { it.title })
    }

    @Test
    fun dayLayoutAddsHouseholdColumnAndComputesNonOverlappingLanes() {
        val today = LocalDate.parse("2026-11-26")
        val family = listOf(
            ScreenPerson("sam", "Sam", null, PersonColour.Teal, PersonKind.Adult),
            ScreenPerson("jo", "Jo", null, PersonColour.Violet, PersonKind.Adult),
            ScreenPerson("eli", "Eli", null, PersonColour.Orange, PersonKind.Child),
        )

        // When every timed event is tagged (or for everyone), no Household column is added.
        val taggedOnly = listOf(
            ScreenEvent("e1", today, 9 * 60, 10 * 60, "Dentist", null, listOf("sam"), null),
            ScreenEvent("e2", today, 18 * 60, 19 * 60, "Family dinner", null, listOf("sam", "jo", "eli"), null),
        )
        val noHousehold = DayColumns.layout(taggedOnly, family)
        assertFalse(noHousehold.hasUntagged)
        assertEquals(3, noHousehold.columnCount)
        assertEquals(0..2, noHousehold.blocks.first { it.event.id == "e2" }.run)

        // Untagged timed events create a trailing Household column (index 3) instead of spanning everyone.
        val withUntaggedAndOverlaps = listOf(
            // Sam has 3 events in a cluster: A (9-11), B (9-10), C (10-11) -> A lane 0/2, B lane 1/2, C reuses lane 1/2.
            ScreenEvent("sam-a", today, 9 * 60, 11 * 60, "Workshop", null, listOf("sam"), null),
            ScreenEvent("sam-b", today, 9 * 60, 10 * 60, null, null, emptyList(), "sam"),
            ScreenEvent("sam-c", today, 10 * 60, 11 * 60, "Call", null, listOf("sam"), null),
            // Separate afternoon event for Sam gets full width (lane 0/1).
            ScreenEvent("sam-pm", today, 15 * 60, 16 * 60, "Pickup", null, listOf("sam"), null),
            // Two concurrent untagged household events share the Household column (index 3) side-by-side.
            ScreenEvent("hh-1", today, 13 * 60, 14 * 60, "Plumber", null, emptyList(), null),
            ScreenEvent("hh-2", today, 13 * 60 + 30, 14 * 60 + 30, "Package delivery", null, emptyList(), null),
        )
        val layout = DayColumns.layout(withUntaggedAndOverlaps, family)
        assertTrue(layout.hasUntagged)
        assertEquals(4, layout.columnCount)

        val byEvent = layout.blocks.associateBy { it.event.id }
        // Sam's overlapping cluster packs into 2 lanes with reuse (shorter 9-10 takes lane 0, 9-11 takes lane 1, 10-11 reuses lane 0).
        assertEquals(0..0, byEvent.getValue("sam-b").run)
        assertEquals(0, byEvent.getValue("sam-b").lane)
        assertEquals(2, byEvent.getValue("sam-b").laneCount)

        assertEquals(0..0, byEvent.getValue("sam-a").run)
        assertEquals(1, byEvent.getValue("sam-a").lane)
        assertEquals(2, byEvent.getValue("sam-a").laneCount)

        assertEquals(0..0, byEvent.getValue("sam-c").run)
        assertEquals(0, byEvent.getValue("sam-c").lane)
        assertEquals(2, byEvent.getValue("sam-c").laneCount)

        // Afternoon event is alone in its cluster.
        assertEquals(0, byEvent.getValue("sam-pm").lane)
        assertEquals(1, byEvent.getValue("sam-pm").laneCount)

        // Untagged household events sit in column 3 side-by-side.
        assertEquals(3..3, byEvent.getValue("hh-1").run)
        assertEquals(3..3, byEvent.getValue("hh-2").run)
        assertEquals(2, byEvent.getValue("hh-1").laneCount)
        assertEquals(2, byEvent.getValue("hh-2").laneCount)
        assertEquals(setOf(0, 1), setOf(byEvent.getValue("hh-1").lane, byEvent.getValue("hh-2").lane))

        // Partially overlapping multi-column run (Sam+Jo 17-18) vs Jo solo (17:30-18:30) splits so Jo's column has 2 lanes.
        val partialOverlap = DayColumns.layout(
            listOf(
                ScreenEvent("both", today, 17 * 60, 18 * 60, "Parent-teacher evening", null, listOf("sam", "jo"), null),
                ScreenEvent("jo-solo", today, 17 * 60 + 30, 18 * 60 + 30, "Yoga", null, listOf("jo"), null),
            ),
            family,
        )
        val joBlocks = partialOverlap.blocks.filter { 1 in it.run }
        assertEquals(2, joBlocks.size)
        assertTrue(joBlocks.all { it.run == 1..1 && it.laneCount == 2 })
        assertEquals(setOf(0, 1), joBlocks.map { it.lane }.toSet())
    }

    @Test
    fun wordsNeverGoUnderTheIpadsFloorExceptOnASevenInchFrame() {
        val tablet10 = ScreenMetrics(1280f, 800f)
        assertTrue(tablet10.short)
        assertTrue(tablet10.compact)
        // An event title (28) stays at 25 or more, as on an 11" iPad.
        assertEquals(0.9f, tablet10.t, 0.001f)
        assertTrue(28f * tablet10.t >= 25f)
        val frame7 = ScreenMetrics(854f, 480f)
        assertEquals(0.68f, frame7.t, 0.001f)

        val tablet13 = ScreenMetrics(1376f, 1032f)
        assertFalse(tablet13.short)
        assertFalse(tablet13.compact)
        assertEquals(1.0f, tablet13.t, 0.001f)
    }

    @Test
    fun wallClockAndDayHeadingWords() {
        assertEquals("7:42", ScreenWords.clock(19, 42))
        assertEquals("12:05", ScreenWords.clock(0, 5))
        assertEquals("9 am", ScreenWords.time(9 * 60))
        assertEquals("4:30 pm", ScreenWords.time(16 * 60 + 30))

        val today = LocalDate.parse("2026-11-26")
        assertEquals("Today", ScreenWords.dayHeading(today, today))
        assertEquals("Tomorrow", ScreenWords.dayHeading(today.plusDays(1), today))
        assertEquals("Saturday, November 28", ScreenWords.dayHeading(today.plusDays(2), today))
    }

    @Test
    fun monthGridRespectsWeekStartAndFormatsTitles() {
        // November 2026 starts on Sunday (30 days).
        val sunDays = ScreenMonthGrid.days(2026, 11, weekStartsMonday = false)
        assertEquals(35, sunDays.size)
        assertEquals(LocalDate.of(2026, 11, 1), sunDays.first())
        assertEquals(LocalDate.of(2026, 12, 5), sunDays.last())
        assertEquals("Sun", ScreenMonthGrid.headers(false).first())

        val monDays = ScreenMonthGrid.days(2026, 11, weekStartsMonday = true)
        assertEquals(42, monDays.size)
        assertEquals(LocalDate.of(2026, 10, 26), monDays.first())
        assertEquals(LocalDate.of(2026, 12, 6), monDays.last())
        assertEquals("Mon", ScreenMonthGrid.headers(true).first())

        assertEquals("November", ScreenMonthGrid.title(2026, 11, todayYear = 2026))
        assertEquals("January 2027", ScreenMonthGrid.title(2027, 1, todayYear = 2026))
    }

    @Test
    fun eventsPreserveEventIdAndHomefellowOwnershipForWallEditing() {
        val today = LocalDate.parse("2026-11-26")
        val items = JSONArray()
            .put(JSONObject("""{"event":"hf-1","starts":"2026-11-26T10:00","ends":"2026-11-26T11:00","all_day":false,"title":"Playdate","for_whom":[],"gone":false,"status":"confirmed"}"""))
            .put(JSONObject("""{"event":"ext-1","starts":"2026-11-26T14:00","ends":"2026-11-26T15:00","all_day":false,"title":"Dentist","calendar":{"id":"c1","name":"Family","colour":"#1383CA","busy_only":false},"for_whom":[],"gone":false,"status":"confirmed"}"""))
        val days = ScreenReading.events(agenda(items), listOf(today), emptyList())
        val evs = days.single().second
        assertEquals(2, evs.size)
        assertEquals("hf-1", evs[0].eventId)
        assertTrue(evs[0].isHomefellows)
        assertEquals("ext-1", evs[1].eventId)
        assertEquals("#1383CA", evs[1].calendarColour)
        assertFalse(evs[1].isHomefellows)
    }

    @Test
    fun aBirthdayMadeByTheRuleIsHomefellowsOwnAsOnTheIpad() {
        val today = LocalDate.parse("2026-11-26")
        val items = JSONArray()
            .put(JSONObject("""{"event":"bd-1","starts":"2026-11-26","ends":"2026-11-27","all_day":true,"title":"Nora's birthday","made_by":"birthday","for_whom":[],"gone":false,"status":"confirmed"}"""))
        val ev = ScreenReading.events(agenda(items), listOf(today), emptyList()).single().second.single()
        assertTrue(ev.isHomefellows)
    }

    @Test
    fun weatherParsersCoarsenCoordsAndMapWmoCodes() {
        val geoJson = """{"results":[{"id":4887398,"name":"Chicago","admin1":"Illinois","country":"United States","latitude":41.8781136,"longitude":-87.6297982}]}"""
        val places = org.homefellow.app.core.WeatherClient.parseGeocode(geoJson)
        assertEquals(1, places.size)
        assertEquals("Chicago, Illinois", places[0].label)
        assertEquals("41.88", places[0].coarseLat)
        assertEquals("-87.63", places[0].coarseLon)

        val forecastJson = """{"current":{"temperature_2m":63.7,"weather_code":2,"is_day":1},"daily":{"time":["2026-11-26","2026-11-27"],"weather_code":[2,61],"temperature_2m_max":[68.2,55.4],"temperature_2m_min":[48.1,41.9],"precipitation_probability_max":[10,80]}}"""
        val forecast = org.homefellow.app.core.WeatherClient.parseForecast(forecastJson, "Chicago, Illinois", "f", t0)
        assertEquals(64, forecast?.currentTemp)
        assertEquals(2, forecast?.days?.size)
        assertEquals(68, forecast?.days?.get(0)?.high)
        assertEquals(80, forecast?.days?.get(1)?.precipChance)
        assertEquals("Rain", org.homefellow.app.design.WeatherCodes.describe(61).label)
        assertEquals("Clear", org.homefellow.app.design.WeatherCodes.describe(0, isDay = false).label)
    }

    @Test
    fun restingPhotoRulesCycleShuffleAndFormatSummary() {
        assertNull(RestingPhotoRules.photoIndex(0, t0, t0, 60, 42L, shuffle = true))
        assertEquals(0, RestingPhotoRules.photoIndex(1, t0, t0.plusSeconds(500), 30, 42L, shuffle = true))

        // Sequential order advances every intervalSeconds.
        assertEquals(0, RestingPhotoRules.photoIndex(3, t0, t0, 60, 7L, shuffle = false))
        assertEquals(1, RestingPhotoRules.photoIndex(3, t0, t0.plusSeconds(65), 60, 7L, shuffle = false))
        assertEquals(0, RestingPhotoRules.photoIndex(3, t0, t0.plusSeconds(185), 60, 7L, shuffle = false))

        // Shuffle visits every photo once per cycle and avoids repeating the last photo across cycles.
        val c0 = RestingPhotoRules.shuffledOrder(5, 99L, 0L)
        val c1 = RestingPhotoRules.shuffledOrder(5, 99L, 1L)
        assertEquals(setOf(0, 1, 2, 3, 4), c0.toSet())
        assertEquals(setOf(0, 1, 2, 3, 4), c1.toSet())
        assertTrue(c0.last() != c1.first())

        assertEquals("Paintings", RestingPhotoRules.summary(enabled = false, count = 8, intervalSeconds = 60))
        assertEquals("Paintings", RestingPhotoRules.summary(enabled = true, count = 0, intervalSeconds = 60))
        assertEquals("1 photo · Every 30 sec", RestingPhotoRules.summary(enabled = true, count = 1, intervalSeconds = 30))
        assertEquals("12 photos · Every 3 min", RestingPhotoRules.summary(enabled = true, count = 12, intervalSeconds = 180))
    }
}

class MonthLabelsTest {
    @org.junit.Test fun tallNamesCannotDisplaceEventsOrTheirOverflowCount() {
        org.junit.Assert.assertEquals(MonthLabels(2, 1), monthLabels(2, 3, 80f, 20f, 1f))
        org.junit.Assert.assertEquals(MonthLabels(2, 2), monthLabels(2, 3, 100f, 20f, 1f))
        org.junit.Assert.assertEquals(MonthLabels(2, 0), monthLabels(6, 3, 100f, 20f, 1f))
        org.junit.Assert.assertEquals(MonthLabels(3, 0), monthLabels(6, 3, 114f, 20f, 1f))
        org.junit.Assert.assertEquals(MonthLabels(0, 0), monthLabels(6, 3, 45f, 20f, 1f))
    }
}
