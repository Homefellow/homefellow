package org.homefellow.app.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import java.time.LocalDate
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.PrimarySunButton

/**
 * Who looks after what (iOS `HomeLooksAfterSheet`). From a page: "Who looks after Biscuit?", a search, the helpers
 * already here as rows (nothing chosen), and Add a new provider; a tap chooses, then "Provider role" with the helper's own work
 * chosen to start and "Add as vet". From a helper's page: The whole household first, then the people, animals and
 * things, ticked several at once, and "Add as dentist" adds them as the helper's own trade ("Provider role" to say
 * otherwise).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun LooksAfterSheet(
    model: HomeModel,
    page: HomeEntityPageData,
    allLists: HomeListsData,
    onSaved: () -> Unit,
    onDismiss: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val fromProvider = page.entityType == HomeEntityType.Provider
    var query by remember { mutableStateOf("") }
    var ticked by remember { mutableStateOf<List<String>>(emptyList()) }
    /** Who was picked: (the ids, nil for the whole household), their names, their own work. */
    var chosen by remember { mutableStateOf<Triple<List<String?>, String, String?>?>(null) }
    var job by remember { mutableStateOf<String?>(null) }
    var addingNew by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    var showAll by remember(page.id) { mutableStateOf(false) }
    val policy = remember(allLists, page, showAll) { if (showAll) null else PageLinks.policyTargets(page, allLists) }
    val candidates = remember(allLists, query, page.id, policy) {
        val all = policy?.items ?: if (fromProvider) allLists.people + allLists.animals + allLists.vehicles + allLists.appliances else PageLinks.providers(allLists.providers, page.entityType)
        all.filter { it.id != page.id && PageLinks.matches(it, query) }
    }

    fun addButton(j: String?): String {
        val label = j?.takeIf { it != "other" }?.let { id -> HomeWords.HELPER_TAPS.firstOrNull { it.first == id }?.second } ?: return "Add"
        return "Add as " + label.lowercase()
    }

    fun add(others: List<String?>, j: String) {
        if (saving) return
        saving = true
        error = null
        scope.launch {
            try {
                val reply = if (fromProvider) {
                    model.save(HomeEdits.linkAll(page.id, others, j))
                } else {
                    val provider = others.firstOrNull() ?: return@launch
                    model.save(HomeEdits.link(page.id, provider, j))
                }
                onSaved()
                reply.entry?.let { entry ->
                    model.showUndo("Added") { model.undo(entry) }
                }
            } catch (e: CoreRefusal) {
                error = homeFailure(e)
            } finally {
                saving = false
            }
        }
    }

    fun chosenTicked(does: String?): Triple<List<String?>, String, String?> {
        val others = ticked.map { if (it == "household") null else it }
        val names = ticked.map { key -> if (key == "household") "The whole household" else allLists.allActive.firstOrNull { it.id == key }?.linkName.orEmpty() }
        return Triple(others, HomeWords.list(names), does)
    }

    if (addingNew) {
        val exit = remember { AddDraftSession() }
        val close = { exit.request { addingNew = false } }
        ModalSheetOverlay(onDismiss = close) {
            exit.Confirmation()
            AddHelperWizard(
                exit = exit,
                model = model,
                lists = allLists,
                initialName = query.trim(),
                saveUses = false,
                onBack = close,
                onAdded = { newProviderId ->
                    addingNew = false
                    if (!newProviderId.isNullOrBlank()) {
                        // Back to "Provider role" with them chosen.
                        scope.launch {
                            val p = runCatching { model.core().entityPage(newProviderId, LocalDate.now()) }.getOrNull()
                            chosen = Triple(listOf(newProviderId), p?.name ?: query.trim(), p?.detailText("does"))
                            job = p?.detailText("does")?.takeIf { d -> HomeWords.HELPER_TAPS.any { it.first == d } }
                        }
                    }
                },
                onDismiss = close,
            )
        }
        return
    }

    val c = chosen
    if (c != null) {
        val back = { error = null; chosen = null }
        ModalSheetOverlay(onDismiss = back) {
            AppSheetContainer(
                title = "Provider role", dismissLabel = "Back",
                onDismiss = back,
            ) {
                Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(c.second, style = Look.item.copy(color = Palette.Ink2))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        HomeWords.HELPER_TAPS.forEach { (id, label) ->
                            QuestionChoiceCapsule(label = label, chosen = job == id, onClick = { job = id })
                        }
                    }
                    error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                    if (job == null) Text("Tap what they do.", style = Look.body.copy(color = Palette.Ink2))
                    PrimarySunButton(
                        text = addButton(job),
                        enabled = job != null && !saving,
                        onClick = { add(c.first, job ?: "other") },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }
        return
    }

    ModalSheetOverlay(onDismiss = onDismiss) {
        AppSheetContainer(
            title = when {
                page.coverageLinks -> "Who or what is covered?"
                fromProvider -> "Link people or items"
                else -> "Choose a provider"
            },
            dismissLabel = "Cancel",
            onDismiss = onDismiss,
        ) {
            Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = { Text("Search") },
                    singleLine = true,
                    colors = homeTextFieldColors(),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                )
                org.homefellow.app.design.AppCard(contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)) {
                    Column {
                        if (fromProvider && query.isBlank() && policy?.household != false) {
                            LooksAfterRow(
                                picture = { org.homefellow.app.design.HouseholdPicture(size = 44.dp) },
                                name = "The whole household",
                                line = null,
                                ticked = if (fromProvider) "household" in ticked else null,
                                onClick = { ticked = PageLinks.toggle("household", ticked) },
                            )
                            HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 72.dp))
                        }
                        candidates.forEachIndexed { i, e ->
                            if (i > 0) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 72.dp))
                            LooksAfterRow(
                                picture = { HomeEntityAvatar(entity = e, size = 44.dp) },
                                name = e.name,
                                line = HomeLines.line(e),
                                ticked = if (fromProvider) e.id in ticked else null,
                                onClick = {
                                    if (fromProvider) {
                                        ticked = PageLinks.toggle(e.id, ticked)
                                    } else {
                                        chosen = Triple(listOf(e.id), e.linkName, e.kind)
                                        job = e.kind?.takeIf { d -> HomeWords.HELPER_TAPS.any { it.first == d } }
                                    }
                                },
                            )
                        }
                        if (policy == null && candidates.isEmpty() && query.isNotBlank()) {
                            Text(if (fromProvider) "No matching records." else "No matching providers.", style = Look.body.copy(color = Palette.Ink2), modifier = Modifier.padding(16.dp))
                        }
                        if (policy != null) {
                            if (candidates.isEmpty() && (!policy.household || query.isNotBlank())) {
                                Text("No other matches for this coverage.", style = Look.body.copy(color = Palette.Ink2), modifier = Modifier.padding(16.dp))
                            }
                            TextButton(onClick = { showAll = true }) { Text("Show all records") }
                        }
                        if (!fromProvider) {
                            if (candidates.isNotEmpty()) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                            Row(
                                modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp).clickable { addingNew = true }.padding(horizontal = 16.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Icon(Icons.Filled.Add, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(20.dp))
                                Text("Add a new provider", style = Look.item)
                            }
                        }
                    }
                }
                if (fromProvider) {
                    val does = page.detailText("does")
                    if (ticked.isEmpty()) {
                        Text(if (page.coverageLinks) "Choose who or what this policy covers." else "Choose people, pets or items to link.", style = Look.body.copy(color = Palette.Ink2))
                    } else if (query.isNotBlank()) {
                        TextButton(onClick = { query = "" }) { Text("Clear search (" + ticked.size + " selected)") }
                    }
                    error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                    PrimarySunButton(
                        text = if (page.coverageLinks) "Save links" else addButton(does),
                        enabled = ticked.isNotEmpty() && !saving,
                        onClick = {
                            val ct = chosenTicked(does)
                            if (does != null) add(ct.first, does) else {
                                chosen = ct
                                job = null
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (policy == null && does != null) {
                        QuietOutlineButton(
                            text = "Change role",
                            enabled = ticked.isNotEmpty(),
                            onClick = {
                                chosen = chosenTicked(does)
                                job = does.takeIf { d -> HomeWords.HELPER_TAPS.any { it.first == d } }
                            },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
                Spacer(Modifier.height(6.dp))
            }
        }
    }
}

@Composable
private fun LooksAfterRow(
    picture: @Composable () -> Unit,
    name: String,
    line: String?,
    ticked: Boolean?,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().heightIn(min = 60.dp)
            .then(if (ticked == null) Modifier.clickable(onClick = onClick)
                else Modifier.toggleable(value = ticked, role = androidx.compose.ui.semantics.Role.Checkbox) { onClick() })
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.clearAndSetSemantics { }) { picture() }
        Column(Modifier.weight(1f)) {
            Text(name, style = Look.item)
            if (!line.isNullOrBlank()) Text(line, style = Look.body.copy(color = Palette.Ink2))
        }
        if (ticked != null) {
            Box(
                modifier = Modifier
                    .size(24.dp)
                    .clip(CircleShape)
                    .background(if (ticked) Palette.Ink else Color.Transparent)
                    .border(1.5.dp, if (ticked) Palette.Ink else Palette.Ink3, CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                if (ticked) Icon(Icons.Filled.Check, contentDescription = null, tint = Palette.White, modifier = Modifier.size(14.dp))
            }
        }
    }
}
