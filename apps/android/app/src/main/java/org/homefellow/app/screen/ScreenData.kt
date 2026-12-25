package org.homefellow.app.screen

import org.homefellow.app.family.ListReads
import org.homefellow.app.family.ListSummary
import org.homefellow.app.family.FamilyListView
import org.homefellow.app.family.ListItem
import org.homefellow.app.family.ChoreChart
import org.homefellow.app.family.ChoreGoal
import org.homefellow.app.family.ChoreTarget
import org.homefellow.app.family.ChildChores
import org.homefellow.app.home.HomeReads
import org.homefellow.app.home.HomeListsData
import org.homefellow.app.today.DueTodo
import org.homefellow.app.today.TodoReads
import org.homefellow.app.today.EventWallTime
import org.homefellow.app.today.AgendaItem
import org.homefellow.app.today.CalendarRequests
import org.homefellow.app.HouseholdHeader
import org.homefellow.app.DeviceApps
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.read
import org.homefellow.app.core.ScreenTimes
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import org.homefellow.app.core.Core

// What the family screen shows, read from the core like any device (docs/app.md, "The family screen"). The core
// hands a shared device, or one with its family screen on, nothing it doesn't show: a busy-only calendar's events
// come with no title, and private to-dos or private lists never come (docs/ffi.md). The screen shows what it's
// given, as the iPad does, and doesn't hide anything more itself.

enum class PersonKind { Adult, Other, Child, Animal }

data class ScreenPerson(val id: String, val name: String, val picture: String?, val colour: PersonColour, val kind: PersonKind)

data class ScreenEvent(
    val id: String,
    val day: LocalDate,
    /** Minutes after midnight; null for all day. */
    val start: Int?,
    val end: Int?,
    /** Null for a busy-only calendar's. */
    val title: String?,
    val place: String?,
    val whom: List<String>,
    /** A busy-only calendar's person, "" when it's nobody's in particular; null when not busy-only. */
    val busy: String?,
    /** Underlying household event id (for editing or removing a Homefellow-owned event on the screen). */
    val eventId: String = id.substringBefore('|'),
    /** True when the event is Homefellow-owned (editable from the screen) rather than read from a phone calendar. */
    val isHomefellows: Boolean = false,
    val calendarColour: String? = null,
) {
    fun involves(person: String) = busy == person || person in whom
}

/** An event being added or changed directly on the Family Screen. */
data class ScreenEventDraft(
    val title: String,
    val day: LocalDate,
    val allDay: Boolean,
    val start: Int,
    val end: Int,
    val place: String,
    val whom: List<String>,
)

/** Pure month-grid math for the Family Screen's Month view. */
object ScreenMonthGrid {
    private val monthNames = listOf(
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    )

    fun headers(weekStartsMonday: Boolean): List<String> =
        if (weekStartsMonday) listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
        else listOf("Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat")

    fun days(year: Int, month: Int, weekStartsMonday: Boolean): List<LocalDate> {
        val first = LocalDate.of(year, month, 1)
        // ISO DayOfWeek: Monday=1 ... Sunday=7
        val iso = first.dayOfWeek.value
        val lead = if (weekStartsMonday) iso - 1 else iso % 7
        val length = first.lengthOfMonth()
        val totalCells = ((lead + length + 6) / 7) * 7
        return (0 until totalCells).map { first.plusDays((it - lead).toLong()) }
    }

    fun title(year: Int, month: Int, todayYear: Int): String {
        val name = monthNames[(month - 1).coerceIn(0, 11)]
        return if (year == todayYear) name else "$name $year"
    }
}

data class ScreenTodo(val id: String, val title: String, val who: String?, val line: String)

data class ScreenChore(
    val chore: String, val child: String, val title: String, val icon: String, val stars: Int,
    val doneAt: Instant?, val tick: String?,
    val entry: String? = null, val editRevision: String? = null,
) {
    val key: String get() = "$chore|$child"

    internal fun target() = ChoreTarget(chore, editRevision ?: org.homefellow.app.core.unreadable("edit_revision"))
}

typealias ScreenGoal = ChoreGoal

internal fun ChildChores.screenChores() = chores.map {
    ScreenChore(it.chore, child, it.title, it.icon, it.done?.stars ?: it.stars, it.done?.at, it.done?.id, it.done?.entry, it.editRevision)
}

data class ScreenChild(val id: String, val name: String, val stars: Int, val left: Int, val goal: ScreenGoal?)

data class ScreenItem(val id: String, val text: String, val person: String?, val screen: Boolean)

data class ScreenList(val id: String, val name: String, val icon: String?, val groceries: Boolean, val toGet: List<ScreenItem>, val ticked: List<ScreenItem>, val suggestions: List<String>)

data class ScreenSnapshot(
    val household: String = "",
    val zone: ZoneId = ZoneId.systemDefault(),
    val today: LocalDate = LocalDate.now(),
    val people: List<ScreenPerson> = emptyList(),
    val days: List<Pair<LocalDate, List<ScreenEvent>>> = emptyList(),
    val todos: List<ScreenTodo> = emptyList(),
    val children: List<ScreenChild> = emptyList(),
    val chores: List<ScreenChore> = emptyList(),
    val family: ScreenGoal? = null,
    val lists: List<ScreenList> = emptyList(),
    val showsTodos: Boolean = true,
    val showsChores: Boolean = true,
    val showsLists: Boolean = true,
    /** The household's, shared: taking a star back and giving a reward need the grown-ups' code. */
    val shared: Boolean = false,
    val codeSet: Boolean = false,
    /** Who may add or change events on this screen: `off`, `code` (default), or `anyone`. */
    val eventsEdit: String = "code",
    /** Whether the household's week starts on Monday (`household.week_starts == "monday"`). */
    val weekStartsMonday: Boolean = false,
    /** Coarse household weather location, when turned on in Settings. */
    val weatherConfig: org.homefellow.app.core.WeatherConfig? = null,
    val times: ScreenTimes = ScreenTimes(),
    /** Whether the household's Photos is on: its frames can show while resting. */
    val photos: Boolean = false,
    val hubDevices: List<String> = emptyList(),
) {
    fun person(id: String?) = people.firstOrNull { it.id == id }
    val todayEvents get() = days.firstOrNull()?.second.orEmpty()
    val comingUpDays get() = days.drop(1).take(2)
}

/** One timed event block placed on the Day-by-Person grid, with its column run and overlap lane. */
data class PlacedDayBlock(
    val id: String,
    val event: ScreenEvent,
    val run: IntRange,
    val lane: Int,
    val laneCount: Int,
)

/** Computed columns, hour span, and non-overlapping block placement for a single day. */
data class DayLayout(
    val people: List<ScreenPerson>,
    val hasUntagged: Boolean,
    val columnCount: Int,
    val hours: IntRange,
    val blocks: List<PlacedDayBlock>,
)

/** Pure layout helpers for the Day-by-Person sheet, matching iPad's DayColumns. */
object DayColumns {
    /** Everyone with a column on this day: grown-ups and children always; animals only when something is specifically for them. */
    fun people(events: List<ScreenEvent>, family: List<ScreenPerson>): List<ScreenPerson> =
        family.filter { p ->
            p.kind != PersonKind.Animal || events.any { it.involves(p.id) && !ScreenWords.isEveryone(it.whom, family) }
        }

    /** Dynamic hour range: at least 7 am to 9 pm, expanded to hold any earlier or later events on this day. */
    fun hours(events: List<ScreenEvent>): IntRange {
        val starts = events.mapNotNull { it.start?.div(60) }
        val ends = events.mapNotNull { e ->
            val endMin = e.end ?: e.start?.plus(60) ?: return@mapNotNull null
            (endMin + 59) / 60
        }
        val low = minOf(7, starts.minOrNull() ?: 7).coerceAtLeast(0)
        val high = maxOf(21, minOf(24, ends.maxOrNull() ?: 21))
        return low..high
    }

    /** Joins adjacent column indices into contiguous ranges so non-adjacent people never span across uninvolved columns. */
    fun columnRuns(cols: List<Int>): List<IntRange> {
        val runs = mutableListOf<IntRange>()
        for (c in cols.sorted().distinct()) {
            val last = runs.lastOrNull()
            if (last != null && last.last == c - 1) {
                runs[runs.lastIndex] = last.first..c
            } else {
                runs.add(c..c)
            }
        }
        return runs
    }

    /**
     * Greedy cluster-based lane packing for overlapping time intervals `(id, startMinute, endMinute)`.
     * Returns `id -> (lane, laneCount)` where `lane` is 0-indexed and `laneCount` is the cluster's width.
     */
    fun assignLanes(blocks: List<Triple<String, Int, Int>>): Map<String, Pair<Int, Int>> {
        val sorted = blocks.sortedWith(compareBy({ it.second }, { it.third }, { it.first }))
        val result = mutableMapOf<String, Pair<Int, Int>>()
        val cluster = mutableListOf<Pair<String, Int>>()
        val laneEnds = mutableListOf<Int>()
        var clusterEnd = Int.MIN_VALUE

        fun close() {
            if (cluster.isEmpty()) return
            val count = maxOf(1, laneEnds.size)
            for ((id, lane) in cluster) {
                result[id] = lane to count
            }
            cluster.clear()
            laneEnds.clear()
        }

        for ((id, start, end) in sorted) {
            if (start >= clusterEnd) close()
            val free = laneEnds.indexOfFirst { it <= start }
            if (free >= 0) {
                laneEnds[free] = end
                cluster.add(id to free)
            } else {
                laneEnds.add(end)
                cluster.add(id to (laneEnds.size - 1))
            }
            clusterEnd = maxOf(clusterEnd, end)
        }
        close()
        return result
    }

    /**
     * Computes columns (adding a `"Household"` column for untagged timed events) and side-by-side lanes
     * so concurrent events occupying overlapping columns never draw on top of each other.
     */
    fun layout(events: List<ScreenEvent>, family: List<ScreenPerson>): DayLayout {
        val people = people(events, family)
        val hours = hours(events)
        val timed = events.filter { it.start != null }
        val hasUntagged = timed.any { e ->
            !ScreenWords.isEveryone(e.whom, family) && people.indices.none { e.involves(people[it].id) }
        }
        val untaggedCol = if (hasUntagged) people.size else null
        val columnCount = people.size + if (hasUntagged) 1 else 0

        data class RawEntry(val event: ScreenEvent, val run: IntRange, val start: Int, val end: Int)

        val raw = mutableListOf<RawEntry>()
        for (e in timed) {
            val start = e.start ?: continue
            val end = maxOf(e.end ?: (start + 60), start + 30)
            val cols = if (ScreenWords.isEveryone(e.whom, family)) {
                people.indices.toList()
            } else {
                people.indices.filter { e.involves(people[it].id) }.ifEmpty { listOfNotNull(untaggedCol) }
            }
            for (run in columnRuns(cols)) {
                raw.add(RawEntry(e, run, start, end))
            }
        }

        // If a multi-column run overlaps in time with a different intersecting run, split around conflicted columns
        // so every overlapping pair shares the exact same run and can be cleanly placed into side-by-side lanes.
        val resolved = mutableListOf<RawEntry>()
        for (a in raw) {
            if (a.run.first == a.run.last) {
                resolved.add(a)
                continue
            }
            val conflicted = a.run.filter { col ->
                raw.any { b ->
                    b !== a && b.run != a.run && col in b.run && a.start < b.end && b.start < a.end
                }
            }.toSet()
            if (conflicted.isEmpty()) {
                resolved.add(a)
            } else {
                val pieces = conflicted.map { it..it } + columnRuns(a.run.filter { it !in conflicted })
                for (piece in pieces.sortedBy { it.first }) {
                    resolved.add(RawEntry(a.event, piece, a.start, a.end))
                }
            }
        }

        val placed = mutableListOf<PlacedDayBlock>()
        for ((run, group) in resolved.groupBy { it.run }) {
            val keyed = group.mapIndexed { idx, entry ->
                val key = "${entry.event.id}|${run.first}-${run.last}|$idx"
                key to entry
            }
            val lanes = assignLanes(keyed.map { (key, entry) -> Triple(key, entry.start, entry.end) })
            for ((key, entry) in keyed) {
                val (lane, count) = lanes[key] ?: (0 to 1)
                placed.add(PlacedDayBlock(key, entry.event, run, lane, count))
            }
        }
        placed.sortWith(compareBy({ it.event.start ?: 0 }, { it.run.first }, { it.lane }, { it.id }))
        return DayLayout(people, hasUntagged, columnCount, hours, placed)
    }
}

object ScreenReading {
    /** Reads everything the screen shows for `today`, in the household's zone. */
    suspend fun load(core: Core): ScreenSnapshot {
        val household = core.read(HouseholdHeader.reading)
        val zone = household.timeZone
        val today = LocalDate.now(zone)
        var people = family(core.read(HomeReads.lists(core.read(HomeReads.colours).words)))
        // A missing grant or unreadable settings must never turn this into a personal tablet.
        val settings = core.read(DeviceRequests.settings())
        val apps = DeviceApps.resolve(household.appAccess, wall = true, adult = false)
        val showsTodos = settings.todos
        val showsChores = BuiltInApp.Chores in apps.active
        val showsLists = BuiltInApp.Lists in apps.active
        val shared = settings.shared

        var children = emptyList<ScreenChild>()
        var chores = emptyList<ScreenChore>()
        var familyGoal: ScreenGoal? = null
        if (showsChores) {
            val chart = core.read(ChoreChart.on(today))
            children = chart.children.map { ScreenChild(it.child, it.name, it.stars, it.left, it.goal) }
            chores = chart.children.flatMap { it.screenChores() }
            familyGoal = chart.family
            // Keep children ordered eldest-first (matching the chores chart) everywhere on Today and Chores.
            people = orderChildrenByChart(people, children.map { it.id })
        }

        val agenda = core.read(CalendarRequests.agenda(today, today.plusDays(6), zone)).items
        val days = events(agenda, (0L until 7L).map { today.plusDays(it) }, people)
        val todos = if (showsTodos) todos(core.read(TodoReads.today(today, everyone = true)), today) else emptyList()

        val lists = if (!showsLists) emptyList() else filterScreenLists(core.read(ListReads.summaries))
            .mapNotNull { summary ->
                val view = core.read(ListReads.list(summary.id))
                view.takeUnless { it.isPrivate }?.let { list(it) }
            }

        return ScreenSnapshot(
            household = household.name, zone = zone, today = today, people = people, days = days, todos = todos,
            children = children, chores = chores, family = familyGoal, lists = lists,
            showsTodos = showsTodos, showsChores = showsChores, showsLists = showsLists, shared = shared,
            // A person's own device in the layout acts as that person: no code is asked for.
            codeSet = if (shared) settings.codeSet else true,
            eventsEdit = settings.eventsEdit,
            weekStartsMonday = household.weekStarts == "monday",
            weatherConfig = org.homefellow.app.core.WeatherConfig.from(
                place = household.weatherPlace,
                lat = household.weatherLat,
                lon = household.weatherLon,
                unit = household.weatherUnit,
            ),
            times = settings.times,
            photos = apps.frames,
            hubDevices = settings.hubDevices,
        )
    }

    /** Loads the full grid of days for a Month view in the household's zone. */
    suspend fun loadMonth(core: Core, days: List<LocalDate>, people: List<ScreenPerson>, zone: ZoneId): List<Pair<LocalDate, List<ScreenEvent>>> {
        val first = days.firstOrNull() ?: return emptyList()
        val last = days.lastOrNull() ?: return emptyList()
        val agenda = core.read(CalendarRequests.agenda(first, last, zone)).items
        return events(agenda, days, people)
    }

    /** The lists the family screen shows: made ones and Groceries (offered before it's made). */
    fun filterScreenLists(items: List<ListSummary>) =
        items.filter { !it.isPrivate && (it.made || it.groceries) }

    /** Reorders children in [people] to match the eldest-first order reported by the chores chart. */
    fun orderChildrenByChart(people: List<ScreenPerson>, childIds: List<String>): List<ScreenPerson> {
        if (childIds.isEmpty()) return people
        val order = childIds.withIndex().associate { it.value to it.index }
        val kids = people.filter { it.kind == PersonKind.Child }.sortedBy { order[it.id] ?: Int.MAX_VALUE }
        return people.filter { it.kind == PersonKind.Adult || it.kind == PersonKind.Other } +
            kids + people.filter { it.kind == PersonKind.Animal }
    }

    /** Keep unclassified people in family order. Only explicit adults are named in the grown-up prompt. */
    fun family(lists: HomeListsData): List<ScreenPerson> {
        val people = lists.people.filter { !it.isGone && it.livesHere != false }
        val ordered = people.filter { it.kind == "adult" }.map { it to PersonKind.Adult } +
            people.filter { it.kind != "adult" && it.kind != "child" }.map { it to PersonKind.Other } +
            people.filter { it.kind == "child" }.map { it to PersonKind.Child } +
            lists.animals.filterNot { it.isGone }.map { it to PersonKind.Animal }
        return ordered.mapIndexed { n, (p, kind) ->
            ScreenPerson(p.id, p.name, p.picture, PersonColour.named(p.colour, n), kind)
        }
    }

    fun events(items: List<AgendaItem>, days: List<LocalDate>, family: List<ScreenPerson>): List<Pair<LocalDate, List<ScreenEvent>>> {
        val order = family.withIndex().associate { it.value.id to it.index }
        val byDay = mutableMapOf<LocalDate, MutableList<ScreenEvent>>()
        for (item in items) {
            val whom = item.forWhom.map { it.entity }.filter { it in order }.sortedBy { order[it] }
            val calendar = item.calendar
            val busyOnly = item.isBusyOnly
            val busy = if (busyOnly) calendar?.busyOwner?.entity ?: calendar?.whose?.entity ?: "" else null
            val start = item.startTime ?: continue
            val end = item.endTime ?: continue
            val first = start.day
            val last = if (item.allDay) maxOf(first, end.day.minusDays(1)) else first
            val s = if (start is EventWallTime.Timed) start.hour * 60 + start.minute else null
            val e = when {
                s == null -> null
                end is EventWallTime.Timed && end.day == first -> end.hour * 60 + end.minute
                else -> 23 * 60 + 59
            }
            for (d in days) {
                if (d < first || d > last) continue
                byDay.getOrPut(d) { mutableListOf() }.add(
                    ScreenEvent(
                        id = item.id + "|" + d,
                        day = d,
                        start = s,
                        end = e,
                        title = item.title,
                        place = item.place,
                        whom = whom,
                        busy = busy,
                        eventId = item.event,
                        isHomefellows = item.isHomefellows,
                        calendarColour = if (busyOnly) null else calendar?.colour,
                    ),
                )
            }
        }
        return days.map { d ->
            d to byDay[d].orEmpty().sortedWith(compareBy<ScreenEvent>({ it.start != null }, { it.start ?: 0 }, { it.title ?: "" }))
        }
    }

    /** The to-dos the screen shows: open, showing today, not done, with repeat wording like iPad. */
    fun todos(items: List<DueTodo>, today: LocalDate): List<ScreenTodo> = items.mapNotNull { t ->
        if (!t.open || !t.showing || t.done || t.isPrivate) return@mapNotNull null
        val repeatLine = if (t.repeats) ScreenWords.repeatEvery(t.repeatsEvery?.toCoreText()) else null
        // A to-do whose day has passed leads with its calm line, repeating or not (docs/app.md, screen 8 item 4).
        val line = wasDueLine(t, today) ?: repeatLine ?: dueLine(t, today)
        ScreenTodo(t.id, t.title, t.who, line)
    }

    private fun wasDueLine(t: DueTodo, today: LocalDate): String? {
        val due = t.due ?: return null
        return if (t.overdue || due < today) org.homefellow.app.today.TodoWords.wasDue(due, today) else null
    }

    private fun dueLine(t: DueTodo, today: LocalDate): String {
        val due = t.due ?: return ""
        if (t.target && t.weekOf != null) return "The week of " + ScreenWords.monthDay(t.weekOf)
        return when {
            due == today -> "Due today"
            due == today.plusDays(1) -> "Due tomorrow"
            else -> "By " + ScreenWords.monthDay(due)
        }
    }

    fun list(view: FamilyListView, includeTicked: Boolean = true): ScreenList {
        fun item(row: ListItem) = ScreenItem(row.id, row.text, row.added?.person, row.added?.screen != null)
        return ScreenList(
            view.id, view.name, view.icon, view.groceries, view.toGet.map(::item),
            if (includeTicked) view.ticked.map(::item) else emptyList(), view.suggestions,
        )
    }
}
