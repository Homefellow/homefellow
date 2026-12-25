package org.homefellow.app.home

import android.content.SharedPreferences
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.core.content.edit
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette

/** Each area selects existing records. A provider may help several people in different roles. */
internal enum class HouseholdArea(val title: String, val hint: String, val addLabel: String) {
    Kitchen("Kitchen", "Add a fridge or oven", "Add a kitchen appliance"),
    Systems("Home systems", "Add heating or laundry equipment", "Add equipment or a filter"),
    Vehicles("Vehicles", "Add a car or bike", "Add a vehicle or mechanic"),
    Care("Family care", "Add a doctor or dentist", "Add a care provider"),
    Pets("Pets", "Add a vet or groomer", "Add a pet or provider"),
    Insurance("Insurance", "Add a policy", "Add a policy"),
    Services("Home services", "Add a plumber or repair service", "Add a home service"),
    Bills("Utilities", "Add power or internet", "Add a utility");

    private val key get() = name.lowercase()

    companion object {
        private fun resolve(key: String?) = entries.firstOrNull { it.key == key }
        fun job(id: String?) = resolve(HouseholdRules.jobs[id]?.area) ?: Services
        fun equipment(id: String?) = resolve(HouseholdRules.equipment[id]) ?: Systems
        fun inKitchen(room: String?) = room?.trim().equals(HouseholdRules.roomMatch, ignoreCase = true)
        fun customDestination(room: String?) = if (inKitchen(room)) "Find it in Kitchen and Home systems."
            else "Find it in Home systems. Choose Kitchen to also see it there."
    }

    fun bookmarkArea(row: HomeEntitySummary, guide: HomeAreaGuide) = resolve(guide.bookmarkAreas[row.id]) ?: this

    fun records(lists: HomeListsData): List<HomeEntitySummary> {
        val ids = lists.guide.areas[key]?.rows.orEmpty()
        if (ids.isEmpty()) return emptyList()
        val active = (lists.vehicles + lists.animals + lists.appliances + lists.providers).associateBy { it.id }
        return ids.mapNotNull(active::get)
    }

    fun savedLabel(rows: List<HomeEntitySummary>): String {
        val fallback = rows.size.toString() + " saved"
        if (this != Vehicles && this != Pets) return fallback
        val type = if (this == Vehicles) HomeEntityType.Vehicle else HomeEntityType.Animal
        val primary = rows.filter { it.entityType == type }
        val helpers = rows.count { it.entityType == HomeEntityType.Provider }
        if (helpers == 0 || primary.size + helpers != rows.size) return fallback
        fun count(n: Int, noun: String) = "$n $noun" + if (n == 1) "" else "s"
        val help = count(helpers, if (this == Vehicles) "mechanic" else "provider")
        if (primary.isEmpty()) return help
        val noun = if (this == Pets) "pet" else if (primary.all { it.kind == "car" }) "car" else "vehicle"
        return count(primary.size, noun) + " · " + help
    }

    private fun category(row: HomeEntitySummary): String? {
        if (row.entityType == HomeEntityType.Provider && job(row.kind) != this) {
            return row.jobs.firstOrNull { job(it.job) == this }?.jobLabel
        }
        if (this != Systems) return row.providerFocus?.label ?: row.kindLabel
        return when (row.kind) {
            "furnace" -> "Heating"
            "air_conditioner" -> "Cooling"
            "washer", "dryer" -> "Laundry"
            "solar_panels", "inverter" -> "Solar"
            else -> row.kindLabel
        }
    }

    fun summary(rows: List<HomeEntitySummary>): String {
        if (rows.isEmpty()) return hint
        if (rows.size > 2) {
            if (this == Vehicles) {
                val vehicle = rows.firstOrNull { it.entityType == HomeEntityType.Vehicle }
                val shop = rows.firstOrNull { it.entityType == HomeEntityType.Provider }
                if (vehicle != null && shop != null) return vehicle.householdName + " · " + shop.householdName + " +" + (rows.size - 2)
            }
            val labels = rows.asSequence().mapNotNull(::category).filter { it.isNotBlank() }.distinct().take(4).toList()
            if (labels.size >= 2) return labels.take(3).joinToString(" · ") + if (labels.size > 3) " + more" else ""
        }
        var names = rows.take(2).map { it.householdName }
        if (names.size == 2 && names.first() == names.last()) names = rows.take(2).map { it.linkName }
        if (rows.size > 2 || (names.size == 2 && names.first() == names.last())) {
            return names.first() + " +" + (rows.size - 1)
        }
        return names.joinToString(" · ")
    }

    fun visible(lists: HomeListsData) = lists.guide.areas[key]?.visible == true

    fun suggestions(lists: HomeListsData, coverage: List<String>): List<AreaItem> =
        lists.guide.areas[key]?.suggestions.orEmpty().mapNotNull { prompt ->
            val kind = prompt.kind
            when (prompt) {
                is HomeAreaGuide.Prompt.Coverage -> kind.takeIf { it in coverage }?.let {
                    AreaItem(kind, HelperKinds.focusLabel(kind), AddSearchAction.Helper("insurer", focus = kind))
                }
                is HomeAreaGuide.Prompt.Appliance -> ApplianceKinds.all.firstOrNull { it.id == kind }?.let {
                    AreaItem(kind, it.label, AddSearchAction.Appliance(kind))
                }
                is HomeAreaGuide.Prompt.Vehicle -> HomeWords.kindTaps(HomeEntityType.Vehicle)
                    .firstOrNull { it.first == kind }?.let { AreaItem(kind, it.second, AddSearchAction.Vehicle(kind)) }
                is HomeAreaGuide.Prompt.Provider -> {
                    if (kind !in HouseholdRules.jobs) return@mapNotNull null
                    val job = AddSearchAction.Helper(kind)
                    val title = HelperKinds.label(kind)
                    if (prompt.subject == null) return@mapNotNull AreaItem(kind, title, job)
                    val subject = (lists.people + lists.animals + lists.vehicles).find { it.id == prompt.subject }
                        ?: return@mapNotNull null
                    AreaItem(kind + "." + subject.id, HomeWords.possessive(subject.name) + " " + title.lowercase(),
                        job, subject.id)
                }
            }
        }
}

internal val HomeEntitySummary.householdName: String
    get() {
        val title = when {
            entityType == HomeEntityType.Appliance && !make.isNullOrBlank() &&
                name == ApplianceKinds.all.firstOrNull { it.id == kind }?.defaultName -> make + " " + name.removePrefix("The ")
            entityType == HomeEntityType.Vehicle && make != null && model != null &&
                name in listOf("The " + make, "The " + model, "The car") -> make + " " + model
            else -> name
        }
        return if (location.isNullOrBlank()) title else title + " (" + location + ")"
    }

internal val HomeEntitySummary.linkName: String
    get() = when {
        providerFocus != null -> name + " (" + providerFocus.label + ")"
        entityType == HomeEntityType.Vehicle && year != null && !householdName.contains(year.toString()) ->
            householdName + " (" + year + ")"
        else -> householdName
    }

/** Include the distinguishing label on the Ask chip only when a saved name is ambiguous. */
internal fun HomeListsData.askSubject(id: String, fallback: String): String {
    val records = vehicles + appliances + providers + gone
    val record = records.firstOrNull { it.id == id } ?: return fallback
    val peers = records.filter {
        it.id != id && (HomeSearchWords.sameWords(it.name, record.name) ||
            (it.entityType == record.entityType && record.kind != null && it.kind == record.kind))
    }
    if (peers.isEmpty()) return fallback
    val job = record.jobs.singleOrNull()
    if (record.entityType == HomeEntityType.Provider && job?.other != null && job.otherName.isNotBlank() &&
        peers.any { HomeSearchWords.sameWords(it.linkName, record.linkName) }
    ) {
        val focus = record.providerFocus?.let { it.label + ", " }.orEmpty()
        return HomeWords.inSentence(record.name + " (" + focus + job.otherName + ")")
    }
    if (record.linkName == record.name) return fallback
    return HomeWords.inSentence(record.linkName)
}

internal val HomeListsData.filterUnits: List<HomeEntitySummary>
    get() = appliances.filter { it.id in guide.filterUnits }

internal data class AreaItem(val key: String, val label: String, val action: AddSearchAction, val subject: String? = null) {
    val prompt get() = if (subject == null) label else "Choose " + label
    val laterLabel get() = if (subject == null) "Add " + label else prompt
}

internal data class AreaProgress(
    val later: Set<String> = emptySet(), val hidden: Set<String> = emptySet(), val paused: Boolean = false,
) {
    fun mark(id: String, revisit: Boolean = false, hide: Boolean = false) = copy(
        later = if (revisit) later + id else later - id,
        hidden = if (hide) hidden + id else hidden - id,
    )
}

/** Keep existing personal keys. The board and its expanded areas observe the same choices. */
internal class AreaReviews(private val prefs: SharedPreferences, membership: String) {
    private val prefix = "area." + membership + "."
    private val values = mutableStateMapOf<HouseholdArea, AreaProgress>().apply {
        for (area in HouseholdArea.entries) {
            val key = prefix + area.name
            put(area, AreaProgress(prefs.getStringSet(key + ".later", null).orEmpty().toSet(),
                prefs.getStringSet(key + ".hidden", null).orEmpty().toSet(), prefs.getBoolean(key + ".paused", false)))
        }
    }

    operator fun get(area: HouseholdArea) = values.getValue(area)

    operator fun set(area: HouseholdArea, progress: AreaProgress) {
        val key = prefix + area.name
        values[area] = progress
        prefs.edit {
            putStringSet(key + ".later", progress.later)
            putStringSet(key + ".hidden", progress.hidden)
            putBoolean(key + ".paused", progress.paused)
        }
    }
}

internal data class AreaLater(val area: HouseholdArea, val saved: List<HomeEntitySummary>, val deferred: List<AreaItem>) {
    val count get() = saved.size + deferred.size

    companion object {
        fun groups(areas: List<AreaContent>): List<AreaLater> {
            val seen = mutableSetOf<String>()
            return areas.map { content ->
                content.later.copy(saved = content.later.saved.filter { seen.add(it.id) })
            }.filter { it.count > 0 }
        }
    }
}

internal class AreaContent(
    val area: HouseholdArea, lists: HomeListsData, coverage: List<String>, val progress: AreaProgress, val canEdit: Boolean,
    systemBookmarks: Set<String> = emptySet(),
) {
    private val guide = lists.guide
    fun bookmarkArea(row: HomeEntitySummary) = area.bookmarkArea(row, guide)
    val rows = area.records(lists)
    // Editing a filter remains useful even after its size is known. Keep it out of pending suggestions.
    val showFilter = canEdit && area == HouseholdArea.Systems && lists.filterUnits.isNotEmpty()
    private val items = if (canEdit) area.suggestions(lists, coverage) else emptyList()
    val later = AreaLater(area, rows.filter { row ->
        val ids = if (bookmarkArea(row) == area) progress.later else systemBookmarks
        canEdit && "row." + row.id in ids
    }, items.filter { it.key in progress.later })
    val skipped = items.filter { it.key in progress.hidden }
    val active = items.filter { it.key !in progress.later && it.key !in progress.hidden }.let { candidates ->
        // Keep the whole key for each person, promoting the first remaining suggestion for each job.
        val first = candidates.distinctBy { it.key.substringBefore('.') }
        first + (candidates - first.toSet())
    }
}

internal class AreaExpansion {
    val open = mutableStateOf(false)
    val showAll = mutableStateOf(false)
}

@Composable
internal fun HouseholdLaterCard(
    groups: List<AreaLater>, showing: MutableState<Boolean>, open: (String) -> Unit, start: (AddSearchAction, String?, HouseholdArea) -> Unit,
) {
    if (groups.isEmpty()) return
    var expanded by showing
    AppCard {
        Row(Modifier.fillMaxWidth().clickable { expanded = !expanded }.heightIn(min = 48.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Filled.Bookmark, contentDescription = null)
            Text("Later (" + groups.sumOf { it.count } + ")", Modifier.weight(1f).padding(horizontal = 8.dp), style = Look.item)
            Icon(if (expanded) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore, if (expanded) "Collapse" else "Expand")
        }
        if (expanded) for (group in groups) {
            Text(group.area.title, style = Look.small)
            for (row in group.saved) TextButton(onClick = { open(row.id) }) { Text("Open " + row.householdName) }
            for (item in group.deferred) TextButton(onClick = { start(item.action, item.subject, group.area) }) { Text(item.laterLabel) }
        }
    }
}

@Composable
internal fun HouseholdAreaPanel(
    content: AreaContent, reviews: AreaReviews, expansion: AreaExpansion, justAdded: JustAddedRow?, open: (String) -> Unit,
    start: (AddSearchAction, String?) -> Unit, browse: () -> Unit,
) {
    val area = content.area
    val rows = content.rows
    val canEdit = content.canEdit
    val progress = content.progress
    var expanded by expansion.open
    var all by expansion.showAll
    fun mark(id: String, revisit: Boolean = false, hide: Boolean = false) {
        reviews[area] = progress.mark(id, revisit, hide)
    }
    fun restore(item: AreaItem) {
        reviews[area] = progress.mark(item.key).copy(paused = false)
        all = true
    }
    val count = content.later.count
    LaunchedEffect(justAdded?.token) {
        if (rows.any { it.id == justAdded?.id }) expanded = true
    }
    AppCard {
        Row(Modifier.fillMaxWidth().clickable { expanded = !expanded }.heightIn(min = 56.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(area.title, style = Look.item)
                if (rows.isNotEmpty()) Text(area.savedLabel(rows), style = Look.small)
                if (!expanded) Text(area.summary(rows), style = Look.small)
                if (count > 0) Text("$count for later", style = Look.small)
            }
            Icon(if (expanded) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore,
                contentDescription = if (expanded) "Collapse" else "Expand", tint = Palette.Ink2)
        }
        if (expanded) {
            for (row in rows) {
                val id = "row." + row.id
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) {
                        HomeBinderRows(listOf(row), null, { open(it.id) }, null, justAdded)
                    }
                    if (canEdit) {
                        val marked = row in content.later.saved
                        IconButton(onClick = {
                            val owner = content.bookmarkArea(row)
                            reviews[owner] = reviews[owner].mark(id, revisit = !marked)
                        }) {
                            Icon(if (marked) Icons.Filled.Bookmark else Icons.Filled.BookmarkBorder,
                                if (marked) "Remove " + row.householdName + " from Later" else "Revisit " + row.householdName + " later")
                        }
                    }
                }
            }
            if (canEdit) {
                if (content.later.deferred.isNotEmpty()) Text("Later", style = Look.small)
                for (item in content.later.deferred) {
                    AreaSuggestion(item, true, { start(item.action, item.subject) }, { restore(item) }, { mark(item.key, hide = true) })
                }
                val active = content.active
                if (!progress.paused && active.isNotEmpty()) {
                    Text(if (rows.isEmpty()) "Start with one thing" else "Suggestions", style = Look.small)
                    for (item in if (all) active else active.take(3)) {
                        AreaSuggestion(item, false, { start(item.action, item.subject) }, { mark(item.key, revisit = true) }, { mark(item.key, hide = true) })
                    }
                    if (!all && active.size > 3) TextButton(onClick = { all = true }) { Text("Show all suggestions") }
                }
                val skipped = content.skipped
                if (skipped.isNotEmpty()) {
                    var shown by remember { mutableStateOf(false) }
                    TextButton(onClick = { shown = !shown }) { Text("Doesn’t apply (" + skipped.size + ")") }
                    if (shown) for (item in skipped) {
                        TextButton(onClick = { restore(item) }) { Text("Restore " + item.label) }
                    }
                }
                if (content.showFilter) TextButton(onClick = { start(AddSearchAction.AirFilter, null) }) {
                    Text("Air filter")
                }
                if (area == HouseholdArea.Insurance) TextButton(onClick = { start(AddSearchAction.Helper("insurer"), null) }) {
                    Text("Add by company name")
                }
                Box {
                    var menu by remember { mutableStateOf(false) }
                    TextButton(onClick = { menu = true }) { Text(if (content.showFilter) "Add equipment" else area.addLabel) }
                    DropdownMenu(menu, onDismissRequest = { menu = false }) {
                        fun choose(action: AddSearchAction) { menu = false; start(action, null) }
                        if (area == HouseholdArea.Systems && !content.showFilter) {
                            DropdownMenuItem({ Text("Air filter") }, { choose(AddSearchAction.AirFilter) })
                        }
                        for (job in HelperKinds.GROUPS.flatMap { it.second }.filter { HouseholdArea.job(it) == area && area != HouseholdArea.Insurance }) {
                            DropdownMenuItem({ Text(HelperKinds.label(job)) }, { choose(AddSearchAction.Helper(job)) })
                        }
                        when (area) {
                            HouseholdArea.Vehicles -> DropdownMenuItem({ Text("Car or bike") }, { choose(AddSearchAction.Vehicle(null)) })
                            HouseholdArea.Pets -> DropdownMenuItem({ Text("Pet") }, { choose(AddSearchAction.Pet) })
                            HouseholdArea.Systems, HouseholdArea.Kitchen -> {
                                for (spec in ApplianceKinds.all.filter { HouseholdArea.equipment(it.id) == area }) {
                                    DropdownMenuItem({ Text(spec.label) }, { choose(AddSearchAction.Appliance(spec.id)) })
                                }
                                DropdownMenuItem({ Text("Something else") }, { choose(AddSearchAction.Appliance("other")) })
                            }
                            else -> Unit
                        }
                        DropdownMenuItem({ Text("Someone who helps") }, { choose(AddSearchAction.Helper(null)) })
                        DropdownMenuItem({ Text("Browse all") }, { menu = false; browse() })
                    }
                }
                if (active.isNotEmpty() || progress.paused) {
                    TextButton(onClick = { reviews[area] = progress.copy(paused = !progress.paused) }) {
                        Text(if (progress.paused) "Show suggestions" else "Hide suggestions")
                    }
                }
            }
        }
    }
}

@Composable
private fun AreaSuggestion(item: AreaItem, later: Boolean, open: () -> Unit, move: () -> Unit, hide: () -> Unit) {
    var menu by remember(item.key) { mutableStateOf(false) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f).clickable(onClick = open).heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(if (later) item.laterLabel else item.prompt, style = Look.item)
        }
        Box {
            IconButton(onClick = { menu = true }) { Icon(Icons.Filled.MoreHoriz, "Options for " + item.label) }
            DropdownMenu(menu, onDismissRequest = { menu = false }) {
                DropdownMenuItem({ Text(if (later) "Move to suggestions" else "Later") }, { menu = false; move() })
                DropdownMenuItem({ Text("Doesn’t apply") }, { menu = false; hide() })
            }
        }
    }
}
