package org.homefellow.app.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import kotlinx.coroutines.launch
import java.time.LocalDate
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.DateWheelMode
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette

/** "Add a detail": what its kind could have that isn't said yet, then Something else. */
@Composable
internal fun AddDetailChooserSheet(
    page: HomeEntityPageData,
    onPickTyped: (HomeDetail) -> Unit,
    onPickCustom: () -> Unit,
    onDismiss: () -> Unit,
) {
    val unfilled = remember(page) { HomeDetailRules.unsaid(page) }
    ModalSheetOverlay(onDismiss = onDismiss) {
        AppSheetContainer(title = "Add a detail", onDismiss = onDismiss, dismissLabel = "Cancel") {
            org.homefellow.app.design.AppCard(contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)) {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    val groups = HomeDetailRules.sections(unfilled, page)
                    groups.forEach { (group, fields) ->
                        Text(group.heading(page), style = Look.heading.copy(color = Palette.Ink2),
                            modifier = Modifier.semantics { heading() }.padding(start = 16.dp, top = 16.dp, bottom = 4.dp))
                        fields.forEachIndexed { i, field ->
                            if (i > 0) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
                            PageAddRow(HomeFormatter.detailLabel(field, page)) { onPickTyped(field) }
                        }
                    }
                    if (groups.isNotEmpty()) HorizontalDivider(color = Palette.Line)
                    PageAddRow("Something else", onPickCustom)
                }
            }
        }
    }
}

/**
 * Changing one detail (iOS `HomeDetailSheet`): its control (taps for a word from the core's list, the wheels or the
 * calendar for a date, a stepper for how often, a switch), Save; who set it ("Set by Jo on November 3"); "Add a to-do
 * for this" for a date nothing acts on; Remove for one that's said. "Something else" asks for a name and a value.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DetailEditorSheet(
    model: HomeModel,
    page: HomeEntityPageData,
    detail: HomeDetail?,
    freeDetail: HomeFreeDetail? = null,
    today: LocalDate,
    onAddTodo: (LocalDate?, String) -> Unit = { _, _ -> },
    onSaved: () -> Unit,
    onDismiss: () -> Unit,
) {
    val entityId = page.id
    val revision = remember { page.editRevision.orEmpty() }
    val entityType = page.entityType
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    val isDateKind = detail?.valueKind in setOf("day", "day_year_optional", "day_optional", "any_date")
    var customName by remember(detail?.id, freeDetail?.name) { mutableStateOf(freeDetail?.label.orEmpty()) }
    var textValue by remember(detail?.id, freeDetail?.name) {
        mutableStateOf(
            freeDetail?.value
                ?: if (detail?.valueKind == "length") HowOften.start(detail.valueText).toCoreText() else detail?.valueText.orEmpty(),
        )
    }
    val partialDate = remember(entityId, detail?.id) {
        val mode = DateWheelMode.fromValueKind(detail?.valueKind)
        if (mode == DateWheelMode.Full) null else HouseholdDate(mode, detail?.valueText)
    }
    var boolValue by remember(entityId, detail?.id) { mutableStateOf(detail?.rawValue as? Boolean) }
    var showDatePicker by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var accountLocked by remember(entityId, detail?.id) { mutableStateOf(false) }
    val reviewOnly = freeDetail?.requiresUnlock == true
    if (reviewOnly || (detail?.id == "account" && detail.hasValue)) {
        LifecycleEventEffect(Lifecycle.Event.ON_STOP) { accountLocked = true }
    }
    var provenanceLine by remember(entityId, detail?.id, freeDetail?.name) { mutableStateOf<String?>(null) }
    // A word from a list: a column's from the kind's own taps, a typed detail's as the core gives them.
    var choices by remember(detail?.id) {
        mutableStateOf(
            when {
                detail == null -> emptyList()
                HomeDetailRules.isColumn(detail.id, entityType) && (detail.valueKind == "choice" || detail.id == "kind" || detail.id == "does") ->
                    HomeWords.kindTaps(entityType)
                else -> detail.choices.map { it.id to HomeWords.word(it.id, it.label) }
            },
        )
    }
    val isChoice = detail != null && (detail.valueKind == "choice" || detail.id == "kind" || detail.id == "does")

    LaunchedEffect(detail?.id) {
        if (detail != null && isChoice && choices.isEmpty()) {
            choices = lookupRead {
                model.core().editorChoices(detail.id)
            }.getOrDefault(emptyList())
        }
    }

    LaunchedEffect(entityId, detail?.id, detail?.hasValue, freeDetail?.name) {
        provenanceLine = lookupRead {
            model.core().provenance(entityId, entityType, detail, freeDetail?.name, today)
        }.getOrNull()
    }

    val carField = entityType == HomeEntityType.Vehicle && page.detailText("kind") == "car" &&
        detail?.id in setOf("make", "model", "year")
    val carCatalog = if (carField && detail?.id != "year") remember { org.homefellow.app.core.AssetLists.vehicles(context) } else null
    val models = remember(carCatalog, page) { carCatalog?.modelsFor("car", page.detailText("make")).orEmpty() }
    var picking by remember(entityId, detail?.id) { mutableStateOf(false) }
    if (picking && detail != null && carCatalog != null) {
        VehiclePickSheet(
            title = detail.label,
            choices = if (detail.id == "make") carCatalog.allCarMakes else models.map { it.name },
            current = textValue.takeIf { it.isNotBlank() },
            onPick = { textValue = it.orEmpty(); picking = false },
            onDismiss = { picking = false },
        )
        return
    }

    val applianceChoices = when {
        entityType != HomeEntityType.Appliance -> emptyList()
        detail?.id == "location" -> ApplianceKinds.placesFor(page.detailText("kind").orEmpty())
        detail?.id == "filter_size" -> ApplianceScheduleLogic.FILTER_SIZES
        else -> ApplianceScheduleLogic.filterPlaces(detail?.id)
    }

    fun formattedDateValue(): String = textValue.trim()

    fun offerUndo(entry: String?) {
        if (entry != null) model.showUndo("Saved") { model.undo(entry) }
    }

    val contactOrCare = when (entityType) {
        HomeEntityType.Provider, HomeEntityType.Person, HomeEntityType.Animal -> true
        else -> false
    }

    fun save(clear: Boolean = false) {
        if (saving || (!clear && (partialDate?.incomplete == true || (detail?.valueKind == "yes_no" && boolValue == null)))) return
        saving = true
        error = null
        scope.launch {
            try {
                var firstDate: LocalDate? = null
                if (detail == null) {
                    val remove = clear && freeDetail != null
                    val key = freeDetail?.keyForEdit(customName) ?: customName.trim()
                    val value = textValue.trim().takeUnless { remove }
                    if (!remove && (key.isBlank() || value.isNullOrBlank())) return@launch
                    offerUndo(model.save(HomeEdits.custom(entityId, revision, freeDetail, key, value)).entry)
                } else {
                    val text = if (isDateKind) formattedDateValue() else textValue.trim()
                    val reply = model.save(HomeEdits.detail(entityId, revision, entityType, detail, text, boolValue, clear))
                    val column = HomeDetailRules.isColumn(detail.id, entityType)
                    val identity = entityType == HomeEntityType.Appliance && (detail.id == "make" || detail.id == "model")
                    val suggestUndo = if (column) carField || identity else detail.id in setOf("water_filter_model", "oil_change_every")
                    if (contactOrCare || applianceChoices.isNotEmpty() || suggestUndo) offerUndo(reply.entry)
                    if (!clear && detail.valueKind == "day" && !detail.hasValue) {
                        firstDate = runCatching { LocalDate.parse(text) }.getOrNull()
                    }
                }
                onSaved()
                // A date nothing acts on, saved for the first time: the note offers a to-do for it.
                if (firstDate != null && detail != null && DateTodoOffer.firstTime(context, entityId, detail.id)) {
                    val title = renewTitle(HomeFormatter.detailLabel(detail.id, detail.label), HomeWords.inSentence(page))
                    model.showNote(
                        org.homefellow.app.UndoBanner(
                            message = "Saved",
                            goLabel = "Add a to-do for this",
                            onGo = { onAddTodo(firstDate, title) },
                        ),
                    )
                }
            } catch (e: CoreRefusal) {
                error = if (detail == null && e.code == "out_of_range") {
                    "That name is already in use. Edit the existing detail or choose a different name."
                } else homeFailure(e)
            } catch (e: IllegalArgumentException) {
                error = e.message
            } catch (e: Exception) {
                error = "That didn't work. Try again."
            } finally {
                saving = false
            }
        }
    }

    val energy = EnergyField.fromId(detail?.id)
    val saveReady = !saving && partialDate?.incomplete != true && when {
        energy == EnergyField.Panels -> textValue.isNotBlank() && !EnergyField.invalidCount(textValue)
        detail == null -> customName.trim().isNotEmpty() && textValue.trim().isNotEmpty()
        detail.valueKind == "yes_no" -> boolValue != null
        detail.valueKind == "number" -> detailNumber(textValue) != null
        else -> textValue.trim().isNotEmpty()
    }

    ModalSheetOverlay(onDismiss = onDismiss) {
        AppSheetContainer(
            title = detail?.let { HomeFormatter.detailLabel(it, page) } ?: freeDetail?.label ?: "Something else", dismissLabel = "Cancel",
            onDismiss = onDismiss,
            saveProminent = true,
            saveLabel = if (saving) "Saving…" else "Save",
            saveEnabled = saveReady && !accountLocked && !reviewOnly,
            onSave = { save(clear = false) },
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                if (detail == null && !reviewOnly) {
                    OutlinedTextField(
                        value = customName,
                        onValueChange = { customName = it },
                        label = { Text("Name") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                        colors = homeTextFieldColors(),
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                when {
                    accountLocked -> TextButton(onClick = {
                        authenticateBiometric(
                            context = context,
                            title = if (page.isInsurer) "Change the policy or member number" else "Change the account number",
                            subtitle = "Confirm it's you to continue.",
                            onSuccess = { accountLocked = false },
                            onError = { error = it },
                        )
                    }) { Text("Unlock to continue") }
                    reviewOnly -> {
                        androidx.compose.foundation.text.selection.SelectionContainer { Text(textValue) }
                        Text("This earlier detail is separate. Check the number in the main record before removing it.")
                    }
                    detail != null && detail.valueKind == "yes_no" ->
                        HouseholdAnswer(HomeFormatter.detailLabel(detail, page), boolValue, allowClear = false) { boolValue = it }
                    detail != null && isChoice -> FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        choices.forEach { (id, word) ->
                            QuestionChoiceCapsule(label = word, chosen = textValue == id, onClick = { textValue = id })
                        }
                    }
                    energy != null -> EnergyInput(energy, textValue, titled = true) { textValue = it }
                    detail != null && detail.valueKind == "length" -> HowOftenControl(value = textValue, onChange = { textValue = it })
                    partialDate != null && detail != null ->
                        HouseholdDateField(detail.id, partialDate, today, allowClear = false) { textValue = it.orEmpty() }
                    isDateKind -> DatePickerRowField(
                        label = detail?.let { HomeFormatter.detailLabel(it, page) } ?: "Date",
                        isoValue = formattedDateValue().takeIf { it.isNotBlank() },
                        onClick = { showDatePicker = true },
                        onClear = null,
                    )
                    detail?.id == "year" -> {
                        YearField(HomeFormatter.detailLabel("year", detail.label), textValue.toIntOrNull(), today) {
                            textValue = it?.toString().orEmpty()
                        }
                    }
                    else -> {
                        if (carCatalog != null) {
                            val make = detail?.id == "make"
                            val choices = if (make) carCatalog.gridMakes("car") else {
                                VehicleAdding.prioritizedModels(models, page.detailText("model"), today.year,
                                    page.detailText("year")?.toIntOrNull()).map { it.name }
                            }
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                choices.take(8).forEach { choice ->
                                    QuestionChoiceCapsule(label = choice, chosen = textValue == choice, onClick = { textValue = choice })
                                }
                                if (make || choices.size > 8) {
                                    QuestionChoiceCapsule(label = if (make) "All makes" else "All models", onClick = { picking = true })
                                }
                            }
                            if (make && textValue != page.detailText("make")) {
                                page.detailText("model")?.let { Text("The model will stay $it. You can change it separately.", style = Look.small) }
                            }
                        }
                        if (applianceChoices.isNotEmpty()) {
                            Text(page.name, style = Look.item)
                            if (detail?.id == "location" && page.detailText("kind") == "other") {
                                Text(HouseholdArea.customDestination(textValue), style = Look.body.copy(color = Palette.Ink2))
                            } else {
                                PageSummary.line(page, today)?.let { Text(it, style = Look.small) }
                            }
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                applianceChoices.forEach { choice ->
                                    QuestionChoiceCapsule(label = choice, chosen = textValue.equals(choice, ignoreCase = true), onClick = { textValue = choice })
                                }
                            }
                        }
                        val kbType = when (detail?.id) {
                            in HomeContact.phoneFields -> KeyboardType.Phone
                            "email" -> KeyboardType.Email
                            "website" -> KeyboardType.Uri
                            else -> if (detail?.valueKind == "number") KeyboardType.Number else KeyboardType.Text
                        }
                        OutlinedTextField(
                            value = textValue,
                            onValueChange = { textValue = it },
                            label = { Text(detail?.let { HomeFormatter.detailLabel(it, page) } ?: "Value") },
                            singleLine = detail?.id != "address",
                            keyboardOptions = KeyboardOptions(keyboardType = kbType),
                            colors = homeTextFieldColors(),
                            shape = RoundedCornerShape(12.dp),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
                error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                provenanceLine?.let { Text(it, style = Look.small.copy(color = Palette.Ink2)) }

                if (HomeDetailRules.nothingActsOn(detail)) {
                    // Nothing reminds about this date: a to-do for it is one tap away.
                    TextButton(
                        onClick = {
                            val day = runCatching { LocalDate.parse(textValue.trim()) }.getOrNull()
                            onAddTodo(day, renewTitle(HomeFormatter.detailLabel(detail!!.id, detail.label), HomeWords.inSentence(page)))
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("Add a to-do for this", style = Look.item) }
                }
                if (!accountLocked && ((detail != null && detail.hasValue) || freeDetail != null)) {
                    TextButton(onClick = { save(clear = true) }, enabled = !saving, modifier = Modifier.fillMaxWidth()) {
                        Text("Remove", style = Look.item.copy(color = Palette.Error))
                    }
                }
            }
        }
    }

    if (showDatePicker) {
        HomeDatePickerDialog(
            initialIso = textValue.takeIf { it.length >= 10 } ?: today.toString(),
            onSelectIso = { picked -> textValue = picked },
            onDismiss = { showDatePicker = false },
        )
    }
}

/** A to-do's title for a date: "Renew the Skoda's inspection" (iOS `TodoWords.renew`). */
internal fun renewTitle(label: String, thing: String): String {
    val what = label.lowercase().removeSuffix(" due").removeSuffix(" until").removeSuffix(" renews").trim()
    return "Renew ${HomeWords.possessive(thing)} $what"
}

/** "Add a to-do for this" in the note after saving a date nothing acts on: the first time for each detail. */
internal object DateTodoOffer {
    fun firstTime(context: android.content.Context, entity: String, detail: String): Boolean {
        val prefs = context.getSharedPreferences("homefellow_home", android.content.Context.MODE_PRIVATE)
        val seen = prefs.getStringSet("dateTodoOffered", emptySet()).orEmpty()
        val id = "$entity/$detail"
        if (id in seen) return false
        prefs.edit().putStringSet("dateTodoOffered", (seen + id).take(500).toSet()).apply()
        return true
    }
}
