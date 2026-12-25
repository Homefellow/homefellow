package org.homefellow.app.today

import org.homefellow.app.home.HomeReads
import org.homefellow.app.home.summary
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.settings.DeviceInfoItem
import org.homefellow.app.core.HouseholdTime
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.PersonSummary
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.design.Motion
import org.homefellow.app.design.Palette

/** Snapshot of all data powering Today, Week, Month, DayScreen, TodosScreen, and Event/Todo sheets. */
data class TodayUiState(
    val loaded: Boolean = false,
    val refreshing: Boolean = false,
    val items: List<AgendaItem> = emptyList(),
    val byDay: Map<LocalDate, List<AgendaItem>> = emptyMap(),
    /** The agenda's own placing: each event once, on its first day from today (iOS `AgendaPlacing.byDay`). */
    val agendaByDay: Map<LocalDate, List<AgendaItem>> = emptyMap(),
    val windowStart: LocalDate? = null,
    val windowEnd: LocalDate? = null,
    val weekStarts: String = "monday",
    val cutShort: Boolean = false,
    val notWorkedOutCount: Int = 0,
    val allTodos: List<DueTodo> = emptyList(),
    val todayTodos: List<DueTodo> = emptyList(),
    val todosOnDay: Map<LocalDate, List<DueTodo>> = emptyMap(),
    val todoSheets: Map<String, TodoSheet> = emptyMap(),
    val calendars: List<CalendarInfo> = emptyList(),
    val devices: List<DeviceInfoItem> = emptyList(),
    val animals: List<PersonSummary> = emptyList(),
    val otherEntities: List<PersonSummary> = emptyList(),
    val newEventsCalendarId: String? = null,
    val struckTodoIds: Set<String> = emptySet(),
    /** The event or to-do just added here, so its title can flash where it lands (docs/app.md, "Motion"). */
    val justAdded: JustAdded? = null,
    /** Rows that arrived from another phone while Today was on screen, each flashing once as it lands. */
    val arrived: Map<String, Long> = emptyMap(),
    val sameCalendarQuestion: SameCalendarQuestion? = null,
    val error: String? = null,
) {
    /** People + animals together. */
    fun everyone(people: List<PersonSummary>): List<PersonSummary> = people + animals

    /** People + animals + vehicles + appliances + providers for Event `"Who's it for?"` and To-do `"What it's about"`. */
    fun allEntities(people: List<PersonSummary>): List<PersonSummary> = people + animals + otherEntities

    fun onDay(day: LocalDate): List<AgendaItem> = byDay[day].orEmpty()

    /** Changes when the row with this id was just added: the trigger for its flash; null otherwise. */
    fun flashToken(id: String): Long? = justAdded?.takeIf { it.id == id }?.token ?: arrived[id]

    fun findItem(eventId: String, occurrence: String?): AgendaItem? {
        if (occurrence != null) {
            items.firstOrNull { it.event == eventId && it.occurrence == occurrence }?.let { return it }
        }
        return items.firstOrNull { it.event == eventId }
    }

    fun calendarById(id: String?): CalendarInfo? = if (id == null) null else calendars.firstOrNull { it.id == id }

    /** The household's "New events go to" calendar, when it's said and still here. */
    val newEventsCalendar: CalendarInfo? get() = calendarById(newEventsCalendarId)

    /** Events on a day as the agenda lists them: once, on their first day. */
    fun agendaOn(day: LocalDate): List<AgendaItem> = agendaByDay[day].orEmpty()

    fun deviceName(deviceId: String?): String? = if (deviceId == null) null else devices.firstOrNull { it.device == deviceId }?.reportedName

    fun timingTargetName(timing: TodoTiming): String? = when (timing) {
        is TodoTiming.BeforeEvent -> {
            val match = items.firstOrNull {
                it.event == timing.event && (timing.occurrence == null || it.occurrence == timing.occurrence)
            } ?: items.firstOrNull { it.event == timing.event }
            match?.title
        }
        is TodoTiming.BeforeTodo -> todoSheets[timing.todo]?.title ?: allTodos.firstOrNull { it.id == timing.todo }?.title
        else -> null
    }

    fun todoLine(todo: DueTodo, today: LocalDate): String? =
        TodoWords.line(
            todo = todo,
            timing = todoSheets[todo.id]?.timing,
            today = today,
            targetName = ::timingTargetName,
        )
}

/** What was just added on this phone (and the day it landed on, to scroll to), and a token that is new each time. */
data class JustAdded(val id: String, val token: Long, val day: LocalDate? = null)

/**
 * Asking for reminders after a to-do gets a day: set by whatever added or changed the to-do, from
 * Today or a page; the frame's `RemindersAskHost` asks once the sheet has gone.
 */
internal class RemindersAskState {
    var pending by androidx.compose.runtime.mutableStateOf(false)
}

/** Detail payload loaded on demand for [EventDetailSheet]. */
data class EventDetailData(
    val view: EventView? = null,
    val tiedTodos: List<DueTodo> = emptyList(),
    val noteAuthorLine: String? = null,
    val loaded: Boolean = false,
)

/**
 * Shared colour rules for event rows, timeline blocks, week rows, and month dots (matching iOS `AgendaEventRow.ruleColours`).
 */
object TodayColours {
    fun ruleColours(item: AgendaItem, colourMap: Map<String, String> = emptyMap()): List<Color> {
        val peopleColours = item.forWhom.mapNotNull { w ->
            val word = w.colour ?: colourMap[w.entity]
            word?.let { Palette.personColor(it) }
        }
        if (peopleColours.isNotEmpty()) return peopleColours
        if (item.isBusyOnly) {
            val ownerWord = item.calendar?.busyOwner?.colour
                ?: item.calendar?.whose?.colour
                ?: item.calendar?.busyOwner?.entity?.let { colourMap[it] }
                ?: item.calendar?.whose?.entity?.let { colourMap[it] }
            if (ownerWord != null) return listOf(Palette.personColor(ownerWord))
        }
        item.calendar?.colour?.let { return listOf(Palette.calendarColor(it)) }
        return if (item.isHomefellows) listOf(Palette.Gold) else emptyList()
    }

    /** Up to 3 distinct person/calendar indicator colours for a day cell dot strip. */
    fun dayDots(items: List<AgendaItem>, colourMap: Map<String, String> = emptyMap()): List<Color> {
        val dots = linkedSetOf<Color>()
        for (item in items) {
            val colours = ruleColours(item, colourMap)
            if (colours.isEmpty()) dots.add(Palette.Ink3) else dots.addAll(colours)
            if (dots.size >= 3) break
        }
        return dots.take(3)
    }

    /** Month's dots: the events' colours, or for a day with to-dos and no events one dot in ink 2 (iOS `month`). */
    fun monthDots(items: List<AgendaItem>, hasTodos: Boolean, colourMap: Map<String, String> = emptyMap()): List<Color> =
        if (items.isEmpty() && hasTodos) listOf(Palette.Ink2) else dayDots(items, colourMap)
}

/**
 * Controller for the Today tab, Week/Month views, DayScreen, TodosScreen, and Event/Todo sheets.
 * Talks exclusively to core via [HomeModel.read] and [HomeModel.save].
 */
/** After something is added: its flash plays where it lands first, then Undo comes in (docs/app.md, Motion). */
object AddedThenUndo {
    /** Most of the flash (held for its first quarter, then fading) has played before the note comes in. */
    const val UNDO_AFTER = Motion.ADDED_FLASH * 6L / 10L
}

/**
 * Whether Today shows its rows yet (docs/app.md, Motion: what was last shown stays while anything new arrives): only
 * once the first read has landed, so no empty line, empty week or Monday-start week stands in for the real one.
 */
object TodayHold {
    fun shows(ui: TodayUiState, choresRead: Boolean = true): Boolean = ui.loaded && choresRead
}

class TodayController(
    private val model: HomeModel,
    private val scope: CoroutineScope,
) {
    /** The last complete personal board can be drawn immediately when returning from another tab. */
    internal var lastBoard: PersonalBoardRead? = null

    private val _ui = MutableStateFlow(TodayUiState())
    val ui: StateFlow<TodayUiState> = _ui.asStateFlow()

    private var lastLoadedRevision: Long = -1L
    @Volatile private var placedOnce: Map<LocalDate, List<AgendaItem>> = emptyMap()
    /** What the last read held (events and open to-dos), to tell what has just arrived from another phone. */
    private var known: Set<String>? = null
    /** What this phone added itself: never "arrived". */
    private val addedHere = java.util.Collections.synchronizedSet(HashSet<String>())
    private var lastLoadedDay: LocalDate? = null
    private var loading = false
    private var waitingReader = false
    private var forceAgain = false
    private val extraRanges = LinkedHashMap<String, List<AgendaItem>>()

    private fun update(f: (TodayUiState) -> TodayUiState) {
        _ui.value = f(_ui.value)
    }

    /** Loads the full agenda window, to-dos, open to-do sheets, calendars, devices, and animals. */
    suspend fun load(force: Boolean = false) {
        val st = model.state.value
        val canReadLocal = st.phase == HomeState.Phase.Member || (st.phase == HomeState.Phase.Removed && st.readOnlyBrowse)
        if (!canReadLocal) return
        val today = st.today()
        if (!force && lastLoadedRevision == st.coreRevision && lastLoadedDay == today && _ui.value.loaded) return
        if (loading) {
            waitingReader = true
            forceAgain = forceAgain || force
            return
        }
        loading = true
        try {
            do {
                waitingReader = false
                forceAgain = false
                val cur = model.state.value
                if (cur.phase != HomeState.Phase.Member && !(cur.phase == HomeState.Phase.Removed && cur.readOnlyBrowse)) return
                val rev = cur.coreRevision
                val curToday = cur.today()
                val zone = cur.timeZone
                readAll(curToday, zone, cur)
                lastLoadedRevision = rev
                lastLoadedDay = curToday
                // A second view asking for this same revision can use the read that just finished.
            } while (forceAgain || lastLoadedRevision != model.state.value.coreRevision || lastLoadedDay != model.state.value.today())
            waitingReader = false
        } finally {
            loading = false
            // The caller's effect was cancelled part-way (its keys changed as the app opened) after another load had
            // come and gone on seeing this one under way: that one is owed, or Today stays unread (an empty sheet).
            if (waitingReader) {
                waitingReader = false
                scope.launch { load(force = true) }
            }
        }
    }

    private suspend fun readAll(today: LocalDate, zone: ZoneId, homeState: HomeState) {
        val first = today.minusDays(31)
        val last = today.plusDays(365)

        val agendaData = runCatching {
            model.read(CalendarRequests.agenda(first, last, zone))
        }.getOrNull()

        val dueTodos = runCatching {
            model.read(TodoReads.due(today))
        }.getOrNull()

        val todayList = runCatching {
            val useEveryone = homeState.shared || homeState.thisPersonId == null
            model.read(TodoReads.today(today, useEveryone))
        }.getOrNull()

        val calendars = runCatching {
            model.read(CalendarRequests.calendars)
        }.getOrNull()

        val devices = runCatching {
            model.read(DeviceRequests.devices)
        }.getOrNull()

        val newEventsCalId = runCatching {
            model.read(CalendarRequests.destination)
        }.getOrElse { _ui.value.newEventsCalendarId }

        val home = runCatching { model.read(HomeReads.lists(homeState.colours)) }.getOrNull()
        val animals = home?.animals?.filterNot { it.isGone }?.map { it.summary() }
        val otherEntities = home?.run {
            (vehicles + appliances + providers).filterNot { it.isGone || it.name.isBlank() }.map { it.summary() }
        }

        // Read open to-do sheets for timing/private details (capped to stay fast).
        val openSheets = LinkedHashMap<String, TodoSheet>(_ui.value.todoSheets)
        if (dueTodos != null) {
            for (t in dueTodos.filter { it.open && (!it.done || it.repeats) }.take(80)) {
                currentCoroutineContext().ensureActive()
                runCatching {
                    model.read(TodoReads.sheet(t.id, today))
                }.getOrNull()?.let { openSheets[t.id] = it }
            }
        }

        val items = agendaData?.items ?: _ui.value.items
        val todos = dueTodos ?: _ui.value.allTodos
        val (indexedByDay, todosByDay) = withContext(Dispatchers.Default) {
            val idx = AgendaPlacing.index(items)
            placedOnce = AgendaPlacing.byDay(items, today).toMap()
            val td = LinkedHashMap<LocalDate, MutableList<DueTodo>>()
            for (t in todos) {
                if (t.open && !t.done && t.stopped == null && !t.target && t.due != null) {
                    td.getOrPut(t.due) { mutableListOf() }.add(t)
                }
            }
            idx to td.mapValues { (_, v) -> v.sortedBy { it.title.lowercase() } }
        }

        if (agendaData != null) extraRanges.clear()

        // Anything new that this phone didn't add itself has come from another phone: it flashes as it lands.
        val now = items.map { it.event }.toSet() + todos.filter { it.open && !it.done }.map { it.id }
        val fresh = ArrivalFlash.fresh(known, now, addedHere)
        known = now
        if (fresh.isNotEmpty()) {
            scope.launch {
                kotlinx.coroutines.delay(350)
                val token = System.nanoTime()
                update { prev -> prev.copy(arrived = prev.arrived + fresh.associateWith { token }) }
                kotlinx.coroutines.delay(Motion.ADDED_FLASH + 300L)
                update { prev -> prev.copy(arrived = prev.arrived - fresh) }
            }
        }

        // A sheet sliding in or away moves on its own: what was read lands once it has come to rest (aphone-m03).
        SheetMotion.awaitStill()
        update { prev ->
            prev.copy(
                loaded = true,
                items = items,
                byDay = indexedByDay,
                agendaByDay = placedOnce,
                windowStart = if (agendaData != null) first else prev.windowStart,
                windowEnd = if (agendaData != null) last else prev.windowEnd,
                weekStarts = agendaData?.weekStarts ?: homeState.weekStarts,
                cutShort = agendaData?.cutShort ?: prev.cutShort,
                notWorkedOutCount = agendaData?.notWorkedOutCount ?: prev.notWorkedOutCount,
                allTodos = todos,
                todayTodos = todayList ?: prev.todayTodos,
                todosOnDay = todosByDay,
                todoSheets = openSheets,
                calendars = calendars ?: prev.calendars,
                devices = devices ?: prev.devices,
                animals = animals ?: prev.animals,
                otherEntities = otherEntities ?: prev.otherEntities,
                newEventsCalendarId = newEventsCalId,
                error = null,
            )
        }
    }

    /** Loads additional agenda items when Week or Month scrolls past the primary window. */
    suspend fun ensureRange(first: LocalDate, last: LocalDate) {
        val cur = _ui.value
        val ws = cur.windowStart
        val we = cur.windowEnd
        if (ws != null && we != null && !first.isBefore(ws) && !last.isAfter(we)) return
        val key = "$first|$last"
        if (extraRanges.containsKey(key)) return
        val zone = model.state.value.timeZone
        val got = runCatching {
            model.read(CalendarRequests.agenda(first, last, zone)).items
        }.getOrDefault(emptyList())
        extraRanges[key] = got
        val extraIndex = withContext(Dispatchers.Default) { AgendaPlacing.index(got) }
        update { prev ->
            val merged = LinkedHashMap(prev.byDay)
            for ((d, list) in extraIndex) {
                if (ws == null || we == null || d.isBefore(ws) || d.isAfter(we)) {
                    merged[d] = list
                }
            }
            prev.copy(byDay = merged)
        }
    }

    /**
     * Pull-to-refresh: only asks the other phones for anything new (iOS `store.syncNow()`), then reads again. This
     * phone's own calendars are re-read by themselves when they change (MainActivity's calendar observer).
     */
    fun refreshWithSync() {
        if (_ui.value.refreshing) return
        scope.launch {
            update { it.copy(refreshing = true, error = null) }
            try {
                model.sync()
                load(force = true)
            } finally {
                update { it.copy(refreshing = false) }
            }
        }
    }

    /** Dismisses an open "Is this the same calendar?" prompt without changing calendar linking. */
    fun dismissSameCalendar() {
        update { it.copy(sameCalendarQuestion = null) }
    }

    /** Answers "Is this the same calendar?": `same = true` links via `link_local_calendar`; `false` re-reads with `confirmed_new = true`. */
    fun answerSameCalendar(context: Context, question: SameCalendarQuestion, same: Boolean) {
        scope.launch {
            update { it.copy(sameCalendarQuestion = null) }
            try {
                if (same) {
                    CalendarConnections.link(context, model, question.householdCalendarId, question.localKey)
                } else {
                    AndroidCalendarProvider.readSingleCalendar(
                        context = context,
                        model = model,
                        calendarKey = question.localKey,
                        confirmedNew = true,
                    )
                }
                model.refresh()
                load(force = true)
                model.syncNow()
            } catch (e: CoreRefusal) {
                model.showToast(e.friendlyMessage())
            } catch (_: Exception) {
                model.showToast("That didn't work. Try again.")
            }
        }
    }

    // ---- Event detail & mutations ----

    suspend fun loadEventDetail(eventId: String, occurrence: String?): EventDetailData {
        val today = model.state.value.today()
        val view = runCatching { model.read(EventRequests.read(eventId, occurrence)) }.getOrNull()
        val occ = view?.item?.occurrence ?: occurrence
        val tied = runCatching {
            model.read(TodoReads.forEvent(eventId, occ, today))
                .filter { it.open && !it.done }
        }.getOrDefault(emptyList())
        val noteAuthor = runCatching {
            val setBy = model.read(HomeReads.setBy("event", eventId, "note"))
            val byName = setBy?.name ?: setBy?.person?.let { model.state.value.person(it)?.name }
            val onDay = setBy?.on
            if (byName != null) {
                if (onDay != null) "$byName, ${TodayWords.monthDay(onDay)}" else byName
            } else {
                null
            }
        }.getOrNull()
        return EventDetailData(view = view, tiedTodos = tied, noteAuthorLine = noteAuthor, loaded = true)
    }

    suspend fun setEventWhom(opening: EventView, whom: List<String>): Result<Unit> =
        saved("Saved") { model.save(EventRequests.whom(opening, whom)).entry }

    suspend fun setEventNote(opening: EventView, note: String?): Result<Unit> =
        saved("Saved") { model.save(EventRequests.note(opening, note)).entry }

    internal suspend fun addEvent(
        context: Context,
        day: LocalDate,
        delivery: EventDelivery,
        draft: EventCreation,
    ): Result<Unit> {
        return try {
            val reply = model.save(delivery.request(draft))
            val eventId = reply.event
            addedHere += eventId

            // The durable queue is shared with WorkManager. A retry looks up the same link.
            if (reply.write != null) {
                val core = model.core()
                runCatching { AndroidCalendarProvider.drainPendingWrites(context, core) }
            }

            load(force = true)
            model.buzzSuccess()
            flashAdded(eventId, day)
            val today = model.state.value.today()
            model.showUndo("Added to ${TodayWords.dayName(day, today)}") {
                model.undo(reply.entry)
                load(force = true)
            }
            Result.success(Unit)
        } catch (e: CoreRefusal) {
            Result.failure(Exception(e.friendlyMessage()))
        } catch (_: Exception) {
            Result.failure(Exception("That didn't work. Try again."))
        }
    }

    internal suspend fun editOwnEvent(opening: EventView, draft: EventCreation, repeatChosen: Boolean): Result<Unit> =
        saved("Saved") { model.save(EventRequests.edit(opening, draft, repeatChosen)).entry }

    suspend fun removeOwnEvent(opening: EventView): Result<Unit> =
        saved("Removed") { model.save(EventRequests.remove(opening)).entry }

    // ---- To-do detail & mutations ----

    suspend fun loadTodoDetail(todoId: String): TodoSheet? {
        val today = model.state.value.today()
        val sheet = runCatching {
            model.read(TodoReads.sheet(todoId, today))
        }.getOrNull()
        if (sheet != null) {
            // Kept for the page once the sheet that asked has come to rest: Today redrawn beneath a rising sheet
            // stalls its slide (the sheet itself shows what it read at once, through what this returns).
            scope.launch {
                SheetMotion.awaitStill()
                update { it.copy(todoSheets = it.todoSheets + (todoId to sheet)) }
            }
        }
        return sheet
    }

    /** The day a to-do was added, from who set it first (iOS reads `who_set` for the to-do's `gone`). */
    suspend fun addedOn(todoId: String): LocalDate? = runCatching {
        model.read(HomeReads.setBy("todo", todoId, "gone"))?.on
    }.getOrNull()

    /** Loads recently done to-do sheets (last 14 days) for `TodosScreen`. */
    suspend fun loadDoneLately(): List<TodoSheet> {
        val today = model.state.value.today()
        val all = _ui.value.allTodos
        val sheets = mutableListOf<TodoSheet>()
        for (t in all.filter { it.done && !it.repeats }.take(40)) {
            runCatching {
                model.read(TodoReads.sheet(t.id, today))
            }.getOrNull()?.let(sheets::add)
        }
        sheets += _ui.value.todoSheets.values.filter { it.timing.isRepeating }
        return TodoGroups.doneLately(sheets, today)
    }

    /** Ticks a to-do and shows an Undo banner that calls `take_back_tick` (untick). */
    private val savingTicks = mutableSetOf<String>()

    fun tickTodo(todo: DueTodo, doneBy: String? = null, onSaved: (() -> Unit)? = null) {
        if (!savingTicks.add(todo.id)) return
        scope.launch {
            val today = model.state.value.today()
            update { it.copy(struckTodoIds = it.struckTodoIds + todo.id) }
            try {
                val reply = model.save(completeTodo(todo.id, today, doneBy))
                model.buzzSuccess()
                onSaved?.invoke()
                val note = TodoWords.doneNote(reply.next, todo.repeats)
                load(force = true)
                val entry = reply.entry
                if (entry == null) model.showToast(note) else model.showUndo(note) {
                    model.undo(entry)
                    update { it.copy(struckTodoIds = it.struckTodoIds - todo.id) }
                    load(force = true)
                }
            } catch (e: CoreRefusal) {
                update { it.copy(struckTodoIds = it.struckTodoIds - todo.id) }
                model.showToast(e.friendlyMessage())
            } catch (_: Exception) {
                update { it.copy(struckTodoIds = it.struckTodoIds - todo.id) }
                model.showToast("That didn't work. Try again.")
            } finally {
                savingTicks.remove(todo.id)
            }
        }
    }

    /** Unticks a to-do by id (used when tapping a struck-through row on Today). */
    fun untickById(todoId: String) {
        scope.launch {
            val detail = loadTodoDetail(todoId) ?: return@launch
            val res = untickTodo(detail)
            if (res.isSuccess) {
                update { it.copy(struckTodoIds = it.struckTodoIds - todoId) }
            }
        }
    }

    /** A previously booked appointment may be outside Today's cached range. */
    suspend fun bookedEvent(id: String): AgendaItem? = try {
        model.read(EventRequests.read(id, null)).item
    } catch (cancelled: kotlinx.coroutines.CancellationException) {
        throw cancelled
    } catch (_: Exception) {
        null
    }

    /** Read only the selected week, including dates outside Today's cached window. */
    suspend fun bookingWeek(start: LocalDate, today: LocalDate): AgendaData {
        val zone = model.state.value.timeZone
        val agenda = model.read(CalendarRequests.agenda(maxOf(today, start), start.plusDays(6), zone))
        return agenda.copy(items = Booking.weekEvents(agenda.items, start, today))
    }

    /**
     * Books a repeating to-do's appointment (`tie_appointment`), with Undo: "Booked: Wednesday, December 2, 10 am"
     * (iOS `BookingSheet.book`). The booking can be changed to another event, never cleared, as on the iPhone.
     */
    suspend fun tieAppointment(sheet: TodoSheet, event: AgendaItem): Result<Unit> =
        saved(Booking.booked(event)) { model.save(EventRequests.tie(sheet, event)).entry }

    suspend fun changeWho(sheet: TodoSheet, who: String): Result<Unit> =
        correctCompletion(sheet, who, "Done")

    suspend fun untickTodo(sheet: TodoSheet): Result<Unit> {
        val skipped = sheet.timing.isRepeating && sheet.ticks.firstOrNull()?.skipped == true
        return correctCompletion(sheet, null, if (skipped) "Not skipped after all" else "Not done after all")
    }

    private suspend fun correctCompletion(sheet: TodoSheet, person: String?, label: String) =
        saved(label) {
            val change = TodoChange.correctCompletion(sheet, person)
            val result = model.save(TodayRequests.changeTodo(sheet.id, change))
            if (person == null) update { it.copy(struckTodoIds = it.struckTodoIds - sheet.id) }
            result.entry
        }

    suspend fun skipTodo(todo: DueTodo): Result<Unit> {
        val today = model.state.value.today()
        return try {
            val reply = model.save(skipRound(todo.id, today))
            val entryId = reply.entry
            val nextTodo = reply.next
            val every = (_ui.value.todoSheets[todo.id]?.timing as? TodoTiming.Repeats)?.every ?: todo.repeatsEvery
            val note = TodoWords.skippedNote(nextTodo, every)
            load(force = true)
            if (entryId != null) {
                model.showUndo(note) {
                    model.undo(entryId)
                    load(force = true)
                }
            }
            Result.success(Unit)
        } catch (e: CoreRefusal) {
            Result.failure(Exception(e.friendlyMessage()))
        } catch (_: Exception) {
            Result.failure(Exception("That didn't work. Try again."))
        }
    }

    suspend fun markNotNeeded(todoId: String): Result<Unit> =
        saved("Not needed") { model.save(notNeeded(todoId)).entry }

    suspend fun removeTodo(sheet: TodoSheet): Result<Unit> =
        saved("Removed") { model.save(TodayRequests.removeTodo(sheet.id, sheet.editRevision)).entry }

    private suspend fun editTodo(sheet: TodoSheet, change: TodoChange): Result<Unit> =
        saved("Saved") { model.save(TodayRequests.changeTodo(sheet.id, change)).entry }

    suspend fun setTodoPrivate(sheet: TodoSheet, isPrivate: Boolean): Result<Unit> =
        editTodo(sheet, TodoChange.visibility(sheet, isPrivate))

    suspend fun setTodoWho(sheet: TodoSheet, who: String?): Result<Unit> =
        editTodo(sheet, TodoChange.assign(sheet, who))

    suspend fun setTodoAbout(sheet: TodoSheet, about: List<String>): Result<Unit> =
        editTodo(sheet, TodoChange.about(sheet, about))

    /** Marks a row as just added for the length of its flash, then lets it go so it never plays twice. */
    private fun flashAdded(id: String, day: LocalDate? = null) {
        if (id.isBlank()) return
        val added = JustAdded(id, System.nanoTime(), day)
        update { it.copy(justAdded = added) }
        scope.launch {
            kotlinx.coroutines.delay(Motion.ADDED_FLASH + 300L)
            update { if (it.justAdded == added) it.copy(justAdded = null) else it }
        }
    }

    internal suspend fun saveTodo(
        delivery: TodoDelivery, draft: NewTodo, editing: TodoSheet?, keepDone: Boolean, hasDay: Boolean,
    ): Result<Unit> {
        val request = delivery.request(draft, editing, keepDone)
        if (editing != null) {
            return saved("Saved") {
                val result = model.save(request)
                if (hasDay) model.presentation.reminderPrompt.pending = true
                result.entry
            }
        }
        return try {
            val result = model.save(request)
            model.buzzSuccess()
            val todoId = result.id
            addedHere += todoId
            val entryId = result.entry
            // Saved: the sheet can go now (aphone-m11). The row is read in and flashes where it lands, and Undo
            // comes in once the flash has had its moment, one moment at a time.
            scope.launch {
                load(force = true)
                flashAdded(todoId, (draft.timing as? TodoTiming.On)?.due)
                kotlinx.coroutines.delay(AddedThenUndo.UNDO_AFTER)
                if (entryId != null) {
                    model.showUndo("Added") {
                        model.undo(entryId)
                        load(force = true)
                    }
                } else {
                    model.showToast("Added")
                }
            }
            // The first to-do with a day asks for reminders, after it's added.
            if (hasDay) model.presentation.reminderPrompt.pending = true
            Result.success(Unit)
        } catch (e: CoreRefusal) {
            Result.failure(Exception(e.friendlyMessage()))
        } catch (_: Exception) {
            Result.failure(Exception("That didn't work. Try again."))
        }
    }

    private suspend fun saved(undoMessage: String, block: suspend () -> String?): Result<Unit> {
        return try {
            val entryId = block()
            load(force = true)
            if (entryId != null) {
                model.showUndo(undoMessage) {
                    model.undo(entryId)
                    load(force = true)
                }
            } else {
                model.showToast(undoMessage)
            }
            Result.success(Unit)
        } catch (e: CoreRefusal) {
            Result.failure(Exception(e.friendlyMessage()))
        } catch (_: Exception) {
            Result.failure(Exception("That didn't work. Try again."))
        }
    }
}

/**
 * Done rows that hold their place on Today (matching iOS `DoneHolding`): a ticked to-do is struck, dims, and stays
 * where it was, even though the core's list no longer has it, until Today is left or the tick is taken back.
 */
@androidx.compose.runtime.Stable
class DoneHolding {
    private data class Held(val todo: DueTodo, val index: Int, val list: String)

    private val held = androidx.compose.runtime.mutableStateMapOf<String, Held>()

    /** Holds [todo] where it is in [shown], the rows of the list named [list]. */
    fun hold(todo: DueTodo, shown: List<DueTodo>, list: String) {
        held[todo.id] = Held(todo, shown.indexOfFirst { it.id == todo.id }.coerceAtLeast(0), list)
    }

    /** Lets one row go: its tick was taken back. */
    fun release(id: String) {
        held.remove(id)
    }

    /** [now] as the core has it, with the rows held in [list] back in their places while they are still [struck]. */
    fun list(now: List<DueTodo>, list: String, struck: Set<String>): List<DueTodo> {
        val mine = held.values.filter { it.list == list && it.todo.id in struck }
        if (mine.isEmpty()) return now
        val rows = now.toMutableList()
        val present = now.map { it.id }.toHashSet()
        mine.sortedBy { it.index }.forEach { h ->
            if (h.todo.id !in present) rows.add(h.index.coerceIn(0, rows.size), h.todo)
        }
        return rows
    }
}
