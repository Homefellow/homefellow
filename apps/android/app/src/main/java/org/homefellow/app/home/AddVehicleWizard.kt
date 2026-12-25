package org.homefellow.app.home

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.key
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.AssetLists
import org.homefellow.app.core.VehicleModelSpec
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton

/**
 * Adding a car or bike (iOS `AddVehiclePages`): What is it? as tiles with their drawings; a car can scan or type its
 * VIN ("Have the car handy?"), whose maker and year the phone reads itself, and NHTSA finds the model only when asked.
 * Then the make (the kind's own, All makes, Don't know, Other), the model (every model with its drawing and line,
 * Don't know), the year (the model's years, Don't know the year), and Review: what to call it, the plate and the month
 * the registration renews, whose renewal to-do the core sets in the same change. A boat, a trailer or something else
 * goes straight to Review. The drawing follows the model.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AddVehicleWizard(
    exit: AddDraftSession,
    model: HomeModel,
    today: LocalDate,
    initialKind: String? = null,
    initialMake: String? = null,
    initialModel: String? = null,
    lists: HomeListsData = HomeListsData(),
    onBack: (() -> Unit)?,
    onAdded: (String?) -> Unit,
    onSaved: (SavedAddition) -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val catalog = remember(context) { AssetLists.vehicles(context) }

    var steps by rememberSaveable {
        mutableStateOf(listOf(VehicleAdding.firstStep(initialKind, initialMake, initialModel)))
    }
    val step = steps.last()
    fun push(s: VehicleStep) { steps = steps.visitStep(s) }
    fun back() { if (steps.size > 1) steps = steps.dropLast(1) }

    var kind by rememberSaveable { mutableStateOf(initialKind ?: "car") }
    var make by rememberSaveable { mutableStateOf(initialMake.orEmpty()) }
    var modelName by rememberSaveable { mutableStateOf(initialModel.orEmpty()) }
    var year by rememberSaveable { mutableStateOf<Int?>(null) }
    var typingMake by rememberSaveable { mutableStateOf(false) }
    var typingModel by rememberSaveable { mutableStateOf(false) }
    var typedMake by rememberSaveable(kind, make) { mutableStateOf(make) }
    var typedModel by rememberSaveable(kind, make, modelName) { mutableStateOf(modelName) }
    var manualYear by rememberSaveable(step) { mutableStateOf<String?>(null) }
    var callIt by rememberSaveable { mutableStateOf<String?>(null) }
    var plate by remember { mutableStateOf("") }
    var regMonth by rememberSaveable { mutableStateOf<String?>(null) }
    var registrationOpen by rememberSaveable(kind) { mutableStateOf(false) }
    var vinInput by remember { mutableStateOf("") }
    var showVinField by rememberSaveable { mutableStateOf(false) }
    var showVinScanner by remember { mutableStateOf(false) }
    var vinScanned by rememberSaveable { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var saved by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var confirmedDuplicate by rememberSaveable { mutableStateOf<String?>(null) }
    fun question() = if (steps.last() == VehicleStep.Model && !typingModel && !saving && !saved) {
        VehicleQuestion(kind, make, modelName, year, vinInput)
    } else null

    val decodedVin = remember(vinInput, today.year, context) { VinDecoder.decode(vinInput, thisYear = today.year, context = context) }
    val vinCleanLen = vinInput.count { it.isLetterOrDigit() }
    val bodyStyle = remember(kind, make, modelName) {
        catalog.modelsFor(kind, make).firstOrNull { it.name.equals(modelName.trim(), ignoreCase = true) }
            ?.let { VehicleBodyStyle.fromPicture("body-${it.body}") } ?: VehicleBodyStyle.ofKind(kind)
    }
    val defaultName = VehicleAdding.defaultName(kind, make, modelName)
    val finalName = callIt?.trim()?.takeIf { it.isNotEmpty() } ?: defaultName

    val duplicate = remember(kind, finalName, lists) { AddDuplicates.find(kind, finalName, lists.vehicles) }.takeUnless { it?.id == confirmedDuplicate }

    val enteringMake = step == VehicleStep.Make && typingMake
    val enteringModel = step == VehicleStep.Model && typingModel
    val enteringYear = step == VehicleStep.Year && manualYear != null
    val earlySave = VehicleAdding.offersSaveNow(step, enteringMake || enteringModel || enteringYear)
    val nameReady = kind != "other" || !callIt.isNullOrBlank()

    fun saveVehicle() {
        if (saving || saved || !nameReady || duplicate != null) return
        saving = true
        error = null
        scope.launch {
            try {
                val proposal = HouseholdAddition.vehicle(
                    finalName, bodyStyle.picture, kind, make, modelName, year, plate, decodedVin?.vin, regMonth,
                )
                val receipt = exit.save(model, proposal)
                saved = true
                onSaved(receipt)
            } catch (e: CoreRefusal) {
                error = homeFailure(e)
            } catch (e: Exception) {
                error = "That didn't work. Try again."
            } finally {
                saving = false
            }
        }
    }

    exit.Watch(saving || saved, kind, make, modelName, year, callIt, plate, regMonth, vinInput,
        if (enteringMake) typedMake else make, if (enteringModel) typedModel else modelName, manualYear.orEmpty())
    BackHandler(enabled = steps.size > 1) { if (!saving) back() }

    WizardSheetFrame(
        title = "New car or bike",
        onBack = if (steps.size > 1) ({ if (!saving) back() }) else onBack,
        onClose = onDismiss,
        scrollKey = step,
        actionLabel = if (earlySave) "Save now" else null,
        actionEnabled = !saving && nameReady && duplicate == null,
        onAction = if (earlySave) ::saveVehicle else null,
    ) {
        // The thing takes shape at the top: its drawing and its name.
        Row(
            modifier = Modifier.fillMaxWidth().padding(bottom = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(Modifier.size(60.dp).clip(CircleShape).background(Palette.Fills[5]), contentAlignment = Alignment.Center) {
                VehicleArt(style = bodyStyle, onPastel = true, modifier = Modifier.fillMaxWidth().padding(horizontal = 4.dp))
            }
            Column(Modifier.weight(1f)) {
                Text(finalName, style = Look.title, maxLines = 1, overflow = TextOverflow.Ellipsis)
                HomeWords.vehicleLine(year?.toString(), make, modelName)?.let { Text(it, style = Look.small) }
            }
        }
        // Every answer said is a chip under the name; a tap goes back to its step.
        val chips = buildList<Pair<String, () -> Unit>> {
            if (step != VehicleStep.Kind) add((VehicleAdding.KINDS.firstOrNull { it.first == kind }?.second ?: "Something else") to { push(VehicleStep.Kind) })
            if (make.isNotBlank()) add(make to { push(VehicleStep.Make) })
            if (modelName.isNotBlank()) add(modelName to { push(VehicleStep.Model) })
            year?.let { y -> add(y.toString() to { push(VehicleStep.Year) }) }
            if (plate.isNotBlank()) add(plate to { push(VehicleStep.Review) })
            regMonth?.let { m -> add("Renews ${HomeFormatter.formatPartialDate(m)}" to { push(VehicleStep.Review) }) }
        }
        AnswerChips(chips)
        if (earlySave) {
            error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
            duplicate?.let { dup ->
                AlreadyHereNote(dup, onOpen = { onAdded(dup.id) }, onAddAnother = { confirmedDuplicate = dup.id })
            }
        }

        when (step) {
            VehicleStep.Kind -> Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text("What is it?", style = Look.lead)
                VehicleAdding.KINDS.chunked(2).forEach { row ->
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        row.forEach { (id, label) ->
                            Column(
                                modifier = Modifier
                                    .weight(1f)
                                    .clip(RoundedCornerShape(16.dp))
                                    .background(Palette.White)
                                    .border(2.dp, if (kind == id && steps.size > 1) Palette.Ink else Color.Transparent, RoundedCornerShape(16.dp))
                                    .clickable {
                                        if (kind != id) {
                                            typingMake = false
                                            typingModel = false
                                            vinInput = ""
                                            plate = ""
                                            callIt = null
                                            regMonth = null
                                            make = ""
                                            modelName = ""
                                            year = null
                                        }
                                        kind = id
                                        push(VehicleAdding.firstStep(id, null, null))
                                    }
                                    .padding(12.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                VehicleArt(style = VehicleBodyStyle.ofKind(id), modifier = Modifier.size(width = 76.dp, height = 38.dp))
                                Text(label, style = Look.item)
                            }
                        }
                        if (row.size == 1) Spacer(Modifier.weight(1f))
                    }
                }
                // A car's VIN, under the tiles.
                Text("Have the car handy? Scan the VIN and the phone reads its make and year.", style = Look.body.copy(color = Palette.Ink2))
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    QuietOutlineButton(text = "Scan the VIN", onClick = {
                        showVinField = true
                        showVinScanner = true
                    }, modifier = Modifier.weight(1f))
                    QuietOutlineButton(text = "Type the VIN", onClick = { showVinField = true }, modifier = Modifier.weight(1f))
                }
                if (showVinField) {
                    if (showVinScanner) {
                        VinLiveScannerView(onVinScanned = { scanned ->
                            vinInput = scanned
                            vinScanned = true
                            showVinScanner = false
                        })
                    }
                    OutlinedTextField(
                        value = vinInput,
                        onValueChange = {
                            vinInput = it.uppercase().take(21)
                            vinScanned = false
                        },
                        placeholder = { Text("17 letters and numbers") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Characters),
                        colors = wizardFieldColors(),
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (decodedVin != null) {
                        Surface(shape = RoundedCornerShape(16.dp), color = Palette.White, modifier = Modifier.fillMaxWidth()) {
                            Row(Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                                Column(Modifier.weight(1f)) {
                                    Text(decodedVin.summary(), style = Look.item)
                                    Text(decodedVin.vin, style = Look.small)
                                }
                                TextButton(onClick = {
                                    kind = "car"
                                    make = decodedVin.make.orEmpty()
                                    year = decodedVin.year
                                    modelName = ""
                                    typingModel = false
                                    push(if (make.isBlank()) VehicleStep.Make else VehicleStep.Model)
                                }) { Text("Use this", style = Look.heading.copy(color = Palette.Accent)) }
                            }
                        }
                    } else if (vinCleanLen > 0) {
                        Text("Enter a valid VIN with 17 letters and numbers.", style = Look.small.copy(color = Palette.Error))
                    }
                }
            }

            VehicleStep.Make -> Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(if (kind == "bicycle") "What make?" else "What make is it?", style = Look.lead)
                val makes = if (kind == "car") catalog.allCarMakes else catalog.gridMakes(kind)
                val shown = if (kind == "car" && !typingMake) catalog.gridMakes("car") else makes
                if (!typingMake) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        shown.forEach { m ->
                            QuestionChoiceCapsule(label = m, chosen = make.equals(m, ignoreCase = true), onClick = {
                                // A new make lets go of the model and the year.
                                if (!make.equals(m, ignoreCase = true)) {
                                    modelName = ""
                                    year = null
                                }
                                make = m
                                push(VehicleAdding.firstStep(kind, make, null))
                            })
                        }
                        if (kind == "car") QuestionChoiceCapsule(label = "All makes", onClick = { push(VehicleStep.AllMakes) })
                        QuestionChoiceCapsule(label = "Don't know", onClick = {
                            make = ""
                            modelName = ""
                            year = null
                            push(VehicleStep.Review)
                        })
                        QuestionChoiceCapsule(label = "Other", onClick = { typingMake = true })
                    }
                } else {
                    OutlinedTextField(
                        value = typedMake,
                        onValueChange = { typedMake = it },
                        placeholder = { Text("As it's written on the car") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words),
                        colors = wizardFieldColors(),
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (kind == "car" && typedMake.isNotBlank()) {
                        makes.filter { it.contains(typedMake.trim(), ignoreCase = true) }.take(8).forEach { m ->
                            Text(m, style = Look.item, modifier = Modifier.fillMaxWidth().clickable {
                                make = m
                                modelName = ""
                                year = null
                                typingMake = false
                                push(VehicleStep.Model)
                            }.padding(vertical = 10.dp))
                        }
                    }
                    PrimarySunButton(text = "Next", enabled = typedMake.isNotBlank(), onClick = {
                        if (!make.equals(typedMake.trim(), ignoreCase = true)) {
                            modelName = ""
                            year = null
                        }
                        make = typedMake.trim()
                        typingMake = false
                        push(VehicleAdding.firstStep(kind, make, null))
                    }, modifier = Modifier.fillMaxWidth())
                    TextButton(onClick = { typingMake = false }) { Text("Back to the makes", style = Look.item.copy(color = Palette.Ink2)) }
                }
            }

            VehicleStep.AllMakes -> Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                // Every car make, A to Z under their letters, with a search.
                var query by remember { mutableStateOf("") }
                Text("All makes", style = Look.lead)
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = { Text("Search all makes") },
                    singleLine = true,
                    colors = wizardFieldColors(),
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth(),
                )
                val found = VehicleAdding.allMakes(catalog.allCarMakes, query)
                found.forEach { (letter, makes) ->
                    Text(letter, style = Look.small.copy(color = Palette.Ink2), modifier = Modifier.padding(top = 6.dp))
                    makes.forEach { m ->
                        Text(m, style = Look.item, modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).clickable {
                            if (!make.equals(m, ignoreCase = true)) {
                                modelName = ""
                                year = null
                            }
                            make = m
                            back()
                            push(VehicleAdding.firstStep(kind, make, null))
                        }.heightIn(min = 44.dp).padding(vertical = 10.dp))
                    }
                }
                Text(if (found.isEmpty()) "No make called “${query.trim()}” in the list." else "Not here?", style = Look.body.copy(color = Palette.Ink2))
                QuestionChoiceCapsule(label = "Type it", onClick = {
                    back()
                    typingMake = true
                })
            }

            VehicleStep.Model -> Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                val request = question()
                val lookupScope = key(request) { rememberCoroutineScope() }
                var more by remember(request) { mutableStateOf<MoreModels>(MoreModels.Idle) }
                var lookingUp by remember(request) { mutableStateOf(false) }
                var nhtsaNote by remember(request) { mutableStateOf<String?>(null) }
                decodedVin?.let { v -> VehicleAdding.fromVin(v)?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) } }
                Text(if (kind == "motorcycle") "What kind of ${make.ifBlank { "motorcycle" }}?" else "Which ${make.ifBlank { "one" }}?", style = Look.lead)
                if (request != null && decodedVin != null && modelName.isBlank()) {
                    Text(
                        "The VIN doesn't say the model on the phone. NHTSA, the US road safety agency, can: this sends it the VIN, and nothing else.",
                        style = Look.small.copy(color = Palette.Ink2),
                    )
                    QuietOutlineButton(
                        text = if (lookingUp) "Finding…" else "Find the model online",
                        enabled = !lookingUp,
                        onClick = {
                            lookingUp = true
                            nhtsaNote = null
                            lookupScope.launch {
                                val reply = NhtsaVinLookup.decode(decodedVin.vin)
                                val res = request.suggestion(question(), reply)
                                lookingUp = false
                                if (res?.model != null) {
                                    res.make?.let { make = it }
                                    modelName = res.model
                                    res.year?.let { year = it }
                                    push(VehicleStep.Year)
                                } else {
                                    nhtsaNote = "NHTSA can't be reached. Check the connection, or choose the model below."
                                }
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    nhtsaNote?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                }
                val models = catalog.modelsFor(kind, make)
                if (!typingModel) {
                    Surface(shape = RoundedCornerShape(20.dp), color = Palette.White, modifier = Modifier.fillMaxWidth()) {
                        Column {
                            val online = (more as? MoreModels.Found)?.names.orEmpty()
                            (models.map { it to VehicleAdding.modelLine(it.body, it.years, today.year) } +
                                online.map { VehicleModelSpec(it, "", emptyList()) to "From the online list" }).forEachIndexed { i, (m, line) ->
                                if (i > 0) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 72.dp))
                                Row(
                                    modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp).clickable {
                                        if (!modelName.equals(m.name, ignoreCase = true)) year = null
                                        modelName = m.name
                                        push(VehicleStep.Year)
                                    }.padding(horizontal = 14.dp, vertical = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    VehicleArt(style = VehicleBodyStyle.fromPicture("body-${m.body}") ?: VehicleBodyStyle.ofKind(kind), modifier = Modifier.size(width = 46.dp, height = 26.dp))
                                    Column(Modifier.weight(1f)) {
                                        Text(m.name, style = Look.item)
                                        Text(line, style = Look.small.copy(color = Palette.Ink2))
                                    }
                                }
                            }
                        }
                    }
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        QuestionChoiceCapsule(label = "Don't know", onClick = {
                            modelName = ""
                            year = null
                            push(VehicleStep.Review)
                        })
                    }
                    // Not here? Search more says first what it sends; what it finds comes at the end.
                    when (val m = more) {
                        MoreModels.Idle -> {
                            Text("Not here?", style = Look.body.copy(color = Palette.Ink2))
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                if (kind == "car" && make.isNotBlank()) QuestionChoiceCapsule(label = "Search more", onClick = { more = MoreModels.Asking })
                                QuestionChoiceCapsule(label = "Type it", onClick = { typingModel = true })
                            }
                        }
                        MoreModels.Asking -> {
                            Text(VehicleAdding.searchMoreLine(make), style = Look.body.copy(color = Palette.Ink2))
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                QuestionChoiceCapsule(label = "Search", onClick = {
                                    val asked = request ?: return@QuestionChoiceCapsule
                                    more = MoreModels.Looking
                                    lookupScope.launch {
                                        val names = NhtsaModels.models(asked.make)
                                        if (question() == asked) more = MoreModels.from(names, models)
                                    }
                                })
                                QuestionChoiceCapsule(label = "Not now", onClick = { more = MoreModels.Idle })
                            }
                        }
                        MoreModels.Looking -> Text("Looking…", style = Look.body.copy(color = Palette.Ink2))
                        MoreModels.Failed -> {
                            Text("The online list can't be reached. Type the model instead.", style = Look.small.copy(color = Palette.Error))
                            QuestionChoiceCapsule(label = "Type it", onClick = { typingModel = true })
                        }
                        is MoreModels.Found -> {
                            val n = m.names.size
                            Text(if (n == 0) "Nothing more for $make online." else "Others from the online list are at the end.", style = Look.body.copy(color = Palette.Ink2))
                            QuestionChoiceCapsule(label = "Type it", onClick = { typingModel = true })
                        }
                    }
                } else {
                    OutlinedTextField(
                        value = typedModel,
                        onValueChange = { typedModel = it },
                        placeholder = { Text("As it's written on the car") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words),
                        colors = wizardFieldColors(),
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    PrimarySunButton(text = "Next", enabled = typedModel.isNotBlank(), onClick = {
                        if (modelName != typedModel.trim()) year = null
                        modelName = typedModel.trim()
                        typingModel = false
                        push(VehicleStep.Year)
                    }, modifier = Modifier.fillMaxWidth())
                    TextButton(onClick = { typingModel = false }) { Text("Back to the models", style = Look.item.copy(color = Palette.Ink2)) }
                }
            }

            VehicleStep.Year -> Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text("What year?", style = Look.lead)
                if (manualYear != null) {
                    val parsed = VehicleAdding.typedYear(manualYear.orEmpty())
                    OutlinedTextField(
                        value = manualYear.orEmpty(),
                        onValueChange = { manualYear = it },
                        label = { Text("Four-digit year") },
                        keyboardOptions = KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Number),
                        colors = wizardFieldColors(),
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (!manualYear.isNullOrEmpty() && parsed == null) {
                        Text("Enter a four-digit year.", style = Look.small.copy(color = Palette.Error))
                    }
                    PrimarySunButton(text = "Use year", enabled = parsed != null, onClick = {
                        year = parsed
                        push(VehicleStep.Review)
                    }, modifier = Modifier.fillMaxWidth())
                    TextButton(onClick = { manualYear = null }) { Text("Back to years") }
                } else {
                    TextButton(onClick = { manualYear = "" }) { Text("Type a year") }
                    val spec = catalog.modelsFor(kind, make).firstOrNull { it.name.equals(modelName.trim(), ignoreCase = true) }
                    val maxY = today.year + 1
                    val years = spec?.years?.flatMap { r -> (r.first..minOf(r.last, maxY)).toList() }?.distinct()?.sortedDescending()
                        ?.takeIf { it.isNotEmpty() } ?: (maxY downTo 1980).toList()
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        years.forEach { y ->
                            QuestionChoiceCapsule(label = y.toString(), chosen = year == y, onClick = {
                                year = y
                                push(VehicleStep.Review)
                            })
                        }
                    }
                    TextButton(onClick = {
                        year = null
                        push(VehicleStep.Review)
                    }) { Text("Don't know the year", style = Look.item.copy(color = Palette.Ink2)) }
                }
            }

            VehicleStep.Review -> Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text("Call it", style = Look.heading.copy(color = Palette.Ink2))
                val names = listOfNotNull(
                    modelName.trim().takeIf { it.isNotEmpty() && kind != "motorcycle" }?.let { "The $it" },
                    make.trim().takeIf { it.isNotEmpty() }?.let { "The $it" },
                    VehicleAdding.defaultName(kind, null, null).takeIf { kind != "other" },
                ).distinct()
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    names.forEach { n ->
                        QuestionChoiceCapsule(label = n, chosen = finalName == n && callIt == null || callIt == n, onClick = { callIt = n })
                    }
                    if (names.isNotEmpty()) QuestionChoiceCapsule(label = "Another name", chosen = callIt != null && callIt !in names, onClick = { callIt = "" })
                }
                if (kind == "other" || (callIt != null && callIt !in names)) {
                    OutlinedTextField(
                        value = callIt.orEmpty(),
                        onValueChange = { callIt = it },
                        label = { Text(if (kind == "other") "Name" else "Another name") },
                        placeholder = { Text("Grandpa's truck") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words),
                        colors = wizardFieldColors(),
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (kind != "bicycle") {
                    OutlinedTextField(
                        value = plate,
                        onValueChange = { plate = it.uppercase() },
                        label = { Text("Plate") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Characters),
                        colors = wizardFieldColors(),
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    TextButton(onClick = { registrationOpen = !registrationOpen }) {
                        Text(if (registrationOpen) "Hide registration renewal" else "Registration renewal (optional)")
                    }
                    RegistrationPicker(model, today, regMonth, open = registrationOpen, adding = finalName) {
                        regMonth = it
                    }
                    if (kind in setOf("car", "motorcycle", "trailer")) {
                        Text("VIN", style = Look.heading.copy(color = Palette.Ink2))
                        if (decodedVin != null) {
                            Text("•••• ${decodedVin.vin.takeLast(4)}${if (vinScanned) ", Scanned" else ""}", style = Look.item)
                        } else {
                            Text("On the windshield, driver's side, or the door frame.", style = Look.small.copy(color = Palette.Ink2))
                            if (showVinScanner) {
                                VinLiveScannerView(onVinScanned = { scanned ->
                                    vinInput = scanned
                                    vinScanned = true
                                    showVinScanner = false
                                })
                            } else {
                                QuietOutlineButton(text = "Scan the VIN", onClick = { showVinScanner = true }, modifier = Modifier.fillMaxWidth())
                            }
                        }
                    }
                }
                error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                duplicate?.let { dup ->
                    AlreadyHereNote(dup, onOpen = { onAdded(dup.id) }, onAddAnother = { confirmedDuplicate = dup.id })
                }
                if (duplicate == null) PrimarySunButton(
                    text = if (saving) "Saving…" else "Save",
                    enabled = nameReady && !saving,
                    onClick = ::saveVehicle,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
        Spacer(Modifier.height(6.dp))
    }
}

/** Every answer that will be saved, as chips; a tap goes back to its step. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AnswerChips(chips: List<Pair<String, () -> Unit>>) {
    if (chips.isEmpty()) return
    val haptics = org.homefellow.app.design.rememberHaptics()
    FlowRow(
        modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        chips.forEach { (label, go) ->
            Surface(onClick = { haptics.selection(); go() }, shape = RoundedCornerShape(50), color = Palette.SunPale) {
                Text(label, style = Look.small.copy(color = Palette.Ink), modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp))
            }
        }
    }
}

/** A saved name with Open existing and Add another (iOS `AddDuplicates`). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AlreadyHereNote(dup: HomeEntitySummary, onOpen: () -> Unit, onAddAnother: () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(AddDuplicates.line(dup), style = Look.body)
        HomeLines.line(dup)?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            QuietOutlineButton(text = "Open existing", onClick = onOpen)
            QuietOutlineButton(text = "Add another", onClick = onAddAnother)
        }
    }
}
