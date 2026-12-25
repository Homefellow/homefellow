package org.homefellow.app.home

import androidx.compose.ui.text.font.FontWeight
import android.content.Context
import android.net.Uri
import android.provider.ContactsContract
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.ui.graphics.graphicsLayer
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.DirectionsCar
import androidx.compose.material.icons.outlined.HomeRepairService
import androidx.compose.material.icons.outlined.Kitchen
import androidx.compose.material.icons.outlined.PersonAdd
import androidx.compose.material.icons.outlined.Pets
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.ConfirmAlertDialog
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton

/** Entry route for the guided Add to Home wizard. */
enum class AddWizardStart {
    Chooser,
    Person,
    Pet,
    Vehicle,
    Appliance,
    AirFilter,
    Helper,
}

/** A shortcut starts at one screen. Returning to an open picker never duplicates it. */
internal fun <T> List<T>.visitStep(next: T): List<T> {
    val index = indexOf(next)
    return if (index < 0) this + next else take(index + 1)
}

/** Contact data safely read from `ActivityResultContracts.PickContact` with zero extra permissions. */
internal data class PickedContactInfo(
    val displayName: String? = null,
    val phone: String? = null,
    val email: String? = null,
    val address: String? = null,
    val website: String? = null,
)

/**
 * Reads display name, phone, email, postal address, and website from a contact URI returned by
 * `ActivityResultContracts.PickContact()`. Queries the granted contact URI and its `/data`
 * sub-directory (which inherits the temporary URI read grant on Android without requiring
 * `READ_CONTACTS`). Fails safely to partial/empty info on any OEM restriction.
 */
internal fun readPickedContact(context: Context, contactUri: Uri): PickedContactInfo {
    val resolver = context.contentResolver
    var name: String? = null
    var phone: String? = null
    var email: String? = null
    var address: String? = null
    var website: String? = null

    runCatching {
        resolver.query(
            contactUri,
            arrayOf(ContactsContract.Contacts.DISPLAY_NAME_PRIMARY),
            null,
            null,
            null,
        )?.use { cursor ->
            if (cursor.moveToFirst()) {
                val idx = cursor.getColumnIndex(ContactsContract.Contacts.DISPLAY_NAME_PRIMARY)
                if (idx >= 0) name = cursor.getString(idx)?.trim()?.takeIf { it.isNotEmpty() }
            }
        }
    }

    runCatching {
        val dataUri = Uri.withAppendedPath(contactUri, ContactsContract.Contacts.Data.CONTENT_DIRECTORY)
        resolver.query(
            dataUri,
            arrayOf(
                ContactsContract.Data.MIMETYPE,
                ContactsContract.Data.DATA1,
            ),
            null,
            null,
            null,
        )?.use { cursor ->
            val mimeIdx = cursor.getColumnIndex(ContactsContract.Data.MIMETYPE)
            val dataIdx = cursor.getColumnIndex(ContactsContract.Data.DATA1)
            while (cursor.moveToNext()) {
                if (mimeIdx < 0 || dataIdx < 0) continue
                val mime = cursor.getString(mimeIdx)
                val value = cursor.getString(dataIdx)?.trim()?.takeIf { it.isNotEmpty() } ?: continue
                when (mime) {
                    ContactsContract.CommonDataKinds.Phone.CONTENT_ITEM_TYPE -> if (phone == null) phone = value
                    ContactsContract.CommonDataKinds.Email.CONTENT_ITEM_TYPE -> if (email == null) email = value
                    ContactsContract.CommonDataKinds.StructuredPostal.CONTENT_ITEM_TYPE -> if (address == null) address = value.replace("\n", ", ")
                    ContactsContract.CommonDataKinds.Website.CONTENT_ITEM_TYPE -> if (website == null) website = value
                    ContactsContract.CommonDataKinds.StructuredName.CONTENT_ITEM_TYPE -> if (name == null) name = value
                }
            }
        }
    }

    return PickedContactInfo(
        displayName = name,
        phone = phone,
        email = email,
        address = address,
        website = website,
    )
}

@Composable
internal fun wizardFieldColors() = org.homefellow.app.design.fieldColors()

/** Shared Material 3 DatePickerDialog returning an ISO `"YYYY-MM-DD"` date. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun HomeDatePickerDialog(
    initialIso: String?,
    onSelectIso: (String) -> Unit,
    onDismiss: () -> Unit,
    /** The last day that can be picked (today for when something left; a year ahead for a note). */
    lastDay: LocalDate? = null,
) {
    val initialMillis = remember(initialIso) {
        val parsed = initialIso?.take(10)?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
            ?: LocalDate.now()
        parsed.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()
    }
    val lastMillis = lastDay?.atStartOfDay(ZoneOffset.UTC)?.toInstant()?.toEpochMilli()
    val pickerState = rememberDatePickerState(
        initialSelectedDateMillis = initialMillis,
        selectableDates = object : androidx.compose.material3.SelectableDates {
            override fun isSelectableDate(utcTimeMillis: Long): Boolean = lastMillis == null || utcTimeMillis <= lastMillis
            override fun isSelectableYear(year: Int): Boolean = lastDay == null || year <= lastDay.year
        },
    )
    DatePickerDialog(
        onDismissRequest = onDismiss,
        confirmButton = {
            TextButton(
                onClick = {
                    val millis = pickerState.selectedDateMillis
                    if (millis != null) {
                        val date = Instant.ofEpochMilli(millis).atZone(ZoneOffset.UTC).toLocalDate()
                        onSelectIso(date.toString())
                    }
                    onDismiss()
                },
            ) {
                Text("Done", style = Look.heading.copy(color = Palette.Accent))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Cancel", style = Look.heading.copy(color = Palette.Ink2))
            }
        },
    ) {
        DatePicker(state = pickerState)
    }
}

/** Compare the answers with the opening preset. Picker navigation never marks a draft as changed. */
internal class AddDraftSession {
    // Retry the same logical add or link even when its first reply never reached the UI.
    val delivery = AdditionDelivery()
    val saveToken get() = delivery.token
    private var changed = false
    private var saving = false
    private var pending by mutableStateOf<(() -> Unit)?>(null)

    @Composable
    fun Watch(saving: Boolean, vararg answers: Any?) {
        val original = remember { answers }
        androidx.compose.runtime.SideEffect { update(saving, !original.contentEquals(answers)) }
    }

    fun update(saving: Boolean, changed: Boolean) {
        this.saving = saving
        this.changed = changed
    }

    fun keepEditing() { pending = null }

    fun discard() {
        val leave = pending ?: return
        pending = null
        if (!saving) leave()
    }

    fun request(leave: () -> Unit) {
        if (saving) return
        if (changed) pending = leave else leave()
    }

    @Composable
    fun Confirmation() {
        if (pending == null) return
        ConfirmAlertDialog(
            title = "Discard changes?",
            message = "",
            confirmLabel = "Discard",
            dismissLabel = "Keep editing",
            destructive = true,
            onConfirm = ::discard,
            onDismiss = ::keepEditing,
        )
    }
}

/**
 * Multi-step guided "Add to Home" sheet replacing the flat 3-field form.
 * Supports jumping straight into Person, Pet, Vehicle, Appliance, or Helper flows,
 * or opening on the calm kind chooser.
 */
@Composable
internal fun AddToHomeWizardSheet(
    model: HomeModel,
    revision: Long,
    lists: HomeListsData,
    today: LocalDate,
    start: AddWizardStart = AddWizardStart.Chooser,
    shortcut: AddSearchAction? = null,
    subject: String? = null,
    onAdded: (String?) -> Unit,
    onSaved: (SavedAddition) -> Unit = { it.finish(model, onAdded) },
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    var mode by rememberSaveable(start) { mutableStateOf(start) }
    var searchQuery by rememberSaveable(start) { mutableStateOf("") }
    var retry by remember { mutableIntStateOf(0) }
    val saved = savedLookup(model, if (mode == AddWizardStart.Chooser) searchQuery.trim() else "", revision, retry, limit = 5)

    // Pre-filled seeds from universal AddSearch results
    var seedVehicleKind by rememberSaveable { mutableStateOf((shortcut as? AddSearchAction.Vehicle)?.kind) }
    var seedVehicleMake by rememberSaveable { mutableStateOf((shortcut as? AddSearchAction.Vehicle)?.make) }
    var seedVehicleModel by rememberSaveable { mutableStateOf((shortcut as? AddSearchAction.Vehicle)?.model) }
    var seedApplianceKind by rememberSaveable { mutableStateOf((shortcut as? AddSearchAction.Appliance)?.kind) }
    var seedApplianceName by rememberSaveable { mutableStateOf((shortcut as? AddSearchAction.Appliance)?.name.orEmpty()) }
    var seedApplianceBrand by rememberSaveable { mutableStateOf((shortcut as? AddSearchAction.Appliance)?.brand) }
    var seedHelperJob by rememberSaveable { mutableStateOf((shortcut as? AddSearchAction.Helper)?.job) }
    var seedHelperFocus by rememberSaveable { mutableStateOf((shortcut as? AddSearchAction.Helper)?.focus) }
    var seedHelperName by rememberSaveable { mutableStateOf((shortcut as? AddSearchAction.Helper)?.company.orEmpty()) }
    var seedPetKind by rememberSaveable { mutableStateOf((shortcut as? AddSearchAction.PetOf)?.kind) }
    var seedStraight by rememberSaveable { mutableStateOf<String?>(null) }
    val searchResults = remember(searchQuery, saved, lists) {
        if (saved?.isSuccess != true) emptyList() else AddSearchEngine.search(
            query = searchQuery,
            existingHits = saved.getOrThrow(),
            localEntities = lists.allActive,
            context = context,
        )
    }

    fun clearSeeds() {
        seedVehicleKind = null
        seedVehicleMake = null
        seedVehicleModel = null
        seedApplianceKind = null
        seedApplianceBrand = null
        seedApplianceName = ""
        seedHelperJob = null
        seedHelperName = ""
        seedHelperFocus = null
        seedPetKind = null
        seedStraight = null
    }

    if (mode == AddWizardStart.AirFilter) {
        AirFilterSheet(model, lists, today,
            addUnit = { kind -> clearSeeds(); seedApplianceKind = kind; mode = AddWizardStart.Appliance },
            back = if (start == AddWizardStart.Chooser) ({ mode = start }) else null,
            onSaved = { onAdded(null) }, onDismiss = onDismiss)
        return
    }

    val exit = remember(mode) { AddDraftSession() }
    val close = { exit.request(onDismiss) }
    val back: (() -> Unit)? = if (start == AddWizardStart.Chooser && mode != start) {
        { exit.request { mode = start } }
    } else null
    ModalSheetOverlay(onDismiss = close) {
        exit.Confirmation()
        // Leaving the wizard destroys its answers. Back within it only pops the last step.
        androidx.activity.compose.BackHandler(back != null) { back?.invoke() }
        when (mode) {
            AddWizardStart.AirFilter -> Unit // Uses the existing detail sheet above.
            AddWizardStart.Chooser -> {
                WizardSheetFrame(
                    title = "Add",
                    onBack = null,
                    onClose = onDismiss,
                ) {
                    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        OutlinedTextField(
                            value = searchQuery,
                            onValueChange = { searchQuery = it },
                            placeholder = { Text("Add a vet, a car, the fridge…") },
                            leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null, tint = Palette.Ink2) },
                            trailingIcon = if (searchQuery.isNotEmpty()) {
                                {
                                    IconButton(onClick = { searchQuery = "" }) {
                                        Icon(Icons.Filled.Close, contentDescription = "Clear", tint = Palette.Ink2)
                                    }
                                }
                            } else null,
                            singleLine = true,
                            colors = wizardFieldColors(),
                            shape = RoundedCornerShape(12.dp),
                            modifier = Modifier.fillMaxWidth(),
                        )

                        if (searchQuery.trim().isNotEmpty()) {
                            if (saved == null) {
                                Text("Searching Household…", style = Look.body)
                            } else if (saved.isFailure) {
                                TextButton(onClick = { retry++ }) {
                                    Text("Couldn’t search saved items. Try again")
                                }
                            } else if (searchResults.isNotEmpty()) {
                                Surface(
                                    shape = RoundedCornerShape(24.dp),
                                    color = Palette.White,
                                    modifier = Modifier.fillMaxWidth(),
                                ) {
                                    Column {
                                        searchResults.forEachIndexed { idx, res ->
                                            if (idx == 0 || res.isExisting != searchResults[idx - 1].isExisting) {
                                                Text(
                                                    if (res.isExisting) "Saved" else "Add new",
                                                    style = Look.small,
                                                    modifier = Modifier.padding(start = 14.dp, top = 10.dp).semantics { heading() },
                                                )
                                            }
                                            Row(
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .heightIn(min = 56.dp)
                                                    .clickable {
                                                        clearSeeds()
                                                        when (val act = res.action) {
                                                            is AddSearchAction.OpenExisting -> onAdded(act.entityId)
                                                            is AddSearchAction.Helper -> {
                                                                seedHelperJob = act.job
                                                                seedHelperFocus = act.focus
                                                                seedHelperName = act.company.orEmpty()
                                                                mode = AddWizardStart.Helper
                                                            }
                                                            is AddSearchAction.Vehicle -> {
                                                                seedVehicleKind = act.kind
                                                                seedVehicleMake = act.make
                                                                seedVehicleModel = act.model
                                                                mode = AddWizardStart.Vehicle
                                                            }
                                                            is AddSearchAction.Appliance -> {
                                                                seedApplianceKind = act.kind
                                                                seedApplianceBrand = act.brand
                                                                seedApplianceName = act.name.orEmpty()
                                                                mode = AddWizardStart.Appliance
                                                            }
                                                            AddSearchAction.AirFilter -> mode = AddWizardStart.AirFilter
                                                            AddSearchAction.Pet -> mode = AddWizardStart.Pet
                                                            is AddSearchAction.PetOf -> {
                                                                seedPetKind = act.kind
                                                                mode = AddWizardStart.Pet
                                                            }
                                                            AddSearchAction.Person -> mode = AddWizardStart.Person
                                                        }
                                                    }
                                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                                            ) {
                                                Column(Modifier.weight(1f)) {
                                                    Text(res.title, style = Look.item)
                                                    Text(
                                                        text = res.detail,
                                                        style = Look.small.copy(
                                                            color = if (res.isExisting) Palette.Accent else Palette.Ink2,
                                                        ),
                                                    )
                                                }
                                                Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(18.dp))
                                            }
                                            if (idx < searchResults.lastIndex) {
                                                HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 14.dp))
                                            }
                                        }
                                    }
                                }
                            }
                            if (saved?.isSuccess == true && searchResults.all { it.isExisting }) {
                                Text("Add new", style = Look.small)
                                org.homefellow.app.design.QuietOutlineButton(
                                    text = "Add “${searchQuery.trim()}” at home",
                                    onClick = {
                                        clearSeeds()
                                        seedApplianceKind = "other"
                                        seedApplianceName = searchQuery.trim()
                                        mode = AddWizardStart.Appliance
                                    },
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                org.homefellow.app.design.QuietOutlineButton(
                                    text = "Add “${searchQuery.trim().replaceFirstChar { it.uppercase() }}” as someone who helps",
                                    onClick = {
                                        clearSeeds()
                                        seedHelperJob = "other"
                                        seedHelperName = searchQuery.trim().replaceFirstChar { it.uppercase() }
                                        mode = AddWizardStart.Helper
                                    },
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                        }

                        AddSearchEngine.helperFound(searchResults)?.let { does ->
                            Text("Or go straight to", style = Look.heading.copy(color = Palette.Ink2))
                            org.homefellow.app.design.QuietOutlineButton(
                                text = "Search OpenStreetMap for “${searchQuery.trim()}”",
                                onClick = {
                                    clearSeeds()
                                    seedHelperJob = does
                                    seedStraight = "search:" + searchQuery.trim()
                                    mode = AddWizardStart.Helper
                                },
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Text("Your words go to OpenStreetMap.", style = Look.small.copy(color = Palette.Ink2))
                            org.homefellow.app.design.QuietOutlineButton(
                                text = "Choose one from Contacts",
                                onClick = {
                                    clearSeeds()
                                    seedHelperJob = does
                                    seedStraight = "contacts"
                                    mode = AddWizardStart.Helper
                                },
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }

                        if (searchQuery.trim().isEmpty()) {
                            Surface(
                                shape = RoundedCornerShape(24.dp),
                                color = Palette.White,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column {
                                    ChooserRow(
                                        icon = Icons.Outlined.HomeRepairService,
                                        tintFill = Palette.Fills[3],
                                        title = "Someone who helps",
                                        subtitle = "A vet, a plumber, the internet",
                                        onClick = { clearSeeds(); mode = AddWizardStart.Helper },
                                    )
                                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 66.dp))
                                    ChooserRow(
                                        icon = Icons.Outlined.DirectionsCar,
                                        tintFill = Palette.Fills[5],
                                        title = "A car or bike",
                                        subtitle = "Or a boat, a trailer",
                                        onClick = { clearSeeds(); mode = AddWizardStart.Vehicle },
                                    )
                                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 66.dp))
                                    ChooserRow(
                                        icon = Icons.Outlined.Kitchen,
                                        tintFill = Palette.Fills[2],
                                        title = "Something at home",
                                        subtitle = "The furnace, the fridge, smoke alarms",
                                        onClick = { clearSeeds(); mode = AddWizardStart.Appliance },
                                    )
                                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 66.dp))
                                    ChooserRow(
                                        icon = Icons.Outlined.Pets,
                                        tintFill = Palette.Fills[1],
                                        title = "A pet",
                                        subtitle = "",
                                        onClick = { clearSeeds(); mode = AddWizardStart.Pet },
                                    )
                                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 66.dp))
                                    ChooserRow(
                                        icon = Icons.Outlined.PersonAdd,
                                        tintFill = Palette.Fills[0],
                                        title = "Someone",
                                        subtitle = "In the family, at home or not",
                                        onClick = { clearSeeds(); mode = AddWizardStart.Person },
                                    )
                                }
                            }
                        }
                        Spacer(Modifier.height(6.dp))
                    }
                }
            }
            AddWizardStart.Person -> AddSomeoneForm(
                model = model,
                today = today,
                type = HomeEntityType.Person,
                exit = exit,
                onBack = back,
                onAdded = onAdded,
                onSaved = onSaved,
                onDismiss = close,
            )
            AddWizardStart.Pet -> AddSomeoneForm(
                model = model,
                today = today,
                type = HomeEntityType.Animal,
                initialKind = seedPetKind,
                exit = exit,
                onBack = back,
                onAdded = onAdded,
                onSaved = onSaved,
                onDismiss = close,
            )
            AddWizardStart.Vehicle -> AddVehicleWizard(
                model = model,
                today = today,
                initialKind = seedVehicleKind,
                initialMake = seedVehicleMake,
                initialModel = seedVehicleModel,
                lists = lists,
                exit = exit,
                onBack = back,
                onAdded = onAdded,
                onSaved = onSaved,
                onDismiss = close,
            )
            AddWizardStart.Appliance -> AddApplianceWizard(
                model = model,
                today = today,
                initialKind = seedApplianceKind,
                initialBrand = seedApplianceBrand,
                initialName = seedApplianceName,
                lists = lists,
                exit = exit,
                onBack = back,
                onAdded = onAdded,
                onSaved = onSaved,
                onDismiss = close,
            )
            AddWizardStart.Helper -> AddHelperWizard(
                model = model,
                lists = lists,
                initialJob = seedHelperJob,
                initialSubject = subject,
                initialName = seedHelperName,
                initialFocus = seedHelperFocus,
                straightTo = seedStraight,
                exit = exit,
                onBack = back,
                onAdded = onAdded,
                onSaved = onSaved,
                onDismiss = close,
            )
        }
    }
}

@Composable
internal fun WizardSheetFrame(
    title: String,
    stepLabel: String? = null,
    onBack: (() -> Unit)?,
    onClose: () -> Unit,
    actionLabel: String? = null,
    actionEnabled: Boolean = true,
    onAction: (() -> Unit)? = null,
    scrollKey: Any? = null,
    content: @Composable () -> Unit,
) {
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(topStart = org.homefellow.app.design.Space.sheetCorner, topEnd = org.homefellow.app.design.Space.sheetCorner),
        color = Palette.Cream,
    ) {
        androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth()) {
            val measurer = androidx.compose.ui.text.rememberTextMeasurer()
            val density = androidx.compose.ui.platform.LocalDensity.current
            val width = measurer.measure(title, Look.title, softWrap = false, maxLines = 1).size.width
            val cancel = measurer.measure("Cancel", Look.heading, softWrap = false, maxLines = 1).size.width
            val side = cancel + with(density) { 32.dp.roundToPx() }
            val titleInBar = onBack == null && (actionLabel.isNullOrBlank() || onAction == null) &&
                stepLabel.isNullOrBlank() && width + 2 * side <= constraints.maxWidth
            Column {
                Box(Modifier.fillMaxWidth()) {
                    if (titleInBar) {
                        Text(
                            text = title,
                            style = Look.title,
                            maxLines = 1,
                            modifier = Modifier.align(Alignment.Center).semantics { heading() },
                        )
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 56.dp)
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (onBack != null) {
                            IconButton(onClick = onBack) {
                                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", tint = Palette.Ink)
                            }
                        } else {
                            // Cancel where a step's Back will be, as New event's and New to-do's (atab-106; the guide's Add
                            // to home: "its second has Back where Cancel was").
                            TextButton(onClick = onClose) {
                                Text("Cancel", style = Look.heading.copy(color = Palette.Ink))
                            }
                        }
                        Spacer(Modifier.weight(1f))
                        if (!actionLabel.isNullOrBlank() && onAction != null) {
                            PrimarySunButton(text = actionLabel, onClick = onAction, enabled = actionEnabled, compact = true)
                        } else if (onBack != null) {
                            IconButton(onClick = onClose) {
                                Icon(Icons.Filled.Close, contentDescription = "Close", tint = Palette.Ink2)
                            }
                        }
                    }
                }
                if (!titleInBar) Column(Modifier.padding(start = 20.dp, end = 20.dp, top = 4.dp, bottom = 8.dp)) {
                    Text(
                        text = title,
                        style = Look.title,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.semantics { heading() },
                    )
                    if (!stepLabel.isNullOrBlank()) {
                        Text(text = stepLabel, style = Look.small)
                    }
                }
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .verticalScroll(androidx.compose.runtime.key(scrollKey) { rememberScrollState() })
                        .padding(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 16.dp),
                ) {
                    content()
                }
            }
        }
    }
}

@Composable
private fun ChooserRow(
    icon: ImageVector,
    tintFill: Color,
    title: String,
    subtitle: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 64.dp)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(
            modifier = Modifier
                .size(40.dp)
                .clip(CircleShape)
                .background(tintFill),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, tint = Palette.FixedInk, modifier = Modifier.size(20.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(title, style = Look.item)
            if (subtitle.isNotEmpty()) Text(subtitle, style = Look.small)
        }
        Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(20.dp))
    }
}

// ---- Someone, or a pet ----

/**
 * "New person" / "New pet" (iOS `AddToHomeSheet`): the name first (a placeholder by kind), What kind as taps (none
 * chosen; a pet's kind names it "The dog" when no name is typed), Lives here for someone, the picture (the face tray's
 * row), More about folded (birthday and phone; breed and born; and the kind's own details), then Add Biscuit. A name
 * already here says "Dr. Lee is already here." with Open and Add another. After adding, its page opens with "Added".
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AddSomeoneForm(
    exit: AddDraftSession,
    today: LocalDate,
    model: HomeModel,
    type: HomeEntityType,
    initialKind: String? = null,
    onBack: (() -> Unit)?,
    onAdded: (String?) -> Unit,
    onSaved: (SavedAddition) -> Unit,
    onDismiss: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var name by remember { mutableStateOf(HomeAdding.nameFromKind(type, initialKind).orEmpty()) }
    var kind by remember { mutableStateOf(initialKind) }
    var livesHere by remember { mutableStateOf(true) }
    var face by remember { mutableStateOf<String?>(null) }
    var more by remember { mutableStateOf(false) }
    val values = remember { androidx.compose.runtime.mutableStateMapOf<String, String>() }
    var typed by remember { mutableStateOf<List<HomeDetail>>(emptyList()) }
    var already by remember { mutableStateOf<HomeSearchHit?>(null) }
    var addAnother by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val birth = remember(type) {
        HouseholdDate(if (type == HomeEntityType.Person) org.homefellow.app.design.DateWheelMode.YearOptional
            else org.homefellow.app.design.DateWheelMode.DayOptional)
    }
    exit.Watch(saving, name, kind, livesHere, face, values.toMap(), birth.draft)
    val trimmed = name.trim()
    val faces = remember(type, kind) { BundledFaces.own(BundledFaces.load(context), type, kind) }

    LaunchedEffect(trimmed) {
        addAnother = false
        if (trimmed.isEmpty()) {
            already = null
            return@LaunchedEffect
        }
        delay(300L)
        already = lookupRead { HomeAdding.already(model.core().findHome(trimmed, limit = 5)) }.getOrNull()
    }

    LaunchedEffect(kind) {
        // A kind nobody has said offers nothing extra: the extras are for the kind picked.
        val k = kind
        typed = if (k == null || type == HomeEntityType.Person) emptyList() else runCatching {
            model.read(HomeRequests.detailsFor(type, k)).filterNot { it.id in HomeAdding.whenAdding(type) }
        }.getOrDefault(emptyList())
    }

    fun add() {
        if (trimmed.isEmpty() || saving || birth.incomplete) return
        saving = true
        error = null
        scope.launch {
            try {
                val proposal = HouseholdAddition.form(type, trimmed, kind, livesHere, face, typed, values.toMap())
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

    // What a grey Add still needs: on a large screen under the name field it's about; on a phone the waiting sun
    // says it.
    val wide = org.homefellow.app.today.TabletCard.isCard(androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp)
    WizardSheetFrame(title = HomeAdding.title(type), onBack = onBack, onClose = onDismiss) {
        Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
            OutlinedTextField(
                value = name,
                onValueChange = { name = it; error = null },
                placeholder = { Text(HomeAdding.namePlaceholder(type), style = Look.onest(22.sp, FontWeight.Normal, Palette.Ink3)) },
                textStyle = Look.onest(22.sp, FontWeight.Normal, Palette.Ink),
                maxLines = 4,
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words),
                colors = wizardFieldColors(),
                shape = RoundedCornerShape(12.dp),
                supportingText = if (wide && trimmed.isEmpty()) {
                    { Text(HomeAdding.stillNeeded(type), style = Look.small) }
                } else {
                    null
                },
                modifier = Modifier.fillMaxWidth(),
            )
            val here = already
            if (here != null && !addAnother) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("${here.name} is already here.", style = Look.body)
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        org.homefellow.app.design.QuietOutlineButton(text = "Open ${here.name}", onClick = { onAdded(here.id) })
                        org.homefellow.app.design.QuietOutlineButton(text = "Add another", onClick = { addAnother = true })
                    }
                }
            }

            Text("What kind", style = Look.heading.copy(color = Palette.Ink2))
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                HomeWords.kindTaps(type).forEach { (id, label) ->
                    QuestionChoiceCapsule(
                        label = label,
                        chosen = kind == id,
                        onClick = {
                            val before = HomeAdding.nameFromKind(type, kind)
                            val next = if (kind == id) null else id
                            kind = next
                            // With no name typed, the kind is the name ("The dog"), shown as it will be saved.
                            if (trimmed.isEmpty() || (before != null && name == before)) {
                                name = HomeAdding.nameFromKind(type, next) ?: if (name == before) "" else name
                            }
                        },
                    )
                }
            }
            if (type == HomeEntityType.Person) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text("Lives here", style = Look.item, modifier = Modifier.weight(1f))
                    Switch(
                        checked = livesHere,
                        onCheckedChange = { livesHere = it },
                        colors = SwitchDefaults.colors(checkedThumbColor = Palette.Sheet, checkedTrackColor = Palette.Ink, uncheckedThumbColor = Palette.Ink3, uncheckedTrackColor = Palette.Line, uncheckedBorderColor = Palette.Line),
                    )
                }
            }

            // The picture: their letter, then the kind's own painted faces.
            Text("Picture", style = Look.heading.copy(color = Palette.Ink2))
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(58.dp)
                        .clip(CircleShape)
                        .then(if (face == null) Modifier.border(2.dp, Palette.Ink, CircleShape) else Modifier)
                        .clickable(onClickLabel = "Their letter") { face = null }
                        .padding(3.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    org.homefellow.app.design.PersonAvatar(id = "new", name = trimmed.ifEmpty { HomeAdding.namePlaceholder(type) }, picture = null, size = 52.dp)
                }
                faces.forEach { f ->
                    Box(
                        modifier = Modifier
                            .size(58.dp)
                            .clip(CircleShape)
                            .then(if (face == f.id) Modifier.border(2.dp, Palette.Ink, CircleShape) else Modifier)
                            .clickable(onClickLabel = f.label) { face = f.id }
                            .padding(3.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        org.homefellow.app.design.PersonAvatar(id = f.id, name = f.label, picture = f.id, size = 52.dp)
                    }
                }
            }

            // More about, folded.
            Row(
                modifier = Modifier.fillMaxWidth().heightIn(min = 44.dp).clip(RoundedCornerShape(10.dp)).clickable { more = !more },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(HomeAdding.moreAbout(name, person = type == HomeEntityType.Person), style = Look.item, modifier = Modifier.weight(1f))
                Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(20.dp).graphicsLayer { rotationZ = if (more) 90f else 0f })
            }
            if (more) {
                HomeAdding.whenAdding(type).forEach { id ->
                    when (id) {
                        "birthday", "born" -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(HomeFormatter.detailLabel(id, id.replaceFirstChar { it.uppercase() }), style = Look.small)
                            HouseholdDateField(id, birth, today) { date ->
                                if (date == null) values.remove(id) else values[id] = date
                            }
                        }
                        else -> OutlinedTextField(
                            value = values[id].orEmpty(),
                            onValueChange = { values[id] = it },
                            label = { Text(HomeFormatter.detailLabel(id, id.replaceFirstChar { it.uppercase() })) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(
                                keyboardType = if (id == "phone") KeyboardType.Phone else KeyboardType.Text,
                                capitalization = if (id == "phone") KeyboardCapitalization.None else KeyboardCapitalization.Words,
                            ),
                            colors = wizardFieldColors(),
                            shape = RoundedCornerShape(12.dp),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
                typed.forEach { d -> AddingDetailField(d, values) }
            }

            error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
            if (birth.incomplete && !more) Text("Finish or clear the date in More about.", style = Look.small)
            if (here == null || addAnother) {
                PrimarySunButton(
                    text = when {
                        saving -> "Saving…"
                        trimmed.isEmpty() && !wide -> HomeAdding.stillNeeded(type)
                        else -> HomeWords.addButton(name)
                    },
                    enabled = trimmed.isNotEmpty() && !saving && !birth.incomplete,
                    onClick = ::add,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            Spacer(Modifier.height(6.dp))
        }
    }
}

/** One of the kind's own details when adding ("Microchip", "Rabies shot due"), with its own control. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AddingDetailField(d: HomeDetail, values: androidx.compose.runtime.snapshots.SnapshotStateMap<String, String>) {
    var picking by remember { mutableStateOf(false) }
    when (d.valueKind) {
        "choice" -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(d.label, style = Look.small)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                d.choices.forEach { c ->
                    val active = values[d.id] == c.id
                    QuestionChoiceCapsule(label = HomeWords.word(c.id, c.label), chosen = active, onClick = { if (active) values.remove(d.id) else values[d.id] = c.id })
                }
            }
        }
        "yes_no" -> HouseholdAnswer(d.label, values[d.id]?.toBooleanStrictOrNull(), allowClear = true) {
            if (it == null) values.remove(d.id) else values[d.id] = it.toString()
        }
        "day" -> {
            Surface(
                onClick = { picking = true },
                shape = RoundedCornerShape(12.dp),
                color = Palette.White,
                border = BorderStroke(1.dp, Palette.Line),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(d.label, style = Look.item, modifier = Modifier.weight(1f))
                    Text(values[d.id]?.let(HomeFormatter::formatPartialDate) ?: "Choose", style = Look.item.copy(color = if (values[d.id] == null) Palette.Ink3 else Palette.Ink))
                }
            }
            if (picking) HomeDatePickerDialog(initialIso = values[d.id], onSelectIso = { values[d.id] = it }, onDismiss = { picking = false })
        }
        "length" -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(d.label, style = Look.small)
            HowOftenControl(value = values[d.id] ?: HowOften.start(null).toCoreText(), onChange = { values[d.id] = it })
        }
        else -> OutlinedTextField(
            value = values[d.id].orEmpty(),
            onValueChange = { values[d.id] = it },
            label = { Text(d.label) },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = if (d.valueKind == "number") KeyboardType.Number else KeyboardType.Text),
            colors = wizardFieldColors(),
            shape = RoundedCornerShape(12.dp),
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/** A filter stays on its unit. Read only the selected page and edit the existing typed detail. */
@Composable
private fun AirFilterSheet(
    model: HomeModel, lists: HomeListsData, today: LocalDate, addUnit: (String) -> Unit,
    back: (() -> Unit)?, onSaved: () -> Unit, onDismiss: () -> Unit,
) {
    val units = lists.filterUnits
    var selected by rememberSaveable { mutableStateOf(units.singleOrNull()?.id) }
    val id = selected?.takeIf { target -> units.any { it.id == target } }
    var loaded by remember(id) { mutableStateOf<HomeEntityPageData?>(null) }
    var failed by remember(id) { mutableStateOf(false) }
    LaunchedEffect(id, failed) {
        if (id == null || failed) return@LaunchedEffect
        loaded = runCatching {
            model.core().entityPage(entity = id, today = today)
        }.getOrNull()?.takeIf { it.id == id && it.filterSize() != null }
        failed = loaded == null
    }
    val page = loaded
    if (page != null) {
        DetailEditorSheet(model, page, page.filterSize(), today = today, onSaved = onSaved, onDismiss = onDismiss)
        return
    }
    ModalSheetOverlay(onDismiss = onDismiss) {
        if (back != null) androidx.activity.compose.BackHandler(onBack = back)
        WizardSheetFrame(title = "Air filter", onBack = back, onClose = onDismiss) {
            Column {
                if (units.isEmpty()) {
                    Text("Add the unit first so you’ll know which filter fits it.", style = Look.body)
                    TextButton(onClick = { addUnit("furnace") }) { Text("Add a furnace") }
                    TextButton(onClick = { addUnit("air_conditioner") }) { Text("Add an air conditioner") }
                } else if (id != null && !failed) {
                    Text("Opening air filter…", style = Look.body)
                } else {
                    if (failed) Text("Couldn’t load the filter. Choose a unit to try again.", style = Look.body)
                    else Text("Which unit takes this filter?", style = Look.body)
                    for (unit in units) TextButton(onClick = { selected = unit.id; failed = false }) {
                        Text(unit.householdName)
                    }
                }
            }
        }
    }
}

internal fun HomeEntityPageData.filterSize(): HomeDetail? = (typed + typedUnfilled).firstOrNull { it.id == "filter_size" }
