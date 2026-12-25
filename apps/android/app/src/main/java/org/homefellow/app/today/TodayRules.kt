package org.homefellow.app.today

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import java.time.LocalDate

/**
 * The plain rules behind Today, a to-do's form and sheet, and the event form, kept apart from the screens so they
 * can be checked (`TodayParityTest`). Each follows the iPhone's own (named in its comment).
 */

/** New to-do's "When?" rows, in order (iOS `NewTodoSheet.WhenKind`). */
enum class WhenKind(val words: String) {
    None("No particular day"),
    ByDay("By a day"),
    BeforeEvent("Before something on the calendar"),
    BeforeTodo("Before another to-do"),
    Repeats("Again and again"),
}

/** "How often?": the common ones, Every 6 months its own row, never daily. */
object HowOften {
    val presets: List<TodoLength> = listOf(
        TodoLength(1, TodoLength.Unit.Weeks),
        TodoLength(2, TodoLength.Unit.Weeks),
        TodoLength(1, TodoLength.Unit.Months),
        TodoLength(3, TodoLength.Unit.Months),
        TodoLength(6, TodoLength.Unit.Months),
        TodoLength(1, TodoLength.Unit.Years),
    )

    /** "Another…": 1 to 52, weeks or months (iOS wheels). */
    val anotherCounts: IntRange = 1..52
    val anotherUnits: List<TodoLength.Unit> = listOf(TodoLength.Unit.Weeks, TodoLength.Unit.Months)

    /** "How long before?": The same day, The day before, 2 days before, A week before; "Another…" is 1 to 365. */
    val beforeChoices: List<Int> = listOf(0, 1, 2, 7)
    val anotherBefore: IntRange = 1..365

    fun beforeWords(days: Int): String = when (days) {
        0 -> "The same day"
        2 -> "2 days before"
        else -> TodoWords.before(days)
    }
}

/**
 * What New to-do's "When?" has chosen so far (iOS `NewTodoSheet`'s state). [timing] is null while the choice still
 * needs something; [missing] says what, beside the grey button.
 */
data class TodoWhenForm(
    val kind: WhenKind = WhenKind.None,
    val due: LocalDate,
    val event: AgendaItem? = null,
    val otherTodo: DueTodo? = null,
    val daysBefore: Int = 1,
    val anotherBefore: Boolean = false,
    val every: TodoLength? = null,
    val anotherEvery: Boolean = false,
    val everyCount: Int = 8,
    val everyUnit: TodoLength.Unit = TodoLength.Unit.Weeks,
    /** Nothing until the person gives a day: a tick nobody made is never recorded. */
    val lastDone: LocalDate? = null,
    val notSure: Boolean = false,
    val firstDue: LocalDate,
    /** Editing a to-do that already repeats: when it was last done is in its ticks, so it isn't asked again. */
    val editingRepeats: Boolean = false,
    val editingFirstDue: LocalDate? = null,
) {
    val keepsItsTicks: Boolean get() = editingRepeats && kind == WhenKind.Repeats

    val length: TodoLength? get() = if (anotherEvery) TodoLength(everyCount, everyUnit) else every

    /** The core's timing and the last-done day a repeating one is added with; null while something is needed. */
    fun timing(): Pair<TodoTiming, LocalDate?>? = when (kind) {
        WhenKind.None -> TodoTiming.None to null
        WhenKind.ByDay -> TodoTiming.On(due) to null
        // A repeating event is chosen once: the to-do comes round before each one.
        WhenKind.BeforeEvent -> event?.let {
            TodoTiming.BeforeEvent(it.event, if (it.repeats) null else it.occurrence, daysBefore) to null
        }
        WhenKind.BeforeTodo -> otherTodo?.let { TodoTiming.BeforeTodo(it.id, daysBefore) to null }
        WhenKind.Repeats -> {
            val len = length
            when {
                len == null -> null
                keepsItsTicks -> TodoTiming.Repeats(len, editingFirstDue) to null
                notSure -> TodoTiming.Repeats(len, firstDue) to null
                lastDone != null -> TodoTiming.Repeats(len, null) to lastDone
                else -> null
            }
        }
    }

    /** Whether it will have a day: "Start showing it" is offered, and the first one asks for reminders. */
    fun hasDay(): Boolean {
        val (t, last) = timing() ?: return false
        return when (t) {
            TodoTiming.None -> false
            is TodoTiming.Repeats -> last != null || t.firstDue != null
            else -> true
        }
    }

    /** A row's words; the chosen one once set: "By March 31", "2 days before Alex's party", "Every 8 weeks, last done October 3". */
    fun reading(k: WhenKind): String {
        if (k != kind) return k.words
        return when (k) {
            WhenKind.None -> k.words
            WhenKind.ByDay -> "By ${TodayWords.monthDay(due)}"
            WhenKind.BeforeEvent -> event?.let { "${TodoWords.before(daysBefore)} ${TodayWords.title(it)}" } ?: k.words
            WhenKind.BeforeTodo -> otherTodo?.let { "${TodoWords.before(daysBefore)} ${it.title}" } ?: k.words
            WhenKind.Repeats -> {
                val len = length ?: return k.words
                when {
                    notSure -> "${TodoWords.every(len)}, first on ${TodayWords.monthDay(firstDue)}"
                    lastDone != null -> "${TodoWords.every(len)}, last done ${TodayWords.monthDay(lastDone)}"
                    else -> TodoWords.every(len)
                }
            }
        }
    }

    /** What Add still needs, said beside it so a grey button is never a mystery. */
    fun missing(title: String): String? {
        if (title.isBlank()) return "Give it a title"
        return when {
            kind == WhenKind.BeforeEvent && event == null -> "Choose something on the calendar"
            kind == WhenKind.BeforeTodo && otherTodo == null -> "Choose a to-do"
            kind == WhenKind.Repeats && length == null -> "Choose how often"
            kind == WhenKind.Repeats && timing() == null -> "Say when it was last done, or Not sure"
            else -> null
        }
    }

    companion object {
        /** The form filled in from a to-do being edited (iOS `NewTodoSheet.fillIn(from:)`). */
        fun from(sheet: TodoSheet, today: LocalDate, event: AgendaItem?, otherTodo: DueTodo?): TodoWhenForm {
            val base = TodoWhenForm(due = today, firstDue = today, editingRepeats = sheet.timing.isRepeating)
            return when (val t = sheet.timing) {
                TodoTiming.None -> base
                is TodoTiming.On -> base.copy(kind = WhenKind.ByDay, due = t.due)
                is TodoTiming.BeforeEvent -> base.copy(
                    kind = WhenKind.BeforeEvent,
                    event = event,
                    daysBefore = t.daysBefore,
                    anotherBefore = t.daysBefore !in HowOften.beforeChoices,
                )
                is TodoTiming.BeforeTodo -> base.copy(
                    kind = WhenKind.BeforeTodo,
                    otherTodo = otherTodo,
                    daysBefore = t.daysBefore,
                    anotherBefore = t.daysBefore !in HowOften.beforeChoices,
                )
                is TodoTiming.Repeats -> {
                    val l = t.every
                    val preset = l in HowOften.presets || l.unit !in HowOften.anotherUnits
                    base.copy(
                        kind = WhenKind.Repeats,
                        every = if (preset) l else null,
                        anotherEvery = !preset,
                        everyCount = if (preset) 8 else l.count.coerceAtMost(52),
                        everyUnit = if (preset) TodoLength.Unit.Weeks else l.unit,
                        firstDue = t.firstDue ?: today,
                        editingFirstDue = t.firstDue,
                    )
                }
            }
        }

        /** The events coming up in the next three months, a repeating one once, busy-only ones left out, at most 40. */
        fun comingEvents(items: List<AgendaItem>, today: LocalDate): List<AgendaItem> {
            val end = today.plusDays(90)
            val seen = HashSet<String>()
            return items.filter { item ->
                val d = item.startTime?.day
                !item.isBusyOnly && item.title != null && d != null && !d.isBefore(today) && !d.isAfter(end) &&
                    seen.add(item.event)
            }.take(40)
        }
    }
}

/** A done one-off's line and the questions around it (iOS `DoneLine`). */
object DoneLine {
    /** "Done November 23, by Bea and Tom": the day of the latest tick and everyone who ticked it. */
    fun line(sheet: TodoSheet, person: (String?) -> String?): String? {
        if (sheet.timing.isRepeating || sheet.due?.done != true) return null
        val ticks = sheet.ticks.filter { !it.skipped }
        val latest = ticks.firstOrNull() ?: return null
        val names = ticks.mapNotNull { person(it.by) }.distinct()
        val on = latest.on?.let { " ${TodayWords.monthDay(it)}" }.orEmpty()
        val by = if (names.isEmpty()) "" else ", by " + TodayWords.joinNames(names.reversed())
        return "Done$on$by"
    }

    /** Whether an edit's new timing would leave a done one-off not done (the core counts only ticks made since). */
    fun editUndoes(sheet: TodoSheet, newTiming: TodoTiming): Boolean =
        !sheet.timing.isRepeating && sheet.due?.done == true && newTiming != sheet.timing

    /** "It was done November 23, by Bea. Its new day makes it due again. Mark it not done?" */
    fun stillDoneQuestion(line: String?): String {
        val done = line ?: "Done"
        return "It was ${done.replaceFirstChar { it.lowercaseChar() }}. Its new day makes it due again. Mark it not done?"
    }

    /** Everyone who could have done it, the person holding the phone first. */
    fun <T> people(all: List<T>, me: String?, id: (T) -> String): List<T> =
        all.filter { id(it) == me } + all.filter { id(it) != me }
}

/** Booked?: the appointment for a repeating to-do (iOS `BookingSheet`, `TodayWords.booked`). */
object Booking {
    fun summary(item: AgendaItem?, due: LocalDate?): String? =
        item?.takeIf {
            !it.gone && !it.isBusyOnly && (it.status == null || it.status == "confirmed") &&
                due != null && it.startTime?.day == due
        }?.let(::booked)

    /** "Booked: Wednesday, December 2, 10 am". */
    fun booked(item: AgendaItem): String = when (val s = item.startTime) {
        is EventWallTime.Timed -> "Booked: ${TodayWords.longDay(s.day)}, ${TodayWords.clock(s.hour, s.minute, inRange = true)}"
        is EventWallTime.AllDay -> "Booked: ${TodayWords.longDay(s.day)}"
        null -> "Booked"
    }

    /** Start in the due week, or this week for an overdue round. */
    fun week(due: DueTodo?, today: LocalDate, weekStarts: String?): LocalDate =
        TodayDays.weekStart(appointmentDay(due, today), weekStarts)

    /** A booking identifies the event itself. It cannot identify an occurrence. */
    fun weekEvents(items: List<AgendaItem>, start: LocalDate, today: LocalDate): List<AgendaItem> =
        AgendaPlacing.byDay(items, maxOf(start, today), start.plusDays(6))
            .flatMap { it.second }
            .filter { !it.isBusyOnly && !it.repeats }

    /** The day New event opens on for "Add the appointment": the week it's due, never before today. */
    fun appointmentDay(due: DueTodo?, today: LocalDate): LocalDate {
        val week = due?.weekOf ?: due?.due ?: today
        return if (week.isBefore(today)) today else week
    }
}

/** New event's line saying where it goes (iOS `NewEventSheet.whereItGoes`, `TodayModel.newEventsGo`). */
object WhereItGoes {
    fun line(editing: Boolean, newEventsCalendar: CalendarInfo?, device: String): String {
        if (editing) return "Kept in Homefellow"
        val cal = newEventsCalendar ?: return "Stays in Homefellow."
        val name = cal.name.orEmpty()
        return if (cal.key != null) "Goes on $name." else "Stays in Homefellow. This $device doesn't have $name."
    }
}

/** The week strip's moves (iOS `TodayStrip.moveWeek`): never before this week. */
object StripWeek {
    fun move(from: LocalDate, n: Int, today: LocalDate, weekStarts: String?): LocalDate? {
        val thisWeek = TodayDays.weekStart(today, weekStarts)
        val start = TodayDays.weekStart(from, weekStarts)
        val next = start.plusWeeks(n.toLong()).let { if (it.isBefore(thisWeek)) thisWeek else it }
        return if (next == start) null else next
    }
}

/** Week's heading (iOS `TodayScreen.week`): the month of the week's middle day. */
object WeekHeading {
    /**
     * The month the week is in, "December 2026"; a week that crosses into the next month says its span instead,
     * in full month names, "November 29 – December 5" (across a new year, "December 27, 2026 – January 2, 2027"),
     * so no heading names a month over another month's days.
     */
    fun title(days: List<LocalDate>): String {
        val first = days.firstOrNull() ?: return ""
        val last = days.last()
        if (first.monthValue == last.monthValue && first.year == last.year) return TodayWords.monthTitle(first.year, first.monthValue)
        val withYear = first.year != last.year
        fun end(d: LocalDate) = d.month.getDisplayName(java.time.format.TextStyle.FULL, java.util.Locale.US) + " " + d.dayOfMonth +
            if (withYear) ", ${d.year}" else ""
        return "${end(first)} – ${end(last)}"
    }
}

/** Times are chosen in five-minute steps, as the iPhone's picker gives them (iOS `TodayPickers`). */
object TimeSteps {
    /** The minutes offered: 00, 05, … 55. */
    val minutes: List<Int> = (0..55 step 5).toList()

    fun hour12(hour24: Int): Int = if (hour24 % 12 == 0) 12 else hour24 % 12

    fun hour24(hour12: Int, pm: Boolean): Int = (hour12 % 12) + if (pm) 12 else 0

    fun five(hour: Int, minute: Int): Pair<Int, Int> {
        val total = ((hour * 60 + minute + 2) / 5 * 5) % 1440
        return total / 60 to total % 60
    }
}

/** Search from Today's toolbar: to-dos and events by title, as the iPhone's (iOS `HomeSearch`). */
object TodaySearch {
    fun todos(all: List<DueTodo>, q: String): List<DueTodo> {
        val query = q.trim()
        if (query.isEmpty()) return emptyList()
        return all.filter { it.open && !it.done && it.title.contains(query, ignoreCase = true) }.take(20)
    }

    fun events(items: List<AgendaItem>, q: String): List<AgendaItem> {
        val query = q.trim()
        if (query.isEmpty()) return emptyList()
        val seen = HashSet<String>()
        return items.filter {
            !it.isBusyOnly && !it.gone && (it.title ?: "").contains(query, ignoreCase = true) && seen.add(it.event)
        }.take(20)
    }

    /** "Thursday, November 26, 9 am". */
    fun whenLine(item: AgendaItem, today: LocalDate): String {
        val s = item.startTime ?: return ""
        val day = TodayWords.dayHeading(s.day, today)
        return if (s is EventWallTime.Timed && !item.allDay) "$day, ${TodayWords.clock(s.hour, s.minute, inRange = true)}" else day
    }

    /** The field's prompt: "Search the Riveras' home". */
    fun prompt(household: String): String {
        val name = household.trim()
        if (name.isEmpty()) return "Search your home"
        val inSentence = if (name.startsWith("The ")) "the" + name.substring(3) else name
        val possessive = if (inSentence.endsWith("s")) "$inSentence'" else "$inSentence's"
        return "Search $possessive home"
    }

    /** Nothing found: "Nothing matches “Dr Lee”." */
    fun nothing(q: String): String = "Nothing matches “${q.trim()}”."
}

/**
 * Asking for reminders (iOS `Reminders.askIfNotAsked`): after a to-do gets a day, the app's own word
 * first ("Homefellow can remind you the morning something is due."), Turn on reminders / Not now, then the system's
 * question. Not now asks again a week later, at the next to-do with a day.
 */
object RemindersAsk {
    const val WORDS = "Homefellow can remind you the morning something is due."
    const val WEEK_MS = 7L * 24 * 60 * 60 * 1000

    /** Ask only when the system hasn't been asked and Not now isn't still waiting out its week. */
    /** Whether to-dos about to be added in one go (a Home add's) have a day, so reminders are asked for after. */
    fun anyDated(todos: List<Map<String, Any?>>): Boolean = todos.any { t ->
        val timing = t["timing"] as? Map<*, *> ?: return@any false
        timing["due"] != null || timing["first_due"] != null || t["last_done"] != null
    }

    fun shouldAsk(needsPermission: Boolean, granted: Boolean, systemAsked: Boolean, notNowUntil: Long?, now: Long): Boolean {
        if (!needsPermission || granted || systemAsked) return false
        return notNowUntil == null || now >= notNowUntil
    }

    private const val PREFS = "homefellow_reminders_ask"
    private const val KEY_ASKED = "system_asked"
    private const val KEY_NOT_NOW = "not_now_until"

    private fun prefs(context: Context) = context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun systemAsked(context: Context): Boolean = prefs(context).getBoolean(KEY_ASKED, false)

    fun markSystemAsked(context: Context) = prefs(context).edit().putBoolean(KEY_ASKED, true).apply()

    fun notNowUntil(context: Context): Long? = prefs(context).getLong(KEY_NOT_NOW, 0L).takeIf { it > 0L }

    fun notNow(context: Context, now: Long = System.currentTimeMillis()) =
        prefs(context).edit().putLong(KEY_NOT_NOW, now + WEEK_MS).apply()
}

/** Today's own small memory on this device: a calendar offer put off, and access refused. */
object TodayPrefs {
    private const val PREFS = "homefellow_today"
    private const val KEY_CALENDAR_OFFER_UNTIL = "calendar_offer_until"
    private const val KEY_CALENDAR_REFUSED = "calendar_access_refused"

    private fun prefs(context: Context) = context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** Each offer is put off on its own (iOS keys `today.offer.calendar-access` and `today.offer.calendars`). */
    fun offerKey(offer: TodayOffers.Offer): String = when (offer) {
        TodayOffers.Offer.CalendarAccess -> "today.offer.calendar-access"
        TodayOffers.Offer.Calendars -> KEY_CALENDAR_OFFER_UNTIL
        TodayOffers.Offer.Invite -> "today.offer.invite"
    }

    fun offerHidden(context: Context, offer: TodayOffers.Offer, today: LocalDate): Boolean =
        org.homefellow.app.setup.OfferHiding.hidden(prefs(context).getString(offerKey(offer), null), today)

    fun hideOffer(context: Context, offer: TodayOffers.Offer, today: LocalDate) =
        prefs(context).edit().putString(offerKey(offer), org.homefellow.app.setup.OfferHiding.until(today).toString()).apply()

    /** Access to the calendars was asked for and refused (cleared once it's allowed). */
    fun calendarRefused(context: Context): Boolean = prefs(context).getBoolean(KEY_CALENDAR_REFUSED, false)

    fun setCalendarRefused(context: Context, refused: Boolean) =
        prefs(context).edit().putBoolean(KEY_CALENDAR_REFUSED, refused).apply()
}

/** Today's offers under What needs you (iOS `TodayScreen.currentOffers`): one at a time, calendars then invite. */
object TodayOffers {
    enum class Offer { CalendarAccess, Calendars, Invite }

    fun pick(
        canChange: Boolean,
        loaded: Boolean,
        refused: Boolean,
        nothingToConnect: Boolean,
        showsInvitation: Boolean,
        calendarHidden: Boolean,
        inviteWho: String?,
        isChild: Boolean,
        inviteHidden: Boolean,
        accessHidden: Boolean = false,
    ): Offer? {
        if (!canChange || !loaded) return null
        val list = buildList {
            if (refused) {
                if (!accessHidden) add(Offer.CalendarAccess)
            } else if (!showsInvitation && !nothingToConnect && !calendarHidden) {
                add(Offer.Calendars)
            }
            // A child's device can't invite (the core refuses it): never offered there.
            if (inviteWho != null && !isChild && !inviteHidden) add(Offer.Invite)
        }
        return list.firstOrNull()
    }

    /**
     * The agenda's invitation in place of an empty week: the household has no calendar, this phone could connect
     * one, and Agenda is showing.
     */
    fun showsInvitation(agenda: Boolean, loaded: Boolean, householdHasCalendars: Boolean, canChange: Boolean, refused: Boolean, nothingToConnect: Boolean): Boolean =
        agenda && loaded && !householdHasCalendars && canChange && !refused && !nothingToConnect
}

/** The chore reward-reached notice (iOS `ChoresWords.reached`, `RewardsTold.notify`). */
object RewardNotice {
    const val TITLE = "Homefellow"

    fun body(childName: String?, title: String, stars: Int): String {
        val reached = if (childName == null) "$title, together" else "$childName reached ${title.replaceFirstChar { it.lowercaseChar() }}"
        return "$reached: $stars stars. Mark it given once it's happened."
    }
}

/** An event to open over Today, chosen elsewhere (Today's search, from any tab). */
object TodayNav {
    var pendingEvent by androidx.compose.runtime.mutableStateOf<EventSheetTarget?>(null)
}

/** How far Today's painting stretches on a pull: with the pull, up to 1.5 times the refresh distance (80 dp each). */
object TodayPull {
    fun stretch(distanceFraction: Float): androidx.compose.ui.unit.Dp =
        androidx.compose.ui.unit.Dp(80f * distanceFraction.coerceIn(0f, 1.5f))
}

/** What has just arrived from another phone (iOS `TodayModel.load`): new since the last read, not added here, at most 5. */
object ArrivalFlash {
    fun fresh(known: Set<String>?, now: Set<String>, addedHere: Set<String>): Set<String> {
        if (known == null) return emptySet()
        val fresh = now - known - addedHere
        return if (fresh.size in 1..5) fresh else emptySet()
    }
}

/** Month's chosen day after a move (iOS `moveMonth` clears the choice): today in this month, else the first. */
object MonthChoice {
    fun day(year: Int, month: Int, today: LocalDate): LocalDate =
        if (today.year == year && today.monthValue == month) today else LocalDate.of(year, month, 1)
}
