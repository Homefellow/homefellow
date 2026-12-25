package org.homefellow.app.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import kotlinx.coroutines.launch
import java.time.LocalDate
import org.homefellow.app.design.Space
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.ColourPickerRow
import org.homefellow.app.design.DateWheelMode
import org.homefellow.app.design.ConfirmAlertDialog
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.QuietOutlineButton

/**
 * A page's Edit (iOS `PageEditForm`): every field on one screen. The picture with Change picture, the name, Also
 * called (held until Save), the colour, the same detail groups as the saved page, who helps, then Moving out…
 * or No longer here… and, apart, Delete… for something added by mistake.
 * Save writes only what changed. On a child's device who someone is and whether they live here are shown, not changed.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun EditEntitySheet(
    model: HomeModel,
    page: HomeEntityPageData,
    todayIso: String,
    currentColour: String?,
    colourChoices: List<String>,
    childsDevice: Boolean = false,
    isSelf: Boolean = false,
    allLists: HomeListsData = HomeListsData(),
    onPickPhoto: () -> Unit,
    onMovingOut: () -> Unit = {},
    onLooksAfter: () -> Unit = {},
    onSaved: () -> Unit,
    onGone: () -> Unit = onSaved,
    onDeleted: () -> Unit,
    onDismiss: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    val today = remember(todayIso) { LocalDate.parse(todayIso.take(10)) }
    val type = page.entityType
    val columns = remember(page) { HomeDetailRules.columns(type).mapNotNull { id -> page.columns.firstOrNull { it.id == id } } }
    val typedDetails = remember(page) { (page.typed + page.typedUnfilled).filter { it.id != "installed_between" }.distinctBy { it.id } }
    val roughAge = remember(page) { (page.typed + page.typedUnfilled).firstOrNull { it.id == "installed_between" } }
    val details = remember(page) { columns + typedDetails + listOfNotNull(roughAge) }
    val dates = remember(page) {
        details.mapNotNull { field ->
            val mode = DateWheelMode.fromValueKind(field.valueKind)
            if (mode == DateWheelMode.Full) null else field.id to HouseholdDate(mode, field.valueText)
        }.toMap()
    }
    val invalidDate = dates.values.any { it.incomplete }
    val values = remember(page) { EntityEditDraft(details) }

    var name by remember(page.id) { mutableStateOf(page.name) }
    var otherName by remember(page.id) { mutableStateOf("") }
    var addedOthers by remember(page.id) { mutableStateOf<List<String>>(emptyList()) }
    var removedOthers by remember(page.id) { mutableStateOf<Set<String>>(emptySet()) }
    val originalColour = page.detailText("colour")
    var selectedColour by remember(page.id) { mutableStateOf(originalColour) }
    var exactInstalled by remember(page.id) { mutableStateOf(false) }
    var accountOpen by remember(page.id, page.detailText("account")) { mutableStateOf(false) }
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) { accountOpen = false }
    var hasPhone by remember(page.id) { mutableStateOf<Boolean?>(null) }
    var saving by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var confirmDelete by remember { mutableStateOf(false) }
    var deleteFailure by remember { mutableStateOf<String?>(null) }
    var showGoneEditor by remember { mutableStateOf(false) }
    var picking by remember { mutableStateOf<String?>(null) }
    /** The drawing a new make or model brings, saved as the picture when the picture is a drawing or none. */
    var newDrawing by remember(page.id) { mutableStateOf<VehicleBodyStyle?>(null) }

    LaunchedEffect(page.id) {
        if (type == HomeEntityType.Person) {
            hasPhone = lookupRead {
                model.core().hasActiveDevice(page.id)
            }.getOrNull()
        }
    }

    val kindNow: String? = values["kind"] ?: page.detailText("kind")
    val canDelete = HomeDeleting.offered(type, childsDevice, isMe = isSelf, hasPhone = hasPhone)

    fun addOther() {
        val n = otherName.trim()
        if (n.isEmpty()) return
        if (n !in addedOthers && page.otherNames.none { it.name == n && it.id !in removedOthers }) addedOthers = addedOthers + n
        otherName = ""
    }

    fun saveChanges() {
        if (values.incomplete || invalidDate) return
        val newName = name.trim()
        if (newName.isEmpty() || saving) return
        saving = true
        error = null
        scope.launch {
            try {
                val change = HomeEdits.page(
                    page, newName, values, newDrawing,
                    colour = selectedColour,
                    addNames = addedOthers + listOfNotNull(otherName.trim().takeIf { it.isNotEmpty() }),
                    removeNames = removedOthers,
                )
                model.save(change).entry?.let { entry -> model.showUndo("Saved") { model.undo(entry) } }
                onSaved()
            } catch (e: CoreRefusal) {
                error = homeFailure(e)
            } catch (e: Exception) {
                error = "That didn't work. Try again."
            } finally {
                saving = false
            }
        }
    }

    fun deleteEntity() {
        if (saving) return
        saving = true
        deleteFailure = null
        scope.launch {
            try {
                val reply = model.save(HomeEdits.delete(page.id))
                confirmDelete = false
                onDeleted()
                val entry = reply.entry
                val note = HomeDeleting.deletedNote(page)
                if (entry != null) model.showUndo(note) { model.undo(entry) } else model.showToast(note)
            } catch (e: CoreRefusal) {
                confirmDelete = false
                deleteFailure = homeFailure(e)
            } finally {
                saving = false
            }
        }
    }

    if (showGoneEditor) {
        GoneEditorSheet(
            model = model,
            page = page,
            todayIso = todayIso,
            changing = false,
            onSaved = {
                showGoneEditor = false
                onSaved()
            },
            onMoved = {
                showGoneEditor = false
                onGone()
            },
            onDismiss = { showGoneEditor = false },
        )
        return
    }

    picking?.let { which ->
        val catalog = remember { org.homefellow.app.core.AssetLists.vehicles(context) }
        val choices = if (which == "make") {
            if (kindNow == "car") catalog.allCarMakes else catalog.gridMakes(kindNow)
        } else {
            catalog.modelsFor(kindNow, values["make"]).map { it.name }
        }
        VehiclePickSheet(
            title = if (which == "make") "Make" else "Model",
            choices = choices,
            current = values[which],
            onPick = { chosen ->
                val before = values[which]
                values[which] = chosen
                // A new make lets go of a model and year that were another make's.
                if (which == "make" && chosen != before) {
                    values["model"] = null
                    values["year"] = null
                    newDrawing = VehicleBodyStyle.ofKind(kindNow)
                }
                // A new model is drawn by its body style, unless a picture of its own was chosen.
                if (which == "model" && chosen != null) {
                    newDrawing = catalog.modelsFor(kindNow, values["make"])
                        .firstOrNull { it.name.equals(chosen, ignoreCase = true) }
                        ?.let { VehicleBodyStyle.fromPicture("body-${it.body}") } ?: newDrawing
                }
                picking = null
            },
            onDismiss = { picking = null },
        )
        return
    }

    // These actions replace the editor. A cancelled picture or provider
    // picker cannot restore its fields once that has happened.
    val exit = remember(page.id) { AddDraftSession() }
    fun leave(action: () -> Unit) {
        val changed = name.trim() != page.name || otherName.isNotBlank() ||
            addedOthers.isNotEmpty() || removedOthers.isNotEmpty() || invalidDate ||
            selectedColour != originalColour ||
            EditPlan.drawing(page.picture, newDrawing) != null ||
            values.changed
        exit.update(saving, changed)
        exit.request(action)
    }
    ModalSheetOverlay(onDismiss = { leave(onDismiss) }) {
        AppSheetContainer(
            title = "Edit",
            onDismiss = { leave(onDismiss) },
            saveProminent = true,
            saveLabel = if (saving) "Saving…" else "Save",
            saveEnabled = name.trim().isNotEmpty() && !saving && !values.incomplete && !invalidDate,
            onSave = ::saveChanges,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    HomePageHeroPicture(page = page, colourWord = selectedColour ?: currentColour, size = 72.dp)
                    QuietOutlineButton(text = "Change picture", onClick = { leave(onPickPhoto) })
                }

                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text("Name") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words),
                    colors = homeTextFieldColors(),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                )

                // Also called: names added or removed here are saved with Save, like the rest.
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Also called", style = Look.heading.copy(color = Palette.Ink2))
                    val shownOthers = page.otherNames.filter { it.id !in removedOthers }.map { it.id to it.name } +
                        addedOthers.map { "new:$it" to it }
                    if (shownOthers.isNotEmpty()) {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            shownOthers.forEach { (id, n) ->
                                Surface(shape = RoundedCornerShape(50), color = Palette.White, border = BorderStroke(1.dp, Palette.Line)) {
                                    Row(
                                        modifier = Modifier.padding(start = 12.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                                    ) {
                                        Text(n, style = Look.body)
                                        IconButton(
                                            onClick = {
                                                if (id.startsWith("new:")) addedOthers = addedOthers - n else removedOthers = removedOthers + id
                                            },
                                            modifier = Modifier.size(32.dp),
                                        ) {
                                            Icon(Icons.Filled.Close, contentDescription = "Remove $n", tint = Palette.Ink2, modifier = Modifier.size(14.dp))
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedTextField(
                            value = otherName,
                            onValueChange = { otherName = it },
                            placeholder = { Text(HomeWords.otherNamePlaceholder(type, page.detailText(HomeWords.kindColumn(type)))) },
                            singleLine = true,
                            colors = homeTextFieldColors(),
                            shape = RoundedCornerShape(12.dp),
                            modifier = Modifier.weight(1f),
                        )
                        if (otherName.trim().isNotEmpty()) {
                            TextButton(onClick = ::addOther) { Text("Add", style = Look.heading.copy(color = Palette.Accent)) }
                        }
                    }
                }

                if (type.supportsColour) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Text("Colour", style = Look.heading.copy(color = Palette.Ink2), modifier = Modifier.weight(1f))
                            Text(HomeFormatter.colourDisplayName(selectedColour), style = Look.small)
                        }
                        ColourPickerRow(
                            choices = if (colourChoices.isNotEmpty()) colourChoices else HomeFormatter.DEFAULT_COLOURS,
                            selected = selectedColour,
                            onSelect = { selectedColour = it },
                        )
                    }
                }

                HomeDetailRules.sections(columns + typedDetails, page).forEach { (group, fields) ->
                    HorizontalDivider(color = Palette.Line)
                    Text(group.heading(page), style = Look.heading.copy(color = Palette.Ink2), modifier = Modifier.semantics { heading() })
                    fields.forEach { d ->
                        EditField(
                            model = model,
                            d = d,
                            type = type,
                            page = page,
                            values = values,
                            today = today,
                            childsDevice = childsDevice,
                            date = dates[d.id],
                            roughAge = roughAge,
                            exactInstalled = exactInstalled,
                            onExactInstalled = { exactInstalled = true },
                            accountOpen = accountOpen,
                            onOpenAccount = {
                                authenticateBiometric(
                                    context = context,
                                    title = if (page.isInsurer) "Change the policy or member number" else "Change the account number",
                                    subtitle = "Confirm it's you to change it.",
                                    onSuccess = { accountOpen = true },
                                    onError = { msg -> error = msg },
                                )
                            },
                            kindNow = kindNow,
                            onPick = { picking = it },
                        )
                    }
                }

                error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }

                // Who helps with it (for a helper, who they look after).
                if (!childsDevice || type != HomeEntityType.Person) {
                    HorizontalDivider(color = Palette.Line)
                    Text(
                        if (type == HomeEntityType.Provider) PageLinks.heading(page) else "Who helps with ${HomeWords.inSentence(page)}",
                        style = Look.heading.copy(color = Palette.Ink2),
                    )
                    HomeWords.jobRows(if (type == HomeEntityType.Provider) page.looksAfter else page.providers).forEach { r ->
                        Column(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                            Text(if (r.id == null) "The whole household" else r.name, style = Look.item)
                            if (r.line.isNotEmpty()) Text(r.line, style = Look.body.copy(color = Palette.Ink2))
                        }
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = Space.tapTarget)
                            .clip(RoundedCornerShape(10.dp))
                            .clickable { leave(onLooksAfter) },
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(Icons.Filled.Add, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(20.dp))
                        Text(PageLinks.addLabel(page), style = Look.item)
                    }
                }

                HorizontalDivider(color = Palette.Line)
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    // A gone page's when, why and Bring back are on the page itself.
                    if (page.left == null) {
                        if (type == HomeEntityType.Person && HomeChildRules.mayLeave(type, childsDevice)) {
                            TextButton(onClick = { leave(onMovingOut) }, enabled = !saving, modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget)) {
                                Text("Moving out…", style = Look.item.copy(color = Palette.Ink2))
                            }
                        }
                        if (type != HomeEntityType.Person && !childsDevice) {
                            TextButton(onClick = { showGoneEditor = true }, enabled = !saving, modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget)) {
                                Text("No longer here…", style = Look.item.copy(color = Palette.Ink2))
                            }
                        }
                    }
                    if (canDelete) {
                        Spacer(Modifier.height(12.dp))
                        TextButton(onClick = { confirmDelete = true }, enabled = !saving, modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget)) {
                            Text(HomeDeleting.button(page), style = Look.item.copy(color = Palette.Error))
                        }
                        deleteFailure?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                    }
                }
                Spacer(Modifier.height(6.dp))
            }
        }
    }

    exit.Confirmation()
    if (confirmDelete) {
        ConfirmAlertDialog(
            title = HomeDeleting.question(page),
            message = HomeDeleting.why(type),
            confirmLabel = "Delete",
            destructive = true,
            onConfirm = ::deleteEntity,
            onDismiss = { confirmDelete = false },
        )
    }
}
