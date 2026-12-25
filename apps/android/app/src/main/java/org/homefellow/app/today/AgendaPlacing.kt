package org.homefellow.app.today

import org.homefellow.app.core.HouseholdTime
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.YearMonth
import java.time.ZoneId
import java.util.Locale

/** Week and Month calendar grid calculations (matching iOS `TodayDays`). */
object TodayDays {
    fun firstDayOfWeek(weekStarts: String?): DayOfWeek =
        if (weekStarts.equals("sunday", ignoreCase = true)) DayOfWeek.SUNDAY else DayOfWeek.MONDAY

    fun weekStart(of: LocalDate, weekStarts: String? = "monday"): LocalDate {
        val first = firstDayOfWeek(weekStarts)
        val diff = (of.dayOfWeek.value - first.value + 7) % 7
        return of.minusDays(diff.toLong())
    }

    fun week(of: LocalDate, weekStarts: String? = "monday"): List<LocalDate> {
        val start = weekStart(of, weekStarts)
        return (0L until 7L).map { start.plusDays(it) }
    }

    /** Full weeks spanning a month; cells outside the month are null. */
    fun monthGrid(year: Int, month: Int, weekStarts: String? = "monday"): List<List<LocalDate?>> {
        val ym = YearMonth.of(year, month)
        val first = ym.atDay(1)
        val last = ym.atEndOfMonth()
        val weeks = mutableListOf<List<LocalDate?>>()
        var cursor = weekStart(first, weekStarts)
        while (!cursor.isAfter(last)) {
            weeks += (0L until 7L).map { i ->
                val d = cursor.plusDays(i)
                if (d.year == year && d.monthValue == month) d else null
            }
            cursor = cursor.plusDays(7)
        }
        return weeks
    }

    fun addMonths(year: Int, month: Int, delta: Int): Pair<Int, Int> {
        val ym = YearMonth.of(year, month).plusMonths(delta.toLong())
        return ym.year to ym.monthValue
    }
}

/** Time-slot block used by [AgendaPlacing.columns] for side-by-side overlap layout. */
data class TimelineSpan(
    val id: String,
    val startMinutes: Int,
    val endMinutes: Int,
)

/** Column assignment for one overlapping timeline block. */
data class ColumnPlacement(
    val column: Int,
    val totalColumns: Int,
)

/** Placing agenda items onto days and day-timeline columns (matching iOS `AgendaPlacing`). */
object AgendaPlacing {
    /** Inclusive day range an item covers on the household's wall. */
    fun daysRange(item: AgendaItem): ClosedRange<LocalDate>? {
        val s = item.startTime ?: return null
        val e = item.endTime
        return when {
            s is EventWallTime.AllDay && e is EventWallTime.AllDay -> {
                val last = e.day.minusDays(1)
                s.day..if (last.isBefore(s.day)) s.day else last
            }
            s is EventWallTime.Timed && e is EventWallTime.Timed -> {
                val lastDay = if (e.hour == 0 && e.minute == 0 && e.day.isAfter(s.day)) e.day.minusDays(1) else e.day
                s.day..if (lastDay.isBefore(s.day)) s.day else lastDay
            }
            else -> s.day..s.day
        }
    }

    /** Indexes every item under every day it touches (up to 400 days), sorted for display. */
    fun index(items: List<AgendaItem>): Map<LocalDate, List<AgendaItem>> {
        val by = LinkedHashMap<LocalDate, MutableList<AgendaItem>>()
        for (item in items) {
            val range = daysRange(item) ?: continue
            var d = range.start
            var steps = 0
            while (!d.isAfter(range.endInclusive) && steps < 400) {
                by.getOrPut(d) { mutableListOf() }.add(item)
                d = d.plusDays(1)
                steps++
            }
        }
        return by.mapValues { (day, list) -> sortedForDay(list, day) }
    }

    /** Items placed once on their first day in `[from, through]`. */
    fun byDay(
        items: List<AgendaItem>,
        from: LocalDate,
        through: LocalDate? = null,
    ): List<Pair<LocalDate, List<AgendaItem>>> {
        val placed = LinkedHashMap<LocalDate, MutableList<AgendaItem>>()
        for (item in items) {
            val span = daysRange(item) ?: continue
            if (span.endInclusive.isBefore(from)) continue
            val day = if (span.start.isBefore(from)) from else span.start
            if (through != null && day.isAfter(through)) continue
            placed.getOrPut(day) { mutableListOf() }.add(item)
        }
        return placed.keys.sorted().map { d -> d to sortedForDay(placed[d].orEmpty(), d) }
    }

    fun on(day: LocalDate, items: List<AgendaItem>): List<AgendaItem> =
        sortedForDay(items.filter { daysRange(it)?.contains(day) == true }, day)

    private fun sortedForDay(items: List<AgendaItem>, day: LocalDate): List<AgendaItem> =
        items.withIndex()
            .sortedWith(compareBy<IndexedValue<AgendaItem>> { sortKey(it.value, day) }.thenBy { it.index })
            .map { it.value }

    private fun sortKey(item: AgendaItem, day: LocalDate): Int {
        val span = daysRange(item) ?: return 300_000
        if (span.start.isBefore(day)) return 0
        if (item.allDay) return 1
        val s = item.startTime
        return if (s is EventWallTime.Timed) 20_000 + s.hour * 60 + s.minute else 2
    }

    /** True if the item belongs in the top banner on DayScreen (all-day, carried over, or multi-day). */
    fun isTopOfDay(item: AgendaItem, onDay: LocalDate): Boolean {
        if (item.allDay) return true
        val s = item.startTime as? EventWallTime.Timed ?: return true
        if (s.day.isBefore(onDay)) return true
        val e = item.endTime as? EventWallTime.Timed
        if (e != null && TodayWords.crossesMoreThanMidnight(s, e)) return true
        return false
    }

    /** Minutes since midnight for a timed item on [onDay], clamped to at least 15 minutes. */
    fun minutes(item: AgendaItem, onDay: LocalDate): Pair<Int, Int>? {
        val s = item.startTime as? EventWallTime.Timed ?: return null
        if (s.day != onDay) return null
        val start = s.hour * 60 + s.minute
        val e = item.endTime as? EventWallTime.Timed
        val end = if (e != null && e.day == onDay) e.hour * 60 + e.minute else 24 * 60
        return start to maxOf(end, start + 15)
    }

    /** Side-by-side column assignment for overlapping timeline blocks (matching iOS `AgendaPlacing.columns`). */
    fun columns(blocks: List<TimelineSpan>): Map<String, ColumnPlacement> {
        val sorted = blocks.sortedWith(
            compareBy<TimelineSpan> { it.startMinutes }
                .thenBy { it.endMinutes }
                .thenBy { it.id },
        )
        val result = LinkedHashMap<String, ColumnPlacement>()
        val cluster = mutableListOf<Pair<String, Int>>()
        val columnEnds = mutableListOf<Int>()
        var clusterEnd = Int.MIN_VALUE

        fun closeCluster() {
            if (cluster.isEmpty()) return
            val total = columnEnds.size.coerceAtLeast(1)
            for ((id, col) in cluster) {
                result[id] = ColumnPlacement(column = col, totalColumns = total)
            }
            cluster.clear()
            columnEnds.clear()
        }

        for (b in sorted) {
            if (b.startMinutes >= clusterEnd) closeCluster()
            val freeCol = columnEnds.indexOfFirst { it <= b.startMinutes }
            if (freeCol >= 0) {
                columnEnds[freeCol] = b.endMinutes
                cluster.add(b.id to freeCol)
            } else {
                columnEnds.add(b.endMinutes)
                cluster.add(b.id to (columnEnds.size - 1))
            }
            clusterEnd = maxOf(clusterEnd, b.endMinutes)
        }
        closeCluster()
        return result
    }
}

/** Selection helper for Today's "What needs you" section. */
object NeedsYou {
    const val MAX_ROWS = 5
    const val MAX_UNDATED = 3

    fun pick(list: List<DueTodo>): Pair<List<DueTodo>, Int> {
        val open = list.filter { it.open && !it.done && it.stopped == null }
        val dated = open.filter { it.due != null }
        val undated = open.filter { it.due == null }.take(MAX_UNDATED)
        val wanted = dated + undated
        val rows = wanted.take(MAX_ROWS)
        return rows to (wanted.size - rows.size).coerceAtLeast(0)
    }
}

/** Helpers for creating event start/end times and quick day taps. */
object EventTimes {
    /** Equal times mean a full day. The date builder retains any further days on an edit. */
    fun movedEnd(start: LocalTime, end: LocalTime, newStart: LocalTime): LocalTime =
        newStart.plusSeconds((end.toSecondOfDay() - start.toSecondOfDay()).toLong())

    fun startHour(nowHour: Int): Int = (nowHour + 1).coerceAtMost(23)

    fun dayTaps(today: LocalDate): List<LocalDate> = (0L until 4L).map { today.plusDays(it) }

    fun buildTimes(
        day: LocalDate,
        allDay: Boolean,
        startHour: Int,
        startMinute: Int,
        endHour: Int,
        endMinute: Int,
    ): Pair<EventWallTime, EventWallTime> {
        if (allDay) {
            return EventWallTime.AllDay(day) to EventWallTime.AllDay(day.plusDays(1))
        }
        val start = EventWallTime.Timed(LocalDateTime.of(day, LocalTime.of(startHour, startMinute)))
        val startMin = startHour * 60 + startMinute
        val endMin = endHour * 60 + endMinute
        val endDay = if (endMin <= startMin) day.plusDays(1) else day
        val end = EventWallTime.Timed(LocalDateTime.of(endDay, LocalTime.of(endHour, endMinute)))
        return start to end
    }

    /**
     * The times an edit saves, keeping an event of several days its length: the sheet shows only the first day and
     * the hours, so the days past what [buildTimes] makes ride along, moved with the first day. An all-day event of
     * three days stays three days; a timed one from Friday 6 pm to Sunday 11 am stays so unless its hours change,
     * and then keeps its extra days. Changing between all-day and timed starts afresh.
     */
    fun buildTimesKeepingLength(
        was: Pair<EventWallTime, EventWallTime>?,
        wasAllDay: Boolean,
        day: LocalDate,
        allDay: Boolean,
        startHour: Int,
        startMinute: Int,
        endHour: Int,
        endMinute: Int,
    ): Pair<EventWallTime, EventWallTime> {
        val built = buildTimes(day, allDay, startHour, startMinute, endHour, endMinute)
        val (wasStart, wasEnd) = was ?: return built
        if (wasAllDay != allDay) return built
        // What the sheet would have built for the event as it was: anything past it is the event's own extra length.
        val wasBuilt = if (allDay) {
            buildTimes(wasStart.day, true, 0, 0, 0, 0)
        } else {
            val s = wasStart as? EventWallTime.Timed ?: return built
            val e = wasEnd as? EventWallTime.Timed ?: return built
            buildTimes(s.day, false, s.hour, s.minute, e.hour, e.minute)
        }
        val extraDays = java.time.temporal.ChronoUnit.DAYS.between(wasBuilt.second.day, wasEnd.day)
        if (extraDays <= 0L) return built
        val end = when (val e = built.second) {
            is EventWallTime.AllDay -> EventWallTime.AllDay(e.day.plusDays(extraDays))
            is EventWallTime.Timed -> EventWallTime.Timed(e.dateTime.plusDays(extraDays))
        }
        return built.first to end
    }
}

/**
 * Breaks sorted agenda days into the next 35 days day-by-day, then `"Later"` and each month by name
 * across the full 365-day window (matching iOS `AgendaBreaks`).
 */
sealed class AgendaBreakEntry {
    data object Later : AgendaBreakEntry()
    data class Month(val year: Int, val month: Int, val title: String) : AgendaBreakEntry()
    data class Day(val date: LocalDate) : AgendaBreakEntry()
}

object AgendaBreaks {
    const val NEAR_DAYS: Long = 35L
    const val WINDOW_DAYS: Long = 365L

    fun layout(days: List<LocalDate>, today: LocalDate): List<AgendaBreakEntry> {
        val out = mutableListOf<AgendaBreakEntry>()
        val laterStart = today.plusDays(NEAR_DAYS)
        var currentMonth: Pair<Int, Int>? = null
        for (d in days.sorted().distinct()) {
            if (d.isBefore(today)) continue
            if (!d.isBefore(laterStart)) {
                if (currentMonth == null) {
                    out += AgendaBreakEntry.Later
                }
                val ym = d.year to d.monthValue
                if (currentMonth != ym) {
                    currentMonth = ym
                    out += AgendaBreakEntry.Month(d.year, d.monthValue, TodayWords.monthTitle(d.year, d.monthValue))
                }
            }
            out += AgendaBreakEntry.Day(d)
        }
        return out
    }

    /** Collects all days in `[today, today + windowDays]` with at least one event or open to-do. */
    fun agendaDays(
        today: LocalDate,
        byDay: Map<LocalDate, List<AgendaItem>>,
        todosOnDay: Map<LocalDate, List<DueTodo>>,
        windowDays: Long = WINDOW_DAYS,
    ): List<LocalDate> {
        val end = today.plusDays(windowDays)
        val set = sortedSetOf<LocalDate>()
        byDay.forEach { (d, list) ->
            if (!d.isBefore(today) && !d.isAfter(end) && list.isNotEmpty()) set.add(d)
        }
        todosOnDay.forEach { (d, list) ->
            if (!d.isBefore(today) && !d.isAfter(end) && list.isNotEmpty()) set.add(d)
        }
        return set.toList()
    }
}

/** Pure builder for `take_calendar_reading` payloads matching `crates/core/src/calendar.rs` (`#[serde(deny_unknown_fields)]`). */
object CalendarReadingBuilder {
    const val MAX_NOTES_CODEPOINTS = 4_001

    fun trimNotes(text: String?, busyOnly: Boolean): String {
        if (busyOnly || text.isNullOrEmpty()) return ""
        val cpCount = text.codePointCount(0, text.length)
        if (cpCount <= MAX_NOTES_CODEPOINTS) return text
        val endIdx = text.offsetByCodePoints(0, MAX_NOTES_CODEPOINTS)
        return text.substring(0, endIdx)
    }

    fun formatColorHex(colorInt: Int): String =
        String.format(Locale.US, "#%06X", colorInt and 0xFFFFFF)

    fun buildReading(
        calendarKey: String,
        calendarName: String,
        calendarColourHex: String?,
        accountName: String?,
        fromDay: LocalDate,
        toDay: LocalDate,
        zone: ZoneId,
        events: List<Map<String, Any?>>,
        confirmedNew: Boolean = false,
        partPass: String? = null,
        partLast: Boolean = true,
    ): Map<String, Any?> {
        val fromAt = HouseholdTime.moment(fromDay.atStartOfDay(zone).toInstant())
        val toAt = HouseholdTime.moment(toDay.plusDays(1).atStartOfDay(zone).toInstant())
        val calMap = buildMap<String, Any?> {
            put("key", calendarKey)
            put("name", calendarName.ifBlank { "Calendar" })
            if (!calendarColourHex.isNullOrBlank()) put("colour", calendarColourHex)
            if (!accountName.isNullOrBlank()) put("account", accountName)
            if (confirmedNew) put("confirmed_new", true)
        }
        return buildMap {
            put("calendar", calMap)
            put("from", fromDay.toString())
            put("to", toDay.toString())
            put("from_at", fromAt)
            put("to_at", toAt)
            put("permission", true)
            put("finished", true)
            if (partPass != null) {
                put("part", mapOf("pass" to partPass, "last" to partLast))
            }
            put("events", events)
        }
    }
}
