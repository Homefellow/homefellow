package org.homefellow.app.today

import org.homefellow.app.core.revisionField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.countField
import org.homefellow.app.core.textField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.unreadable
import org.homefellow.app.core.rows
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.util.Locale
import org.homefellow.app.core.ShownAs
import org.homefellow.app.core.optBoolOrNull
import org.homefellow.app.core.optIntOrNull
import org.homefellow.app.core.stringList
import org.json.JSONObject
import org.homefellow.app.core.jsonObjects
import org.homefellow.app.core.nonBlankString
import org.homefellow.app.core.nullableString

/** Someone or something an event is for, or a calendar belongs to. */
data class Whom(
    val entity: String,
    val name: String? = null,
    val colour: String? = null,
)

/** The calendar an agenda item is on. */
data class AgendaCalendar(
    val id: String,
    val name: String? = null,
    val colour: String? = null,
    val whose: Whom? = null,
    val busyOnly: Boolean = false,
    val busyOwner: Whom? = null,
)

/** Structured repeat rule returned by the core on repeating agenda items. */
data class RepeatRule(
    val frequency: String? = null,
    val interval: Int = 1,
    val weekdays: List<String> = emptyList(),
    val position: Int? = null,
    val daysOfMonth: List<Int> = emptyList(),
    val months: List<Int> = emptyList(),
    val until: LocalDate? = null,
    val count: Int? = null,
    val complicated: Boolean = false,
)

/** Parsed event start or end in the household's wall time. */
sealed class EventWallTime : Comparable<EventWallTime> {
    abstract val day: LocalDate
    abstract fun toCoreText(): String

    data class AllDay(override val day: LocalDate) : EventWallTime() {
        override fun toCoreText(): String = day.toString()
        override fun compareTo(other: EventWallTime): Int = when (other) {
            is AllDay -> day.compareTo(other.day)
            is Timed -> day.atStartOfDay().compareTo(other.dateTime)
        }
    }

    data class Timed(val dateTime: LocalDateTime) : EventWallTime() {
        override val day: LocalDate get() = dateTime.toLocalDate()
        val hour: Int get() = dateTime.hour
        val minute: Int get() = dateTime.minute

        override fun toCoreText(): String =
            String.format(Locale.US, "%sT%02d:%02d", day.toString(), hour, minute)

        override fun compareTo(other: EventWallTime): Int = when (other) {
            is AllDay -> dateTime.compareTo(other.day.atStartOfDay())
            is Timed -> dateTime.compareTo(other.dateTime)
        }
    }

    companion object {
        fun parse(text: String?): EventWallTime? {
            if (text.isNullOrBlank()) return null
            val trimmed = text.trim()
            if (trimmed.length == 10) {
                return runCatching { AllDay(LocalDate.parse(trimmed)) }.getOrNull()
            }
            val tIdx = trimmed.indexOf('T')
            if (tIdx == 10 && trimmed.length >= 16) {
                val datePart = trimmed.substring(0, 10)
                val timePart = trimmed.substring(11, 16)
                val hm = timePart.split(':')
                if (hm.size == 2) {
                    val d = runCatching { LocalDate.parse(datePart) }.getOrNull() ?: return null
                    val h = hm[0].toIntOrNull() ?: return null
                    val m = hm[1].toIntOrNull() ?: return null
                    if (h in 0..23 && m in 0..59) {
                        return Timed(LocalDateTime.of(d, LocalTime.of(h, m)))
                    }
                }
            }
            return null
        }
    }
}

/** One occurrence on the agenda. */
data class AgendaItem(
    val event: String,
    val occurrence: String? = null,
    val startsAt: String = "",
    val endsAt: String = "",
    val starts: String,
    val ends: String,
    val allDay: Boolean = false,
    val title: String? = null,
    val place: String? = null,
    val calendar: AgendaCalendar? = null,
    val forWhom: List<Whom> = emptyList(),
    val note: String? = null,
    val kind: String? = null,
    val status: String? = null,
    val gone: Boolean = false,
    val madeBy: String? = null,
    val repeats: Boolean = false,
    val moved: Boolean = false,
    val repeatRule: RepeatRule? = null,
    val calendarNotes: String? = null,
    val calendarNotesCut: Boolean = false,
) {
    val id: String get() = "$event|${occurrence.orEmpty()}"
    val startTime: EventWallTime? get() = EventWallTime.parse(starts)
    val endTime: EventWallTime? get() = EventWallTime.parse(ends)
    val isHomefellows: Boolean get() = calendar == null
    val isBusyOnly: Boolean get() = calendar?.busyOnly == true
}

/** Full agenda payload from `agenda`. */
data class AgendaData(
    val items: List<AgendaItem> = emptyList(),
    val weekStarts: String = "monday",
    val cutShort: Boolean = false,
    val notWorkedOutCount: Int = 0,
)

/** One event or occurrence as returned by `event`. */
data class EventView(
    val item: AgendaItem,
    val editRevision: String,
    val ownRepeat: String? = null,
    val skipped: Boolean = false,
    val own: Boolean = false,
    val canChange: Boolean = false,
    val addedBy: Whom? = null,
    val addedAt: String? = null,
    val calendarKey: String? = null,
    val sourceId: String? = null,
)

/** A household calendar as returned by `calendars`. */
data class CalendarInfo(
    val id: String,
    val name: String? = null,
    val colour: String? = null,
    val whose: String? = null,
    val account: String? = null,
    val sentBy: String? = null,
    val sentHere: Boolean = false,
    val senderRemoved: Boolean = false,
    val shownAs: ShownAs? = null,
    val readFrom: String? = null,
    val readTo: String? = null,
    val readAt: String? = null,
    val key: String? = null,
) {
    val displayName: String get() = name ?: "Calendar"
}

/** A repeat length in ISO-8601 duration form (`P1D`, `P2W`, `P1M`, `P1Y`). */
data class TodoLength(val count: Int, val unit: Unit) {
    enum class Unit(val suffix: String, val singular: String) {
        Days("D", "day"),
        Weeks("W", "week"),
        Months("M", "month"),
        Years("Y", "year");

        companion object {
            fun fromSuffix(ch: Char): Unit? = entries.firstOrNull { it.suffix == ch.toString() }
        }
    }

    fun toCoreText(): String = "P${count.coerceIn(1, 9999)}${unit.suffix}"

    companion object {
        fun parse(text: String?): TodoLength? {
            if (text.isNullOrBlank() || text.length < 3 || !text.startsWith("P")) return null
            val unit = Unit.fromSuffix(text.last()) ?: return null
            val n = text.substring(1, text.length - 1).toIntOrNull() ?: return null
            if (n !in 1..9999) return null
            return TodoLength(n, unit)
        }
    }
}

/** Typed timing of a to-do, matching `crates/core/src/todos.rs` `Timing`. */
sealed class TodoTiming {
    data object None : TodoTiming()
    data class On(val due: LocalDate) : TodoTiming()
    data class BeforeEvent(val event: String, val occurrence: String? = null, val daysBefore: Int = 0) : TodoTiming()
    data class BeforeTodo(val todo: String, val daysBefore: Int = 0) : TodoTiming()
    data class Repeats(val every: TodoLength, val firstDue: LocalDate? = null) : TodoTiming()

    val isRepeating: Boolean get() = this is Repeats

    fun toCoreMap(): Map<String, Any?> = when (this) {
        None -> mapOf("way" to "none")
        is On -> mapOf("way" to "on", "due" to due.toString())
        is BeforeEvent -> buildMap {
            put("way", "before_event")
            put("event", event)
            if (!occurrence.isNullOrBlank()) put("occurrence", occurrence)
            put("days_before", daysBefore.coerceAtLeast(0))
        }
        is BeforeTodo -> mapOf(
            "way" to "before_todo",
            "todo" to todo,
            "days_before" to daysBefore.coerceAtLeast(0),
        )
        is Repeats -> buildMap {
            put("way", "repeats")
            put("every", every.toCoreText())
            if (firstDue != null) put("first_due", firstDue.toString())
        }
    }

    companion object {
        fun parse(obj: JSONObject): TodoTiming {
            fun date(key: String): LocalDate? = obj.optionalText(key)?.let {
                runCatching { LocalDate.parse(it) }.getOrNull() ?: unreadable(key)
            }
            fun days(): Int = if (!obj.has("days_before")) 0 else
                obj.countField("days_before").takeIf { it <= Int.MAX_VALUE }?.toInt() ?: unreadable("days_before")
            return when (obj.textField("way")) {
                "none" -> None
                "on" -> On(date("due") ?: unreadable("due"))
                "before_event" -> BeforeEvent(obj.textField("event"), obj.optionalText("occurrence"), days())
                "before_todo" -> BeforeTodo(obj.textField("todo"), days())
                "repeats" -> Repeats(TodoLength.parse(obj.textField("every")) ?: unreadable("every"), date("first_due"))
                else -> unreadable("way")
            }
        }
    }
}

/** Where a to-do stands on a given day, from `due` / `today` / `event_todos`. */
data class DueTodo(
    val id: String,
    val title: String,
    val who: String? = null,
    val due: LocalDate? = null,
    val target: Boolean = false,
    val weekOf: LocalDate? = null,
    val showsFrom: LocalDate? = null,
    val showing: Boolean = false,
    val overdue: Boolean = false,
    val done: Boolean = false,
    val repeats: Boolean = false,
    val lastDone: LocalDate? = null,
    val repeatsEvery: TodoLength? = null,
    val open: Boolean = true,
    val stopped: String? = null,
    val about: List<String> = emptyList(),
    val aboutGone: Boolean = false,
    val isPrivate: Boolean = false,
)

/** One tick or skip record on a to-do. */
data class TodoTick(
    val id: String,
    val on: LocalDate? = null,
    val by: String? = null,
    val skipped: Boolean = false,
)

/** Full to-do sheet from `todo`. */
data class TodoSheet(
    val id: String,
    val title: String,
    val note: String? = null,
    val who: String? = null,
    val status: String? = null,
    val showsBefore: TodoLength? = null,
    val gone: Boolean = false,
    val timing: TodoTiming = TodoTiming.None,
    val appointment: String? = null,
    val about: List<String> = emptyList(),
    val addedBy: String? = null,
    val due: DueTodo? = null,
    val ticks: List<TodoTick> = emptyList(),
    val isPrivate: Boolean = false,
    val editRevision: String = "",
)

/** Repeat choices offered when creating or editing an event. */
enum class EventRepeatChoice(val label: String, val pattern: String?) {
    Never("Never", null),
    Daily("Every day", "FREQ=DAILY"),
    Weekly("Every week", "FREQ=WEEKLY"),
    Fortnightly("Every 2 weeks", "FREQ=WEEKLY;INTERVAL=2"),
    Monthly("Every month", "FREQ=MONTHLY"),
    Yearly("Every year", "FREQ=YEARLY"),
}

/** To-do "Start showing it" choices. */
enum class StartShowingChoice(val label: String, val length: TodoLength?) {
    OnTheDay("On the day", null),
    DayBefore("The day before", TodoLength(1, TodoLength.Unit.Days)),
    WeekBefore("A week before", TodoLength(1, TodoLength.Unit.Weeks)),
    MonthBefore("A month before", TodoLength(1, TodoLength.Unit.Months)),
}

/** "Is this the same calendar?" deduplication prompt when `take_calendar_reading` refuses with `looks_like_calendar`. */
data class SameCalendarQuestion(
    val localKey: String,
    val localName: String,
    val localAccount: String,
    val householdCalendarId: String,
    val householdCalendarName: String? = null,
    val fromDeviceName: String? = null,
)

/** Pure JSON parsers for Today, Calendar, Events, and To-dos FFI commands. */
object TodayJson {
    private fun parseDate(text: String?): LocalDate? =
        text?.trim()?.takeIf { it.isNotEmpty() }?.let { runCatching { LocalDate.parse(it) }.getOrNull() }

    fun parseWhom(obj: JSONObject?): Whom? {
        if (obj == null) return null
        val entity = obj.nonBlankString("entity") ?: return null
        return Whom(
            entity = entity,
            name = obj.nonBlankString("name"),
            colour = obj.nonBlankString("colour"),
        )
    }

    private fun parseAgendaCalendar(obj: JSONObject): AgendaCalendar {
        return AgendaCalendar(
            id = obj.textField("id"),
            name = obj.nonBlankString("name"),
            colour = obj.nonBlankString("colour"),
            whose = parseWhom(obj.optJSONObject("whose")),
            busyOnly = obj.flagField("busy_only"),
            busyOwner = parseWhom(obj.optJSONObject("busy_owner")),
        )
    }

    fun parseRepeatRule(obj: JSONObject?): RepeatRule? {
        if (obj == null) return null
        val daysOfMonth = obj.optJSONArray("days_of_month")?.let { arr ->
            (0 until arr.length()).mapNotNull { i -> if (arr.isNull(i)) null else runCatching { arr.getInt(i) }.getOrNull() }
        }.orEmpty()
        val months = obj.optJSONArray("months")?.let { arr ->
            (0 until arr.length()).mapNotNull { i -> if (arr.isNull(i)) null else runCatching { arr.getInt(i) }.getOrNull() }
        }.orEmpty()
        return RepeatRule(
            frequency = obj.nonBlankString("frequency"),
            interval = obj.optInt("interval", 1),
            weekdays = obj.optJSONArray("weekdays")?.stringList().orEmpty(),
            position = obj.optIntOrNull("position"),
            daysOfMonth = daysOfMonth,
            months = months,
            until = parseDate(obj.nullableString("until")),
            count = obj.optIntOrNull("count"),
            complicated = obj.optBoolean("complicated", false),
        )
    }

    private fun parseAgendaItem(obj: JSONObject): AgendaItem {
        val calendar = if (obj.isNull("calendar")) null
            else parseAgendaCalendar(obj.optJSONObject("calendar") ?: unreadable("calendar"))
        val busy = calendar?.busyOnly == true
        val allDay = obj.flagField("all_day")
        fun wall(key: String): String = obj.textField(key).also {
            val time = EventWallTime.parse(it) ?: unreadable(key)
            if ((time is EventWallTime.AllDay) != allDay) unreadable(key)
        }
        val forArr = obj.optJSONArray("for_whom")?.jsonObjects().orEmpty()
        return AgendaItem(
            event = obj.textField("event"),
            occurrence = obj.nonBlankString("occurrence"),
            startsAt = obj.optString("starts_at"),
            endsAt = obj.optString("ends_at"),
            starts = wall("starts"),
            ends = wall("ends"),
            allDay = allDay,
            title = if (busy) null else obj.nullableString("title"),
            place = if (busy) null else obj.nonBlankString("place"),
            calendar = calendar,
            forWhom = forArr.mapNotNull(::parseWhom),
            note = if (busy) null else obj.nonBlankString("note"),
            kind = obj.nonBlankString("kind"),
            status = obj.nonBlankString("status"),
            gone = obj.optBoolean("gone", false),
            madeBy = obj.nonBlankString("made_by"),
            repeats = obj.optBoolean("repeats", false),
            moved = obj.optBoolean("moved", false),
            repeatRule = parseRepeatRule(obj.optJSONObject("repeat_rule")),
            calendarNotes = if (busy) null else obj.nonBlankString("calendar_notes"),
            calendarNotesCut = !busy && obj.optBoolean("calendar_notes_cut", false),
        )
    }

    fun parseAgenda(reply: JSONObject): AgendaData {
        val agenda = reply.optJSONObject("agenda") ?: unreadable("agenda")
        val items = agenda.rows("items")
            .map(::parseAgendaItem)
            .filter { !it.gone && it.status != "cancelled" }
        return AgendaData(
            items = items,
            weekStarts = agenda.nonBlankString("week_starts") ?: "monday",
            cutShort = agenda.optBoolean("cut_short", false),
            notWorkedOutCount = agenda.optJSONArray("not_worked_out")?.length() ?: 0,
        )
    }

    fun parseEventView(reply: JSONObject): EventView? {
        val ev = reply.optJSONObject("event") ?: return null
        val itemObj = ev.optJSONObject("item") ?: return null
        val item = parseAgendaItem(itemObj)
        val ids = itemObj.rows("for_whom").map { it.textField("entity") }
        if (ids != item.forWhom.map { it.entity } || ids.distinct().size != ids.size) unreadable("for_whom")
        val own = ev.flagField("own")
        if (own != item.isHomefellows) unreadable("own")
        val repeats = itemObj.flagField("repeats")
        val pattern = ev.optionalText("own_repeat")
        if (pattern != null && (!own || !repeats || pattern.isBlank())) unreadable("own_repeat")
        itemObj.flagField("gone")
        for (key in listOf("title", "place", "note", "occurrence")) itemObj.optionalText(key)
        return EventView(
            item = item,
            editRevision = ev.revisionField("edit_revision"),
            ownRepeat = pattern,
            skipped = ev.flagField("skipped"),
            own = own,
            canChange = ev.flagField("can_change"),
            addedBy = parseWhom(ev.optJSONObject("added_by")),
            addedAt = ev.optionalText("added_at"),
            calendarKey = ev.optionalText("calendar_key"),
            sourceId = ev.optionalText("source_id"),
        )
    }

    fun parseDueTodo(obj: JSONObject): DueTodo = DueTodo(
        id = obj.optString("id"),
        title = obj.optString("title"),
        who = obj.nonBlankString("who"),
        due = parseDate(obj.nullableString("due")),
        target = obj.optBoolean("target", false),
        weekOf = parseDate(obj.nullableString("week_of")),
        showsFrom = parseDate(obj.nullableString("shows_from")),
        showing = obj.optBoolean("showing", false),
        overdue = obj.optBoolean("overdue", false),
        done = obj.optBoolean("done", false),
        repeats = obj.optBoolean("repeats", false),
        lastDone = parseDate(obj.nullableString("last_done")),
        repeatsEvery = TodoLength.parse(obj.nonBlankString("repeats_every")),
        open = obj.optBoolOrNull("open") ?: true,
        stopped = obj.nonBlankString("stopped"),
        about = obj.optJSONArray("about")?.stringList().orEmpty(),
        aboutGone = obj.optBoolean("about_gone", false),
        isPrivate = obj.optBoolean("private", false),
    )

    fun parseDueTodos(reply: JSONObject): List<DueTodo> = reply.rows("todos").map { row ->
        row.textField("id")
        row.textField("title")
        row.flagField("open")
        row.flagField("showing")
        row.flagField("done")
        row.flagField("private")
        parseDueTodo(row)
    }.filter { !it.aboutGone }

    fun parseTodoSheet(reply: JSONObject): TodoSheet? {
        val t = reply.optJSONObject("todo") ?: return null
        val ticks = t.rows("ticks").map { k ->
            TodoTick(
                id = k.textField("id"),
                on = parseDate(k.textField("on")) ?: unreadable("on"),
                by = k.optionalText("by"),
                skipped = k.flagField("skipped"),
            )
        }
        val about = t.optJSONArray("about") ?: unreadable("about")
        return TodoSheet(
            id = t.textField("id"),
            title = t.textField("title"),
            note = t.optionalText("note"),
            who = t.optionalText("who"),
            status = t.optionalText("status"),
            showsBefore = t.optionalText("shows_before")?.let { TodoLength.parse(it) ?: unreadable("shows_before") },
            gone = t.flagField("gone"),
            timing = TodoTiming.parse(t.optJSONObject("timing") ?: unreadable("timing")),
            appointment = t.optionalText("appointment"),
            about = List(about.length()) { i ->
                (about.opt(i) as? String)?.takeIf { it.isNotBlank() } ?: unreadable("about")
            },
            addedBy = t.optionalText("added_by"),
            due = if (t.isNull("due")) null else parseDueTodo(t.optJSONObject("due") ?: unreadable("due")),
            ticks = ticks,
            isPrivate = t.flagField("private"),
            editRevision = t.revisionField("edit_revision"),
        )
    }
}

/**
 * A repeating to-do always has a date to start from (iOS `NewTodoSheet`: "Say when it was last done, or Not sure"):
 * the last time it was done, or its first day. "First due: Today" left as it is sends today; one already repeating
 * keeps its own start (it may run from its ticks).
 */
object TodoRepeatStart {
    fun firstDue(adding: Boolean, fromLastDone: Boolean, wasRepeating: Boolean, chosen: LocalDate?, today: LocalDate): LocalDate? = when {
        adding && fromLastDone -> null
        !adding && wasRepeating -> chosen
        else -> chosen ?: today
    }
}
