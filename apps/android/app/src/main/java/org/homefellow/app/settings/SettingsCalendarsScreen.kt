package org.homefellow.app.settings

import org.homefellow.app.today.DeviceCalendarPrefs
import org.homefellow.app.today.CalendarConnections
import org.homefellow.app.today.CalendarInfo
import org.homefellow.app.today.CalendarRequests
import org.homefellow.app.access
import org.homefellow.app.core.ShownAs
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import java.time.LocalDate
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.ThisDevice
import org.homefellow.app.setup.SetupPrefs
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.Space
import org.homefellow.app.today.AndroidCalendarProvider
import org.homefellow.app.today.DeviceCalendar

/**
 * Settings' Calendars (docs/app.md section 20; iOS `CalendarsPage`): "From this phone", each calendar this phone
 * sends with its colour, name, account and "Read at 7:02 am", and a menu (Everything, Only when I'm busy, Off); Add a
 * calendar from this phone, listing the ones that are off, only while one is. Then "From Jo's phone", how each of hers shows, hers to
 * change; a calendar this phone has too offers "Keep it up to date from this phone" in its row's menu, and one whose
 * phone was removed says so. Without access: "Homefellow can't see your calendars." with Open Settings.
 */
@Composable
internal fun SettingsCalendarsScreen(
    model: HomeModel,
    onBack: () -> Unit,
) {
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var calendars by remember { mutableStateOf<List<CalendarInfo>>(emptyList()) }
    var devices by remember { mutableStateOf<List<DeviceInfoItem>>(emptyList()) }
    var local by remember { mutableStateOf<List<DeviceCalendar>>(emptyList()) }
    var activeKeys by remember { mutableStateOf(DeviceCalendarPrefs.switchedOnKeys(context)) }
    var hasAccess by remember { mutableStateOf(AndroidCalendarProvider.hasReadPermission(context)) }
    var reloadKey by remember { mutableIntStateOf(0) }
    var adding by remember { mutableStateOf(false) }
    var ownerSaving by remember { mutableStateOf(false) }
    val people = SetupPrefs.people(context, state)
    @Composable
    fun Owner(cal: CalendarInfo) {
        if (state.cannotChange || state.isChild || state.shared || state.familyScreen || state.role != "adult") return
        val choices = listOf("" to "Family") + people.map { it.id to it.name }
        val current = choices.firstOrNull { it.first == cal.whose.orEmpty() }?.second ?: "Someone"
        var expanded by remember(cal.id) { mutableStateOf(false) }
        Box(Modifier.padding(horizontal = Space.m)) {
            androidx.compose.material3.TextButton(onClick = { expanded = true }, enabled = !ownerSaving) {
                Text("Calendar owner · $current", style = Look.item)
            }
            DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
                choices.forEach { (id, name) ->
                    DropdownMenuItem(text = { Text(name, style = Look.item) },
                        trailingIcon = if (id == cal.whose.orEmpty()) ({ Icon(Icons.Filled.Check, "Selected") }) else null,
                        onClick = {
                            expanded = false
                            if (id != cal.whose.orEmpty()) {
                                ownerSaving = true
                                scope.launch {
                                    try {
                                        model.save(CalendarRequests.setOwner(cal.id, id.ifEmpty { null }))
                                        reloadKey++
                                    } catch (_: Exception) {
                                        model.showToast("Couldn't change this calendar's owner. Try again.")
                                    } finally { ownerSaving = false }
                                }
                            }
                        },
                    )
                }
            }
        }
    }

    // Back from the system's settings with access given: the list appears by itself.
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    DisposableEffect(lifecycle) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                hasAccess = AndroidCalendarProvider.hasReadPermission(context)
                reloadKey += 1
            }
        }
        lifecycle.addObserver(observer)
        onDispose { lifecycle.removeObserver(observer) }
    }

    LaunchedEffect(state.coreRevision, reloadKey) {
        activeKeys = DeviceCalendarPrefs.switchedOnKeys(context)
        calendars = runCatching { model.read(CalendarRequests.calendars) }.getOrDefault(emptyList())
        devices = runCatching { model.read(DeviceRequests.devices) }.getOrDefault(emptyList())
        local = if (hasAccess && state.access.personal) withContext(Dispatchers.IO) { runCatching { AndroidCalendarProvider.queryCalendars(context) }.getOrDefault(emptyList()) } else emptyList()
    }

    val mine = calendars.filter { it.sentHere && it.shownAs != ShownAs.Off }
    val theirs = calendars.filter { !it.sentHere }.groupBy { it.sentBy.orEmpty() }.toSortedMap()
    val localKeys = local.map { it.key }.toSet()
    val off = SettingsWords.calendarsOff(
        localKeys = local.map { it.key },
        sentHereKeys = mine.mapNotNull { it.key }.toSet(),
        theirKeys = calendars.filter { !it.sentHere }.mapNotNull { it.key }.toSet(),
    ).mapNotNull { k -> local.firstOrNull { it.key == k } }
    val today = LocalDate.now(state.timeZone)

    fun deviceName(id: String): String = SettingsWords.otherDevice(devices.firstOrNull { it.device == id }?.name)

    fun change(action: suspend () -> Unit) {
        scope.launch {
            try {
                action()
                adding = false
            } catch (_: Exception) {
                model.showToast("Couldn't update calendar sharing. Try again.")
            } finally { reloadKey++ }
        }
    }

    fun setShown(cal: CalendarInfo, shown: ShownAs) {
        val key = cal.key ?: return
        change { CalendarConnections.share(context, model, key, shown) }
    }

    fun takeOver(cal: CalendarInfo, key: String) {
        change { CalendarConnections.takeOver(context, model, cal.id, key) }
    }

    fun switchOn(cal: DeviceCalendar) {
        change { CalendarConnections.share(context, model, cal.key, ShownAs.Everything) }
    }

    if (adding) {
        BackHandler { adding = false }
        SettingsPage(title = "Add a calendar", onBack = { adding = false }) {
            SettingsGroup {
                off.forEachIndexed { i, cal ->
                    CalendarLine(
                        colour = cal.colourHex,
                        name = cal.name,
                        lines = listOf(cal.accountName),
                        trailing = null,
                        onClick = { switchOn(cal) },
                    )
                    if (i < off.lastIndex) RowDivider()
                }
            }
        }
        return
    }

    SettingsPage(title = "Calendars", onBack = onBack) {
        if (!hasAccess) {
            SettingsGroup {
                Column(Modifier.padding(horizontal = Space.m, vertical = Space.s), verticalArrangement = Arrangement.spacedBy(Space.s)) {
                    Text(SettingsWords.CANT_SEE_CALENDARS, style = Look.item)
                    QuietOutlineButton(
                        text = "Open Settings",
                        onClick = {
                            val intent = android.content.Intent(
                                android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                                android.net.Uri.fromParts("package", context.packageName, null),
                            )
                            runCatching { context.startActivity(intent) }
                        },
                    )
                }
            }
        }

        // Add a calendar is there only while one is off (never a way in to an empty list); with neither a calendar
        // sent from here nor one to add, the section isn't there.
        val canAdd = hasAccess && off.isNotEmpty()
        if (mine.isNotEmpty() || canAdd) {
            SettingsGroup(heading = "From this ${ThisDevice.word}", footer = if (theirs.isEmpty()) SettingsWords.CALENDARS_FOOTER else null) {
                mine.forEachIndexed { i, cal ->
                    val selected = (cal.shownAs ?: ShownAs.Everything).takeIf { cal.key in activeKeys }
                    MenuCalendarLine(
                        colour = cal.colour,
                        name = cal.displayName,
                        lines = listOfNotNull(local.firstOrNull { it.key == cal.key }?.accountName ?: cal.account, SettingsWords.readAt(cal.readAt, today, state.timeZone)),
                        trailing = selected?.label ?: "Paused",
                        items = listOf(ShownAs.Everything to "Everything", ShownAs.BusyOnly to "Only when I'm busy", ShownAs.Off to "Off"),
                        selected = selected,
                        onChoose = { setShown(cal, it) },
                    )
                    Owner(cal)
                    if (i < mine.lastIndex || canAdd) RowDivider()
                }
                if (canAdd) {
                    SettingsRow(title = "Add a calendar from this ${ThisDevice.word}", onClick = { adding = true }, modifier = Modifier.testTag("calendars-add"))
                }
            }
        }

        val groups = theirs.entries.toList()
        groups.forEachIndexed { gi, (device, cals) ->
            val phone = deviceName(device)
            SettingsGroup(heading = "From $phone", footer = if (gi == groups.lastIndex) SettingsWords.CALENDARS_FOOTER else null) {
                cals.forEachIndexed { i, cal ->
                    val key = cal.key
                    when {
                        cal.senderRemoved -> Column {
                            CalendarLine(colour = cal.colour, name = cal.displayName, lines = listOf("$phone was removed."), trailing = null)
                            if (SettingsWords.canTakeOver(key, localKeys)) {
                                QuietOutlineButton(
                                    text = "Keep it up to date from this ${ThisDevice.word}",
                                    onClick = { takeOver(cal, key!!) },
                                    modifier = Modifier.padding(start = Space.m, bottom = Space.s),
                                )
                            }
                        }
                        SettingsWords.canTakeOver(key, localKeys) -> MenuCalendarLine(
                            colour = cal.colour,
                            name = cal.displayName,
                            lines = emptyList(),
                            trailing = (cal.shownAs ?: ShownAs.Everything).label,
                            items = listOf("take" to "Keep it up to date from this ${ThisDevice.word}"),
                            selected = null,
                            onChoose = { takeOver(cal, key!!) },
                        )
                        else -> CalendarLine(colour = cal.colour, name = cal.displayName, lines = emptyList(), trailing = (cal.shownAs ?: ShownAs.Everything).label)
                    }
                    Owner(cal)
                    if (i < cals.lastIndex) RowDivider()
                }
            }
        }
    }
}

/** A calendar's row: its colour dot, its name and the lines under it, and how it shows at the trailing edge. */
@Composable
private fun CalendarLine(colour: String?, name: String, lines: List<String>, trailing: String?, onClick: (() -> Unit)? = null) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = Space.m, vertical = Space.s),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        Box(Modifier.size(10.dp).clip(CircleShape).background(Palette.calendarColor(colour)))
        Column(Modifier.weight(1f)) {
            Text(name, style = Look.item)
            lines.forEach { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
        }
        if (trailing != null) Text(trailing, style = Look.body.copy(color = Palette.Ink2))
    }
}

/** A calendar's row whose tap opens its menu. */
@Composable
private fun <T> MenuCalendarLine(
    colour: String?,
    name: String,
    lines: List<String>,
    trailing: String?,
    items: List<Pair<T, String>>,
    selected: T?,
    onChoose: (T) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Box {
        CalendarLine(colour, name, lines, trailing, onClick = { open = true })
        DropdownMenu(expanded = open, onDismissRequest = { open = false }, modifier = Modifier.align(Alignment.TopEnd)) {
            items.forEach { (wire, label) ->
                DropdownMenuItem(
                    text = { Text(label) },
                    trailingIcon = if (wire == selected) ({ Icon(Icons.Filled.Check, null, tint = Palette.Ink) }) else null,
                    onClick = { open = false; if (wire != selected) onChoose(wire) },
                )
            }
        }
    }
}
