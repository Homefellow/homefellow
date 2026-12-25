package org.homefellow.app.home

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.semantics.Role
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.YearMonth
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.ConfirmAlertDialog
import org.homefellow.app.design.DateDraft
import org.homefellow.app.design.DateWheelMode
import org.homefellow.app.design.DateWheels
import org.homefellow.app.design.FormScroll
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.fieldColors

@Composable
internal fun MaintenanceCard(
    history: ServiceHistory,
    supplies: List<HouseholdSupply>,
    pet: Boolean,
    vehicle: Boolean,
    canEdit: Boolean,
    interval: HomeDetail?,
    onInterval: (HomeDetail) -> Unit,
    onRepeat: (String) -> Unit,
    onOpen: (ServiceRecord?) -> Unit,
) {
    if (!canEdit && history.records.isEmpty() && interval == null) return
    var expanded by remember { mutableStateOf(false) }
    val recent = if (vehicle) history.vehicleHighlights else history.highlights
    PageActionCard(if (pet) "Care history" else "Maintenance") {
        val controls: @Composable () -> Unit = {
            if (canEdit) {
                TextButton(onClick = { onOpen(null) }) { Text(if (pet) "Log care" else "Log maintenance") }
                val repeatable = history.repeatable(supplies)
                if (repeatable.isNotEmpty()) {
                    var show by remember { mutableStateOf(false) }
                    Box {
                        TextButton(onClick = { show = true }) { Text("Log again") }
                        DropdownMenu(expanded = show, onDismissRequest = { show = false }) {
                            for (prior in repeatable) {
                                DropdownMenuItem(text = { Text(history.label(prior.work)) }, onClick = {
                                    show = false
                                    onRepeat(prior.work)
                                })
                            }
                        }
                    }
                }
                if (recent.isEmpty()) Text(history.options.take(3).joinToString(" · ") { it.label }, style = Look.small)
            }
        }
        if (!vehicle) controls()
        val visible = if (expanded) history.records else recent
        visible.forEachIndexed { index, item ->
            if (index > 0 || (!vehicle && canEdit)) HorizontalDivider(color = Palette.Line)
            Row(
                modifier = Modifier.fillMaxWidth().clickable(enabled = canEdit, role = Role.Button, onClickLabel = "Edit record") { onOpen(item) }
                    .padding(vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Text(history.label(item.work), style = Look.item)
                    val date = item.on?.let(HomeFormatter::formatPartialDate) ?: "Date unknown"
                    Text(listOfNotNull(date, item.distance).joinToString(" · "), style = Look.small)
                    item.note?.let { Text(it, style = Look.small, maxLines = if (expanded || !canEdit) Int.MAX_VALUE else 2) }
                }
                if (canEdit) Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(18.dp))
            }
        }
        if (history.records.size > recent.size) {
            TextButton(onClick = { expanded = !expanded }) {
                Text(if (expanded) "Show recent" else "All records (" + history.records.size + ")")
            }
        }
        if (interval != null) {
            if (visible.isNotEmpty()) HorizontalDivider(color = Palette.Line)
            Row(
                modifier = Modifier.fillMaxWidth().clickable(enabled = canEdit, role = Role.Button, onClickLabel = "Edit interval") { onInterval(interval) }
                    .padding(vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Text("Oil change interval", style = Look.item)
                    Text(HomeFormatter.displayDetailValue(interval).orEmpty(), style = Look.small)
                }
                if (canEdit) Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink2)
            }
        }
        if (vehicle && canEdit) {
            if (recent.isNotEmpty() || interval != null) HorizontalDivider(color = Palette.Line)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { controls() }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun MaintenanceEditor(
    model: HomeModel,
    page: HomeEntityPageData,
    record: ServiceRecord?,
    repeatWork: String?,
    today: LocalDate,
    onSaved: () -> Unit,
    onDismiss: () -> Unit,
) {
    // The app keys the whole presentation by access generation.
    val session = remember(model) { model.visitSession() }
    VisitSheet(session, page, record, repeatWork, today, onDismiss) { saved ->
        onSaved()
        showAdded(model, saved.entry, saved.message)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun VisitSheet(
    session: VisitSession,
    page: HomeEntityPageData,
    record: ServiceRecord?,
    repeatWork: String?,
    today: LocalDate,
    onDismiss: () -> Unit,
    onSaved: (FinishedVisit) -> Unit,
) {
    // A remote edit must not replace the choices the person reviewed.
    val history = remember(page.id) { page.service } ?: return
    val pet = page.entityType == HomeEntityType.Animal
    val choices = if (record != null && history.options.none { it.id == record.work }) {
        listOf(HomeChoice(record.work, history.label(record.work))) + history.options
    } else history.options
    val editor = remember(session, page.id, record?.id) {
        VisitEditor(session, page.id, history, record, repeatWork, pet)
    }
    val state by editor.screen.collectAsStateWithLifecycle()
    LaunchedEffect(editor, state.loading) { if (state.loading) editor.open() }
    DisposableEffect(editor) { onDispose { editor.retire() } }
    val fields = state.fields
    val (work, on, reading, unit, note, selected) = fields
    val saving = state.saving
    val visitDay = fields.day
    val controls = editor.controls(state, today)
    val choicesForVisit = controls.available
    val scope = rememberCoroutineScope()
    var custom by remember { mutableStateOf(false) }
    var choseUnknown by remember { mutableStateOf(record != null && record.on == null) }
    var more by remember { mutableStateOf(choices.size <= 5 || record != null || repeatWork != null) }
    var removing by remember { mutableStateOf(false) }

    fun save(remove: Boolean) {
        scope.launch {
            if (state.pending != null) more = true
            editor.submit(today, remove)?.let(onSaved)
        }
    }
    fun date(day: String?) = editor.edit(VisitIntent.Date(day))
    val close: () -> Unit = { if (!saving) onDismiss() }
    ModalSheetOverlay(onDismiss = close) {
        AppSheetContainer(
            title = if (record != null) "Edit record" else if (pet) "Log care" else "Log maintenance",
            dismissLabel = "Cancel", onDismiss = close, saveProminent = true,
            saveLabel = state.label,
            saveEnabled = controls.canSave,
            onSave = { save(false) },
        ) {
            FormScroll(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                val pending = state.pending
                if (state.unavailable) {
                    Text("Couldn’t check the last save. Close this sheet and reopen it.")
                    return@FormScroll
                }
                if (state.loading) {
                    Text("Checking visits…")
                    return@FormScroll
                }
                if (pending != null) {
                    VisitSummary(pending, history)
                    return@FormScroll
                }
                Text(if (pet) "What care did ${HomeWords.inSentence(page)} get?" else "What was done on ${HomeWords.inSentence(page)}?", style = Look.item)
                if (record == null) Text("Choose everything done in the same visit.", style = Look.small)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (option in if (more) choices else choices.take(3)) {
                        FilterChip(
                            selected = option.id in work,
                            onClick = { editor.edit(VisitIntent.Work(option.id)) },
                            label = { Text(option.label) },
                        )
                    }
                    if (!more) TextButton(onClick = { more = true }) { Text("More kinds of work") }
                }
                Text(on?.let(HomeFormatter::formatPartialDate) ?: if (choseUnknown) "Date unknown" else "When?", style = Look.item)
                FlowRow {
                    TextButton(onClick = { custom = false; date(today.toString()) }) { Text("Today") }
                    TextButton(onClick = { custom = false; date(YearMonth.from(today).minusMonths(1).toString()) }) { Text("Last month") }
                    TextButton(onClick = { custom = true; if (on == null) date(today.year.toString()) }) { Text("Choose date") }
                    TextButton(onClick = { custom = false; date(null); choseUnknown = true }) { Text("I’m not sure") }
                }
                if (custom) {
                    val mode = DateWheelMode.DayOptional
                    DateWheels(draft = DateDraft.parse(on), mode = mode, onDraftChange = { date(it.toWire(mode)) })
                }
                if (visitDay != null && choicesForVisit.isNotEmpty()) {
                    Text("Also mark done", style = Look.item)
                    for (task in choicesForVisit) {
                        val checked = task in selected
                        Row(
                            Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(
                                value = checked, enabled = !saving, role = Role.Checkbox,
                                onValueChange = { editor.edit(VisitIntent.Completion(task, visitDay, it)) },
                            ),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Checkbox(checked, onCheckedChange = null, modifier = Modifier.padding(end = 12.dp))
                            Column(Modifier.weight(1f)) {
                                Text(task.title, style = Look.item)
                                val target = if (checked) task.nextTarget(visitDay) else task.due
                                val prefix = if (checked) " · Next target " else " · Due "
                                Text(HomeFormatter.formatLength(task.every) + target?.let {
                                    prefix + HomeFormatter.formatPartialDate(it)
                                }.orEmpty(), style = Look.small)
                            }
                        }
                    }
                    Text("Selected to-dos repeat from the visit date.", style = Look.small)
                } else if (controls.needsDay) {
                    Text("Choose an exact date to also mark a repeating to-do done.", style = Look.small)
                }
                if (page.entityType == HomeEntityType.Vehicle) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        OutlinedTextField(
                            value = reading, onValueChange = { editor.edit(VisitIntent.Reading(it)) }, singleLine = true,
                            label = { Text("Odometer") }, colors = fieldColors(),
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.weight(1f),
                        )
                        for (u in listOf("mi", "km")) FilterChip(selected = u == unit, onClick = { editor.edit(VisitIntent.Units(u)) }, label = { Text(u) })
                    }
                }
                OutlinedTextField(
                    value = note, onValueChange = { editor.edit(VisitIntent.Note(it)) },
                    label = { Text(if (pet) "Who helped or what happened" else "Shop, parts or other notes") },
                    minLines = 2, maxLines = 6, colors = fieldColors(), modifier = Modifier.fillMaxWidth(),
                )
                Text(
                    if (record != null) "Editing or removing a record leaves to-dos unchanged."
                    else if (page.entityType == HomeEntityType.Vehicle) "A date, an odometer reading or a note is enough."
                    else "A date or a note is enough.",
                    style = Look.small,
                )
                controls.issue?.let { Text(it, color = Palette.Error) }
                if (record != null) {
                    TextButton(onClick = { removing = true }) { Text("Remove record", color = Palette.Error) }
                }
            }
        }
    }
    if (removing) {
        ConfirmAlertDialog(
            title = "Remove this record?", message = "Other records from the same visit will stay.",
            confirmLabel = "Remove", destructive = true, onConfirm = { removing = false; save(true) },
            onDismiss = { removing = false },
        )
    }
}

@Composable
private fun VisitSummary(pending: PendingVisit, history: ServiceHistory) {
    Text(when (pending.outcome) {
        is VisitOutcome.Committed -> "This visit was saved."
        is VisitOutcome.Refused -> "This visit wasn’t saved. Check the date and to-dos before saving again."
        VisitOutcome.Uncertain -> "The last save was interrupted. Retry the same visit to check it."
    }, style = Look.item)
    val visit = pending.service
    Text(visit.work.joinToString(", ", transform = history::label))
    visit.on?.let { Text(HomeFormatter.formatPartialDate(it)) }
    visit.odometer?.let { Text(it.toString() + " " + visit.unit.orEmpty()) }
    visit.note?.let { Text(it) }
    visit.complete.forEach { Text(it.title) }
}
