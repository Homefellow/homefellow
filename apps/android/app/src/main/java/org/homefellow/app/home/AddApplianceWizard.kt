package org.homefellow.app.home

import org.homefellow.app.ThisDevice
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CameraAlt
import androidx.compose.material.icons.outlined.PhotoLibrary
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton

private enum class ApplianceAgeOption(val label: String) {
    UnderFive("Under 5 years"),
    FiveToTen("5 to 10 years"),
    OverTen("More than 10"),
    DontKnow("Don't know");

    fun installedBetween(thisYear: Int): String? = when (this) {
        UnderFive -> "${thisYear - 5}/"
        FiveToTen -> "${thisYear - 10}/${thisYear - 5}"
        OverTen -> "/${thisYear - 10}"
        DontKnow -> null
    }
}

/**
 * Multi-step Appliance & home-system wizard matching iOS `AddAppliance.swift`:
 * - Bundled brands from `assets/lists/brands.json`
 * - On-device ML Kit label photo OCR (camera or gallery) to tap-fill Model # & Serial #
 * - Custom location input alongside quick location chips
 * - Kind-specific maintenance questions (furnace/AC filter & size, smoke alarms count/battery,
 *   water heater fuel/flush, fridge water filter) generating accurate repeating reminders in one save
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AddApplianceWizard(
    exit: AddDraftSession,
    model: HomeModel,
    today: LocalDate,
    initialKind: String? = null,
    initialBrand: String? = null,
    initialName: String = "",
    lists: HomeListsData = HomeListsData(),
    onBack: (() -> Unit)?,
    onAdded: (String?) -> Unit,
    onSaved: (SavedAddition) -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var steps by rememberSaveable {
        mutableStateOf(listOf(if (initialKind != null || initialBrand != null) 1 else 0))
    }
    val step = steps.last()
    fun visit(next: Int) { steps = steps.visitStep(next) }
    fun back() { if (steps.size > 1) steps = steps.dropLast(1) }
    var selectedKind by rememberSaveable(initialKind) { mutableStateOf(initialKind ?: "furnace") }
    var customName by rememberSaveable(initialName) { mutableStateOf(initialName) }
    var brand by rememberSaveable(initialBrand) { mutableStateOf(initialBrand.orEmpty()) }
    var modelNumber by rememberSaveable { mutableStateOf("") }
    var serialNumber by remember { mutableStateOf("") }
    var location by rememberSaveable { mutableStateOf("") }
    var age by rememberSaveable { mutableStateOf<ApplianceAgeOption?>(null) }

    // Label OCR state
    var pendingCameraFile by remember { mutableStateOf<File?>(null) }
    var ocrBusy by remember { mutableStateOf(false) }
    var ocrLines by remember { mutableStateOf<List<String>>(emptyList()) }
    var ocrTargetSerial by remember { mutableStateOf(false) }
    var confirmedDuplicate by rememberSaveable { mutableStateOf<String?>(null) }

    // Kind-specific smart maintenance answers (matches iOS AddAppliance.swift)
    var filterLast by rememberSaveable { mutableStateOf<HowLongAgo?>(null) }
    var filterSize by rememberSaveable { mutableStateOf("") }
    var filterLocation by rememberSaveable { mutableStateOf("") }
    var alarmCountText by rememberSaveable { mutableStateOf("") }
    var batteryType by rememberSaveable { mutableStateOf<String?>(null) }
    var remindAboutTests by rememberSaveable { mutableStateOf(false) }
    var batteriesLast by rememberSaveable { mutableStateOf<HowLongAgo?>(null) }
    var waterHeaterFuel by rememberSaveable { mutableStateOf<String?>(null) }
    var waterHeaterFuelOther by rememberSaveable { mutableStateOf("") }
    var flushedLast by rememberSaveable { mutableStateOf<HowLongAgo?>(null) }
    var heaterType by rememberSaveable { mutableStateOf<String?>(null) }
    var dryerVenting by rememberSaveable { mutableStateOf<String?>(null) }
    var fridgeHasWaterFilter by rememberSaveable { mutableStateOf<Boolean?>(null) }
    var fridgeFilterLast by rememberSaveable { mutableStateOf<HowLongAgo?>(null) }
    var waterFilterModel by rememberSaveable { mutableStateOf("") }
    var filterInterval by rememberSaveable { mutableStateOf<Int?>(null) }

    var saving by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var typingName by rememberSaveable { mutableStateOf(false) }
    var typingSize by rememberSaveable { mutableStateOf(false) }
    var otherBattery by rememberSaveable { mutableStateOf(false) }
    var otherFuel by rememberSaveable { mutableStateOf(false) }

    /** Another kind keeps what fits: a dishwasher lets go of a furnace's filter and of a brand that doesn't make it. */
    fun chooseKind(id: String) {
        if (id != selectedKind) {
            filterLast = null
            filterSize = ""
            typingSize = false
            otherBattery = false
            otherFuel = false
            filterLocation = ""
            waterFilterModel = ""
            filterInterval = null
            alarmCountText = ""
            batteryType = null
            batteriesLast = null
            remindAboutTests = false
            waterHeaterFuel = null
            waterHeaterFuelOther = ""
            flushedLast = null
            heaterType = null
            dryerVenting = null
            fridgeHasWaterFilter = null
            fridgeFilterLast = null
            if (brand.isNotBlank() && ApplianceKinds.brandsFor(selectedKind, context).any { it.equals(brand, ignoreCase = true) }
                && ApplianceKinds.brandsFor(id, context).none { it.equals(brand, ignoreCase = true) }) brand = ""
            if (id != "other") customName = ""
        }
        selectedKind = id
        visit(1)
    }

    fun runLabelOcr(uri: Uri) {
        ocrBusy = true
        scope.launch {
            // The label's lines as read, top to bottom: the person taps which is the model, then the serial.
            ocrLines = ApplianceLabelOcr.readAllLines(context, uri)
            ocrTargetSerial = false
            ocrBusy = false
            if (ocrLines.isEmpty()) {
                model.showToast("Couldn't read text from that label. Try closer lighting or type it in.")
            }
        }
    }

    val takeLabelPhoto = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.TakePicture(),
    ) { ok ->
        val file = pendingCameraFile
        if (ok && file != null && file.isFile) {
            runLabelOcr(Uri.fromFile(file))
        }
    }

    val pickLabelPhoto = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.PickVisualMedia(),
    ) { uri ->
        if (uri != null) runLabelOcr(uri)
    }

    val kindSpec = remember(selectedKind) { ApplianceKinds.specFor(selectedKind) }
    val energyFields = remember(selectedKind) { EnergyField.fieldsFor(selectedKind) }
    var energy by rememberSaveable(selectedKind) { mutableStateOf(emptyMap<EnergyField, String>()) }
    val energyDetails = EnergyField.detailsFor(selectedKind, energy)
    val displayName = remember(customName, kindSpec, selectedKind) {
        customName.trim().takeIf { it.isNotEmpty() }
            ?: if (selectedKind == "other") "" else kindSpec.defaultName
    }
    val duplicate = remember(selectedKind, displayName, lists) {
        AddDuplicates.find(if (selectedKind in ApplianceKinds.all.map { it.id }) selectedKind else "other", displayName, lists.appliances)
    }.takeUnless { it?.id == confirmedDuplicate }
    val hasSmartMaintenance = selectedKind in ApplianceCare.reminderKinds

    fun answers() = ApplianceAnswers(
            kind = selectedKind,
            name = displayName,
            filterLast = filterLast,
            filterSize = filterSize,
            filterLocation = filterLocation,
            alarmCount = alarmCountText,
            batteryType = batteryType,
            batteriesLast = batteriesLast,
            remindAboutTests = remindAboutTests,
            flushedLast = flushedLast.takeIf { heaterType == "tank" },
            fridgeHasWaterFilter = fridgeHasWaterFilter,
            fridgeFilterLast = fridgeFilterLast,
            waterFilterModel = waterFilterModel,
            filterInterval = filterInterval,
        )

    val member by model.state.collectAsState()
    val draftId = rememberSaveable { java.util.UUID.randomUUID().toString().replace("-", "") }
    var day by remember(today, member.timeZone) { mutableStateOf(LocalDate.now(member.timeZone)) }
    fun input(on: LocalDate, owner: String?) = ApplianceInput(
        ApplianceAddition(
            answers(), brand, modelNumber, serialNumber, location, age?.installedBetween(on.year),
            energy, dryerVenting, heaterType, waterHeaterFuel, waterHeaterFuelOther,
        ), on, draftId, owner,
    )

    val request = if (step > 0 && displayName.isNotBlank() && energyDetails != null) input(day, member.accessRevision) else null
    var attempt by remember { mutableIntStateOf(0) }
    var review by remember(request, attempt) { mutableStateOf<ReviewedAppliance?>(null) }
    var unavailable by remember(request, attempt) { mutableStateOf(false) }
    LaunchedEffect(request, attempt) {
        if (request == null) return@LaunchedEffect
        try {
            val plan = model.read(request.request())
            ensureActive()
            if (request.owner == model.state.value.accessRevision) review = ReviewedAppliance(request, plan)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            unavailable = true
        }
    }

    fun saveAppliance() {
        if (saving || duplicate != null || energyDetails == null) return
        val checked = review ?: return
        saving = true
        error = null
        scope.launch {
            try {
                val current = model.state.value
                day = LocalDate.now(current.timeZone)
                val proposal = checked.confirm(input(day, current.accessRevision))
                if (proposal == null) {
                    error = "Review the reminders again before saving."
                    return@launch
                }
                onSaved(exit.save(model, proposal))
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: CoreRefusal) {
                error = homeFailure(e)
            } catch (e: Exception) {
                error = "That didn't work. Try again."
            } finally {
                saving = false
            }
        }
    }

    exit.Watch(saving, answers(), customName, brand, modelNumber, serialNumber, location, age,
        waterHeaterFuel, waterHeaterFuelOther, heaterType, dryerVenting, energy, ocrLines)
    val custom = selectedKind == "other"
    val earlySave = step == 1
    androidx.activity.compose.BackHandler(enabled = steps.size > 1) { if (!saving) back() }

    WizardSheetFrame(
        title = when {
            step == 2 -> displayName
            step == 1 && (custom || energyFields.isNotEmpty()) -> kindSpec.label
            else -> "Something at home"
        },
        scrollKey = step,
        onBack = if (steps.size > 1) ({ if (!saving) back() }) else onBack,
        onClose = onDismiss,
        actionLabel = if (earlySave) "Save now" else null,
        actionEnabled = review != null && !saving && duplicate == null,
        onAction = if (earlySave) ::saveAppliance else null,
    ) {
        // The maintenance step already has the appliance name as its title.
        if (step == 1 && !custom && energyFields.isEmpty()) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                ApplianceBadge(kind = selectedKind, id = selectedKind, size = 60.dp)
                Text(
                    text = displayName.ifBlank { "Something else" },
                    style = Look.title.copy(color = Palette.Ink),
                    maxLines = 2,
                )
            }
        }
        if (step > 0 && !custom && energyFields.isEmpty()) {
            AnswerChips(
                buildList {
                    if (step == 1) add(kindSpec.label to { visit(0) })
                    if (step == 1 && answers().filterLabel != null) {
                        answers().filterPart?.let { add(it to { visit(2) }) }
                        if (filterLocation.isNotBlank()) add(filterLocation to { visit(2) })
                    }
                    if (brand.isNotBlank()) add(brand to { visit(1) })
                    age?.takeIf { it.installedBetween(today.year) != null }?.let { a -> add(a.label to { visit(1) }) }
                    if (location.isNotBlank()) add(location to { visit(1) })
                },
            )
        }
        if (step > 0) {
            if (unavailable) {
                Text("Couldn’t check the reminders.", style = Look.small.copy(color = Palette.Error))
                TextButton(onClick = { attempt++ }) { Text("Try again") }
            }
            error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
            duplicate?.let { dup ->
                AlreadyHereNote(dup, onOpen = { onAdded(dup.id) }, onAddAnother = { confirmedDuplicate = dup.id })
            }
        }
        when (step) {
            0 -> {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text("What is it?", style = Look.lead)
                    if (typingName) {
                        OutlinedTextField(
                            value = customName,
                            onValueChange = { customName = it },
                            placeholder = { Text("The sump pump") },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                            colors = wizardFieldColors(),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        PrimarySunButton(
                            text = "Next",
                            enabled = customName.isNotBlank(),
                            onClick = {
                                chooseKind("other")
                            },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        TextButton(onClick = { typingName = false }) { Text("Back to the list", style = Look.item.copy(color = Palette.Ink2)) }
                    } else {
                        Text("The house's systems", style = Look.heading.copy(color = Palette.Ink2))
                        ApplianceKindGrid(
                            items = ApplianceKinds.systems,
                            selectedId = selectedKind,
                            across = 2,
                            onSelect = { spec -> chooseKind(spec.id) },
                        )
                        Text("Appliances", style = Look.heading.copy(color = Palette.Ink2))
                        ApplianceKindGrid(
                            items = ApplianceKinds.appliances,
                            selectedId = selectedKind,
                            onSelect = { spec -> chooseKind(spec.id) },
                        )
                        QuestionChoiceCapsule(label = "Something else", onClick = { typingName = true })
                    }
                }
            }
            1 -> {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    val room = remember { BringIntoViewRequester() }
                    val roomChoices: @Composable () -> Unit = {
                        Column(Modifier.bringIntoViewRequester(room), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            Text(if (custom) "Room (optional)" else "Where is it?", style = Look.heading.copy(color = Palette.Ink2))
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                ApplianceKinds.placesFor(selectedKind).forEach { place ->
                                    QuestionChoiceCapsule(
                                        label = place,
                                        chosen = location.equals(place, ignoreCase = true),
                                        onClick = { location = if (location.equals(place, ignoreCase = true)) "" else place },
                                    )
                                }
                            }
                            OutlinedTextField(
                                value = location,
                                onValueChange = { location = it },
                                label = { Text("Or type a location") },
                                placeholder = { Text("Hallway closet, crawlspace…") },
                                singleLine = true,
                                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                                colors = wizardFieldColors(),
                                shape = RoundedCornerShape(14.dp),
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                    if (!custom) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        QuestionChoiceCapsule(label = "Room", onClick = { scope.launch { room.bringIntoView() } })
                        answers().filterLabel?.let { label ->
                            QuestionChoiceCapsule(label = label, onClick = { visit(2) })
                        }
                    }
                    OutlinedTextField(
                        value = customName,
                        onValueChange = { customName = it },
                        label = { Text(if (custom) "What do you call it?" else "Name (optional)") },
                        placeholder = { Text(if (custom) "Coffee maker or sump pump" else kindSpec.defaultName) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                        colors = wizardFieldColors(),
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (custom) {
                        Text(HouseholdArea.customDestination(location), style = Look.body.copy(color = Palette.Ink2))
                        roomChoices()
                    }
                    if (selectedKind == "dryer") {
                        Text("Dryer venting (optional)", style = Look.heading)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            for (type in listOf("vented", "ventless")) {
                                QuestionChoiceCapsule(label = type.replaceFirstChar { it.uppercase() }, chosen = dryerVenting == type,
                                    onClick = { dryerVenting = type.takeUnless { dryerVenting == it } })
                            }
                        }
                    }
                    val brands = remember(selectedKind, context) {
                        ApplianceKinds.brandsFor(selectedKind, context)
                    }
                    if (brands.isNotEmpty()) {
                        Text("What brand?", style = Look.heading.copy(color = Palette.Ink2))
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            brands.forEach { b ->
                                QuestionChoiceCapsule(
                                    label = b,
                                    chosen = brand.equals(b, ignoreCase = true),
                                    onClick = { brand = if (brand.equals(b, ignoreCase = true)) "" else b },
                                )
                            }
                            // Don't know: said, and nothing saved.
                            QuestionChoiceCapsule(label = "Don't know", chosen = false, onClick = { brand = "" })
                        }
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedTextField(
                            value = brand,
                            onValueChange = { brand = it },
                            label = { Text(if (brands.isNotEmpty() && brand.isBlank()) "Other brand" else "Brand") },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words),
                            colors = wizardFieldColors(),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.weight(1f),
                        )
                        OutlinedTextField(
                            value = modelNumber,
                            onValueChange = { modelNumber = it },
                            label = { Text("Model #") },
                            singleLine = true,
                            colors = wizardFieldColors(),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.weight(1f),
                        )
                    }
                    if (energyFields.isNotEmpty()) {
                        Text("Add what you know. You can fill in the rest later.", style = Look.body.copy(color = Palette.Ink2))
                        energyFields.forEach { field ->
                            EnergyInput(field, energy[field].orEmpty()) { energy = energy + (field to it) }
                        }
                    }
                    OutlinedTextField(
                        value = serialNumber,
                        onValueChange = { serialNumber = it },
                        label = { Text("Serial # (optional)") },
                        singleLine = true,
                        colors = wizardFieldColors(),
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (!custom) roomChoices()
                    Text("How long ago was it installed?", style = Look.heading.copy(color = Palette.Ink2))
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        ApplianceAgeOption.entries.forEach { opt ->
                            QuestionChoiceCapsule(
                                label = opt.label,
                                chosen = age == opt,
                                onClick = { age = if (age == opt) null else opt },
                            )
                        }
                    }
                    Text("You can skip this if you only know when it was made.", style = Look.body.copy(color = Palette.Ink2))
                    val hasCamera = remember { context.packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_CAMERA_ANY) }
                    QuietOutlineButton(
                        text = if (hasCamera) "Take a photo of the label" else "Choose a photo of the label",
                        enabled = !ocrBusy,
                        onClick = {
                            if (hasCamera) {
                                val (file, uri) = createCameraCaptureUri(context, "label")
                                pendingCameraFile = file
                                takeLabelPhoto.launch(uri)
                            } else {
                                pickLabelPhoto.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (ocrBusy) Text("Reading the label…", style = Look.small)
                    if (ocrLines.isNotEmpty()) {
                        // The label's lines as the phone reads them: nothing guesses which is which.
                        Text(if (!ocrTargetSerial) "Which line is the model number?" else "And the serial number?", style = Look.lead)
                        Text("Tap it.", style = Look.body.copy(color = Palette.Ink2))
                        Surface(shape = RoundedCornerShape(16.dp), color = Palette.White, modifier = Modifier.fillMaxWidth()) {
                            Column {
                                ocrLines.forEach { line ->
                                    Text(
                                        line,
                                        style = Look.item,
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clickable {
                                                if (!ocrTargetSerial) {
                                                    modelNumber = ApplianceLabelOcr.value(line)
                                                    ocrTargetSerial = true
                                                } else {
                                                    serialNumber = ApplianceLabelOcr.value(line)
                                                    ocrLines = emptyList()
                                                }
                                            }
                                            .padding(horizontal = 14.dp, vertical = 12.dp),
                                    )
                                }
                            }
                        }
                        if (ocrTargetSerial) {
                            TextButton(onClick = { ocrLines = emptyList() }) { Text("Skip", style = Look.item.copy(color = Palette.Ink2)) }
                        }
                    }
                    // Only the furnace, air conditioner, smoke alarms, water heater and fridge ask more.
                    if (!custom && (duplicate == null || hasSmartMaintenance)) PrimarySunButton(
                        text = if (hasSmartMaintenance) "Next" else if (saving) "Saving…" else HomeWords.addButton(displayName),
                        enabled = displayName.isNotBlank() && energyDetails != null && !saving && (hasSmartMaintenance || review != null),
                        onClick = { if (hasSmartMaintenance) visit(2) else saveAppliance() },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
            else -> {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    when (selectedKind) {
                        "furnace", "air_conditioner" -> {
                            Text("Filter size, if you know it", style = Look.lead)
                            Text("Printed on the filter's edge.", style = Look.small.copy(color = Palette.Ink2))
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                ApplianceScheduleLogic.FILTER_SIZES.forEach { sz ->
                                    QuestionChoiceCapsule(
                                        label = sz,
                                        chosen = !typingSize && filterSize == sz,
                                        onClick = {
                                            typingSize = false
                                            filterSize = if (filterSize == sz) "" else sz
                                        },
                                    )
                                }
                                QuestionChoiceCapsule(label = "Another size", chosen = typingSize, onClick = { typingSize = true })
                                QuestionChoiceCapsule(label = "Don't know", onClick = {
                                    typingSize = false
                                    filterSize = ""
                                })
                            }
                            if (typingSize) {
                                OutlinedTextField(
                                    value = filterSize,
                                    onValueChange = { filterSize = it },
                                    placeholder = { Text("16 × 25 × 4") },
                                    singleLine = true,
                                    colors = wizardFieldColors(),
                                    shape = RoundedCornerShape(14.dp),
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                            FilterLocationField(filterLocation) { filterLocation = it }
                            FilterReminderOptions(
                                months = answers().filterMonths, last = filterLast,
                                changeMonths = { filterInterval = it }, changeLast = { filterLast = it },
                            )
                        }
                        "smoke_alarm" -> {
                            Text("How many are there?", style = Look.lead)
                            val count = alarmCountText.toIntOrNull()
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                Text(count?.toString() ?: "–", style = Look.title, modifier = Modifier.weight(1f))
                                TextButton(onClick = { alarmCountText = ((count ?: 1) - 1).coerceAtLeast(1).toString() }, enabled = (count ?: 0) > 1) {
                                    Text("−", style = Look.heading.copy(color = Palette.Ink))
                                }
                                TextButton(onClick = { alarmCountText = ((count ?: 0) + 1).coerceAtMost(99).toString() }) {
                                    Text("+", style = Look.heading.copy(color = Palette.Ink))
                                }
                            }
                            Text("What battery do they take?", style = Look.heading.copy(color = Palette.Ink2))
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                ApplianceScheduleLogic.BATTERY_TYPES.forEach { (id, label) ->
                                    QuestionChoiceCapsule(label = label, chosen = !otherBattery && batteryType == id, onClick = {
                                        otherBattery = false
                                        batteryType = if (batteryType == id) null else id
                                        if (batteryType == "sealed") batteriesLast = null
                                    })
                                }
                                QuestionChoiceCapsule(label = "Other", chosen = otherBattery, onClick = {
                                    otherBattery = true
                                    batteryType = null
                                })
                                QuestionChoiceCapsule(label = "Don't know", chosen = !otherBattery && batteryType == "", onClick = {
                                    otherBattery = false
                                    batteryType = ""
                                })
                            }
                            if (otherBattery) {
                                OutlinedTextField(
                                    value = batteryType.orEmpty(),
                                    onValueChange = { batteryType = it },
                                    placeholder = { Text("CR123A") },
                                    singleLine = true,
                                    colors = wizardFieldColors(),
                                    shape = RoundedCornerShape(14.dp),
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                            ReminderSwitch("Remind me to test the alarms monthly", remindAboutTests) { remindAboutTests = it }
                            if (batteryType != "sealed") {
                                ReminderSwitch("Remind me to change the batteries yearly", batteriesLast != null) {
                                    batteriesLast = if (it) HowLongAgo.DontKnow else null
                                }
                                if (batteriesLast != null) {
                                    Text("When were the batteries last changed?", style = Look.heading.copy(color = Palette.Ink2))
                                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                        HowLongAgo.yearsOptions.forEach { opt ->
                                            QuestionChoiceCapsule(label = opt.label, chosen = batteriesLast == opt, onClick = { batteriesLast = opt })
                                        }
                                    }
                                }
                            }
                        }
                        "water_heater" -> {
                            Text("Gas or electric?", style = Look.lead)
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                ApplianceScheduleLogic.WATER_HEATER_FUELS.forEach { (id, label) ->
                                    QuestionChoiceCapsule(label = label, chosen = !otherFuel && waterHeaterFuel == id, onClick = {
                                        otherFuel = false
                                        waterHeaterFuelOther = ""
                                        waterHeaterFuel = if (waterHeaterFuel == id) null else id
                                    })
                                }
                                QuestionChoiceCapsule(label = "Other", chosen = otherFuel, onClick = {
                                    otherFuel = true
                                    waterHeaterFuel = null
                                })
                                QuestionChoiceCapsule(label = "Don't know", chosen = !otherFuel && waterHeaterFuel == "", onClick = {
                                    otherFuel = false
                                    waterHeaterFuelOther = ""
                                    waterHeaterFuel = ""
                                })
                            }
                            if (otherFuel) {
                                OutlinedTextField(
                                    value = waterHeaterFuelOther,
                                    onValueChange = { waterHeaterFuelOther = it },
                                    placeholder = { Text("Wood pellets") },
                                    singleLine = true,
                                    colors = wizardFieldColors(),
                                    shape = RoundedCornerShape(14.dp),
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                            Text("Water heater type (optional)", style = Look.heading)
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                for (type in listOf("tank", "tankless")) {
                                    QuestionChoiceCapsule(label = type.replaceFirstChar { it.uppercase() }, chosen = heaterType == type,
                                        onClick = {
                                            heaterType = type.takeUnless { heaterType == it }
                                            if (heaterType != "tank") flushedLast = null
                                        })
                                }
                            }
                            if (heaterType == "tank") {
                                ReminderSwitch("Remind me to flush the tank yearly", flushedLast != null) {
                                    flushedLast = if (it) HowLongAgo.DontKnow else null
                                }
                            }
                            if (heaterType == "tank" && flushedLast != null) {
                                Text("When was the tank last flushed?", style = Look.heading.copy(color = Palette.Ink2))
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                    HowLongAgo.flushOptions.forEach { opt ->
                                        QuestionChoiceCapsule(label = opt.label, chosen = flushedLast == opt, onClick = { flushedLast = opt })
                                    }
                                }
                            }
                        }
                        "fridge" -> {
                            Text("Does it have a water filter?", style = Look.lead)
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                listOf(true, false).forEach { present ->
                                    QuestionChoiceCapsule(
                                        label = if (present) "Yes" else "No",
                                        chosen = fridgeHasWaterFilter == present,
                                        onClick = {
                                            fridgeHasWaterFilter = present.takeUnless { fridgeHasWaterFilter == it }
                                            if (fridgeHasWaterFilter != true) {
                                                filterLocation = ""
                                                waterFilterModel = ""
                                                fridgeFilterLast = null
                                                filterInterval = null
                                            }
                                        },
                                    )
                                }
                            }
                            if (fridgeHasWaterFilter == true) {
                                OutlinedTextField(
                                    value = waterFilterModel,
                                    onValueChange = { waterFilterModel = it },
                                    label = { Text("Filter code (optional)") },
                                    keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Characters),
                                    singleLine = true,
                                    colors = wizardFieldColors(),
                                    shape = RoundedCornerShape(14.dp),
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                FilterLocationField(filterLocation) { filterLocation = it }
                                FilterReminderOptions(
                                    months = answers().filterMonths, last = fridgeFilterLast,
                                    changeMonths = { filterInterval = it }, changeLast = { fridgeFilterLast = it },
                                )
                            }
                        }
                        else -> Unit
                    }

                    // Each to-do it will set, said in full.
                    review?.reminders?.forEach { reminder ->
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(reminder.title + ":", style = Look.item)
                            Text(reminder.line, style = Look.small.copy(color = Palette.Ink2))
                        }
                    }

                    if (duplicate == null) PrimarySunButton(
                        text = if (saving) "Saving…" else HomeWords.addButton(displayName),
                        enabled = review != null && !saving,
                        onClick = ::saveAppliance,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }
        Spacer(Modifier.height(6.dp))
    }
}

@Composable
private fun ApplianceKindGrid(
    items: List<ApplianceKindSpec>,
    selectedId: String,
    across: Int = 3,
    onSelect: (ApplianceKindSpec) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items.chunked(across).forEach { rowItems ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                rowItems.forEach { spec ->
                    val selected = selectedId == spec.id
                    Surface(
                        onClick = { onSelect(spec) },
                        shape = RoundedCornerShape(14.dp),
                        color = if (selected) Palette.Line else Palette.White,
                        border = BorderStroke(if (selected) 1.5.dp else 1.dp, if (selected) Palette.Accent else Palette.Line),
                        modifier = Modifier.weight(1f),
                    ) {
                        Column(
                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 10.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(38.dp)
                                    .clip(CircleShape)
                                    .background(Palette.Fills[spec.fillIndex]),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(spec.icon, contentDescription = null, tint = Palette.FixedInk, modifier = Modifier.size(20.dp))
                            }
                            Text(
                                text = spec.label,
                                style = Look.onest(12.sp, FontWeight.Medium, Palette.Ink),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
                repeat(across - rowItems.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

/** The empty dashed circle a thing takes shape in before its kind is picked. */
@Composable
internal fun DashedRing(size: androidx.compose.ui.unit.Dp) {
    val ink = Palette.Ink.copy(alpha = 0.35f)
    androidx.compose.foundation.Canvas(Modifier.size(size)) {
        drawCircle(
            ink,
            radius = this.size.minDimension / 2f - 1.dp.toPx(),
            style = androidx.compose.ui.graphics.drawscope.Stroke(
                1.5.dp.toPx(),
                pathEffect = androidx.compose.ui.graphics.PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(), 5.dp.toPx())),
            ),
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FilterReminderOptions(
    months: Int,
    last: HowLongAgo?,
    changeMonths: (Int) -> Unit,
    changeLast: (HowLongAgo?) -> Unit,
) {
    ReminderSwitch("Remind me to change the filter", last != null) { changeLast(if (it) HowLongAgo.DontKnow else null) }
    if (last == null) return
    fun frequency(n: Int) = if (n == 1) "Once a month" else "Every $n months"
    var expanded by remember { mutableStateOf(false) }
    Box {
        QuietOutlineButton(
            text = "Repeat · " + frequency(months),
            onClick = { expanded = true },
            modifier = Modifier.fillMaxWidth(),
        )
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            ApplianceCare.intervals.forEach { n ->
                DropdownMenuItem(
                    text = { Text(frequency(n)) },
                    onClick = {
                        expanded = false
                        changeMonths(n)
                    },
                )
            }
        }
    }
    Text("When was the filter last changed?", style = Look.heading.copy(color = Palette.Ink2))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        HowLongAgo.monthsOptions.forEach { opt ->
            QuestionChoiceCapsule(label = opt.label, chosen = last == opt, onClick = { changeLast(opt) })
        }
    }
}

@Composable
private fun FilterLocationField(location: String, update: (String) -> Unit) {
    OutlinedTextField(
        value = location,
        onValueChange = update,
        label = { Text("Filter location (optional)") },
        singleLine = true,
        colors = wizardFieldColors(),
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun ReminderSwitch(label: String, checked: Boolean, change: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().toggleable(
            value = checked,
            role = Role.Switch,
            onValueChange = change,
        ),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(label, style = Look.item, modifier = Modifier.weight(1f))
        Switch(checked = checked, onCheckedChange = null)
    }
}
