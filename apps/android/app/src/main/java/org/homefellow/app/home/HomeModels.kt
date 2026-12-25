package org.homefellow.app.home

import org.homefellow.app.core.rows
import org.homefellow.app.core.revisionField
import org.homefellow.app.core.unreadable
import org.homefellow.app.core.flagField
import org.homefellow.app.core.textField
import org.homefellow.app.core.optionalText
import java.time.LocalDate
import org.homefellow.app.core.ServiceReminder
import org.homefellow.app.core.SupplyOrder
import org.homefellow.app.today.TodoLength
import org.homefellow.app.core.jsonObjects
import org.homefellow.app.core.nonBlankString
import org.homefellow.app.core.nullableString
import org.homefellow.app.core.optBoolOrNull
import org.homefellow.app.core.optIntOrNull
import org.json.JSONArray
import org.json.JSONObject

/** The five entity types in the Home binder (`crates/core/src/home.rs`). */
enum class HomeEntityType(
    val wire: String,
    val singular: String,
    val plural: String,
    val supportsColour: Boolean = false,
) {
    Person("person", "Person", "People", supportsColour = true),
    Animal("animal", "Animal", "Animals", supportsColour = true),
    Vehicle("vehicle", "Vehicle", "Vehicles"),
    Appliance("appliance", "Appliance", "Appliances"),
    Provider("provider", "Helper", "Helpers & providers");

    companion object {
        fun fromWire(raw: String?): HomeEntityType =
            entries.firstOrNull { it.wire.equals(raw, ignoreCase = true) } ?: Person
    }
}

/** When and why an entity left the household. */
data class HomeLeft(
    val on: String?,
    val why: String?,
    val whyLabel: String?,
)

/** One link between an entity and a helper/provider (`uses` row). */
data class HomeJob(
    val id: String,
    val other: String?,
    val otherName: String,
    val job: String?,
    val jobLabel: String?,
    val phone: String? = null,
)

/** One entity summary from `home_lists`. */
data class HomeEntitySummary(
    val id: String,
    val name: String,
    val entityType: HomeEntityType,
    val picture: String? = null,
    val kind: String? = null,
    val kindLabel: String? = null,
    val livesHere: Boolean? = null,
    val breed: String? = null,
    val year: Int? = null,
    val make: String? = null,
    val model: String? = null,
    val location: String? = null,
    val jobs: List<HomeJob> = emptyList(),
    val providerFocus: HomeChoice? = null,
    val left: HomeLeft? = null,
    val colour: String? = null,
) {
    val isGone: Boolean get() = left != null
}

/** Everything returned by `home_lists`. */
data class HomeListsData(
    val people: List<HomeEntitySummary> = emptyList(),
    val animals: List<HomeEntitySummary> = emptyList(),
    val vehicles: List<HomeEntitySummary> = emptyList(),
    val appliances: List<HomeEntitySummary> = emptyList(),
    val providers: List<HomeEntitySummary> = emptyList(),
    val gone: List<HomeEntitySummary> = emptyList(),
    val peopleList: String = "unknown",
    val animalsList: String = "unknown",
    val vehiclesList: String = "unknown",
    val guide: HomeAreaGuide = HomeAreaGuide(),
) {
    val allActive: List<HomeEntitySummary>
        get() = people + animals + vehicles + appliances + providers

    /** The recogniser needs distinct words. Ask keeps both names when two pages share a name. */
    val activeNames: List<String>
        get() = allActive.filterNot { it.isGone }.mapNotNull { it.name.trim().takeIf(String::isNotEmpty) }

    /** A move to No longer here keeps the page. Only a disappearing ID invalidates a visit. */
    internal fun removedPagesSince(previous: HomeListsData): Set<String> {
        val removed = (previous.allActive + previous.gone).mapTo(mutableSetOf()) { it.id }
        for (row in allActive + gone) removed.remove(row.id)
        return removed
    }

    /** People living here (or unspecified) followed by household pets, shown in the top portrait row. */
    val residentFamily: List<HomeEntitySummary>
        get() = people.filter { it.livesHere != false } + animals

    /** Family members explicitly marked `lives_here == false`, shown in "Family who don't live here". */
    val awayFamily: List<HomeEntitySummary>
        get() = people.filter { it.livesHere == false }
}

/** One choice offered for a word-based detail or column. */
data class HomeChoice(
    val id: String,
    val label: String,
)

/** One column or typed detail on an entity's page (`Shown` in `crates/core/src/home.rs`). */
data class HomeDetail(
    val id: String,
    val label: String,
    val rawValue: Any?,
    val valueText: String?,
    val valueLabel: String?,
    val valueKind: String,
    val choices: List<HomeChoice> = emptyList(),
    val isColumn: Boolean = true,
) {
    val hasValue: Boolean
        get() = rawValue != null && rawValue != JSONObject.NULL && !(rawValue is String && rawValue.isBlank())
}

/** A free-form detail on an entity page. */
data class HomeFreeDetail(
    val name: String,
    val value: String,
    val label: String = name,
    val requiresUnlock: Boolean = false,
) {
    fun keyForEdit(edited: String): String = if (edited.trim() == label) name else edited.trim()
}

/** Keep the stored key and replacement together for a single undoable edit. */
internal fun freeDetailFields(name: String, value: String, previous: HomeFreeDetail?): Map<String, String> =
    buildMap {
        put("name", name)
        put("value", value)
        previous?.let { put("previous_name", it.name) }
    }

/** Another name an entity goes by. */
data class HomeOtherName(
    val id: String,
    val name: String,
)

data class ServiceRecord(
    val id: String,
    val work: String,
    val on: String?,
    val odometer: Int?,
    val unit: String?,
    val note: String?,
    val workLabel: String? = null,
    val editRevision: String? = null,
) {
    val hasReading: Boolean get() = odometer != null && (unit == "mi" || unit == "km")
    val distance: String? get() = if (hasReading) "%,d".format(odometer) + " " + unit else null
}

/** The preview uses the same month-end rule as the core. Only a saved tick changes the target. */
internal fun ServiceReminder.nextTarget(day: LocalDate): String? {
    val length = TodoLength.parse(every) ?: return null
    val n = length.count.toLong()
    val next = when (length.unit) {
        TodoLength.Unit.Days -> day.plusDays(n)
        TodoLength.Unit.Weeks -> day.plusWeeks(n)
        TodoLength.Unit.Months -> day.plusMonths(n)
        TodoLength.Unit.Years -> day.plusYears(n)
    }
    return next.takeIf { it.year <= 9999 }?.toString()
}

data class ServiceHistory(
    val options: List<HomeChoice>,
    val records: List<ServiceRecord>,
    val reminders: List<ServiceReminder> = emptyList(),
) {
    fun available(day: LocalDate?, today: LocalDate): List<ServiceReminder> {
        if (day == null || day > today) return emptyList()
        return reminders.filter { it.earliest == null || it.earliest <= day.toString() }
    }

    fun label(key: String): String = options.firstOrNull { it.id == key }?.label
        ?: records.firstOrNull { it.work == key }?.workLabel ?: key.replace('_', ' ')
    // Keep the date, units and edit target of each record in the store's order.
    val vehicleHighlights: List<ServiceRecord> get() {
        val recent = highlights
        val reading = records.firstOrNull { it.hasReading } ?: return recent
        if (recent.any { it.id == reading.id }) return recent
        val keep = recent.take(2).map { it.id }.toSet() + reading.id
        return records.filter { it.id in keep }
    }
    val highlights get() = records.distinctBy { it.work }.take(3)
    /** Jobs already offered by a supply's Log change button stay in history only. */
    fun repeatable(supplies: List<HouseholdSupply> = emptyList()) = records.distinctBy { it.work }.filter { record ->
        options.any { it.id == record.work } && supplies.none { it.work == record.work }
    }
}

/** A dated note on an entity page. */
data class HomeNote(
    val id: String,
    val on: String?,
    val text: String,
    val by: String?,
    val isPrivate: Boolean,
    val editRevision: String? = null,
) {
    fun editFields() = mapOf("note" to id, "revision" to editRevision.orEmpty())
}

/** An upcoming event linked to an entity. */
data class HomeComingEvent(
    val eventId: String,
    val title: String,
    val day: String,
    val starts: String?,
    val allDay: Boolean,
    val place: String?,
    val madeBy: String?,
    val colour: String? = null,
    /** For an occurrence of a repeating event, when it would have started: the occurrence's name. */
    val originalStart: String? = null,
)

/** An open to-do linked to an entity. */
data class HomeComingTodo(
    val id: String,
    val title: String,
    val due: String?,
    val overdue: Boolean,
    val repeats: Boolean,
    val repeatsEvery: String? = null,
    val lastDone: String? = null,
    val who: String? = null,
    val target: Boolean = false,
    val weekOf: String? = null,
)

/** Repeating to-do rhythm bar model (matching iOS `PageRhythm`). */
data class PageRhythm(
    val segments: Int,
    val filled: Float,
    val fromLabel: String,
    val everyLabel: String,
) {
    fun segmentFill(index: Int): Float = (filled * segments - index).coerceIn(0f, 1f)

    fun emptied(): PageRhythm = copy(filled = 0f, fromLabel = "Today")

    companion object {
        fun of(todo: HomeComingTodo, today: LocalDate): PageRhythm? {
            if (!todo.repeats) return null
            val every = todo.repeatsEvery?.trim()?.takeIf { it.length >= 2 } ?: return null
            val last = todo.lastDone?.take(10)?.let { runCatching { LocalDate.parse(it) }.getOrNull() } ?: return null
            val next = todo.due?.take(10)?.let { runCatching { LocalDate.parse(it) }.getOrNull() } ?: return null
            val span = java.time.temporal.ChronoUnit.DAYS.between(last, next)
            if (span <= 0L) return null
            val elapsed = java.time.temporal.ChronoUnit.DAYS.between(last, today)
            val filled = (elapsed.toFloat() / span.toFloat()).coerceIn(0f, 1f)
            return PageRhythm(
                segments = segmentsForLength(every),
                filled = filled,
                fromLabel = "Last done ${HomeFormatter.formatMonthDay(last)}",
                everyLabel = HomeFormatter.formatLength(every),
            )
        }

        fun of(todo: org.homefellow.app.today.DueTodo, today: LocalDate): PageRhythm? {
            if (!todo.repeats) return null
            val every = todo.repeatsEvery ?: return null
            val last = todo.lastDone ?: return null
            val next = todo.due ?: return null
            val span = java.time.temporal.ChronoUnit.DAYS.between(last, next)
            if (span <= 0L) return null
            val elapsed = java.time.temporal.ChronoUnit.DAYS.between(last, today)
            return PageRhythm(
                segments = segmentsForLength(every.toCoreText()),
                filled = (elapsed.toFloat() / span.toFloat()).coerceIn(0f, 1f),
                fromLabel = "Last done ${HomeFormatter.formatMonthDay(last)}",
                everyLabel = HomeFormatter.lengthWords(every),
            )
        }

        /** One bar for each week or month of the gap, between 2 and 12, from the core's length (`P8W`, `P3M`). */
        fun segmentsForLength(raw: String): Int {
            val length = org.homefellow.app.today.TodoLength.parse(raw.trim()) ?: return 4
            val count = length.count
            val n = when (length.unit) {
                org.homefellow.app.today.TodoLength.Unit.Days -> if (count >= 14) Math.round(count / 7f) else count
                org.homefellow.app.today.TodoLength.Unit.Weeks, org.homefellow.app.today.TodoLength.Unit.Months -> count
                org.homefellow.app.today.TodoLength.Unit.Years -> count * 12
            }
            return n.coerceIn(2, 12)
        }
    }
}

/** Thin-page detection and subtle invite taps (matching iOS `PageThin`). */
object PageThin {
    enum class Invite(val detailId: String?) {
        Birthday("birthday"),
        Phone("phone"),
        Picture(null),
        Helper(null),
        Born("born"),
        Plate("plate"),
        Location("location"),
        Address("address"),
        LooksAfter(null),
    }

    fun isThin(page: HomeEntityPageData): Boolean {
        if (page.left != null) return false
        val listed = HomeFormatter.listedColumns(page.entityType)
        val hasKnownColumn = listed.any { id ->
            id != "kind" && page.columns.any { it.id == id && it.hasValue }
        }
        val hasTyped = page.typed.any { it.hasValue }
        return !hasKnownColumn &&
            !hasTyped &&
            page.free.isEmpty() &&
            page.notes.isEmpty() && page.service?.records.isNullOrEmpty() &&
            page.events.isEmpty() &&
            page.todos.isEmpty() &&
            page.providers.isEmpty() &&
            page.looksAfter.isEmpty()
    }

    fun invites(type: HomeEntityType): List<Invite> = when (type) {
        HomeEntityType.Person -> listOf(Invite.Birthday, Invite.Phone, Invite.Picture, Invite.Helper)
        HomeEntityType.Animal -> listOf(Invite.Born, Invite.Picture, Invite.Helper)
        HomeEntityType.Vehicle -> listOf(Invite.Plate, Invite.Picture, Invite.Helper)
        HomeEntityType.Appliance -> listOf(Invite.Location, Invite.Picture, Invite.Helper)
        HomeEntityType.Provider -> listOf(Invite.Phone, Invite.Address, Invite.LooksAfter)
    }

    fun label(invite: Invite, page: HomeEntityPageData): String = when (invite) {
        Invite.Birthday -> "Birthday"
        Invite.Phone -> "Phone"
        Invite.Picture -> "Picture"
        Invite.Helper -> when (page.entityType) {
            HomeEntityType.Vehicle, HomeEntityType.Appliance -> "Who helps"
            else -> "Who looks after ${page.name}"
        }
        Invite.Born -> "Born"
        Invite.Plate -> "Plate"
        Invite.Location -> "Where it is"
        Invite.Address -> "Address"
        Invite.LooksAfter -> "Who they look after"
    }
}

/** Supplied by the core. Never infer a job from a task title or a note. */
data class HouseholdSupply(
    val detail: String,
    val label: String,
    val locationDetail: String?,
    val work: String?,
    val item: String?,
) {
    fun order(entity: String) = item?.let { SupplyOrder(entity, detail, it) }

    fun lastChange(history: ServiceHistory?): String? {
        val record = history?.records?.firstOrNull { it.work == work } ?: return null
        return record.on?.let { "Last changed · " + HomeFormatter.formatPartialDate(it) }
            ?: "Change recorded · Date unknown"
    }
}

/** The personal birthday from the same reading as the page's calendar and tasks. */
data class NextBirthday(val event: String, val day: LocalDate, val turns: Int?)

/** Full data for `EntityDetailScreen` from `entity_page`. */
data class HomeEntityPageData(
    val id: String,
    val entityType: HomeEntityType,
    val name: String,
    val picture: String?,
    val left: HomeLeft?,
    val columns: List<HomeDetail>,
    val typed: List<HomeDetail>,
    val typedUnfilled: List<HomeDetail>,
    val free: List<HomeFreeDetail>,
    val otherNames: List<HomeOtherName>,
    val providers: List<HomeJob>,
    val looksAfter: List<HomeJob>,
    val notes: List<HomeNote>,
    val todos: List<HomeComingTodo>,
    val events: List<HomeComingEvent>,
    /** The same to-dos as Today reads them, for their lines ("By December 1", "Every 8 weeks, next …"). */
    val dueTodos: List<org.homefellow.app.today.DueTodo> = emptyList(),
    val service: ServiceHistory? = null,
    val supplies: List<HouseholdSupply> = emptyList(),
    val editRevision: String? = null,
    val nextBirthday: NextBirthday? = null,
) {
    val isInsurer: Boolean get() = entityType == HomeEntityType.Provider && detailText("does") == "insurer"
    val coverageLinks: Boolean get() = isInsurer && looksAfter.all { it.job == "insurer" }

    val motorVehicle: Boolean get() = left == null && entityType == HomeEntityType.Vehicle &&
        detailText("kind") in setOf("car", "motorcycle")

    val nextCarField: HomeDetail? get() {
        if (!motorVehicle || detailText("kind") != "car") return null
        return listOf("make", "model", "year").firstNotNullOfOrNull { id -> columns.firstOrNull { it.id == id && !it.hasValue } }
    }

    fun detailText(id: String): String? =
        (columns + typed).firstOrNull { it.id == id }?.valueText?.trim()?.takeIf { it.isNotEmpty() }

    fun detailLabel(id: String): String? =
        (columns + typed).firstOrNull { it.id == id }?.valueLabel?.trim()?.takeIf { it.isNotEmpty() }
}

/** One search result from `find`. */
data class HomeSearchHit(
    val id: String,
    val name: String,
    val matched: String,
    val entityType: HomeEntityType,
    val kind: String?,
    val gone: Boolean,
    val score: Int,
)

/** One guided question from `guided_questions`. */
data class HomeGuidedQuestion(
    val id: String,
    val ask: String,
    val answer: String,
    val noLabel: String?,
    val hint: String?,
    val choices: List<HomeChoice>,
    val job: String? = null,
    val subjects: List<HomeChoice> = choices,
    val noAction: GuidedNo = GuidedNo.None,
    val revision: String? = null,
)

/** One colour entry for the 10-colour + Automatic colour picker. */
data class ColourChoiceOption(
    /** Core colour word (`"teal"`, `"violet"`, ...), or `null` for Automatic. */
    val word: String?,
    val label: String,
)

/** Pure JSON parsers for Home binder commands. */
object HomeParser {
    fun parseHomeLists(reply: JSONObject, colours: Map<String, String> = emptyMap()): HomeListsData {
        val lists = reply.optJSONObject("lists") ?: reply
        return HomeListsData(
            people = parseSummaries(lists.optJSONArray("people"), HomeEntityType.Person, colours),
            animals = parseSummaries(lists.optJSONArray("animals"), HomeEntityType.Animal, colours),
            vehicles = parseSummaries(lists.optJSONArray("vehicles"), HomeEntityType.Vehicle, colours),
            appliances = parseSummaries(lists.optJSONArray("appliances"), HomeEntityType.Appliance, colours),
            providers = parseSummaries(lists.optJSONArray("providers"), HomeEntityType.Provider, colours),
            gone = parseSummaries(lists.optJSONArray("gone"), null, colours),
            peopleList = lists.nonBlankString("people_list") ?: "unknown",
            animalsList = lists.nonBlankString("animals_list") ?: "unknown",
            vehiclesList = lists.nonBlankString("vehicles_list") ?: "unknown",
            guide = HomeAreaGuide.from(lists.optJSONObject("guide")),
        ).also { home ->
            val seen = mutableSetOf<String>()
            if ((home.allActive + home.gone).any { !seen.add(it.id) }) unreadable("id")
        }
    }

    private fun parseSummaries(
        arr: JSONArray?,
        group: HomeEntityType?,
        colours: Map<String, String>,
    ): List<HomeEntitySummary> {
        if (arr == null) return emptyList()
        return List(arr.length()) { index ->
            val o = arr.optJSONObject(index) ?: unreadable("lists")
            val id = o.textField("id")
            val type = if (o.has("entity_type")) {
                val wire = o.textField("entity_type")
                HomeEntityType.entries.firstOrNull { it.wire == wire } ?: unreadable("entity_type")
            } else group ?: unreadable("entity_type")
            if (group != null && type != group) unreadable("entity_type")
            val gone = o.has("gone") && o.flagField("gone")
            val left = if (o.isNull("left")) null else {
                val value = o.opt("left")
                if (value is String) value.takeIf(String::isNotBlank)?.let { HomeLeft(it, null, null) }
                else parseLeft(value as? JSONObject ?: unreadable("left"))
            }
            HomeEntitySummary(
                id = id,
                // A partial area projection can omit a name. Keep its ID without inventing a label.
                name = if (o.has("name")) o.opt("name") as? String ?: unreadable("name") else "",
                entityType = type,
                picture = o.optionalText("picture"),
                kind = o.optionalText("kind"),
                kindLabel = o.optionalText("kind_label"),
                livesHere = if (o.isNull("lives_here")) null else o.flagField("lives_here"),
                breed = o.optionalText("breed"),
                year = if (o.isNull("year")) null else o.opt("year") as? Int ?: unreadable("year"),
                make = o.optionalText("make"),
                model = o.optionalText("model"),
                location = o.optionalText("location"),
                jobs = parseJobs(o.optJSONArray("jobs")),
                providerFocus = o.optJSONObject("provider_focus")?.let { focus ->
                    val key = focus.nonBlankString("id") ?: return@let null
                    HomeChoice(key, focus.nonBlankString("label") ?: HelperKinds.focusLabel(key))
                },
                left = left ?: if (gone || group == null) HomeLeft(null, null, null) else null,
                colour = o.optionalText("colour") ?: colours[id],
            )
        }
    }

    fun parseEntityPage(reply: JSONObject): HomeEntityPageData? {
        val page = reply.optJSONObject("page") ?: reply
        val id = page.nonBlankString("id") ?: return null
        val entityType = HomeEntityType.fromWire(page.nonBlankString("entity_type"))
        return HomeEntityPageData(
            id = id,
            editRevision = page.nonBlankString("edit_revision"),
            entityType = entityType,
            name = page.nullableString("name").orEmpty(),
            picture = page.nonBlankString("picture"),
            left = parseLeft(page.optJSONObject("left")),
            columns = parseDetails(page.optJSONArray("columns"), isColumn = true),
            typed = parseDetails(page.optJSONArray("typed"), isColumn = false),
            typedUnfilled = parseDetails(page.optJSONArray("typed_unfilled"), isColumn = false),
            free = parseFreeDetails(page.optJSONArray("free")),
            otherNames = parseOtherNames(page.optJSONArray("other_names")),
            providers = parseJobs(page.optJSONArray("providers")),
            looksAfter = parseJobs(page.optJSONArray("looks_after")),
            notes = parseNotes(page.optJSONArray("notes")),
            supplies = MaintenanceJson.supplies(page),
            service = MaintenanceJson.history(page),
            todos = parseComingTodos(page.optJSONArray("todos")),
            events = parseComingEvents(page.optJSONArray("events")),
            dueTodos = page.optJSONArray("todos")?.jsonObjects().orEmpty()
                .map(org.homefellow.app.today.TodayJson::parseDueTodo),
        )
    }

    fun parseGuidedQuestions(reply: JSONObject): List<HomeGuidedQuestion> =
        reply.rows("questions").map { item ->
            fun people(key: String) = item.rows(key).map { HomeChoice(it.textField("id"), it.textField("name")) }
            val choices = people("choices")
            val answer = item.textField("answer")
            val reviewed = listOf("revision", "subjects", "job", "no_action").any(item::has)
            val subjects = if (reviewed) people("subjects") else choices
            val job = item.optionalText("job")
            if (subjects.distinctBy { it.id }.size != subjects.size) unreadable("subjects")
            if ((choices.isNotEmpty() || subjects.size > 1) && choices != subjects) unreadable("choices")
            val noAction = if (!reviewed) GuidedNo.None else when (item.textField("no_action")) {
                "none" -> GuidedNo.None
                "complete_list" -> GuidedNo.CompleteList
                "dismiss" -> GuidedNo.Dismiss
                else -> unreadable("no_action")
            }
            when (answer) {
                "provider" -> {
                    if (reviewed && job == null) unreadable("job")
                    if (noAction == GuidedNo.CompleteList) unreadable("no_action")
                }
                "none_or_names" -> {
                    if (job != null || subjects.isNotEmpty()) unreadable("subjects")
                    if (noAction == GuidedNo.Dismiss) unreadable("no_action")
                }
                else -> unreadable("answer")
            }
            HomeGuidedQuestion(
                id = item.textField("id"),
                ask = item.textField("ask"),
                answer = answer,
                noLabel = item.optionalText("no"),
                hint = item.optionalText("hint"),
                choices = choices,
                job = job,
                subjects = subjects,
                noAction = noAction,
                revision = if (reviewed) item.revisionField("revision") else null,
            )
        }

    /** Live detail prompts require all their identifiers, labels and choice lists. */
    internal fun parseDetailFields(reply: JSONObject): List<HomeDetail> {
        val seen = mutableSetOf<String>()
        return reply.rows("details").map { field ->
            val id = field.textField("id")
            if (!seen.add(id)) unreadable("details")
            field.textField("value_type")
            val choices = field.rows("choices").map { HomeChoice(it.textField("id"), it.textField("label")) }
            if (choices.distinctBy { it.id }.size != choices.size) unreadable("choices")
            HomeDetail(
                id, field.textField("label"), rawValue = null, valueText = null, valueLabel = null,
                valueKind = field.textField("value_kind"), choices = choices, isColumn = false,
            )
        }
    }

    private fun parseLeft(o: JSONObject?): HomeLeft? {
        if (o == null) return null
        return HomeLeft(
            on = o.nonBlankString("on"),
            why = o.nonBlankString("why"),
            whyLabel = o.nonBlankString("why_label"),
        )
    }

    private fun parseJobs(arr: JSONArray?): List<HomeJob> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val id = o.nonBlankString("id") ?: return@mapNotNull null
            HomeJob(
                id = id,
                other = o.nonBlankString("other"),
                otherName = o.nullableString("other_name").orEmpty(),
                job = o.nonBlankString("job"),
                jobLabel = o.nonBlankString("job_label"),
                phone = o.nonBlankString("phone"),
            )
        }
    }

    private fun parseDetails(arr: JSONArray?, isColumn: Boolean): List<HomeDetail> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val id = o.nonBlankString("id") ?: return@mapNotNull null
            val label = o.nonBlankString("label") ?: HomeFormatter.detailLabel(id)
            val raw = if (!o.has("value") || o.isNull("value")) null else o.opt("value")
            val text = when (raw) {
                null, JSONObject.NULL -> null
                is Boolean -> if (raw) "Yes" else "No"
                else -> raw.toString().takeIf { it.isNotBlank() }
            }
            HomeDetail(
                id = id,
                label = label,
                rawValue = raw,
                valueText = text,
                valueLabel = o.nonBlankString("value_label"),
                valueKind = o.nonBlankString("value_kind") ?: "text",
                choices = parseChoices(o.optJSONArray("choices")),
                isColumn = isColumn,
            )
        }
    }

    private fun parseFreeDetails(arr: JSONArray?): List<HomeFreeDetail> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val name = o.nonBlankString("name") ?: return@mapNotNull null
            val raw = if (!o.has("value") || o.isNull("value")) null else o.opt("value")
            val value = raw?.toString()?.trim()?.takeIf { it.isNotEmpty() } ?: return@mapNotNull null
            HomeFreeDetail(name = name, value = value, label = o.nonBlankString("label") ?: name, requiresUnlock = o.optBoolean("requires_unlock"))
        }
    }

    private fun parseOtherNames(arr: JSONArray?): List<HomeOtherName> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val id = o.nonBlankString("id") ?: return@mapNotNull null
            val name = o.nonBlankString("name") ?: return@mapNotNull null
            HomeOtherName(id = id, name = name)
        }
    }

    private fun parseNotes(arr: JSONArray?): List<HomeNote> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val id = o.nonBlankString("id") ?: return@mapNotNull null
            val text = o.nullableString("text").orEmpty()
            HomeNote(
                id = id,
                on = o.nonBlankString("on"),
                text = text,
                by = o.nonBlankString("by"),
                isPrivate = o.optBoolean("private", false),
                editRevision = o.nonBlankString("edit_revision"),
            )
        }
    }

    private fun parseComingTodos(arr: JSONArray?): List<HomeComingTodo> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val id = o.nonBlankString("id") ?: return@mapNotNull null
            HomeComingTodo(
                id = id,
                title = o.nullableString("title").orEmpty(),
                due = o.nonBlankString("due"),
                overdue = o.optBoolean("overdue", false),
                repeats = o.optBoolean("repeats", false),
                repeatsEvery = o.nonBlankString("repeats_every"),
                lastDone = o.nonBlankString("last_done"),
                who = o.nonBlankString("who"),
                target = o.optBoolean("target", false),
                weekOf = o.nonBlankString("week_of"),
            )
        }
    }

    private fun parseComingEvents(arr: JSONArray?): List<HomeComingEvent> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val eventId = o.nonBlankString("event") ?: return@mapNotNull null
            HomeComingEvent(
                eventId = eventId,
                title = o.nonBlankString("title") ?: "Event",
                day = o.nonBlankString("day") ?: o.nonBlankString("starts")?.take(10).orEmpty(),
                starts = o.nonBlankString("starts"),
                allDay = o.optBoolean("all_day", false),
                place = o.nonBlankString("place"),
                madeBy = o.nonBlankString("made_by"),
                colour = o.nonBlankString("colour"),
                originalStart = o.optJSONObject("original_start")?.let { it.nonBlankString("at") ?: it.nonBlankString("day") }
                    ?: o.nonBlankString("original_start"),
            )
        }
    }

    private fun parseChoices(arr: JSONArray?): List<HomeChoice> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val id = o.nonBlankString("id") ?: return@mapNotNull null
            val label = o.nonBlankString("label") ?: o.nonBlankString("name") ?: id
            HomeChoice(id = id, label = label)
        }
    }
}

/** Pure formatting, masking, and colour-picker logic for the Home binder. */
object HomeFormatter {
    /** Core's 10 person/animal colours, matching `crates/core/src/schema.rs` `COLOURS`. */
    val DEFAULT_COLOURS: List<String> = listOf(
        "teal",
        "violet",
        "orange",
        "blue",
        "rose",
        "brown",
        "green",
        "plum",
        "red",
        "slate",
    )

    private val MONTHS = listOf(
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    )

    /** Builds the Automatic (`null`) + 10 core colour options for the colour picker. */
    fun colourOptions(coreChoices: List<String> = emptyList()): List<ColourChoiceOption> {
        val words = if (coreChoices.isNotEmpty()) coreChoices else DEFAULT_COLOURS
        return listOf(ColourChoiceOption(word = null, label = "Automatic")) +
            words.map { w -> ColourChoiceOption(word = w, label = colourDisplayName(w)) }
    }

    fun colourDisplayName(word: String?): String {
        if (word.isNullOrBlank()) return "Automatic"
        return word.lowercase().replaceFirstChar(Char::uppercaseChar)
    }

    /** Only a helper's account number is hidden until the screen lock opens it; a VIN or serial shows. */
    @Suppress("UNUSED_PARAMETER")
    fun isSensitiveDetail(id: String, label: String = ""): Boolean = id.trim() == "account"

    /** Masks a sensitive value (`••••4471`); values with 4 or fewer characters are fully hidden (`••••`). */
    fun maskSensitive(value: String): String {
        val compact = value.filterNot(Char::isWhitespace)
        if (compact.length <= 4) return "••••"
        return "••••" + compact.takeLast(4)
    }

    fun detailLabel(detail: HomeDetail, page: HomeEntityPageData): String {
        if (page.isInsurer) when (detail.id) {
            "account" -> return "Policy or member number"
            "coverage_type" -> return "Coverage"
            "phone" -> return "Support number"
        }
        return detailLabel(detail.id, detail.label)
    }

    /** Human-readable detail label matching iOS `HomeDetails.label`. */
    fun detailLabel(id: String, coreLabel: String? = null): String = when (id) {
        "location" -> "Where it is"
        "serial" -> "Serial number"
        "account" -> "Account"
        "registration_expires" -> "Registration renews"
        "warranty_until" -> "Warranty until"
        "role" -> "Who they are"
        "does" -> "What they do"
        "lives_here" -> "Lives here"
        "vin" -> "VIN"
        else -> coreLabel?.takeIf { it.isNotBlank() }
            ?: id.replace('_', ' ').replaceFirstChar(Char::uppercaseChar)
    }

    /** Formats a detail's displayed value, masking sensitive fields unless [unlocked] is true. */
    fun displayDetailValue(detail: HomeDetail, unlocked: Boolean = false): String? {
        if (!detail.hasValue) return null
        if (isSensitiveDetail(detail.id, detail.label)) {
            return if (unlocked) detail.valueText else detail.valueText?.let(::maskSensitive)
        }
        if (!detail.valueLabel.isNullOrBlank()) {
            return if (detail.valueText == "other") "Something else" else detail.valueLabel
        }
        val text = detail.valueText ?: return null
        return when (detail.valueKind) {
            "day", "day_year_optional", "day_optional", "any_date" -> formatPartialDate(text)
            "length" -> formatLength(text)
            else -> if (detail.id == "installed_between") roughAgeWords(text) ?: text else text
        }
    }

    /** Formats `YYYY-MM-DD`, `--MM-DD`, `YYYY-MM`, or `YYYY` cleanly. */
    fun formatPartialDate(raw: String): String {
        val trimmed = raw.trim()
        if (trimmed.startsWith("--") && trimmed.length == 7) {
            val m = trimmed.substring(2, 4).toIntOrNull()
            val d = trimmed.substring(5, 7).toIntOrNull()
            if (m != null && m in 1..12 && d != null) return "${MONTHS[m - 1]} $d"
        }
        val parts = trimmed.split('-')
        return when (parts.size) {
            3 -> {
                val y = parts[0].toIntOrNull()
                val m = parts[1].toIntOrNull()
                val d = parts[2].toIntOrNull()
                if (y != null && m != null && m in 1..12 && d != null) "${MONTHS[m - 1]} $d, $y" else trimmed
            }
            2 -> {
                val y = parts[0].toIntOrNull()
                val m = parts[1].toIntOrNull()
                if (y != null && m != null && m in 1..12) "${MONTHS[m - 1]} $y" else trimmed
            }
            else -> trimmed
        }
    }

    /** Formats a note's date (`October 3`, with year only when not the current year). */
    fun formatNoteDate(raw: String?, today: LocalDate): String? {
        if (raw.isNullOrBlank()) return null
        val parsed = runCatching { LocalDate.parse(raw.take(10)) }.getOrNull() ?: return formatPartialDate(raw)
        val month = MONTHS[parsed.monthValue - 1]
        return if (parsed.year == today.year) "$month ${parsed.dayOfMonth}" else "$month ${parsed.dayOfMonth}, ${parsed.year}"
    }

    /** Formats `"October 3"` for a [LocalDate]. */
    fun formatMonthDay(date: LocalDate): String = "${MONTHS[date.monthValue - 1]} ${date.dayOfMonth}"

    /** Short 3-letter month (`"Jan"`..`"Dec"`) for calendar leaves. */
    fun shortMonth(month: Int): String = if (month in 1..12) MONTHS[month - 1].take(3) else ""

    /** Says a core length (`"P3M"`, `"P8W"`, `"P1Y"`) as `"Every 3 months"`, `"Every week"` (iOS `HomeWords.length`). */
    fun formatLength(raw: String): String {
        val length = org.homefellow.app.today.TodoLength.parse(raw.trim()) ?: return raw
        return lengthWords(length)
    }

    /** `"Every 3 months"`, `"Every week"`. */
    fun lengthWords(length: org.homefellow.app.today.TodoLength): String {
        val n = length.count
        val unit = if (n == 1) length.unit.singular else length.unit.singular + "s"
        return if (n == 1) "Every $unit" else "Every $n $unit"
    }

    /** A rough age as the years it lies between (`"2016/2021"`, `"2021/"`, `"/2016"`), in words (iOS `ApplianceAge.words`). */
    fun roughAgeWords(range: String): String? {
        val parts = range.trim().split('/')
        if (parts.size != 2) return null
        val a = parts[0].toIntOrNull()
        val b = parts[1].toIntOrNull()
        return when {
            a != null && b != null -> "Between $a and $b"
            a != null && parts[1].isEmpty() -> "$a or later"
            b != null && parts[0].isEmpty() -> "Before $b"
            else -> null
        }
    }

    /** One-line subtitle on a Home binder card (iOS `HomeLines.line`; a gone one says why and when). */
    fun cardSubtitle(entity: HomeEntitySummary): String? = HomeLines.rowLine(entity)

    /** One-line summary under the entity's name on its detail page (iOS `PageSummary.line`). */
    fun pageSummaryLine(page: HomeEntityPageData, today: LocalDate): String? = PageSummary.line(page, today)

    fun goneLine(left: HomeLeft): String = HomeWords.goneLine(left)

    fun possessive(name: String): String {
        val trimmed = name.trim()
        return if (trimmed.endsWith("s", ignoreCase = true)) "$trimmed'" else "$trimmed's"
    }

    /** Columns shown as details on an entity page (excluding role/lives_here/does which live in summary & Edit). */
    fun listedColumns(type: HomeEntityType): List<String> = when (type) {
        HomeEntityType.Person -> listOf("birthday", "phone", "email")
        HomeEntityType.Animal -> listOf("kind", "breed", "born")
        HomeEntityType.Vehicle -> listOf("kind", "make", "model", "year", "plate", "vin", "registration_expires")
        HomeEntityType.Appliance -> listOf("kind", "make", "model", "serial", "location", "installed", "warranty_until")
        HomeEntityType.Provider -> listOf("phone", "email", "website", "address", "account")
    }
}

/** The "how often" control's rules (iOS `DetailSheet`, `.length`): 1 to 9,999 days, weeks, months or years, in the core's form. */
object HowOften {
    const val MAX = 9999
    val UNITS = listOf(
        org.homefellow.app.today.TodoLength.Unit.Days to "Days",
        org.homefellow.app.today.TodoLength.Unit.Weeks to "Weeks",
        org.homefellow.app.today.TodoLength.Unit.Months to "Months",
        org.homefellow.app.today.TodoLength.Unit.Years to "Years",
    )

    /** What the control opens on: the length already said, or every month. */
    fun start(value: String?): org.homefellow.app.today.TodoLength =
        value?.trim()?.let(org.homefellow.app.today.TodoLength::parse)
            ?: org.homefellow.app.today.TodoLength(1, org.homefellow.app.today.TodoLength.Unit.Months)

    /** One more or one fewer, kept from 1 to 9,999. */
    fun step(length: org.homefellow.app.today.TodoLength, by: Int): org.homefellow.app.today.TodoLength =
        length.copy(count = (length.count + by).coerceIn(1, MAX))
}

/** What Edit writes: only what changed (iOS `HomeEditing.changed`), so a kind nobody chose is never set. */
object EditChanges {
    /** A value to write; [value] null clears it. */
    data class Set(val value: String?)

    /** The role to write, or null when it's as it was: an unset role left alone stays unset. */
    fun role(was: String?, now: String?): Set? {
        val before = was?.trim()?.takeIf { it.isNotEmpty() }
        val after = now?.trim()?.takeIf { it.isNotEmpty() }
        return if (before == after) null else Set(after)
    }

    /** An account number that's said stays masked in Edit until the screen lock opens it. */
    fun accountHidden(id: String, value: String?, open: Boolean): Boolean =
        id == "account" && !value.isNullOrBlank() && !open
}
