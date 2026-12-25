package org.homefellow.app.today

import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale

/** Plain, warm English formatting for Today, events, and dates (matching iOS `TodayWords`). */
object TodayWords {
    private val longDayFmt = DateTimeFormatter.ofPattern("EEEE, MMMM d", Locale.US)
    private val weekdayFmt = DateTimeFormatter.ofPattern("EEEE", Locale.US)
    private val shortWeekdayFmt = DateTimeFormatter.ofPattern("EEE", Locale.US)
    private val narrowWeekdayFmt = DateTimeFormatter.ofPattern("EEEEE", Locale.US)
    private val monthDayFmt = DateTimeFormatter.ofPattern("MMMM d", Locale.US)
    private val shortMonthDayFmt = DateTimeFormatter.ofPattern("MMM d", Locale.US)
    private val monthYearFmt = DateTimeFormatter.ofPattern("MMMM yyyy", Locale.US)

    fun clock(hour: Int, minute: Int, inRange: Boolean = false, half: Boolean = true): String {
        val h = if (hour % 12 == 0) 12 else hour % 12
        val m = when {
            minute == 0 && inRange -> ""
            minute == 0 -> ":00"
            else -> String.format(Locale.US, ":%02d", minute)
        }
        val suffix = if (half) (if (hour < 12) " am" else " pm") else ""
        return "$h$m$suffix"
    }

    fun range(start: EventWallTime.Timed, end: EventWallTime.Timed): String {
        if (end <= start) return clock(start.hour, start.minute)
        val sameHalf = (start.hour < 12) == (end.hour < 12) && end.day == start.day
        return "${clock(start.hour, start.minute, inRange = true, half = !sameHalf)} to ${clock(end.hour, end.minute, inRange = true)}"
    }

    fun crossesMoreThanMidnight(start: EventWallTime.Timed, end: EventWallTime.Timed): Boolean {
        if (end.day <= start.day) return false
        if (end.day == start.day.plusDays(1)) {
            return end.hour * 60 + end.minute >= start.hour * 60 + start.minute
        }
        return true
    }

    fun time(item: AgendaItem): String {
        val s = item.startTime
        if (item.allDay || s !is EventWallTime.Timed) return "All day"
        val e = item.endTime
        if (e !is EventWallTime.Timed) return clock(s.hour, s.minute)
        return if (crossesMoreThanMidnight(s, e)) "From ${clock(s.hour, s.minute, inRange = true)}" else range(s, e)
    }

    fun until(item: AgendaItem, onDay: LocalDate): String? {
        val s = item.startTime
        val e = item.endTime
        return when {
            s is EventWallTime.AllDay && e is EventWallTime.AllDay -> {
                val last = e.day.minusDays(1)
                if (last.isAfter(s.day)) "Until ${longDay(last)}" else null
            }
            s is EventWallTime.Timed && e is EventWallTime.Timed -> when {
                !onDay.isAfter(s.day) ->
                    if (crossesMoreThanMidnight(s, e)) "Until ${longDay(e.day)}, ${clock(e.hour, e.minute, inRange = true)}" else null
                e.day == onDay -> "Until ${clock(e.hour, e.minute, inRange = true)}"
                else -> "Until ${longDay(e.day)}, ${clock(e.hour, e.minute, inRange = true)}"
            }
            else -> null
        }
    }

    fun whenText(item: AgendaItem): String {
        val s = item.startTime
        val e = item.endTime
        return when {
            s is EventWallTime.AllDay && e is EventWallTime.AllDay -> {
                val last = e.day.minusDays(1)
                if (last.isAfter(s.day)) "${longDay(s.day)} to ${longDay(last)}" else "${longDay(s.day)}, all day"
            }
            s is EventWallTime.Timed && e is EventWallTime.Timed -> {
                if (crossesMoreThanMidnight(s, e)) {
                    "${longDay(s.day)}, ${clock(s.hour, s.minute, inRange = true)} to ${longDay(e.day)}, ${clock(e.hour, e.minute, inRange = true)}"
                } else {
                    "${longDay(s.day)}, ${range(s, e)}"
                }
            }
            s is EventWallTime.Timed -> "${longDay(s.day)}, ${clock(s.hour, s.minute)}"
            s is EventWallTime.AllDay -> "${longDay(s.day)}, all day"
            else -> ""
        }
    }

    fun busyTitle(item: AgendaItem): String {
        val owner = item.calendar?.busyOwner?.name ?: item.calendar?.whose?.name ?: "Someone"
        return "$owner is busy"
    }

    fun title(item: AgendaItem): String = if (item.isBusyOnly) busyTitle(item) else item.title.orEmpty().ifBlank { "Untitled event" }

    fun weekLine(item: AgendaItem, onDay: LocalDate): String {
        if (item.allDay) return "All day"
        val s = item.startTime as? EventWallTime.Timed ?: return ""
        val e = item.endTime as? EventWallTime.Timed
        if (s.day.isBefore(onDay) && e != null) {
            return if (e.day == onDay) "Until ${clock(e.hour, e.minute, inRange = true)}" else "All day"
        }
        return clock(s.hour, s.minute, inRange = true)
    }

    fun dayHeading(day: LocalDate, today: LocalDate): String = when (day) {
        today -> "Today"
        today.plusDays(1) -> "Tomorrow"
        else -> longDay(day)
    }

    fun dayName(day: LocalDate, today: LocalDate): String = when {
        day == today -> "today"
        day == today.plusDays(1) -> "tomorrow"
        day.isAfter(today) && day.isBefore(today.plusDays(7)) -> weekday(day)
        else -> monthDay(day)
    }

    fun ownDayName(day: LocalDate, today: LocalDate): String = when (day) {
        today -> "today"
        today.plusDays(1) -> "tomorrow"
        else -> weekday(day)
    }

    fun longDay(day: LocalDate): String = day.format(longDayFmt)
    fun weekday(day: LocalDate): String = day.format(weekdayFmt)
    fun shortWeekday(day: LocalDate): String = day.format(shortWeekdayFmt)
    fun shortDay(day: LocalDate): String = "${shortWeekday(day)} ${day.dayOfMonth}"
    fun stripLetter(day: LocalDate): String = day.format(narrowWeekdayFmt)
    fun monthDay(day: LocalDate): String = day.format(monthDayFmt)
    fun shortMonthDay(day: LocalDate): String = day.format(shortMonthDayFmt)
    fun monthTitle(year: Int, month: Int): String = LocalDate.of(year, month, 1).format(monthYearFmt)

    fun weekRangeTitle(weekDays: List<LocalDate>): String {
        val first = weekDays.firstOrNull() ?: return ""
        val last = weekDays.lastOrNull() ?: return ""
        return when {
            first.year != last.year -> "${shortMonthDay(first)}, ${first.year} – ${shortMonthDay(last)}, ${last.year}"
            first.month != last.month -> "${shortMonthDay(first)} – ${shortMonthDay(last)}, ${last.year}"
            else -> "${shortMonthDay(first)} – ${last.dayOfMonth}, ${last.year}"
        }
    }

    fun joinNames(names: List<String>): String = when (names.size) {
        0 -> ""
        1 -> names[0]
        2 -> "${names[0]} and ${names[1]}"
        else -> names.dropLast(1).joinToString(", ") + ", and " + names.last()
    }

    fun secondLine(names: List<String>, place: String?): String? {
        val parts = buildList {
            if (names.isNotEmpty()) add(joinNames(names))
            if (!place.isNullOrBlank()) add(place)
        }
        return parts.takeIf { it.isNotEmpty() }?.joinToString(" · ")
    }

    fun eventFootFrom(calendarName: String?): String {
        val trimmed = calendarName?.trim().orEmpty()
        if (trimmed.isEmpty()) return "From its calendar."
        if (trimmed.lowercase(Locale.US).endsWith("calendar")) return "From your $trimmed."
        return "From the $trimmed calendar."
    }
}

/** Plain-language repeat rule wording (matching iOS `RepeatWords`). */
object RepeatWords {
    private val order = listOf("monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday")

    fun words(rule: RepeatRule, weekStarts: String? = "monday"): String {
        if (rule.complicated || rule.frequency == null) return "Repeats"
        val n = rule.interval.coerceAtLeast(1)
        val sortedDays = sortedWeekdays(rule.weekdays, weekStarts)
        val dayNames = sortedDays.map { it.replaceFirstChar { c -> c.uppercaseChar() } }
        val dayList = TodayWords.joinNames(dayNames)

        var text = when (rule.frequency.lowercase(Locale.US)) {
            "daily" -> if (n == 1) "Every day" else "Every $n days"
            "weekly" -> when {
                dayNames.isEmpty() -> if (n == 1) "Every week" else "Every $n weeks"
                n == 1 -> "Every $dayList"
                else -> "Every $n weeks on $dayList"
            }
            "monthly" -> {
                val every = if (n == 1) "every month" else "every $n months"
                when {
                    rule.position != null && dayNames.isNotEmpty() -> {
                        val weekdaysOnly = rule.weekdays.map { it.lowercase(Locale.US) }.toSet() == order.take(5).toSet()
                        "The ${position(rule.position)} ${if (weekdaysOnly) "weekday" else dayList} of $every"
                    }
                    rule.daysOfMonth.isNotEmpty() -> {
                        val dom = TodayWords.joinNames(rule.daysOfMonth.map(::dayOfMonth))
                        "${every.replaceFirstChar { it.uppercaseChar() }} on $dom"
                    }
                    else -> every.replaceFirstChar { it.uppercaseChar() }
                }
            }
            "yearly" -> if (n == 1) "Every year" else "Every $n years"
            else -> return "Repeats"
        }

        if (rule.until != null) {
            text += " until ${TodayWords.monthDay(rule.until)}"
        } else if (rule.count != null) {
            text += ", ${rule.count} times"
        }
        return text
    }

    fun sortedWeekdays(days: List<String>, weekStarts: String?): List<String> {
        val week = if (weekStarts.equals("sunday", ignoreCase = true)) {
            listOf("sunday") + order.dropLast(1)
        } else {
            order
        }
        return days.map { it.lowercase(Locale.US) }
            .filter { it in week }
            .distinct()
            .sortedBy { week.indexOf(it) }
    }

    fun position(p: Int): String = when (p) {
        1 -> "first"
        2 -> "second"
        3 -> "third"
        4 -> "fourth"
        5 -> "fifth"
        -1 -> "last"
        -2 -> "second to last"
        else -> if (p > 0) "${p}th" else "${-p}th to last"
    }

    fun dayOfMonth(d: Int): String {
        if (d == -1) return "the last day"
        if (d < 0) return "${position(d)} day"
        val mod100 = d % 100
        val suffix = if (mod100 in 11..13) {
            "th"
        } else {
            when (d % 10) {
                1 -> "st"
                2 -> "nd"
                3 -> "rd"
                else -> "th"
            }
        }
        return "the $d$suffix"
    }

    fun choiceFor(rule: RepeatRule?, start: LocalDate?): EventRepeatChoice? {
        if (rule == null) return EventRepeatChoice.Never
        if (rule.complicated || rule.until != null || rule.count != null || rule.position != null) return null
        val startWeekday = start?.dayOfWeek?.name?.lowercase(Locale.US)
        if (rule.months.isNotEmpty() && !(rule.frequency == "yearly" && rule.months == listOfNotNull(start?.monthValue))) {
            return null
        }
        return when (rule.frequency?.lowercase(Locale.US) to rule.interval) {
            "daily" to 1 -> if (rule.weekdays.isEmpty() && rule.daysOfMonth.isEmpty()) EventRepeatChoice.Daily else null
            "weekly" to 1 -> if (rule.weekdays.isEmpty() || rule.weekdays == listOfNotNull(startWeekday)) EventRepeatChoice.Weekly else null
            "weekly" to 2 -> if (rule.weekdays.isEmpty() || rule.weekdays == listOfNotNull(startWeekday)) EventRepeatChoice.Fortnightly else null
            "monthly" to 1 -> if (rule.weekdays.isEmpty() && (rule.daysOfMonth.isEmpty() || rule.daysOfMonth == listOfNotNull(start?.dayOfMonth))) EventRepeatChoice.Monthly else null
            "yearly" to 1 -> if (rule.weekdays.isEmpty() && (rule.daysOfMonth.isEmpty() || rule.daysOfMonth == listOfNotNull(start?.dayOfMonth))) EventRepeatChoice.Yearly else null
            else -> null
        }
    }
}

/** Plain-language to-do timing and status wording (matching iOS `TodoWords`). */
object TodoWords {
    fun every(length: TodoLength): String =
        if (length.count == 1) "Every ${length.unit.singular}" else "Every ${length.count} ${length.unit.singular}s"

    fun before(days: Int): String = when {
        days <= 0 -> "The same day as"
        days == 1 -> "The day before"
        days == 7 -> "A week before"
        days % 7 == 0 -> "${days / 7} weeks before"
        else -> "$days days before"
    }

    fun next(todo: DueTodo): String? {
        if (todo.target && todo.weekOf != null) return "the week of ${TodayWords.monthDay(todo.weekOf)}"
        return todo.due?.let(TodayWords::monthDay)
    }

    /**
     * "Was due yesterday", "Was due Sunday" (within the week), "Was due November 29" (a week or more back): never
     * the word "overdue", no count (docs/app.md, screen 8 item 4).
     */
    fun wasDue(due: LocalDate, today: LocalDate): String {
        val days = java.time.temporal.ChronoUnit.DAYS.between(due, today)
        return when {
            days <= 1L -> "Was due yesterday"
            days < 7L -> "Was due ${TodayWords.weekday(due)}"
            else -> "Was due ${TodayWords.monthDay(due)}"
        }
    }

    /** A short phrase kept on one line mid-paragraph: "Was due Monday" never leaves "Was" at a line's end. */
    private fun unbroken(phrase: String): String = phrase.replace(' ', '\u00A0')

    fun stopped(reason: String?): String? = when (reason) {
        "event_cancelled" -> "Its event was cancelled"
        "event_gone" -> "Its event is no longer on the calendar"
        "occurrence_skipped" -> "That one was skipped on the calendar"
        "todo_ended" -> "What it was before has ended"
        else -> null
    }

    fun line(
        todo: DueTodo,
        timing: TodoTiming? = null,
        today: LocalDate,
        targetName: (TodoTiming) -> String? = { null },
    ): String? {
        stopped(todo.stopped)?.let { return it }
        // A to-do whose day has passed says so calmly, in the row's usual grey (docs/app.md, screen 8 item 4).
        todo.due?.takeIf { todo.overdue || (!todo.done && it.isBefore(today)) }?.let { return wasDue(it, today) }
        if (todo.repeats || timing?.isRepeating == true) {
            val length = (timing as? TodoTiming.Repeats)?.every ?: todo.repeatsEvery
            val everyText = length?.let(::every)
            val nextText = next(todo) ?: return everyText
            return if (everyText != null) "$everyText, next $nextText" else "Next $nextText"
        }
        val due = todo.due ?: return null
        if (due == today) return "Due today"
        if (due == today.plusDays(1)) return "Due tomorrow"
        if (timing is TodoTiming.BeforeEvent || timing is TodoTiming.BeforeTodo) {
            val what = targetName(timing)
            val days = if (timing is TodoTiming.BeforeEvent) timing.daysBefore else (timing as TodoTiming.BeforeTodo).daysBefore
            if (!what.isNullOrBlank()) {
                val dayWord = if (due.isAfter(today) && due.isBefore(today.plusDays(7))) {
                    TodayWords.weekday(due)
                } else {
                    TodayWords.monthDay(due)
                }
                val rel = before(days).replaceFirstChar { it.lowercaseChar() }
                return "$dayWord, $rel $what"
            }
        }
        return "By ${TodayWords.monthDay(due)}"
    }

    fun sentence(
        sheet: TodoSheet,
        targetName: (TodoTiming) -> String? = { null },
        personName: (String?) -> String? = { null },
        today: LocalDate? = null,
    ): String {
        val parts = mutableListOf<String>()
        val open = sheet.due?.let { it.open && !it.done && it.stopped == null } ?: true
        // "By Monday, November 30." kept whole on one line; once the day has passed, "Was due Monday." as the to-do's
        // row says it (the same words as iOS's sheet).
        fun by(due: LocalDate): String =
            if (today != null && open && due.isBefore(today)) "${unbroken(wasDue(due, today))}." else "By\u00A0${TodayWords.longDay(due)}."
        when (val t = sheet.timing) {
            TodoTiming.None -> parts += "No particular day."
            is TodoTiming.On -> parts += by(t.due)
            is TodoTiming.BeforeEvent -> {
                // The other thing's name in quotes, so a capitalised title reads as a name mid-sentence.
                targetName(t)?.let { parts += "${before(t.daysBefore)} \u2018$it\u2019." }
                sheet.due?.due?.let { parts += by(it) }
            }
            is TodoTiming.BeforeTodo -> {
                targetName(t)?.let { parts += "${before(t.daysBefore)} \u2018$it\u2019." }
                val due = sheet.due?.due
                if (due != null) parts += by(due) else parts += "No date yet."
            }
            is TodoTiming.Repeats -> {
                parts += "${every(t.every)}."
                val last = sheet.ticks.firstOrNull { !it.skipped }
                if (last?.on != null) {
                    val by = personName(last.by)?.let { ", by $it" }.orEmpty()
                    parts += "Last done ${TodayWords.monthDay(last.on)}$by."
                }
                val d = sheet.due
                val late = d?.due?.takeIf { today != null && open && it.isBefore(today) }
                if (late != null && today != null) parts += "${unbroken(wasDue(late, today))}." else d?.let(::next)?.let { parts += "Next: $it." }
            }
        }
        return parts.joinToString(" ")
    }

    fun history(tick: TodoTick, personName: (String?) -> String?): String {
        val verb = if (tick.skipped) "Skipped" else "Done"
        val on = tick.on?.let { " ${TodayWords.monthDay(it)}" }.orEmpty()
        val by = personName(tick.by)?.let { ", by $it" }.orEmpty()
        return "$verb$on$by"
    }

    fun doneNote(next: DueTodo?, repeats: Boolean): String {
        if (!repeats || next == null) return "Done"
        val nextText = next(next) ?: return "Done"
        return "Done. Next: $nextText."
    }

    /** "Skipped. Next: the week of January 25, a month from today." (the gap counts from the day it was skipped). */
    fun skippedNote(next: DueTodo?, every: TodoLength? = null): String {
        val nextText = next?.let(::next) ?: return "Skipped"
        if (every != null && next.target) return "Skipped. Next: $nextText, ${fromToday(every)}."
        return "Skipped. Next: $nextText."
    }

    /** "a month from today", "2 weeks from today". */
    fun fromToday(l: TodoLength): String =
        if (l.count == 1) "a ${l.unit.singular} from today" else "${l.count} ${l.unit.singular}s from today"
}

/** All to-dos' groups, as the iPhone's: "Today" (due today or before), "This week", "Later", "Anytime" (no day). */
enum class TodoGroup(val title: String) {
    Today("Today"),
    ThisWeek("This week"),
    Later("Later"),
    Anytime("Anytime"),
}

object TodoGroups {
    fun group(
        list: List<DueTodo>,
        today: LocalDate,
        weekStarts: String? = "monday",
    ): List<Pair<TodoGroup, List<DueTodo>>> {
        val weekEnd = TodayDays.weekStart(today, weekStarts).plusDays(7)
        val buckets = LinkedHashMap<TodoGroup, MutableList<DueTodo>>()
        for (t in list) {
            if (!t.open || t.done) continue
            val g = when {
                t.due == null -> TodoGroup.Anytime
                !t.due.isAfter(today) || t.overdue -> TodoGroup.Today
                t.due.isBefore(weekEnd) -> TodoGroup.ThisWeek
                else -> TodoGroup.Later
            }
            buckets.getOrPut(g) { mutableListOf() }.add(t)
        }
        val farFuture = LocalDate.of(9999, 12, 31)
        return TodoGroup.entries.mapNotNull { g ->
            val items = buckets[g]?.takeIf { it.isNotEmpty() } ?: return@mapNotNull null
            g to items.sortedWith(compareBy<DueTodo> { it.due ?: farFuture }.thenBy { it.title.lowercase(Locale.US) })
        }
    }

    fun doneLately(sheets: List<TodoSheet>, today: LocalDate): List<TodoSheet> {
        val since = today.minusDays(14)
        return sheets.mapNotNull { s ->
            val on = s.ticks.firstOrNull { !it.skipped }?.on ?: return@mapNotNull null
            if (on.isBefore(since)) return@mapNotNull null
            s to on
        }.sortedByDescending { it.second }.map { it.first }
    }
}
