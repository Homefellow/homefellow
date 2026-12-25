package org.homefellow.app.today

import org.homefellow.app.access
import org.homefellow.app.core.ShownAs
import android.Manifest
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.PersonSummary
import org.homefellow.app.ThisDevice
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.Household
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.PersonRule
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.Space
import org.homefellow.app.setup.SetupPrefs

/**
 * "Is this the same calendar?" deduplication modal (matching iOS `SameCalendarSheet`).
 * Lets the user link this device's calendar to the existing household calendar (`link_local_calendar`)
 * or keep it separate (`take_calendar_reading` with `confirmed_new = true`).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SameCalendarSheet(
    question: SameCalendarQuestion,
    onSameCalendar: () -> Unit,
    onKeepSeparate: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberAdaptiveSheetState(skipPartiallyExpanded = true)
    AdaptiveSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Palette.Cream,
    ) {
        AppSheetContainer(
            title = "Is this the same calendar?",
            onDismiss = onDismiss,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                // As the iPhone asks it: "Family is already here, from another device."
                Text(
                    text = "${question.householdCalendarName ?: question.localName} is already here, from another device.",
                    style = Look.body.copy(color = Palette.Ink2),
                )
                PrimarySunButton(
                    text = "The same calendar",
                    onClick = onSameCalendar,
                    modifier = Modifier.fillMaxWidth(),
                )
                QuietOutlineButton(
                    text = "A different one",
                    onClick = onKeepSeparate,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}

/**
 * Full warm Homefellow Calendar connection experience used during onboarding and from Today / Settings.
 * Invites the user cleanly with a family preview before asking for Android Calendar permissions,
 * then lets them toggle device calendars with Everything / Busy only visibility and pushes readings into core.
 */
@Composable
fun CalendarConnectFlow(
    model: HomeModel,
    onDone: () -> Unit,
    inSheet: Boolean = false,
    /** Joining: the household already said where new events go, so a joiner isn't asked (iOS `WeekScreen`). */
    asksWhereNewEventsGo: Boolean = true,
    /** Setup's week behind: a calendar is read as soon as its switch turns on, so the week fills in. */
    readsOnSwitch: Boolean = false,
    /** Setup's week: the heading is on the painting, not repeated here. */
    showHeading: Boolean = true,
    /** Said once over setup's week instead of here ("New events you add here stay in Homefellow."). */
    onSaid: ((String) -> Unit)? = null,
    /** From Today: the household's painting at this hour heads the first page, the headline on its sky. */
    withPainting: Boolean = false,
) {
    val context = LocalContext.current
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()

    var hasPermission by remember { mutableStateOf(AndroidCalendarProvider.hasReadPermission(context)) }
    // A refusal is remembered: opened again, the sheet says so rather than asking again.
    var permissionDenied by remember { mutableStateOf(!hasPermission && TodayPrefs.calendarRefused(context)) }
    var loadingList by remember { mutableStateOf(false) }
    var syncing by remember { mutableStateOf(false) }
    var errorMessage by remember { mutableStateOf<String?>(null) }

    var deviceCalendars by remember { mutableStateOf<List<DeviceCalendar>>(emptyList()) }
    var alreadyHereByKey by remember { mutableStateOf<Map<String, SharedCalendar>>(emptyMap()) }
    val selectedKeys = remember { mutableStateMapOf<String, Boolean>() }
    val shownByKey = remember { mutableStateMapOf<String, ShownAs>() }
    val owners = remember { mutableStateMapOf<String, String>() }
    val touched = remember { mutableStateMapOf<String, Boolean>() }
    val people = SetupPrefs.people(context, state)
    var chosenTarget by remember { mutableStateOf<String?>(null) }
    val writable = deviceCalendars.filter {
        selectedKeys[it.key] == true && it.canWrite && AndroidCalendarProvider.hasWritePermission(context)
    }
    val target = if (chosenTarget == null) writable.firstOrNull { it.name.trim().equals("Family", ignoreCase = true) }
        else writable.firstOrNull { it.key == chosenTarget }
    var pendingSameCalendar by remember { mutableStateOf<SameCalendarQuestion?>(null) }
    var askingWhere by remember { mutableStateOf(false) }
    androidx.activity.compose.BackHandler(enabled = askingWhere) { askingWhere = false }

    suspend fun loadDeviceCalendars() {
        loadingList = true
        errorMessage = null
        try {
            check(model.state.value.access.personal)
            val cals = withContext(Dispatchers.IO) { AndroidCalendarProvider.queryCalendars(context) }
            val choices = CalendarConnections.choices(context, model, cals, recovering = SetupPrefs.isRecovered(context))
            val savedOn = DeviceCalendarPrefs.switchedOnKeys(context)
            for (cal in cals) {
                if (touched[cal.key] == true) continue
                val info = choices.mine.firstOrNull { it.key == cal.key }
                val shown = info?.shownAs ?: DeviceCalendarPrefs.shownAs(context, cal.key)
                selectedKeys[cal.key] = cal.key in savedOn && shown != ShownAs.Off
                // A previously off calendar requires an explicit new selection.
                shownByKey[cal.key] = if (shown == ShownAs.Off) ShownAs.BusyOnly else shown
                if (info != null) owners[cal.key] = info.whose.orEmpty()
            }
            alreadyHereByKey = choices.shared
            deviceCalendars = cals
        } catch (_: Exception) {
            errorMessage = "Couldn't load your calendars. Try again."
        } finally {
            loadingList = false
        }
    }

    val permissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestMultiplePermissions(),
    ) { result ->
        val granted = result[Manifest.permission.READ_CALENDAR] == true || AndroidCalendarProvider.hasReadPermission(context)
        hasPermission = granted
        permissionDenied = !granted
        TodayPrefs.setCalendarRefused(context, !granted)
    }

    LaunchedEffect(hasPermission) {
        if (hasPermission && deviceCalendars.isEmpty()) {
            loadDeviceCalendars()
        }
    }

    // Back from Settings with access allowed: the list appears by itself.
    val lifecycleOwner = androidx.lifecycle.compose.LocalLifecycleOwner.current
    androidx.compose.runtime.DisposableEffect(lifecycleOwner) {
        val observer = androidx.lifecycle.LifecycleEventObserver { _, event ->
            if (event == androidx.lifecycle.Lifecycle.Event.ON_RESUME && !hasPermission && AndroidCalendarProvider.hasReadPermission(context)) {
                hasPermission = true
                permissionDenied = false
                TodayPrefs.setCalendarRefused(context, false)
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    suspend fun connectAndSync(finish: Boolean = true, confirmed: String? = null) {
        if (syncing) return
        syncing = true
        errorMessage = null
        try {
            val generation = model.state.value.accessGeneration
            fun checkAccess() = check(model.state.value.access.personal && generation == model.state.value.accessGeneration)
            // Save privacy before a provider read. Never send a calendar just because its name matched.
            for (cal in deviceCalendars) {
                checkAccess()
                val key = cal.key
                val existing = alreadyHereByKey[key]
                if (existing != null) {
                    if (finish) CalendarConnections.link(context, model, existing.calendar, key)
                    continue
                }
                if (touched[key] != true) continue
                if (selectedKeys[key] != true) {
                    CalendarConnections.share(context, model, key, ShownAs.Off)
                } else {
                    val shown = requireNotNull(shownByKey[key])
                    try {
                        CalendarConnections.share(context, model, key, shown, confirmedNew = key == confirmed)
                    } catch (e: CoreRefusal) {
                        val id = AndroidCalendarProvider.extractLooksLikeCalendarId(e) ?: throw e
                        val match = model.read(CalendarRequests.calendars).firstOrNull { it.id == id }
                        pendingSameCalendar = SameCalendarQuestion(
                            localKey = key, localName = cal.name, localAccount = cal.accountName,
                            householdCalendarId = id, householdCalendarName = match?.name, fromDeviceName = null,
                        )
                        return
                    }
                    val info = model.read(CalendarRequests.calendars).firstOrNull { it.key == key && it.sentHere }
                        ?: error("Calendar wasn't linked")
                    checkAccess()
                    val owner = owners[key]?.takeIf { it.isNotBlank() }
                    if (info.whose != owner) model.save(CalendarRequests.setOwner(info.id, owner))
                }
                touched.remove(key)
            }
            if (finish && asksWhereNewEventsGo) {
                val id = target?.let { chosen ->
                    model.read(CalendarRequests.calendars).first { it.key == chosen.key }.id
                }
                checkAccess()
                model.save(CalendarRequests.setDestination(id))
                onSaid?.invoke(target?.let { "New events go to ${it.name}." } ?: "New events you add here stay in Homefellow.")
            }
            model.refresh()
            Household.changed()
            model.syncNow()
            checkAccess()
            if (finish) onDone()
        } catch (e: CoreRefusal) {
            errorMessage = e.friendlyMessage()
        } catch (_: Exception) {
            errorMessage = "Couldn't save those calendars. Try again."
        } finally {
            syncing = false
        }
    }

    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        if (!hasPermission) {
            if (withPainting) ConnectPainting(hour = org.homefellow.app.design.rememberCurrentHour(state.timeZone))
            CalendarPreviewCard(people = people, today = state.today())

            AppCard {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(44.dp)
                            .clip(CircleShape)
                            .background(Palette.Line),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.CalendarMonth,
                            contentDescription = null,
                            tint = Palette.Accent,
                            modifier = Modifier.size(24.dp),
                        )
                    }
                    Column(Modifier.weight(1f)) {
                        if (showHeading && !withPainting) Text("Everyone's week, in one place.", style = Look.lead)
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "Homefellow shows the calendars you choose. They stay as they are in your calendar app.",
                            style = Look.body.copy(color = Palette.Ink2),
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Lock,
                        contentDescription = null,
                        tint = Palette.Ink2,
                        modifier = Modifier.size(15.dp),
                    )
                    Text(
                        "They're read on this ${ThisDevice.word} and shared only with your family's phones, sealed so nobody else can read them.",
                        style = Look.small,
                    )
                }

                Spacer(Modifier.height(16.dp))
                if (permissionDenied) {
                    // An ordinary state, said in ink: no alarm.
                    Text("Homefellow can't see your calendars.", style = Look.item)
                    Text(
                        "Turn on Calendar access for Homefellow in Settings, then come back.",
                        style = Look.body.copy(color = Palette.Ink2),
                    )
                    Spacer(Modifier.height(12.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        PrimarySunButton(
                            text = "Open Settings",
                            onClick = {
                                val intent = Intent(
                                    Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                                    Uri.fromParts("package", context.packageName, null),
                                )
                                runCatching { context.startActivity(intent) }
                            },
                            modifier = Modifier.weight(1f),
                        )
                        QuietOutlineButton(text = "Not now", onClick = onDone)
                    }
                } else {
                    Text("Where are your calendars?", style = Look.heading)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Google Calendar, and any Outlook, Samsung or other calendars already set up on this ${ThisDevice.word}.",
                        style = Look.small.copy(color = Palette.Ink2),
                    )
                    Spacer(Modifier.height(8.dp))
                    PrimarySunButton(
                        text = "Calendars on this ${ThisDevice.word}",
                        onClick = {
                            permissionLauncher.launch(
                                arrayOf(
                                    Manifest.permission.READ_CALENDAR,
                                    Manifest.permission.WRITE_CALENDAR,
                                ),
                            )
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    TextButton(
                        onClick = onDone,
                        modifier = Modifier.align(Alignment.CenterHorizontally),
                    ) {
                        Text("Not now", style = Look.heading.copy(color = Palette.Ink2))
                    }
                }
            }
        } else if (askingWhere) {
            // Its own step: the switched-on calendars this phone can add to; a tap chooses and moves on.
            AppCard {
                TextButton(onClick = { askingWhere = false }) { Text("Back", style = Look.item) }
                Text("Where should new events go?", style = Look.title)
                Spacer(Modifier.height(12.dp))

                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    CalendarSetupOrder.familyFirst(writable) { it.name }.forEach { cal ->
                        WritableTargetChip(
                            label = cal.name,
                            dotColor = Palette.calendarColor(cal.colourHex),
                            selected = target?.key == cal.key,
                            onClick = {
                                chosenTarget = cal.key
                                askingWhere = false
                            },
                        )
                    }
                    WritableTargetChip(
                        label = "Keep them in Homefellow only",
                        dotColor = Palette.Gold,
                        selected = target == null,
                        onClick = {
                            chosenTarget = ""
                            askingWhere = false
                        },
                    )
                }
                errorMessage?.let { msg ->
                    Spacer(Modifier.height(10.dp))
                    Text(msg, style = Look.body.copy(color = Palette.Error))
                }
            }
        } else {
            AppCard {
                Text("Which calendars, and whose are they?", style = Look.title)
                Text("Choose what to share, then tap a face or the house to connect. A dotted ring is a suggestion. Tap the selected face again to turn it off.", style = Look.body.copy(color = Palette.Ink2))
                Spacer(Modifier.height(14.dp))

                when {
                    loadingList -> {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 20.dp),
                            horizontalArrangement = Arrangement.Center,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("Looking for calendars on this ${ThisDevice.word}…", style = Look.body.copy(color = Palette.Ink2))
                        }
                    }
                    deviceCalendars.isEmpty() -> {
                        Text("This ${ThisDevice.word} has no calendars yet.", style = Look.item)
                        Text(
                            "Add an account in Settings, Passwords and accounts, or carry on: your week fills in when there's something to show.",
                            style = Look.body.copy(color = Palette.Ink2),
                        )
                    }
                    else -> {
                        // Grouped under the phone's account names; read-only (subscribed) calendars last in each.
                        val grouped = deviceCalendars.groupBy { it.accountName }
                            .mapValues { (_, cals) -> CalendarSetupOrder.subscribedLast(cals, { it.canWrite }) }
                        Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                            grouped.forEach { (account, cals) ->
                                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                    Text(
                                        text = account,
                                        style = Look.small.copy(fontWeight = FontWeight.SemiBold, color = Palette.Ink2),
                                    )
                                    cals.forEachIndexed { idx, cal ->
                                        val already = alreadyHereByKey[cal.key]
                                        DeviceCalendarRow(
                                            cal = cal,
                                            alreadyFrom = already?.sender,
                                            enabled = selectedKeys[cal.key] == true,
                                            shownAs = shownByKey[cal.key] ?: ShownAs.Everything,
                                            owner = owners[cal.key].orEmpty(), people = people, me = state.thisPersonId,
                                            busy = syncing,
                                            onSelect = { owner ->
                                                selectedKeys[cal.key] = selectedKeys[cal.key] != true || owners[cal.key] != owner
                                                owners[cal.key] = owner
                                                touched[cal.key] = true
                                                if (readsOnSwitch) scope.launch { connectAndSync(finish = false) }
                                            },
                                            onShownChange = { shown ->
                                                shownByKey[cal.key] = shown
                                                if (selectedKeys[cal.key] == true) {
                                                    touched[cal.key] = true
                                                    if (readsOnSwitch) scope.launch { connectAndSync(finish = false) }
                                                }
                                            },
                                        )
                                        if (idx < cals.lastIndex) {
                                            HorizontalDivider(color = Palette.Line)
                                        }
                                    }
                                }
                            }
                        }

                        Spacer(Modifier.height(10.dp))
                        Text("Your ${ThisDevice.word} keeps these up to date for everyone.", style = Look.small.copy(color = Palette.Ink2))

                        if (asksWhereNewEventsGo && selectedKeys.values.any { it }) {
                            Text(target?.let { "New events go to ${it.name}." } ?: "New events you add here stay in Homefellow.", style = Look.body)
                            if (writable.isNotEmpty()) TextButton(enabled = !syncing, onClick = { askingWhere = true }) {
                                Text("Change", style = Look.item)
                            }
                        }
                    }
                }

                errorMessage?.let { msg ->
                    Spacer(Modifier.height(10.dp))
                    Text(msg, style = Look.body.copy(color = Palette.Error))
                }

                Spacer(Modifier.height(18.dp))
                val anySelected = selectedKeys.values.any { it } || alreadyHereByKey.isNotEmpty() || touched.isNotEmpty()
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    // Next once a calendar is on; until then Not now stands in its place (Carry on with none at all).
                    if (anySelected) {
                        PrimarySunButton(
                            text = "Next",
                            enabled = !syncing && !loadingList,
                            onClick = {
                                scope.launch { connectAndSync() }
                            },
                            modifier = Modifier.weight(1f),
                        )
                    } else if (!loadingList && deviceCalendars.isEmpty()) {
                        PrimarySunButton(text = "Carry on", onClick = onDone, modifier = Modifier.weight(1f))
                    } else {
                        QuietOutlineButton(text = "Not now", onClick = onDone, modifier = Modifier.weight(1f))
                    }
                }
            }
        }
    }

    pendingSameCalendar?.let { question ->
        SameCalendarSheet(
            question = question,
            onSameCalendar = {
                pendingSameCalendar = null
                scope.launch {
                    val key = question.localKey
                    try {
                        CalendarConnections.link(context, model, question.householdCalendarId, key)
                        alreadyHereByKey = alreadyHereByKey + (key to SharedCalendar(question.householdCalendarId, "another device"))
                        selectedKeys[key] = false
                        touched.remove(key)
                        model.refresh()
                    } catch (_: Exception) { errorMessage = "Couldn't link this calendar. Try again." }
                }
            },
            onKeepSeparate = {
                pendingSameCalendar = null
                scope.launch { connectAndSync(finish = false, confirmed = question.localKey) }
            },
            onDismiss = { pendingSameCalendar = null },
        )
    }
}

@Composable
private fun CalendarPreviewCard(people: List<PersonSummary>, today: LocalDate) {
    val children = people.filter { it.kind == "child" }
    val grownUps = people.filter { it.kind != "child" }
    val firstEventPerson = children.firstOrNull() ?: grownUps.firstOrNull()
    val secondEventPerson = grownUps.firstOrNull { it.id != firstEventPerson?.id } ?: people.getOrNull(1)

    // One thing for TalkBack, as the iPhone: "An example week, with your family's names".
    AppCard(
        modifier = Modifier.clearAndSetSemantics { contentDescription = "An example week, with your family's names" },
    ) {
        Text(
            text = TodayWords.weekday(today.plusDays(1)),
            style = Look.small.copy(fontWeight = FontWeight.SemiBold, color = Palette.Ink2),
        )
        Spacer(Modifier.height(8.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            PersonRule(
                colours = listOf(Palette.personColor(firstEventPerson?.colour, 0)),
                height = 36.dp,
            )
            Column(Modifier.weight(1f)) {
                Text(
                    text = if (children.isNotEmpty()) "Soccer practice" else "Dentist",
                    style = Look.item,
                )
                Text(
                    text = if (children.isNotEmpty()) "4:30 pm · Ridgeway Park" else "9:00 am",
                    style = Look.small,
                )
            }
            if (firstEventPerson != null) {
                PersonAvatar(person = firstEventPerson, size = 28.dp)
            }
        }
        Spacer(Modifier.height(10.dp))
        HorizontalDivider(color = Palette.Line)
        Spacer(Modifier.height(10.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            PersonRule(
                colours = listOf(Palette.personColor(secondEventPerson?.colour, 1)),
                height = 36.dp,
            )
            Column(Modifier.weight(1f)) {
                Text("Family dinner", style = Look.item)
                Text("6:30 pm", style = Look.small)
            }
            if (secondEventPerson != null) {
                PersonAvatar(person = secondEventPerson, size = 28.dp)
            }
        }
        Spacer(Modifier.height(10.dp))
        Text("An example, with your family's faces.", style = Look.small.copy(color = Palette.Ink3))
    }
}

/** A hint never selects or sends a calendar. Empty id is the house, null means no suggestion. */
internal fun suggestedOwner(name: String, account: String, people: List<PersonSummary>, me: String?): String? {
    fun words(value: String) = java.text.Normalizer.normalize(value.lowercase(), java.text.Normalizer.Form.NFD)
        .replace(Regex("\\p{M}+"), "").split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }
    val names = words(name).toSet()
    val matched = people.singleOrNull { words(it.name).firstOrNull() in names }
    if (matched != null) return matched.id
    if (names.any { it in setOf("family", "shared", "holidays", "birthdays") } || account.contains("subscribed", true)) return ""
    return me
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DeviceCalendarRow(
    cal: DeviceCalendar, alreadyFrom: String?, enabled: Boolean, shownAs: ShownAs,
    owner: String, people: List<PersonSummary>, me: String?, busy: Boolean,
    onSelect: (String) -> Unit, onShownChange: (ShownAs) -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }
    val hint = remember(cal, people, me) { suggestedOwner(cal.name, cal.accountName, people, me) }
    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(Modifier.size(12.dp).clip(CircleShape).background(Palette.calendarColor(cal.colourHex)))
            Text(cal.name, style = Look.item, modifier = Modifier.weight(1f))
        }
        if (alreadyFrom != null) {
            Text("Already here, from $alreadyFrom", style = Look.small)
            return@Column
        }
        val status = when {
            !enabled -> "Off"
            owner.isEmpty() -> "Everyone's"
            else -> people.firstOrNull { it.id == owner }?.name?.let(org.homefellow.app.setup.SetupWords::possessive) ?: "Someone's"
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.s)) {
            Box(Modifier.heightIn(min = 48.dp), contentAlignment = Alignment.CenterStart) { Text(status, style = Look.body) }
            Box {
                TextButton(enabled = !busy, onClick = { menuOpen = true }) {
                    Text(if (shownAs == ShownAs.BusyOnly) "When busy" else "Everything", style = Look.item)
                    Icon(Icons.Filled.ArrowDropDown, "Visibility for ${cal.name}", tint = Palette.Ink2)
                }
                DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                    listOf(ShownAs.Everything, ShownAs.BusyOnly).forEach { value ->
                        DropdownMenuItem(
                            text = { Text(if (value == ShownAs.BusyOnly) "Only when I'm busy" else "Everything", style = Look.body) },
                            onClick = { menuOpen = false; onShownChange(value) },
                        )
                    }
                }
            }
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            (listOf<PersonSummary?>(null) + people).forEach { person ->
                val id = person?.id.orEmpty()
                val chosen = enabled && owner == id
                val suggested = !enabled && hint == id
                val ink = Palette.Ink
                val name = person?.name ?: "Everyone"
                IconButton(onClick = { onSelect(id) }, enabled = !busy, modifier = Modifier.size(52.dp).drawBehind {
                    if (chosen || suggested) drawCircle(ink, radius = size.minDimension / 2 - 2.dp.toPx(),
                        style = Stroke(if (chosen) 3.dp.toPx() else 1.5.dp.toPx(),
                            pathEffect = if (suggested) PathEffect.dashPathEffect(floatArrayOf(3.dp.toPx(), 4.dp.toPx())) else null))
                }.semantics {
                    selected = chosen
                    contentDescription = "${cal.name}, $name, " + when {
                        chosen -> "on, tap to turn off"
                        suggested -> "suggested, off"
                        else -> "off"
                    }
                }) {
                    if (person == null) Icon(Icons.Outlined.Home, null, tint = Palette.Ink)
                    else PersonAvatar(person, 40.dp, ringed = true)
                }
            }
        }
    }
}

@Composable
private fun WritableTargetChip(
    label: String,
    dotColor: Color,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(12.dp),
        color = if (selected) Palette.Line else Palette.Cream,
        border = BorderStroke(1.dp, if (selected) Palette.Accent else Palette.Line),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(10.dp)
                    .clip(CircleShape)
                    .background(dotColor),
            )
            Text(label, style = Look.body, modifier = Modifier.weight(1f))
            if (selected) {
                Icon(
                    imageVector = Icons.Filled.Check,
                    contentDescription = "Selected",
                    tint = Palette.Accent,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}

/** The orders setup's calendar list keeps (iOS `CalendarsSheet`). Pure, so they're checked by tests. */
object CalendarSetupOrder {
    /** Calendars this phone can't write to (subscribed ones) after the rest, otherwise as they came. */
    fun <T> subscribedLast(cals: List<T>, canWrite: (T) -> Boolean): List<T> =
        cals.filter(canWrite) + cals.filterNot(canWrite)

    /** "Where should new events go?" is its own step only when asked here and something on this phone can take them. */
    fun asksWhere(asksWhereNewEventsGo: Boolean, anyWritableOn: Boolean): Boolean = asksWhereNewEventsGo && anyWritableOn

    /** A calendar named "Family" first, then the rest as they came. */
    fun <T> familyFirst(cals: List<T>, name: (T) -> String): List<T> =
        cals.sortedBy { if (name(it).trim().equals("Family", ignoreCase = true)) 0 else 1 }
}

/** The first page's painting (iOS `ConnectCalendarsScreen.header` in a sheet): 220 dp, the headline high on its sky. */
@Composable
private fun ConnectPainting(hour: Int) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(220.dp)
            .clip(RoundedCornerShape(Space.sheetCorner)),
    ) {
        org.homefellow.app.screen.PaintingImage(
            painting = org.homefellow.app.screen.Painting.forHour(hour),
            modifier = Modifier.fillMaxSize(),
        )
        Text(
            "Everyone's week, in one place.",
            style = Look.display.copy(
                color = Palette.SkyCream,
                shadow = androidx.compose.ui.graphics.Shadow(
                    color = Palette.Night.copy(alpha = 0.65f),
                    offset = androidx.compose.ui.geometry.Offset(0f, 2f),
                    blurRadius = 10f,
                ),
            ),
            maxLines = 3,
            modifier = Modifier
                .fillMaxWidth(0.62f)
                .padding(start = Space.m, top = Space.l)
                .semantics { heading() },
        )
    }
}
