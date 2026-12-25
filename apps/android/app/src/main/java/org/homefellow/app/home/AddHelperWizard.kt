package org.homefellow.app.home

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Contacts
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.Bolt
import androidx.compose.material.icons.outlined.Build
import androidx.compose.material.icons.outlined.ChildCare
import androidx.compose.material.icons.outlined.CleaningServices
import androidx.compose.material.icons.outlined.ContentCut
import androidx.compose.material.icons.outlined.ElectricBolt
import androidx.compose.material.icons.outlined.Grass
import androidx.compose.material.icons.outlined.Handyman
import androidx.compose.material.icons.outlined.LocalFireDepartment
import androidx.compose.material.icons.outlined.LocalHospital
import androidx.compose.material.icons.outlined.MoreHoriz
import androidx.compose.material.icons.outlined.Mode
import androidx.compose.material.icons.outlined.Pets
import androidx.compose.material.icons.outlined.Phone
import androidx.compose.material.icons.outlined.Plumbing
import androidx.compose.material.icons.outlined.School
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material.icons.outlined.Thermostat
import androidx.compose.material.icons.outlined.WaterDrop
import androidx.compose.material.icons.outlined.Wifi
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.AssetLists
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.Space

/** A helper kind's symbol on its pastel, as the iPhone's tiles. */
internal fun helperSymbol(does: String): Pair<ImageVector, Color> = when (does) {
    "vet" -> Icons.Outlined.Pets to Palette.Fills[1]
    "doctor" -> Icons.Outlined.LocalHospital to Palette.Fills[2]
    "dentist" -> Icons.Outlined.Mode to Palette.Fills[3]
    "school" -> Icons.Outlined.School to Palette.Fills[5]
    "childcare" -> Icons.Outlined.ChildCare to Palette.Fills[0]
    "groomer" -> Icons.Outlined.ContentCut to Palette.Fills[4]
    "plumber" -> Icons.Outlined.Plumbing to Palette.Fills[2]
    "electrician" -> Icons.Outlined.ElectricBolt to Palette.Fills[5]
    "handyman" -> Icons.Outlined.Handyman to Palette.Fills[0]
    "heating_and_cooling" -> Icons.Outlined.Thermostat to Palette.Fills[4]
    "mechanic" -> Icons.Outlined.Build to Palette.Fills[3]
    "cleaning" -> Icons.Outlined.CleaningServices to Palette.Fills[4]
    "landscaping" -> Icons.Outlined.Grass to Palette.Fills[1]
    "internet" -> Icons.Outlined.Wifi to Palette.Fills[2]
    "electricity" -> Icons.Outlined.Bolt to Palette.Fills[5]
    "gas" -> Icons.Outlined.LocalFireDepartment to Palette.Fills[0]
    "water" -> Icons.Outlined.WaterDrop to Palette.Fills[2]
    "phone" -> Icons.Outlined.Phone to Palette.Fills[1]
    "insurer" -> Icons.Outlined.Shield to Palette.Fills[3]
    else -> Icons.Outlined.MoreHoriz to Palette.Fills[5]
}

/** Where what was filled in came from, said under the fields. */
private sealed class FilledFrom {
    data object Search : FilledFrom()
    data class Contact(val name: String) : FilledFrom()
}

/**
 * Adding someone who helps (iOS `AddSheet`, the helper's pages): What do they do? as tiles three across with their
 * symbol on a pastel, in For the family, For the house, Bills and cover, then Something else; a tap moves on. Then
 * the question by kind ("Which vet?", "Who's your internet with?"): those already here doing this job first, Find a
 * business, a contact, or a name typed (Next grey until one is). Then who for: faces of those who live here and the
 * animals with a tick, and The whole household, which stands alone (Skip while nobody is chosen). The helper, what was
 * said and who it looks after are one change; the note says "Added Paws & Claws" with Undo.
 *
 * [saveUses] false (Someone new, from Who looks after what) asks only who they are: "Provider role" comes after.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AddHelperWizard(
    exit: AddDraftSession,
    model: HomeModel,
    lists: HomeListsData,
    initialJob: String? = null,
    initialSubject: String? = null,
    initialName: String = "",
    initialFocus: String? = null,
    saveUses: Boolean = true,
    /** "Or go straight to" from the one search: "search:<words>" opens the business search, "contacts" the picker. */
    straightTo: String? = null,
    onBack: (() -> Unit)?,
    onAdded: (String?) -> Unit,
    onSaved: (SavedAddition) -> Unit = { it.finish(model, onAdded) },
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    val catalog = remember(context) { AssetLists.providers(context) }
    var focus by rememberSaveable(initialFocus) { mutableStateOf(initialFocus) }
    var steps by rememberSaveable {
        mutableStateOf(listOf(when {
            initialJob == "insurer" && initialName.isNotBlank() -> 2
            !initialJob.isNullOrBlank() -> 1
            else -> 0
        }))
    }
    val step = steps.last()
    fun visit(next: Int) { steps = steps.visitStep(next) }
    fun back() { if (steps.size > 1) steps = steps.dropLast(1) }
    var job by rememberSaveable(initialJob) { mutableStateOf(initialJob?.takeIf { it.isNotBlank() } ?: "vet") }
    var existingId by rememberSaveable { mutableStateOf<String?>(null) }
    val existingProvider = lists.providers.firstOrNull { it.id == existingId }
    var name by rememberSaveable(initialName) { mutableStateOf(initialName) }
    /** The name what was brought belongs to: a different name typed lets it go. */
    var broughtFor by rememberSaveable { mutableStateOf<String?>(null) }
    var filledFrom by remember { mutableStateOf<FilledFrom?>(null) }
    var phone by rememberSaveable { mutableStateOf("") }
    var email by rememberSaveable { mutableStateOf("") }
    var address by rememberSaveable { mutableStateOf("") }
    var website by rememberSaveable { mutableStateOf("") }
    var accountNumber by remember { mutableStateOf("") }
    var forWholeHousehold by rememberSaveable { mutableStateOf(false) }
    var selectedEntityIds by rememberSaveable(initialSubject) { mutableStateOf(setOfNotNull(initialSubject)) }
    var showFindBusiness by remember { mutableStateOf(false) }
    var findQuery by remember { mutableStateOf<String?>(null) }
    var saving by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    fun changeFocus(id: String?) {
        if (focus == id) return
        if (existingProvider != null) {
            existingId = null
            name = ""
        }
        focus = id
        if (job == "insurer") {
            selectedEntityIds = emptySet()
            forWholeHousehold = false
            accountNumber = ""
        }
    }

    fun letGoOfBrought() {
        accountNumber = ""
        phone = ""
        email = ""
        address = ""
        website = ""
        broughtFor = null
        filledFrom = null
    }

    val contactPicker = rememberLauncherForActivityResult(ActivityResultContracts.PickContact()) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        val picked = readPickedContact(context, uri)
        existingId = null
        accountNumber = ""
        if (!picked.displayName.isNullOrBlank()) name = picked.displayName
        phone = picked.phone.orEmpty()
        email = picked.email.orEmpty()
        address = picked.address.orEmpty()
        website = picked.website.orEmpty()
        broughtFor = name.trim()
        filledFrom = picked.displayName?.let { FilledFrom.Contact(it) }
        visit(maxOf(step, 1))
    }

    fun choose(does: String) {
        if (does != job) {
            existingId = null
            forWholeHousehold = false
            selectedEntityIds = emptySet()
            focus = null
            accountNumber = ""
        }
        job = does
        visit(1)
    }

    val currentFocus = if (existingId == null) focus else existingProvider?.takeIf { it.kind == job }?.providerFocus?.id
    val links = ProviderLinks(job, currentFocus, lists, existingProvider, forWholeHousehold, selectedEntityIds)
    val targets = links.targets
    val profiles = catalog.profiles[job].orEmpty()
    val quickSave = existingId == null && profiles.isNotEmpty() && name.isNotBlank()
    val nobodyChosen = links.pending.isEmpty()
    val effectiveName = name.trim()
    val candidate = remember(job, effectiveName, lists, existingId, focus) {
        if (existingId != null) null else AddDuplicates.provider(job, effectiveName, focus, lists.providers)
    }
    var addAnother by remember(candidate?.id, job, focus) { mutableStateOf(false) }
    val duplicate = candidate.takeUnless { addAnother }

    // Straight from the one search: the business search, or a contact, as soon as the step shows.
    androidx.compose.runtime.LaunchedEffect(straightTo) {
        when {
            straightTo == null -> Unit
            straightTo.startsWith("search:") -> {
                findQuery = straightTo.removePrefix("search:")
                showFindBusiness = true
            }
            straightTo == "contacts" -> contactPicker.launch(null)
        }
    }

    fun saveHelper() {
        val chosenExisting = existingProvider
        if (existingId != null && chosenExisting == null) return
        if (chosenExisting == null && effectiveName.isEmpty()) return
        if (saving || duplicate != null) return
        saving = true
        error = null
        scope.launch {
            try {
                val entityTargets = links.pending
                if (chosenExisting != null) {
                    // One already here takes on more: nothing to do until someone is chosen.
                    if (entityTargets.isEmpty()) return@launch
                    val receipt = exit.deliver(model, HomeEdits.linkAll(chosenExisting.id, entityTargets, job))
                    onAdded(null)
                    showAdded(model, receipt.entry, "Linked " + chosenExisting.name)
                    return@launch
                }
                val proposal = HouseholdAddition.provider(
                    effectiveName, job, phone, email, address, website, accountNumber,
                    focus, if (saveUses) entityTargets else emptyList(),
                )
                onSaved(exit.save(model, proposal))
            } catch (e: CoreRefusal) {
                error = homeFailure(e)
            } catch (e: Exception) {
                error = "That didn't work. Try again."
            } finally {
                saving = false
            }
        }
    }

    exit.Watch(saving, focus, job, existingId, name, phone, email, address, website, accountNumber,
        forWholeHousehold, selectedEntityIds)
    val earlySave = step == 2 && !quickSave && existingId == null && effectiveName.isNotEmpty()
    BackHandler(enabled = steps.size > 1) { if (!saving) back() }

    WizardSheetFrame(
        title = if (step > 0) HelperKinds.label(job) else "Someone who helps",
        scrollKey = step,
        onBack = if (steps.size > 1) ({ if (!saving) back() }) else onBack,
        onClose = onDismiss,
        actionLabel = if (earlySave) "Save now" else null,
        onAction = if (earlySave) ::saveHelper else null,
        actionEnabled = !saving && duplicate == null,
    ) {
        if (step != 1) Row(
            modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (step == 0) {
                DashedRing(60.dp)
            } else {
                val (icon, fill) = helperSymbol(job)
                Box(Modifier.size(60.dp).clip(CircleShape).background(fill), contentAlignment = Alignment.Center) {
                    Icon(icon, contentDescription = null, tint = Palette.FixedInk, modifier = Modifier.size(28.dp))
                }
            }
            val shown = existingProvider?.name ?: effectiveName
            Text(
                text = shown.ifBlank { "Paws & Claws" },
                style = Look.title.copy(color = if (shown.isBlank()) Palette.Ink3 else Palette.Ink),
                maxLines = 3,
            )
        }
        if (step > 2) {
            AnswerChips(
                buildList {
                    add(HelperKinds.label(job) to { visit(0) })
                    (existingProvider?.name ?: name.trim().takeIf { it.isNotEmpty() })?.let { n -> add(n to { visit(1) }) }
                    if (step > 2 || forWholeHousehold || selectedEntityIds.isNotEmpty()) {
                        val whom = if (forWholeHousehold) "The whole household" else HomeWords.list(targets.filter { it.id in selectedEntityIds }.map { it.linkName })
                        if (whom.isNotEmpty()) add(whom to { visit(2) })
                    }
                },
            )
        }
        when (step) {
            0 -> Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Text("What do they do?", style = Look.lead)
                HelperKinds.GROUPS.forEach { (heading, kinds) ->
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(heading, style = Look.heading.copy(color = Palette.Ink2))
                        kinds.chunked(3).forEach { row ->
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                row.forEach { does -> HelperTile(does, chosen = job == does && step > 0, modifier = Modifier.weight(1f)) { choose(does) } }
                                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
                            }
                        }
                    }
                }
                QuestionChoiceCapsule(label = "Something else", onClick = { choose("other") })
            }
            1 -> Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(links.question, style = Look.lead)
                val query = name.trim()
                val nameReady = query.isNotEmpty()
                val nameEntry: @Composable () -> Unit = {
                    OutlinedTextField(
                        value = name,
                        onValueChange = {
                            existingId = null
                            if (name != it) accountNumber = ""
                            name = it
                            // What a business search or a contact brought belongs to its name.
                            if (broughtFor != null && it.trim() != broughtFor) letGoOfBrought()
                        },
                        placeholder = { Text(if (job == "insurer") "Find or enter a company" else HelperKinds.namePlaceholder(job)) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words),
                        colors = wizardFieldColors(),
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (profiles.isEmpty() || nameReady) {
                        PrimarySunButton(
                            text = "Next",
                            enabled = nameReady && !saving,
                            onClick = { visit(if (!saveUses) 3 else 2) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
                val already = HelperKinds.saved(job, focus, query, lists)
                if (already.isNotEmpty()) {
                    Text("Saved in Household", style = Look.heading.copy(color = Palette.Ink2))
                    Surface(shape = RoundedCornerShape(20.dp), color = Palette.White, modifier = Modifier.fillMaxWidth()) {
                        Column {
                            already.forEach { prov ->
                                val open = saveUses && HelperKinds.opensCompany(prov, job, focus)
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = 56.dp)
                                        .clickable {
                                            if (open || !saveUses) {
                                                onAdded(prov.id)
                                                return@clickable
                                            }
                                            existingId = prov.id
                                            letGoOfBrought()
                                            if (job == "insurer") {
                                                forWholeHousehold = false
                                                selectedEntityIds = emptySet()
                                            }
                                            visit(2)
                                        }
                                        .padding(horizontal = 14.dp, vertical = 8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    Box(Modifier.clearAndSetSemantics { }) { HomeEntityAvatar(entity = prov, size = 36.dp) }
                                    Column(Modifier.weight(1f)) {
                                        Text(prov.name, style = Look.item)
                                        val detail = if (open) "Open to add insurance type" else HomeLines.line(prov)
                                        detail?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
                                    }
                                }
                            }
                        }
                    }
                    Text(HelperKinds.newProvider(job), style = Look.heading.copy(color = Palette.Ink2))
                }
                if (profiles.isNotEmpty()) {
                    ProviderPicker(job, profiles, focus, ::changeFocus)
                    nameEntry()
                }
                val names = if (job == "insurer") catalog.suggestions(focus, query) else emptyList()
                if (names.isNotEmpty()) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        names.forEach { company ->
                            QuestionChoiceCapsule(label = company, chosen = name == company, onClick = {
                                if (company != name) letGoOfBrought()
                                existingId = null
                                name = company
                                visit(if (saveUses) 2 else 3)
                            })
                        }
                    }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    QuietOutlineButton(text = "Find a business", onClick = { showFindBusiness = true }, modifier = Modifier.weight(1f))
                    QuietOutlineButton(text = "From Contacts", onClick = { contactPicker.launch(null) }, modifier = Modifier.weight(1f))
                }
                if (profiles.isEmpty()) {
                    Text("Type a name", style = Look.heading.copy(color = Palette.Ink2))
                    nameEntry()
                }
                error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                if (profiles.isEmpty() && !nameReady) Text("Type a name to go on.", style = Look.small.copy(color = Palette.Ink2))
            }
            2 -> Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                val question = when {
                    existingId != null && existingProvider == null -> "This provider is no longer available. Go back to choose another."
                    job in listOf("vet", "groomer") && lists.animals.isEmpty() ->
                        if (existingId != null) "Add a pet in Household to link this practice." else "Save the practice now and link a pet later."
                    existingId != null && targets.isEmpty() && !links.offersHousehold -> "No one else to link yet."
                    currentFocus == "home_insurance" || currentFocus == "renters_insurance" -> "Does this cover your household?"
                    currentFocus == "car_insurance" && targets.isEmpty() -> "Add a car or motorcycle in Household to link this policy."
                    currentFocus == "pet_insurance" && targets.isEmpty() -> "Add a pet in Household to link this policy."
                    else -> HelperKinds.forQuestion(job)
                }
                Text(question, style = Look.lead)
                if (links.linked.isNotEmpty()) Text("Already linked to " + links.linked, style = Look.body.copy(color = Palette.Ink2))
                if (links.summary.isNotEmpty()) Text(links.summary, style = Look.item)
                if (quickSave) {
                    ProviderPicker(job, profiles, focus, ::changeFocus)
                    if (nobodyChosen) {
                        Text(if (job == "insurer") "Save now and add who’s covered later." else "You can choose patients later.", style = Look.body.copy(color = Palette.Ink2))
                    }
                    TextButton(onClick = { visit(3) }) {
                        Text(if (job == "insurer") "Add policy or contact details" else "Add contact details")
                    }
                }
                Surface(shape = RoundedCornerShape(20.dp), color = Palette.White, modifier = Modifier.fillMaxWidth()) {
                    Column {
                        if (links.offersHousehold) WhoForRow(
                            picture = { org.homefellow.app.design.HouseholdPicture(size = 36.dp) },
                            name = "The whole household",
                            ticked = forWholeHousehold,
                            onClick = {
                                // The whole household stands alone.
                                forWholeHousehold = !forWholeHousehold
                                if (forWholeHousehold) selectedEntityIds = emptySet()
                            },
                        )
                        targets.forEach { e ->
                            val ticked = !forWholeHousehold && e.id in selectedEntityIds
                            WhoForRow(
                                picture = { HomeEntityAvatar(entity = e, size = 36.dp) },
                                name = e.linkName,
                                ticked = ticked,
                                onClick = {
                                    // Choosing someone ends the household.
                                    forWholeHousehold = false
                                    selectedEntityIds = if (ticked) selectedEntityIds - e.id else selectedEntityIds + e.id
                                },
                            )
                        }
                    }
                }
                error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                val existing = existingProvider
                if (duplicate != null) {
                    AlreadyHereNote(duplicate, onOpen = { onAdded(duplicate.id) }, onAddAnother = { addAnother = true })
                }
                if (!nobodyChosen || existingId != null || quickSave) PrimarySunButton(
                    text = when {
                        saving -> "Saving…"
                        existingId != null -> "Link provider"
                        quickSave && job == "insurer" && nobodyChosen && focus == null -> "Save company only"
                        quickSave -> "Save"
                        else -> "Next"
                    },
                    enabled = !saving && (existingId == null || existing != null) && (if (quickSave) duplicate == null else !nobodyChosen),
                    onClick = { if (existing != null || quickSave) saveHelper() else visit(3) },
                    modifier = Modifier.fillMaxWidth(),
                )
                // Skip while nobody is chosen (never for one already here: it would add nothing).
                if (nobodyChosen && existingId == null && !quickSave) {
                    TextButton(onClick = { visit(3) }, enabled = !saving, modifier = Modifier.fillMaxWidth()) {
                        Text("Skip", style = Look.item.copy(color = Palette.Ink2))
                    }
                }
            }
            else -> Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                // How to reach them, last, after who they look after (iOS's review step).
                Text("How to reach them", style = Look.lead)
                HelperField("Name", name, KeyboardType.Text) {
                    name = it
                    if (broughtFor != null && it.trim() != broughtFor) letGoOfBrought()
                }
                HelperField("Phone", phone, KeyboardType.Phone) { phone = it }
                HelperField("Address", address, KeyboardType.Text) { address = it }
                HelperField("Website", website, KeyboardType.Uri) { website = it }
                HelperField("Email", email, KeyboardType.Email) { email = it }
                HelperField(if (job == "insurer") "Policy or member number" else "Account", accountNumber, KeyboardType.Ascii) { accountNumber = it }
                filledFrom?.let {
                    Text(
                        when (it) {
                            FilledFrom.Search -> "Filled in from OpenStreetMap."
                            is FilledFrom.Contact -> "Filled in from ${it.name} in Contacts."
                        },
                        style = Look.small.copy(color = Palette.Ink2),
                    )
                }
                error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                duplicate?.let { dup -> AlreadyHereNote(dup, onOpen = { onAdded(dup.id) }, onAddAnother = { addAnother = true }) }
                if (duplicate == null) {
                    PrimarySunButton(
                        text = if (saving) "Saving…" else HelperKinds.addButton(name, job),
                        enabled = !saving && effectiveName.isNotEmpty(),
                        onClick = ::saveHelper,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }
        Spacer(Modifier.height(6.dp))
    }

    if (showFindBusiness) {
        FindBusinessSheet(
            initialQuery = findQuery ?: HelperKinds.label(job).lowercase().takeIf { job != "other" } ?: "",
            onPicked = { picked ->
                existingId = null
                accountNumber = ""
                name = picked.name
                phone = picked.phone.orEmpty()
                address = picked.address.orEmpty()
                website = picked.website.orEmpty()
                email = ""
                broughtFor = picked.name.trim()
                filledFrom = FilledFrom.Search
                showFindBusiness = false
                visit(maxOf(step, 1))
            },
            onDismiss = { showFindBusiness = false },
        )
    }
}

@Composable
private fun HelperTile(does: String, chosen: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val (icon, fill) = helperSymbol(does)
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(16.dp))
            .background(Palette.White)
            .border(if (chosen) 2.dp else 0.dp, if (chosen) Palette.Ink else Color.Transparent, RoundedCornerShape(16.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 12.dp, horizontal = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(Modifier.size(40.dp).clip(CircleShape).background(fill), contentAlignment = Alignment.Center) {
            Icon(icon, contentDescription = null, tint = Palette.FixedInk, modifier = Modifier.size(20.dp))
        }
        Text(HelperKinds.label(does), style = Look.small.copy(color = Palette.Ink), textAlign = TextAlign.Center, maxLines = 2)
    }
}

@Composable
private fun HelperField(label: String, value: String, keyboard: KeyboardType, onChange: (String) -> Unit) {
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        label = { Text(label) },
        singleLine = label != "Address",
        keyboardOptions = KeyboardOptions(
            keyboardType = keyboard,
            capitalization = if (label == "Address") KeyboardCapitalization.Words else KeyboardCapitalization.None,
        ),
        colors = wizardFieldColors(),
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun WhoForRow(picture: @Composable () -> Unit, name: String, ticked: Boolean, onClick: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget + 8.dp).toggleable(value = ticked, role = androidx.compose.ui.semantics.Role.Checkbox) { onClick() }.padding(horizontal = 14.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.clearAndSetSemantics { }) { picture() }
        Text(name, style = Look.item, modifier = Modifier.weight(1f))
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

@Composable
private fun ProviderPicker(job: String, choices: List<String>, focus: String?, onChange: (String?) -> Unit) {
    var expanded by remember { mutableStateOf(false) }
    val title = if (job == "insurer") "Insurance type" else "Specialty"
    Box {
        QuietOutlineButton(
            text = "$title · " + (focus?.let(HelperKinds::focusLabel) ?: "Not sure yet"),
            modifier = Modifier.fillMaxWidth(),
            onClick = { expanded = true },
        )
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            (listOf(null) + choices).forEach { key ->
                DropdownMenuItem(
                    text = { Text(key?.let(HelperKinds::focusLabel) ?: "Not sure yet") },
                    trailingIcon = { if (focus == key) Icon(Icons.Filled.Check, contentDescription = "Selected") },
                    onClick = { expanded = false; onChange(key) },
                )
            }
        }
    }
}
