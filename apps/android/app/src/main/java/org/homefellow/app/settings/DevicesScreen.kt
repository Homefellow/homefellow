package org.homefellow.app.settings

import org.homefellow.app.core.ShownAs
import android.content.Context
import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.TabletAndroid
import androidx.compose.material.icons.outlined.Tv
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.PhoneAndroid
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDefaults
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.material3.rememberTimePickerState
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
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.NearJoinState
import org.homefellow.app.ThisDevice
import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.NOT_A_SCREEN_WORDS
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.words
import org.homefellow.app.design.ConfirmAlertDialog
import org.homefellow.app.design.InkProgress
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.Space
import org.homefellow.app.design.SheetScrim
import org.homefellow.app.hub.HubWords
import org.homefellow.app.screen.QrCodeCanvas
import org.homefellow.app.setup.SetupParityLogic
import uniffi.homefellow_ffi.QrMatrix
import uniffi.homefellow_ffi.nearQrMatrix

/** A refused device setting: "Only a tablet or a frame can be a family screen." for `not_a`, or the saving words. */
internal fun CoreRefusal.deviceSettingsWords(): String? =
    if (refusalCode == RefusalCode.NotA) NOT_A_SCREEN_WORDS else words(CoreAction.Saving)

/**
 * Devices (docs/app.md section 20; iOS `PhonesPage`): Set up a new phone of mine above one list of every device,
 * this one first then by name, each saying whose it is and when it was last here; a grown-up swipes a row left for
 * Remove (asked first, needing a connection), and Add a device side by side ends the list. On a tablet, Family
 * screen on this tablet opens its own page. A child's device has no Remove and says "A grown-up can remove a phone."
 */
@Composable
internal fun DevicesScreen(
    model: HomeModel,
    onBack: () -> Unit,
    onOpenDevice: (DeviceInfoItem) -> Unit,
    onStartAdmit: () -> Unit,
    initialOpenInvite: Boolean = false,
    /** Set up a new phone of mine: side by side, the new phone becomes this person's with no question. */
    onStartNewPhoneOfMine: () -> Unit = onStartAdmit,
    /** They're here with me, from the invite: a child's device offers only the children. */
    onStartAdmitFromInvite: (adult: Boolean) -> Unit = { onStartAdmit() },
) {
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var devices by remember { mutableStateOf<List<DeviceInfoItem>>(emptyList()) }
    var missingFiles by remember { mutableIntStateOf(0) }
    var showInviteDialog by remember { mutableStateOf(initialOpenInvite) }
    var thisDeviceSheet by remember { mutableStateOf(false) }
    var reloadKey by remember { mutableIntStateOf(0) }
    var removing by remember { mutableStateOf<DeviceInfoItem?>(null) }
    var cantRemove by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    var removedLine by remember { mutableStateOf<String?>(null) }
    val prefs = remember { context.getSharedPreferences("homefellow_devices_prefs", Context.MODE_PRIVATE) }
    var offerAnswered by remember { mutableStateOf(prefs.getBoolean("old_device_offer_answered", false)) }

    // A child's device and a removed phone can't remove phones (iOS `canRemove`).
    val canRemove = !state.cannotChange && !state.isChild && !state.shared
    val offered = org.homefellow.app.setup.SetupPrefs.offersRemoveOld(context)
    val recovered = org.homefellow.app.setup.SetupPrefs.isRecovered(context)
    val myName = state.person(state.thisPersonId)?.name
    val oldPhones = remember(devices, state.thisPersonId, offerAnswered, canRemove, offered) {
        val me = state.thisPersonId
        // Offered once, only after recovering or setting up a new phone of mine side by side.
        if (!canRemove || offerAnswered || me.isNullOrBlank() || !offered) emptyList()
        else devices.filter { !it.thisDevice && it.person == me }
    }

    fun nameOf(d: DeviceInfoItem): String =
        SettingsWords.deviceName(d.name, d.thisDevice, mine = d.person != null && d.person == state.thisPersonId, oldPhoneOffered = offered, myName = myName)

    fun answerOffer() {
        offerAnswered = true
        prefs.edit().putBoolean("old_device_offer_answered", true).apply()
    }

    /** Remove asks first; with no connection, the question is replaced by the line saying it needs one. */
    fun ask(d: DeviceInfoItem) {
        if (!canRemove) return
        if (state.offline) cantRemove = true else removing = d
    }

    LaunchedEffect(Unit) { runCatching { model.syncNow() } }
    LaunchedEffect(state.coreRevision, reloadKey) {
        devices = runCatching { model.read(DeviceRequests.devices).filter { it.isActive } }
            .getOrDefault(emptyList())
            .sortedWith(compareBy({ if (it.thisDevice) 0 else 1 }, { it.name }))
        missingFiles = runCatching { model.read(DeviceRequests.missingFiles) }.getOrDefault(0)
    }
    LaunchedEffect(removedLine) {
        if (removedLine != null) {
            delay(5_000)
            removedLine = null
        }
    }

    SettingsPage(title = "Devices", onBack = onBack) {
        removedLine?.let { Text(it, style = Look.body.copy(color = Palette.Ink2), modifier = Modifier.padding(horizontal = Space.m).testTag("devices-removed")) }

        oldPhones.forEach { old ->
            SettingsGroup {
                Column(Modifier.padding(horizontal = Space.m, vertical = Space.s), verticalArrangement = Arrangement.spacedBy(Space.s)) {
                    if (state.filesOwed > 0) {
                        // Never while photos are still to come from it.
                        Text(
                            if (state.filesOwed == 1) "One photo is still to come from your other phone. Keep it until it's here."
                            else "${state.filesOwed} photos are still to come from your other phone. Keep it until they're here.",
                            style = Look.body.copy(color = Palette.Ink2),
                        )
                    } else {
                        Text("Is your old ${ThisDevice.word} gone? Remove it.", style = Look.item)
                        if (recovered) Text(SettingsWords.BACKUP_FIRST, style = Look.small.copy(color = Palette.Ink2))
                        Row(horizontalArrangement = Arrangement.spacedBy(Space.s), verticalAlignment = Alignment.CenterVertically) {
                            QuietOutlineButton(text = DeviceRemovalWords.button(nameOf(old)), onClick = { ask(old) })
                            TextButton(onClick = ::answerOffer) { Text("Keep it", style = Look.item.copy(color = Palette.Ink2)) }
                        }
                    }
                }
            }
        }

        if (canRemove) {
            SettingsGroup(footer = "Hold it next to this one: your home goes straight across.") {
                IconRow(
                    icon = Icons.Outlined.PhoneAndroid,
                    title = "Set up a new phone of mine",
                    onClick = onStartNewPhoneOfMine,
                    modifier = Modifier.testTag("devices-new-phone-of-mine"),
                )
            }
        }

        SettingsGroup(
            footer = failure ?: if (state.isChild) SettingsWords.CHILD_CANT_REMOVE else null,
            footerColor = if (failure != null) Palette.Error else Palette.Ink2,
        ) {
            devices.forEachIndexed { idx, d ->
                val seen = SettingsWords.lastSeen(d.lastEntryAt, LocalDate.now(state.timeZone), state.timeZone)
                // A phone that has never caught up holds the household's queue back: said on its row, in ink 2.
                val behind = state.holdingBack[d.device]?.let { raw ->
                    val day = runCatching { org.homefellow.app.today.TodayWords.monthDay(LocalDate.parse(raw.take(10))) }.getOrNull() ?: raw.take(10)
                    "Hasn't caught up since $day"
                }
                val whose = SettingsWords.whose(d.node, d.shared, d.person?.let { state.person(it)?.name }, d.adult)
                // The hub's page opens for anyone who can change things (its address is this phone's own).
                val opens = d.thisDevice || canRemove || (d.node && !state.cannotChange)
                val row: @Composable () -> Unit = {
                    SettingsRow(
                        title = nameOf(d),
                        detail = SettingsWords.deviceLine(d.thisDevice, whose, seen, behind),
                        chevron = false,
                        onClick = if (opens) ({ if (d.thisDevice && !d.node) thisDeviceSheet = true else onOpenDevice(d) }) else null,
                        // Each device's kind in the icon column the add rows use, so the group shares one text edge;
                        // the row on the card's own fill, "this phone" said in words, never a second ground (T53).
                        icon = when {
                            d.node || d.shared || d.familyScreen -> Icons.Outlined.Tv
                            d.thisDevice && org.homefellow.app.ThisDevice.word == "tablet" -> Icons.Outlined.TabletAndroid
                            else -> Icons.Outlined.PhoneAndroid
                        },
                        modifier = Modifier
                            .background(Palette.White)
                            .semantics { if (canRemove && !d.thisDevice) contentDescription = "${nameOf(d)}. Swipe left for Remove." },
                    )
                }
                if (canRemove && !d.thisDevice) {
                    val swipe = rememberSwipeToDismissBoxState(
                        confirmValueChange = { v ->
                            if (v == SwipeToDismissBoxValue.EndToStart) ask(d)
                            false
                        },
                    )
                    SwipeToDismissBox(
                        state = swipe,
                        enableDismissFromStartToEnd = false,
                        backgroundContent = {
                            // Only while swiped: nothing red at the card's corners at rest.
                            if (swipe.dismissDirection == SwipeToDismissBoxValue.EndToStart) {
                                Box(
                                    Modifier.fillMaxSize().background(Palette.Error).padding(horizontal = Space.m),
                                    contentAlignment = Alignment.CenterEnd,
                                ) { Text("Remove", style = Look.item.copy(color = Palette.White)) }
                            }
                        },
                    ) { row() }
                } else {
                    row()
                }
                RowDivider(afterIcon = true)
            }
            if (canRemove) {
                IconRow(
                    icon = Icons.Filled.Add,
                    title = org.homefellow.app.setup.NearWords.ADD_SIDE_BY_SIDE,
                    onClick = onStartAdmit,
                    modifier = Modifier.testTag("devices-add-side-by-side"),
                )
            }
        }

        // On a tablet that isn't the household's: this device's own family-screen page.
        val me = devices.firstOrNull { it.thisDevice }
        if (me != null && !state.shared && !state.cannotChange && org.homefellow.app.setup.DeviceKind.canBeFamilyScreen(org.homefellow.app.setup.DeviceKind.type)) {
            SettingsGroup {
                SettingsRow(
                    title = "Family screen on this ${ThisDevice.word}",
                    value = if (me.familyScreen) "On" else "Off",
                    onClick = { onOpenDevice(me) },
                    modifier = Modifier.testTag("devices-family-screen"),
                )
            }
        }
    }

    if (showInviteDialog) {
        InviteLinkDialog(
            model = model,
            context = context,
            onSideBySide = { adult ->
                showInviteDialog = false
                onStartAdmitFromInvite(adult)
            },
            onDismiss = {
                showInviteDialog = false
                reloadKey += 1
            },
        )
    }

    if (thisDeviceSheet) {
        ThisDeviceSheet(
            model = model,
            owed = maxOf(missingFiles, state.filesOwed),
            onDismiss = {
                thisDeviceSheet = false
                reloadKey += 1
            },
        )
    }

    if (cantRemove) {
        AlertDialog(
            onDismissRequest = { cantRemove = false },
            containerColor = Palette.Sheet,
            title = { Text(SettingsWords.REMOVING_NEEDS_CONNECTION, style = Look.lead) },
            confirmButton = { TextButton(onClick = { cantRemove = false }) { Text("OK", style = Look.heading.copy(color = Palette.Ink)) } },
        )
    }

    removing?.let { target ->
        val name = nameOf(target)
        ConfirmAlertDialog(
            title = DeviceRemovalWords.title(name),
            message = DeviceRemovalWords.message(state.household, target.adult),
            confirmLabel = DeviceRemovalWords.button(name),
            destructive = true,
            onConfirm = {
                removing = null
                scope.launch {
                    try {
                        model.save(DeviceRequests.remove(target.device))
                        failure = null
                        // No Undo: a removed phone can come back only with a new invite.
                        removedLine = SettingsWords.removed(name)
                        if (target.person != null && target.person == state.thisPersonId) answerOffer()
                        reloadKey += 1
                    } catch (e: CoreRefusal) {
                        if (e.refusalCode.isNoConnection) cantRemove = true else failure = e.words(CoreAction.RemovingPhone)
                    }
                }
            },
            onDismiss = { removing = null },
        )
    }
}

/** A row that does something at once: Material's symbol, then its name (Set up a new phone of mine, Add a device side by side). */
@Composable
private fun IconRow(icon: ImageVector, title: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clickable(onClick = onClick)
            .padding(horizontal = Space.m, vertical = Space.s),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        Icon(icon, contentDescription = null, tint = Palette.Ink)
        Text(title, style = Look.item)
    }
}

/**
 * This device, from its row in Devices (iOS `ThisPhoneSheet`): whether every photo is here, and Bring photos from
 * another phone, which shows this device's code so one of the family's phones held next to it sends what it lacks.
 */
@Composable
private fun ThisDeviceSheet(model: HomeModel, owed: Int, onDismiss: () -> Unit) {
    var holding by remember { mutableStateOf(false) }
    if (holding) {
        SideBySideRefillDialog(model = model, onDismiss = { model.pairing.cancelNearJoin(); holding = false })
        return
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        title = { Text("This ${ThisDevice.word}", style = Look.title) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Space.s)) {
                Text(SettingsWords.photosHere(owed), style = Look.body.copy(color = Palette.Ink2), modifier = Modifier.testTag("this-device-photos"))
                QuietOutlineButton(text = SettingsWords.BRING_PHOTOS, onClick = { holding = true })
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text("Done", style = Look.heading.copy(color = Palette.Ink)) } },
    )
}

/**
 * A device's page (docs/app.md section 20; iOS `DevicePage`): Role, Shared by the household (a switch for a device
 * that isn't a grown-up's), a shared device's Name, Family screen (Always on for a shared device; a switch on
 * someone's own tablet; none on a phone or computer), and while that's on what it shows, what a shared device can do
 * with the Grown-ups' code, and Resting and night; then Remove. This phone's own page is reached only on a tablet.
 */
@Composable
internal fun DevicePageScreen(
    model: HomeModel,
    deviceId: String,
    isThis: Boolean,
    adult: Boolean,
    onBack: () -> Unit,
    node: Boolean = false,
    /** The device's kind (`device_type`): a phone or a computer is never offered shared or a family screen. */
    deviceType: String = "unknown",
    onOpenRestingPhotos: () -> Unit = {},
) {
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val canBeScreen = org.homefellow.app.setup.DeviceKind.canBeFamilyScreen(deviceType)

    var settings by remember(deviceId) { mutableStateOf<DeviceSettingsData?>(null) }
    var failure by remember(deviceId) { mutableStateOf<String?>(null) }
    var reloadKey by remember { mutableIntStateOf(0) }
    var renaming by remember { mutableStateOf(false) }
    var settingCode by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf(false) }
    var picking by remember { mutableStateOf<NightTime?>(null) }

    val grownUp = !state.cannotChange && !state.isChild && !state.shared

    LaunchedEffect(deviceId, state.coreRevision, reloadKey) {
        try {
            settings = model.read(DeviceRequests.settings(deviceId))
        } catch (_: CoreRefusal) {
            // An ordinary wait: the page fills when it arrives, with nothing said.
        }
    }

    fun change(change: DeviceChange) {
        scope.launch {
            try {
                model.save(DeviceRequests.change(deviceId, change))
                failure = null
                reloadKey += 1
            } catch (e: CoreRefusal) {
                failure = e.deviceSettingsWords()
            }
        }
    }

    fun calendar(id: String, shownAs: ShownAs) {
        scope.launch {
            try {
                model.save(DeviceRequests.calendar(deviceId, id, shownAs))
                reloadKey += 1
            } catch (e: CoreRefusal) {
                failure = e.savingWords()
            }
        }
    }

    fun setCode(code: String) {
        scope.launch {
            try {
                model.save(DeviceRequests.code(deviceId, code))
                reloadKey += 1
            } catch (e: CoreRefusal) {
                failure = e.savingWords()
            }
        }
    }

    fun remove() {
        scope.launch {
            try {
                model.save(DeviceRequests.remove(deviceId))
                onBack()
            } catch (e: CoreRefusal) {
                failure = if (e.refusalCode.isNoConnection) "Removing a device needs a connection." else e.words(CoreAction.RemovingPhone)
            }
        }
    }

    val s = settings
    val removable = s != null && !isThis && grownUp
    SettingsPage(title = s?.name ?: "", onBack = onBack) {
        // A refused setting is said on the page itself; with Remove on the page, at Remove's foot instead.
        if (!removable) FailedLine(failure)
        if (node || s?.node == true) {
            // The household's always-on Homefellow: what it may write, and where this phone finds it.
            HubDeviceSections(
                model = model,
                deviceId = deviceId,
                settings = s,
                isGrownUp = grownUp,
                cannotChange = state.cannotChange,
                onChanged = { reloadKey += 1 },
                onError = { failure = it },
            )
        } else if (s != null) {
            // Another phone or a computer is never a family screen: no switch, and it can't be made the household's.
            val otherPhone = !isThis && !canBeScreen
            SettingsGroup(footer = if (otherPhone) null else SettingsWords.familyScreenFooter(s.shared)) {
                SettingsRow(title = "Role", value = SettingsWords.role(s.shared, if (isThis) state.role == "adult" || state.role == "grown_up" else adult))
                if (!isThis && !adult && grownUp && (!otherPhone || s.shared)) {
                    RowDivider()
                    SettingsSwitchRow(
                        title = "Shared by the household",
                        detail = SettingsWords.sharedLine(s.shared),
                        checked = s.shared,
                        onChange = { change(DeviceChange(shared = it)) },
                    )
                }
                if (s.shared && grownUp) {
                    RowDivider()
                    SettingsRow(title = "Name", value = s.name, chevron = false, onClick = { renaming = true })
                }
                if (!otherPhone) {
                    RowDivider()
                    if (s.shared) {
                        SettingsRow(title = "Family screen", value = "Always on")
                    } else {
                        SettingsSwitchRow(title = "Family screen", checked = s.familyScreen, onChange = { change(DeviceChange(familyScreen = it)) })
                    }
                }
            }

            if ((s.familyScreen || s.shared) && !otherPhone) {
                // What it shows: each calendar, never more than its phone shares.
                SettingsGroup(heading = "What it shows", footer = SettingsWords.NEVER_MORE) {
                    if (s.calendars.isEmpty()) SettingsRow(title = SettingsWords.NO_CALENDARS, titleColor = Palette.Ink2)
                    s.calendars.forEachIndexed { i, cal ->
                        CalendarShownRow(cal = cal, onChoose = { calendar(cal.calendar, it) })
                        if (i < s.calendars.lastIndex) RowDivider()
                    }
                }
                SettingsGroup(footer = SettingsWords.eventsEditFooter(s.eventsEdit)) {
                    if (state.choresEnabled) SettingsSwitchRow("Chores and stars", s.chores, { change(DeviceChange(chores = it)) })
                    else SettingsRow(title = "Chores and stars", value = "Off in Household apps", titleColor = Palette.Ink2)
                    RowDivider()
                    if (state.listsEnabled) SettingsSwitchRow("Lists", s.lists, { change(DeviceChange(lists = it)) })
                    else SettingsRow(title = "Lists", value = "Off in Household apps", titleColor = Palette.Ink2)
                    RowDivider()
                    SettingsSwitchRow("To-dos due today", s.todos, { change(DeviceChange(todos = it)) })
                    RowDivider()
                    ChoiceRow(
                        title = "Adding events on this screen",
                        value = SettingsWords.eventsEditLabel(s.eventsEdit),
                        options = EventAccess.entries.map { it.wire to SettingsWords.eventsEditLabel(it.wire) },
                        selected = s.eventsEdit,
                        onChoose = { change(DeviceChange(events = EventAccess.entries.first { choice -> choice.wire == it })) },
                    )
                }
                SettingsGroup(heading = "Never on a shared device") {
                    SettingsWords.NEVER_ON_SHARED.forEach { MarkIconRow(Icons.Outlined.VisibilityOff, it) }
                }
                if (s.shared) {
                    SettingsGroup(heading = "Anyone at it can") {
                        SettingsWords.anyoneCan(s.eventsEdit).forEach { (t, sub) -> MarkIconRow(Icons.Filled.Check, t, sub, tint = Palette.Ink) }
                    }
                    SettingsGroup(heading = "With a grown-up's code") {
                        SettingsWords.withCode(s.eventsEdit).forEach { MarkIconRow(Icons.Outlined.Lock, it) }
                        RowDivider()
                        SettingsRow(
                            title = "Grown-ups' code",
                            value = if (s.codeSet) "••••" else "Set a code",
                            chevron = false,
                            onClick = if (grownUp) ({ settingCode = true }) else null,
                            modifier = Modifier.testTag("device-code"),
                        )
                    }
                    SettingsGroup(heading = "Only on a phone") {
                        SettingsWords.ONLY_ON_A_PHONE.forEach { MarkIconRow(Icons.Outlined.PhoneAndroid, it) }
                    }
                }
                SettingsGroup(heading = "Resting and night", footer = SettingsWords.NIGHT_FOOTER) {
                    ChoiceRow(
                        title = "Rests after",
                        value = SettingsWords.restMinutes(s.restsAfter),
                        options = SettingsRules.REST_MINUTE_OPTIONS.map { it.toString() to SettingsWords.restMinutes(it) },
                        selected = s.restsAfter.toString(),
                        onChoose = { change(DeviceChange(restsAfter = it.toInt())) },
                    )
                    RowDivider()
                    if (isThis) {
                        val photos = remember(reloadKey) { org.homefellow.app.screen.RestingPhotosStore.loadState(context) }
                        SettingsRow(
                            title = "While resting, shows",
                            value = org.homefellow.app.screen.RestingPhotoRules.summary(photos.enabled, photos.files.size, photos.intervalSeconds),
                            onClick = onOpenRestingPhotos,
                        )
                    } else {
                        SettingsRow(title = "While resting, shows", value = SettingsWords.RESTING_OTHER)
                    }
                    RowDivider()
                    SettingsRow(title = "Night starts", value = SettingsWords.clock(s.nightFrom), chevron = false, onClick = { picking = NightTime.Start })
                    RowDivider()
                    SettingsRow(title = "Night ends", value = SettingsWords.clock(s.nightTo), chevron = false, onClick = { picking = NightTime.End })
                }
            }
        }

        if (removable && s != null) {
            SettingsGroup(footer = failure, footerColor = Palette.Error) {
                SettingsRow(
                    title = DeviceRemovalWords.button(s.name),
                    titleColor = Palette.Error,
                    chevron = false,
                    onClick = { if (state.offline) failure = SettingsWords.REMOVING_NEEDS_CONNECTION else removing = true },
                    modifier = Modifier.testTag("device-remove"),
                )
            }
        }
    }

    val current = settings
    if (renaming && current != null) {
        NameDialog(initial = current.name, onSave = { renaming = false; change(DeviceChange(name = it)) }, onDismiss = { renaming = false })
    }
    if (settingCode) {
        PinCodeDialog(hasExisting = current?.codeSet == true, onSave = { settingCode = false; setCode(it) }, onClear = null, onDismiss = { settingCode = false })
    }
    picking?.let { field ->
        val minutes = if (field == NightTime.Start) current?.nightFrom ?: (21 * 60) else current?.nightTo ?: (6 * 60 + 30)
        TimeDialog(
            title = if (field == NightTime.Start) "Night starts" else "Night ends",
            minutes = minutes,
            onDone = { minutes ->
                picking = null
                change(if (field == NightTime.Start) DeviceChange(nightFrom = minutes) else DeviceChange(nightTo = minutes))
            },
            onDismiss = { picking = null },
        )
    }
    if (removing && current != null) {
        ConfirmAlertDialog(
            title = DeviceRemovalWords.title(current.name),
            message = DeviceRemovalWords.message(state.household, adult),
            confirmLabel = DeviceRemovalWords.button(current.name),
            destructive = true,
            onConfirm = { removing = false; remove() },
            onDismiss = { removing = false },
        )
    }
}

/** A calendar on a screen: its colour, its name, and a menu of Everything, Busy only or Off (never more than shared). */
@Composable
private fun CalendarShownRow(cal: ScreenCalendarItem, onChoose: (ShownAs) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 52.dp)
                .clickable { open = true }
                .padding(horizontal = Space.m, vertical = Space.s),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.s),
        ) {
            Box(Modifier.size(10.dp).clip(CircleShape).background(Palette.calendarColor(cal.colour)))
            Text(cal.name, style = Look.item, modifier = Modifier.weight(1f))
            Text(SettingsWords.shown(cal.shownAs), style = Look.body.copy(color = Palette.Ink2))
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }, modifier = Modifier.align(Alignment.TopEnd)) {
            ShownAs.entries.forEach { choice ->
                val enabled = when (choice) {
                    ShownAs.Everything -> cal.sharedAs == "everything"
                    ShownAs.BusyOnly -> cal.sharedAs == "everything" || cal.sharedAs == "busy_only"
                    ShownAs.Off -> true
                }
                DropdownMenuItem(
                    text = { Text(choice.label) },
                    enabled = enabled,
                    trailingIcon = if (cal.shownAs == choice.wireValue) ({ Icon(Icons.Filled.Check, null, tint = Palette.Ink) }) else null,
                    onClick = { open = false; onChoose(choice) },
                )
            }
        }
    }
}

/** A row whose value is one of a few choices, chosen from a menu (the iPhone's Picker in a Form). */
@Composable
internal fun ChoiceRow(title: String, value: String, options: List<Pair<String, String>>, selected: String, onChoose: (String) -> Unit) {
    val haptics = org.homefellow.app.design.rememberHaptics()
    var open by remember { mutableStateOf(false) }
    Box {
        SettingsRow(title = title, value = value, chevron = false, onClick = { open = true })
        DropdownMenu(expanded = open, onDismissRequest = { open = false }, modifier = Modifier.align(Alignment.TopEnd)) {
            options.forEach { (wire, label) ->
                DropdownMenuItem(
                    text = { Text(label) },
                    trailingIcon = if (wire == selected) ({ Icon(Icons.Filled.Check, null, tint = Palette.Ink) }) else null,
                    onClick = { open = false; if (wire != selected) { haptics.selection(); onChoose(wire) } },
                )
            }
        }
    }
}

@Composable
private fun MarkIconRow(icon: ImageVector, title: String, detail: String? = null, tint: androidx.compose.ui.graphics.Color = Palette.Ink2) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 44.dp)
            .padding(horizontal = Space.m, vertical = Space.xs)
            .semantics(mergeDescendants = true) {},
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
        Column(Modifier.weight(1f)) {
            Text(title, style = Look.item)
            if (detail != null) Text(detail, style = Look.body.copy(color = Palette.Ink2))
        }
    }
}

/** A shared device's Name: "The kitchen screen", never saved empty. */
@Composable
private fun NameDialog(initial: String, onSave: (String) -> Unit, onDismiss: () -> Unit) {
    var draft by remember { mutableStateOf(initial) }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        title = { Text("Name", style = Look.lead) },
        text = {
            OutlinedTextField(
                value = draft,
                onValueChange = { draft = it },
                placeholder = { Text("The kitchen screen") },
                singleLine = true,
                modifier = Modifier.testTag("device-name-field"),
            )
        },
        confirmButton = {
            TextButton(enabled = draft.isNotBlank(), onClick = { onSave(draft.trim()) }) {
                Text("Save", style = Look.heading.copy(color = if (draft.isNotBlank()) Palette.Ink else Palette.Ink3))
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel", style = Look.heading.copy(color = Palette.Ink2)) } },
    )
}

/** Night starts / Night ends: Material's time picker, any hour and minute. */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun TimeDialog(title: String, minutes: Int, onDone: (Int) -> Unit, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val picker = rememberTimePickerState(
        initialHour = minutes.coerceIn(0, 1439) / 60,
        initialMinute = minutes.coerceIn(0, 1439) % 60,
        is24Hour = android.text.format.DateFormat.is24HourFormat(context),
    )
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        title = { Text(title, style = Look.lead) },
        text = {
            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                TimePicker(
                    state = picker,
                    colors = TimePickerDefaults.colors(
                        selectorColor = Palette.Ink,
                        timeSelectorSelectedContainerColor = Palette.Line,
                        timeSelectorSelectedContentColor = Palette.Ink,
                        periodSelectorSelectedContainerColor = Palette.Line,
                        periodSelectorSelectedContentColor = Palette.Ink,
                    ),
                )
            }
        },
        confirmButton = { TextButton(onClick = { onDone(picker.hour * 60 + picker.minute) }) { Text("Done", style = Look.heading.copy(color = Palette.Ink)) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel", style = Look.heading.copy(color = Palette.Ink2)) } },
    )
}

/**
 * The grown-ups' code (iOS `CodeSheet`): "Grown-ups' code" with its line, four dots filling as digits are typed on
 * the number pad, Next, then "Once more" and Set code; a mismatch says "Those didn't match. Try again." It can be
 * replaced, never cleared, and nobody sees it again.
 */
@Composable
internal fun PinCodeDialog(
    hasExisting: Boolean,
    onSave: (String) -> Unit,
    @Suppress("UNUSED_PARAMETER") onClear: (() -> Unit)? = null,
    onDismiss: () -> Unit,
) {
    var first by remember { mutableStateOf("") }
    var again by remember { mutableStateOf("") }
    var confirming by remember { mutableStateOf(false) }
    var mismatch by remember { mutableStateOf(false) }
    val typed = if (confirming) again else first
    val focus = remember { FocusRequester() }
    LaunchedEffect(confirming) { runCatching { focus.requestFocus() } }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        title = { Text(if (confirming) "Once more" else "Grown-ups' code", style = Look.lead) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Space.m), horizontalAlignment = Alignment.CenterHorizontally) {
                if (!confirming) Text(SettingsWords.CODE_LINE, style = Look.body.copy(color = Palette.Ink2))
                Box(contentAlignment = Alignment.Center) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(Space.m),
                        modifier = Modifier.semantics { contentDescription = "${typed.length} of 4 digits" },
                    ) {
                        repeat(4) { i ->
                            Box(
                                Modifier
                                    .size(18.dp)
                                    .clip(CircleShape)
                                    .background(if (i < typed.length) Palette.Ink else androidx.compose.ui.graphics.Color.Transparent)
                                    .border(1.5.dp, Palette.Ink, CircleShape),
                            )
                        }
                    }
                    BasicTextField(
                        value = typed,
                        onValueChange = { v ->
                            val digits = v.filter(Char::isDigit).take(4)
                            mismatch = false
                            if (confirming) again = digits else first = digits
                        },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword),
                        singleLine = true,
                        textStyle = Look.item.copy(color = androidx.compose.ui.graphics.Color.Transparent),
                        cursorBrush = androidx.compose.ui.graphics.SolidColor(androidx.compose.ui.graphics.Color.Transparent),
                        modifier = Modifier.matchParentSizeCompat().focusRequester(focus).testTag("code-field"),
                    )
                }
                if (mismatch) Text(SettingsWords.CODE_MISMATCH, style = Look.body.copy(color = Palette.Error))
            }
        },
        confirmButton = {
            TextButton(
                enabled = typed.length == 4,
                onClick = {
                    when {
                        !confirming -> { confirming = true; again = "" }
                        again == first -> onSave(first)
                        else -> { mismatch = true; again = "" }
                    }
                },
                modifier = Modifier.testTag("code-next"),
            ) {
                Text(if (confirming) "Set code" else "Next", style = Look.heading.copy(color = if (typed.length == 4) Palette.Ink else Palette.Ink3))
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel", style = Look.heading.copy(color = Palette.Ink2)) } },
    )
}

/** The hidden field covers the dots, so a tap on them brings up the number pad. */
private fun Modifier.matchParentSizeCompat(): Modifier = this.size(width = 160.dp, height = 28.dp)

/**
 * Reusable invite panel (used in Settings -> Devices, onboarding's "Invite the other parent" step,
 * and Today's invite offer). Matches iOS `InviteContent`:
 * - Dynamic heading ("Invite Jo" / "Invite someone")
 * - Send a link (Share sheet + Copy)
 * - Show a code to scan (crisp QR code of `homefellow://join?invite=…` via `nearQrMatrix` + `QrCodeCanvas`)
 * - Optional "They're here with me" side-by-side shortcut
 * - Live detection when a new device joins while open
 */
@Composable
internal fun InvitePanel(
    model: HomeModel,
    context: Context,
    allowChildToggle: Boolean = true,
    onSideBySide: ((adult: Boolean) -> Unit)? = null,
    onDone: () -> Unit,
    doneLabel: String = "Later",
) {
    // docs/app.md section 5 and Settings' Invite someone (iOS `InviteContent`): "Invite Jo" or "Invite someone",
    // the line, what a grown-up will be able to do; Send a link (the share sheet; setup ends once it's sent), They're
    // here with me, Show a code to scan (the code large, with Done), and Later. From Settings, "Who's it for?" first.
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()
    var forAdult by remember { mutableStateOf<Boolean?>(if (allowChildToggle) null else true) }
    var inviteCode by remember { mutableStateOf<String?>(null) }
    var inviteQr by remember { mutableStateOf<QrMatrix?>(null) }
    var showQr by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var devicesAtOpen by remember { mutableStateOf<Set<String>?>(null) }
    var joinedDeviceName by remember { mutableStateOf<String?>(null) }
    val shareLauncher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        // The share sheet closed with the link on its way: the invite is done (iOS finishes on a completed share).
        onDone()
    }

    val adult = forAdult
    if (adult == null) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("Who's it for?", style = Look.title)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                QuietOutlineButton(text = "A grown-up's phone", onClick = { forAdult = true })
                QuietOutlineButton(text = "A child's device", onClick = { forAdult = false })
            }
            TextButton(onClick = onDone, modifier = Modifier.align(Alignment.CenterHorizontally)) {
                Text(doneLabel, style = Look.heading.copy(color = Palette.Ink2))
            }
        }
        return
    }

    val otherGrownUps = remember(state.people, state.thisPersonId) {
        state.people.filter { !it.gone && it.kind == "adult" && it.id != state.thisPersonId }.map { it.name }
    }
    val (heading, subtitle) = remember(otherGrownUps, adult) {
        SetupParityLogic.inviteCopy(otherGrownUps, forChild = !adult)
    }

    // Watch for a new device joining while this panel is open (matches iOS InviteContent.lookForTheJoin).
    LaunchedEffect(state.coreRevision) {
        if (joinedDeviceName != null) return@LaunchedEffect
        val list = runCatching {
            model.read(DeviceRequests.devices)
                .filter { !it.thisDevice && it.isActive && !it.person.isNullOrBlank() }
        }.getOrNull() ?: return@LaunchedEffect
        val before = devicesAtOpen
        if (before == null) {
            devicesAtOpen = list.map { it.device }.toSet()
        } else {
            val newcomer = list.firstOrNull { it.device !in before }
            if (newcomer != null) {
                joinedDeviceName = newcomer.name
            }
        }
    }

    /** Makes the invite the first time it's needed; says so in one line when there's no connection. */
    suspend fun ensureInvite(): String? {
        inviteCode?.let { return it }
        busy = true
        error = null
        return try {
            val code = model.perform(DeviceRequests.invite(adult))
            inviteCode = code
            val link = org.homefellow.app.setup.InviteLink.url(code)
            inviteQr = withContext(Dispatchers.Default) {
                runCatching { nearQrMatrix(link) }.getOrNull()
            }
            code
        } catch (e: CoreRefusal) {
            error = e.words(CoreAction.Inviting) ?: "Inviting needs a connection."
            null
        } catch (_: Exception) {
            error = "Inviting needs a connection."
            null
        } finally {
            busy = false
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (joinedDeviceName != null) {
            Text("$joinedDeviceName joined.", style = Look.title)
            PrimarySunButton(
                text = "Done",
                onClick = onDone,
                modifier = Modifier.fillMaxWidth(),
            )
            return@Column
        }

        Text(heading, style = Look.title)
        Text(subtitle, style = Look.body.copy(color = Palette.Ink2))
        if (adult) {
            Text(org.homefellow.app.setup.SetupWords.GROWN_UP_CAN, style = Look.body.copy(color = Palette.Ink2))
        }
        // Inviting needs a connection: an ordinary wait, said in ink 2.
        error?.let { Text(it, style = Look.body.copy(color = Palette.Ink2), modifier = Modifier.testTag("invite-failure")) }

        PrimarySunButton(
            text = "Send a link",
            enabled = !busy,
            onClick = {
                scope.launch {
                    val code = ensureInvite() ?: return@launch
                    val link = org.homefellow.app.setup.InviteLink.url(code)
                    val share = Intent(Intent.ACTION_SEND).apply {
                        type = "text/plain"
                        putExtra(Intent.EXTRA_SUBJECT, org.homefellow.app.setup.SetupWords.shareMessage(state.household))
                        putExtra(Intent.EXTRA_TEXT, SetupParityLogic.shareMessage(state.household, link))
                    }
                    runCatching { shareLauncher.launch(Intent.createChooser(share, null)) }
                }
            },
            modifier = Modifier.fillMaxWidth().testTag("invite-send"),
        )
        if (onSideBySide != null) {
            QuietOutlineButton(
                text = "They're here with me",
                onClick = { onSideBySide(adult) },
                modifier = Modifier.fillMaxWidth().testTag("invite-side-by-side"),
            )
        }
        QuietOutlineButton(
            text = "Show a code to scan",
            enabled = !busy,
            onClick = {
                scope.launch {
                    val code = ensureInvite()
                    if (code != null && inviteQr != null) showQr = true
                }
            },
            modifier = Modifier.fillMaxWidth().testTag("invite-show-code"),
        )
        TextButton(
            onClick = onDone,
            modifier = Modifier.align(Alignment.CenterHorizontally),
        ) {
            Text(doneLabel, style = Look.heading.copy(color = Palette.Ink2))
        }
    }

    if (showQr && inviteQr != null) {
        // "Show a code to scan": the code large in the middle, the line under it, and Done (back to the invite).
        androidx.compose.ui.window.Dialog(
            onDismissRequest = { showQr = false },
            properties = SheetScrim.dialogProperties,
        ) {
            SheetScrim.PageWindow()
            Column(
                modifier = Modifier.fillMaxSize().background(Palette.Sheet).statusBarsPadding().navigationBarsPadding().padding(Space.margin),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(Space.l),
            ) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    TextButton(onClick = { showQr = false }) { Text("Done", style = Look.heading) }
                }
                Spacer(Modifier.weight(1f))
                Box(
                    modifier = Modifier
                        .background(androidx.compose.ui.graphics.Color.White, RoundedCornerShape(16.dp))
                        .padding(Space.m),
                ) {
                    QrCodeCanvas(inviteQr!!, Modifier.size(268.dp).testTag("invite-qr"))
                }
                Text(
                    org.homefellow.app.setup.SetupWords.scanLine(otherGrownUps, child = !adult),
                    style = Look.body.copy(color = Palette.Ink2),
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.weight(1f))
            }
        }
    }
}

/** Generate a single-use invite link/code (`invite` command) with QR code, Copy, and Android Share Sheet. */
@Composable
internal fun InviteLinkDialog(
    model: HomeModel,
    context: Context,
    allowChildToggle: Boolean = true,
    onSideBySide: ((adult: Boolean) -> Unit)? = null,
    onDismiss: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        text = {
            Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
                InvitePanel(
                    model = model,
                    context = context,
                    allowChildToggle = allowChildToggle,
                    onSideBySide = onSideBySide,
                    onDone = onDismiss,
                    doneLabel = "Done",
                )
            }
        },
        confirmButton = {},
    )
}

/**
 * Member-device side-by-side refill dialog (`load_near` + `missing_files`): shows this device's
 * `hfnear2:` QR code so another phone in the household can scan it (Settings -> Add a device side by side)
 * and send missing photos or a fresh household copy. Matches iOS `ThisDeviceSheet`.
 */
@Composable
internal fun SideBySideRefillDialog(
    model: HomeModel,
    onDismiss: () -> Unit,
) {
    val state by model.state.collectAsState()
    LaunchedEffect(Unit) {
        model.pairing.startRefillNearJoin(onFinished = onDismiss)
    }
    DisposableEffect(Unit) {
        onDispose { model.pairing.cancelNearJoin() }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        title = { Text(SettingsWords.BRING_PHOTOS, style = Look.lead) },
        text = {
            Column(
                modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                when (val nj = state.nearJoin) {
                    NearJoinState.Idle, NearJoinState.Starting -> {
                        Text("Getting a code ready…", style = Look.body.copy(color = Palette.Ink2))
                    }
                    is NearJoinState.Showing -> {
                        Text(
                            "On a device that's already in your home, open Settings, Devices, and tap Add a device side by side. Then scan this code.",
                            style = Look.body.copy(color = Palette.Ink2),
                            textAlign = TextAlign.Center,
                        )
                        Box(
                            Modifier
                                .background(Palette.White, RoundedCornerShape(16.dp))
                                .border(1.dp, Palette.Line, RoundedCornerShape(16.dp))
                                .padding(12.dp),
                        ) {
                            QrCodeCanvas(nj.qr, Modifier.size(200.dp))
                        }
                    }
                    is NearJoinState.AskingOther -> {
                        Text("Confirm on the other phone…", style = Look.item)
                        nj.digits?.let { digits ->
                            Text(
                                text = digits,
                                style = Look.onest(32.sp, FontWeight.Bold, Palette.Ink),
                            )
                        }
                    }
                    is NearJoinState.Copy -> {
                        Text("Bringing household copy across…", style = Look.item)
                        if (nj.total > 0) {
                            InkProgress(progress = (nj.have.toFloat() / nj.total.toFloat()).coerceIn(0f, 1f), modifier = Modifier.fillMaxWidth())
                        } else {
                        }
                    }
                    NearJoinState.Loading -> {
                        Text("Updating this ${ThisDevice.word}…", style = Look.item)
                    }
                    is NearJoinState.Photos -> {
                        Text("Bringing photos across (${nj.done} of ${nj.of})…", style = Look.item)
                        InkProgress(progress = if (nj.of > 0) (nj.done.toFloat() / nj.of.toFloat()).coerceIn(0f, 1f) else 1f, modifier = Modifier.fillMaxWidth())
                    }
                    is NearJoinState.Arrived -> {
                        Text(org.homefellow.app.setup.NearWords.UP_TO_DATE, style = Look.item)
                    }
                    is NearJoinState.Failed -> {
                        Text(nj.words, style = Look.body.copy(color = Palette.Error), textAlign = TextAlign.Center)
                        PrimarySunButton(
                            text = "Try again",
                            onClick = { model.pairing.startRefillNearJoin(onFinished = onDismiss) },
                        )
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("Close", style = Look.heading.copy(color = Palette.Accent))
            }
        },
    )
}
