package org.homefellow.app.settings

import org.homefellow.app.home.HouseholdChange
import org.homefellow.app.today.CalendarInfo
import org.homefellow.app.today.CalendarRequests
import org.homefellow.app.core.ShownAs
import androidx.compose.material.icons.outlined.MoveToInbox
import androidx.compose.material.icons.outlined.PersonAdd
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material.icons.outlined.People
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.WbCloudy
import androidx.compose.material.icons.outlined.Apps
import androidx.compose.material.icons.outlined.Home
import org.homefellow.app.design.PageLayout
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Home
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDefaults
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.material3.adaptive.layout.AnimatedPane
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffold
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffoldRole
import androidx.compose.material3.adaptive.layout.ThreePaneScaffoldDestinationItem
import androidx.compose.material3.adaptive.navigation.rememberListDetailPaneScaffoldNavigator
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.BuildConfig
import org.homefellow.app.HomeModel
import org.homefellow.app.ThisDevice
import org.homefellow.app.ask.AskTestingPrefs
import org.homefellow.app.ask.ForTestingTapTracker
import org.homefellow.app.ask.SmallModel
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.SectionHeading
import org.homefellow.app.design.Space
import org.homefellow.app.notify.NotificationHelper
import org.homefellow.app.screen.Pictures

internal sealed interface SettingsRoute {
    data object Root : SettingsRoute
    data class Devices(val openInvite: Boolean = false) : SettingsRoute
    data class DeviceDetail(val device: DeviceInfoItem) : SettingsRoute
    data class RestingPhotos(val device: DeviceInfoItem) : SettingsRoute
    data class AdmitDevice(val childrenOnly: Boolean = false, val fromInvite: Boolean = false, val mine: Boolean = false) : SettingsRoute
    data object People : SettingsRoute
    data object InviteSomeone : SettingsRoute
    data object MovingOut : SettingsRoute
    data object Recovery : SettingsRoute
    data object Calendars : SettingsRoute
    /** Household beside Settings' list (medium and wider): Name, Time zone and First day of the week, as the iPad's. */
    data object Household : SettingsRoute
    data object HouseholdName : SettingsRoute
    data object TimeZone : SettingsRoute
    data object HouseholdApps : SettingsRoute
    data object Weather : SettingsRoute
    data object AskUses : SettingsRoute
    data object AskTesting : SettingsRoute
    data object Licences : SettingsRoute
}

/**
 * Settings (docs/app.md section 20), over the whole screen from the household's picture as Android's own settings
 * are: the iPhone's rows, options, defaults, rules and words, in its order: The household, Calendars,
 * People and devices, Keeping it safe, Reminders, Ask, About (and For testing once unlocked). A child's device has
 * the household's rows with no way in and no Invite someone, Someone moving out or Recovery code; a removed device
 * only this device's name and About.
 */
@OptIn(androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)
@Composable
fun SettingsFullScreen(
    model: HomeModel,
    onBack: () -> Unit,
) {
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
        SettingsPanesContent(model, onBack, maxWidth)
    }
}

@OptIn(androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)
@Composable
private fun SettingsPanesContent(model: HomeModel, onBack: () -> Unit, width: androidx.compose.ui.unit.Dp) {
    val state by model.state.collectAsState()
    var route by remember { mutableStateOf<SettingsRoute>(SettingsRoute.Root) }

    // Open Devices directly when launched from a device notification (e.g. "Jo's phone joined").
    LaunchedEffect(state.openSettingsDevices) {
        if (state.openSettingsDevices) {
            route = SettingsRoute.Devices()
            model.navigation.consumeSettingsDevices()
        }
    }

    val tier = org.homefellow.app.app.LocalWindowTier.current
    val besidePages = tier.hasRail && !state.readOnlyBrowse && PageLayout.split(
        width, androidx.compose.ui.platform.LocalDensity.current.fontScale, org.homefellow.app.app.PanePlan.listWidth(tier, width),
    )

    fun back(from: SettingsRoute): SettingsRoute = when (from) {
        is SettingsRoute.DeviceDetail, is SettingsRoute.AdmitDevice -> SettingsRoute.Devices()
        is SettingsRoute.RestingPhotos -> SettingsRoute.DeviceDetail(from.device)
        else -> if (besidePages) SettingsPanes.parent(from) else SettingsRoute.Root
    }

    // From medium up, Settings is a list and its page side by side (LAYOUT-SYSTEM section 4: 50/50 at medium, the
    // sections at 360 beside the page wider), as Android's own Settings. A removed device's two rows stay one page.
    if (besidePages) {
        val first = SettingsPanes.first(grownUp = !state.cannotChange && !state.isChild && !state.shared)
        val shown = if (route is SettingsRoute.Root) first else route
        BackHandler(enabled = route !is SettingsRoute.Root) { route = back(route) }
        androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize().background(Palette.Cream)) {
            // Material's list-detail scaffold, both panes up: the sections (half the content at medium, 360 wider)
            // and the page.
            val directive = org.homefellow.app.app.paneDirective(tier, maxWidth, splitAtMedium = true)
            val navigator = rememberListDetailPaneScaffoldNavigator<Nothing>(
                scaffoldDirective = directive,
                initialDestinationHistory = listOf(ThreePaneScaffoldDestinationItem(ListDetailPaneScaffoldRole.Detail)),
            )
            ListDetailPaneScaffold(
                directive = navigator.scaffoldDirective,
                value = navigator.scaffoldValue,
                listPane = {
                    AnimatedPane {
                        Row(Modifier.fillMaxSize()) {
                            Box(Modifier.weight(1f).fillMaxHeight()) {
                                // Beside the rail, whose gear opens and closes Settings, the list needs no back arrow either.
                                CompositionLocalProvider(LocalSettingsPaneTop provides true) {
                                    SettingsRootScreen(
                                        model = model,
                                        onBack = onBack,
                                        onNavigate = { route = it },
                                        selected = SettingsPanes.section(shown),
                                        besidePages = true,
                                    )
                                }
                            }
                            androidx.compose.material3.VerticalDivider(color = Palette.Line)
                        }
                    }
                },
                detailPane = {
                    AnimatedPane {
                        // A section's own page has no back arrow beside its list; a page within it keeps one.
                        CompositionLocalProvider(LocalSettingsPaneTop provides SettingsPanes.isSection(shown)) {
                            SettingsRouteContent(route = shown, model = model, onRoute = { route = it }, besidePages = true)
                        }
                    }
                },
            )
        }
        return
    }

    BackHandler(enabled = route !is SettingsRoute.Root) { route = back(route) }

    if (route is SettingsRoute.Root) {
        SettingsRootScreen(model = model, onBack = onBack, onNavigate = { route = it })
    } else {
        SettingsRouteContent(route = route, model = model, onRoute = { route = it })
    }
}

/** A page of Settings other than its list of sections. */
@Composable
private fun SettingsRouteContent(
    route: SettingsRoute,
    model: HomeModel,
    onRoute: (SettingsRoute) -> Unit,
    besidePages: Boolean = false,
) {
    // Where a page's back arrow goes: the list on a phone; beside the list, the section it was opened from.
    val up: (SettingsRoute) -> SettingsRoute = { if (besidePages) SettingsPanes.parent(it) else SettingsRoute.Root }
    when (val r = route) {
        is SettingsRoute.Root -> Unit
        is SettingsRoute.Devices -> DevicesScreen(
            model = model,
            onBack = { onRoute(SettingsRoute.Root) },
            onOpenDevice = { dev -> onRoute(SettingsRoute.DeviceDetail(dev)) },
            onStartAdmit = { onRoute(SettingsRoute.AdmitDevice()) },
            onStartNewPhoneOfMine = { onRoute(SettingsRoute.AdmitDevice(mine = true)) },
            onStartAdmitFromInvite = { adult -> onRoute(SettingsRoute.AdmitDevice(childrenOnly = !adult, fromInvite = true)) },
            initialOpenInvite = r.openInvite,
        )
        is SettingsRoute.DeviceDetail -> DevicePageScreen(
            model = model,
            deviceId = r.device.device,
            isThis = r.device.thisDevice,
            adult = r.device.adult,
            onBack = { onRoute(SettingsRoute.Devices()) },
            node = r.device.node,
            deviceType = r.device.deviceType,
            onOpenRestingPhotos = { onRoute(SettingsRoute.RestingPhotos(r.device)) },
        )
        is SettingsRoute.RestingPhotos -> SettingsPage(title = "Resting photos", onBack = { onRoute(SettingsRoute.DeviceDetail(r.device)) }) {
            org.homefellow.app.screen.RestingPhotosSettingsCard(model)
        }
        is SettingsRoute.AdmitDevice -> AdmitDeviceScreen(
            model = model,
            onDone = { onRoute(SettingsRoute.Devices()) },
            onInviteWithLink = if (r.fromInvite) ({ onRoute(SettingsRoute.InviteSomeone) }) else null,
            childrenOnly = r.childrenOnly,
            mine = r.mine,
        )
        is SettingsRoute.People -> {
            val state by model.state.collectAsState()
            SettingsPage(title = "People", onBack = { onRoute(SettingsRoute.Root) }) {
                SettingsGroup { HouseholdRosterRows(state.people) }
            }
        }
        is SettingsRoute.InviteSomeone -> InviteSomeonePage(
            model = model,
            onBack = { onRoute(SettingsRoute.Root) },
            onSideBySide = { adult -> onRoute(SettingsRoute.AdmitDevice(childrenOnly = !adult, fromInvite = true)) },
        )
        is SettingsRoute.MovingOut -> MovingOutScreen(model = model, onBack = { onRoute(SettingsRoute.Root) })
        is SettingsRoute.Recovery -> RecoveryScreen(model = model, onBack = { onRoute(SettingsRoute.Root) })
        is SettingsRoute.Calendars -> SettingsCalendarsScreen(model = model, onBack = { onRoute(SettingsRoute.Root) })
        is SettingsRoute.Household -> HouseholdPage(model = model, onRoute = onRoute)
        is SettingsRoute.HouseholdName -> HouseholdNamePage(model = model, onBack = { onRoute(up(r)) })
        is SettingsRoute.TimeZone -> TimeZonePage(model = model, onBack = { onRoute(up(r)) })
        is SettingsRoute.HouseholdApps -> HouseholdAppsPage(model = model, onBack = { onRoute(SettingsRoute.Root) })
        is SettingsRoute.Weather -> WeatherPage(model = model, onBack = { onRoute(SettingsRoute.Root) })
        is SettingsRoute.AskUses -> AskModelSettingsScreen(model = model, onBack = { onRoute(SettingsRoute.Root) }, forTesting = false)
        is SettingsRoute.AskTesting -> AskModelSettingsScreen(model = model, onBack = { onRoute(SettingsRoute.Root) }, forTesting = true)
        is SettingsRoute.Licences -> LicencesScreen(onBack = { onRoute(SettingsRoute.Root) })
    }
}

/** Settings as a list and its page (medium and wider): which page shows first, and which row a page belongs to. */
internal object SettingsPanes {
    /**
     * Shown beside the list until a row is chosen: the first page, Household (Name, Time zone, First day of the
     * week), as the iPad opens; its Name waits for a tap. A device that can't change the household opens on the
     * first page it can, Devices (docs/app.md, Settings).
     */
    fun first(grownUp: Boolean): SettingsRoute = if (grownUp) SettingsRoute.Household else SettingsRoute.Devices()

    /** The list's row a page belongs to, to show it chosen. */
    fun section(route: SettingsRoute): SettingsRoute? = when (route) {
        is SettingsRoute.Root -> null
        is SettingsRoute.Devices, is SettingsRoute.DeviceDetail, is SettingsRoute.RestingPhotos,
        is SettingsRoute.AdmitDevice -> SettingsRoute.Devices()
        is SettingsRoute.HouseholdName, is SettingsRoute.TimeZone -> SettingsRoute.Household
        is SettingsRoute.AskTesting -> null
        else -> route
    }

    /** Where a page's back arrow goes beside the list: the section it was opened from (Name and Time zone to Household). */
    fun parent(route: SettingsRoute): SettingsRoute = when (route) {
        is SettingsRoute.HouseholdName, is SettingsRoute.TimeZone -> SettingsRoute.Household
        else -> SettingsRoute.Root
    }

    /** Whether the page is a row's own (no back arrow beside the list), not one opened within it. */
    fun isSection(route: SettingsRoute): Boolean = section(route) == route

    fun isChosen(selected: SettingsRoute?, row: SettingsRoute): Boolean =
        selected != null && (selected == row || (selected is SettingsRoute.Devices && row is SettingsRoute.Devices))
}

/** True for a section's own page shown beside Settings' list: its bar has no back arrow (the list is right there). */
internal val LocalSettingsPaneTop = androidx.compose.runtime.compositionLocalOf { false }

@Composable
private fun SettingsRootScreen(
    model: HomeModel,
    onBack: () -> Unit,
    onNavigate: (SettingsRoute) -> Unit,
    selected: SettingsRoute? = null,
    /** The list beside its page (medium and wider): the people are a row with their own page, not rows here. */
    besidePages: Boolean = false,
) {
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    // A grown-up's own device changes the household; a child's sees its rows with no way in (iOS `isChildsDevice`).
    val isGrownUp = !state.cannotChange && !state.isChild && !state.shared
    val canChange = !state.cannotChange
    val meName = remember(state.people, state.thisPersonId) { state.person(state.thisPersonId)?.name ?: "You" }

    var testingUnlocked by remember { mutableStateOf(AskTestingPrefs.isUnlocked(context)) }
    var showAskWorking by remember { mutableStateOf(AskTestingPrefs.showAskWorking(context)) }
    var frameMeterOn by remember { mutableStateOf(FrameMeter.isShown(context)) }
    var calendars by remember { mutableStateOf<List<CalendarInfo>>(emptyList()) }
    var newEventsCalendar by remember { mutableStateOf<String?>(null) }
    var thisDeviceName by remember { mutableStateOf("") }
    var devicesKnown by remember { mutableIntStateOf(0) }
    var mailbox by remember { mutableStateOf<String?>(null) }
    var newEventsMenu by remember { mutableStateOf(false) }

    fun setDestination(id: String?) {
        newEventsMenu = false
        scope.launch {
            try {
                model.save(CalendarRequests.setDestination(id))
                newEventsCalendar = id
            } catch (_: Exception) { model.showToast("Couldn't change the calendar. Try again.") }
        }
    }

    LaunchedEffect(state.coreRevision) {
        testingUnlocked = AskTestingPrefs.isUnlocked(context)
        showAskWorking = AskTestingPrefs.showAskWorking(context)
        calendars = runCatching { model.read(CalendarRequests.calendars) }.getOrDefault(emptyList())
            .filter { it.shownAs != ShownAs.Off }
        newEventsCalendar = runCatching { model.read(CalendarRequests.destination) }.getOrNull()
        val devices = runCatching { model.read(DeviceRequests.devices) }.getOrDefault(emptyList())
        thisDeviceName = devices.firstOrNull { it.thisDevice }?.name.orEmpty()
        devicesKnown = devices.count { it.isActive }
        mailbox = runCatching { model.read(DeviceRequests.mailbox) }.getOrNull()
    }

    SettingsPage(title = "Settings", onBack = onBack) {
        // At the top: the household's picture, its name, and who this is on which device; not beside the expanded
        // rail, whose head already says it (T52).
        if (!org.homefellow.app.app.LocalWindowTier.current.railExpanded) AppCard {
            Row(
                modifier = Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                HouseholdIdentityPhoto(size = 56.dp)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(state.household, style = Look.lead)
                    Text(settingsHeaderLine(meName), style = Look.body.copy(color = Palette.Ink2))
                }
            }
        }

        // The recovery code, until it's been kept: a quiet banner here and a line on its row.
        if (!state.readOnlyBrowse && isGrownUp && state.recoveryNudge) {
            AppCard(onClick = { onNavigate(SettingsRoute.Recovery) }, color = Palette.SunPale) {
                Text(
                    "Keep your recovery code somewhere safe. If every phone is lost, its 24 words bring your home back.",
                    style = Look.body,
                    modifier = Modifier.testTag("settings-recovery-nudge"),
                )
            }
        }
        // Waiting for the household's copy, or carried on with a gap, and two of a name: at the top of Settings too.
        SettingsCopyStateBlock(model = model, state = state)

        if (state.readOnlyBrowse) {
            // A removed device: this device's name, then About.
            SettingsGroup {
                SettingsRow(title = "This ${ThisDevice.word}", value = thisDeviceName)
            }
        } else {
            SettingsGroup(heading = "The household") {
                // Beside the pages, a grown-up's Name, Time zone and First day of the week are one page of their own,
                // Household, as the iPad's; a child's device keeps them as rows with no way in.
                if (besidePages && isGrownUp) {
                    SettingsRow(
                        title = "Household", icon = androidx.compose.material.icons.Icons.Outlined.Home,
                        onClick = { onNavigate(SettingsRoute.Household) },
                        selected = SettingsPanes.isChosen(selected, SettingsRoute.Household),
                        modifier = Modifier.testTag("settings-household"),
                    )
                    RowDivider()
                } else {
                    SettingsRow(
                        title = "Name",
                        value = state.household,
                        selected = SettingsPanes.isChosen(selected, SettingsRoute.HouseholdName),
                        onClick = if (isGrownUp) ({ onNavigate(SettingsRoute.HouseholdName) }) else null,
                    )
                    RowDivider()
                    SettingsRow(
                        title = "Time zone",
                        selected = SettingsPanes.isChosen(selected, SettingsRoute.TimeZone),
                        value = SettingsWords.zoneName(state.timeZone.id),
                        onClick = if (isGrownUp) ({ onNavigate(SettingsRoute.TimeZone) }) else null,
                    )
                    RowDivider()
                }
                SettingsRow(
                    title = "Household apps", icon = androidx.compose.material.icons.Icons.Outlined.Apps,
                    selected = SettingsPanes.isChosen(selected, SettingsRoute.HouseholdApps),
                    value = SettingsWords.appsSummary(state.deviceApps.active),
                    onClick = if (state.canManageHouseholdApps) ({ onNavigate(SettingsRoute.HouseholdApps) }) else null,
                )
                RowDivider()
                SettingsRow(
                    title = "Weather", icon = androidx.compose.material.icons.Icons.Outlined.WbCloudy,
                    selected = SettingsPanes.isChosen(selected, SettingsRoute.Weather),
                    value = state.weatherPlace ?: "Off",
                    onClick = if (isGrownUp) ({ onNavigate(SettingsRoute.Weather) }) else null,
                )
                if (!(besidePages && isGrownUp)) {
                    RowDivider()
                    WeekStartsRow(model, state.weekStarts, enabled = isGrownUp)
                }
            }

            SettingsGroup(heading = "Calendars") {
                SettingsRow(title = "Connected calendars", icon = androidx.compose.material.icons.Icons.Outlined.CalendarMonth, onClick = { onNavigate(SettingsRoute.Calendars) }, selected = SettingsPanes.isChosen(selected, SettingsRoute.Calendars))
                RowDivider()
                Box {
                    SettingsRow(
                        title = "New events go to",
                        value = calendars.firstOrNull { it.id == newEventsCalendar }?.displayName ?: "Keep them in Homefellow only",
                        chevron = false,
                        picker = canChange,
                        onClick = if (canChange) ({ newEventsMenu = true }) else null,
                        modifier = Modifier.testTag("settings-new-events"),
                    )
                    DropdownMenu(expanded = newEventsMenu, onDismissRequest = { newEventsMenu = false }, modifier = Modifier.align(Alignment.TopEnd)) {
                        calendars.forEach { cal ->
                            DropdownMenuItem(
                                text = { Text(cal.displayName) },
                                trailingIcon = if (cal.id == newEventsCalendar) ({ Icon(Icons.Filled.Check, null, tint = Palette.Ink) }) else null,
                                onClick = { setDestination(cal.id) },
                            )
                        }
                        DropdownMenuItem(
                            text = { Text("Keep them in Homefellow only") },
                            trailingIcon = if (newEventsCalendar == null) ({ Icon(Icons.Filled.Check, null, tint = Palette.Ink) }) else null,
                            onClick = { setDestination(null) },
                        )
                    }
                }
            }

            SettingsGroup(heading = "People and devices") {
                // The household's people first, with their roles: who's here before Invite someone or Someone
                // moving out. Beside the pages they're a row of their own (as the iPad's People).
                if (besidePages) {
                    SettingsRow(title = "People", icon = androidx.compose.material.icons.Icons.Outlined.People, onClick = { onNavigate(SettingsRoute.People) }, selected = SettingsPanes.isChosen(selected, SettingsRoute.People))
                    RowDivider()
                } else if (SettingsRules.roster(state.people).isNotEmpty()) {
                    HouseholdRosterRows(state.people)
                    RowDivider()
                }
                SettingsRow(title = "Devices", icon = androidx.compose.material.icons.Icons.Outlined.Devices, onClick = { onNavigate(SettingsRoute.Devices()) }, selected = SettingsPanes.isChosen(selected, SettingsRoute.Devices()))
                if (isGrownUp) {
                    RowDivider()
                    SettingsRow(title = "Invite someone", icon = androidx.compose.material.icons.Icons.Outlined.PersonAdd, onClick = { onNavigate(SettingsRoute.InviteSomeone) }, selected = SettingsPanes.isChosen(selected, SettingsRoute.InviteSomeone))
                    RowDivider()
                    SettingsRow(title = "Someone moving out", icon = androidx.compose.material.icons.Icons.Outlined.MoveToInbox, onClick = { onNavigate(SettingsRoute.MovingOut) }, selected = SettingsPanes.isChosen(selected, SettingsRoute.MovingOut))
                }
            }

            if (isGrownUp) {
                SettingsGroup(heading = "Keeping it safe") {
                    SettingsRow(
                        title = RecoveryPageWords.TITLE,
                        detail = if (state.recoveryNudge) "Not kept yet" else null,
                        onClick = { onNavigate(SettingsRoute.Recovery) },
                        selected = SettingsPanes.isChosen(selected, SettingsRoute.Recovery),
                    )
                }
            }

            RemindersSection()

            SettingsGroup(heading = "Ask") {
                SettingsRow(title = "Ask uses", onClick = { onNavigate(SettingsRoute.AskUses) }, selected = SettingsPanes.isChosen(selected, SettingsRoute.AskUses))
            }
        }

        AboutSection(
            model = model,
            mailbox = mailbox,
            devicesKnown = devicesKnown,
            onUnlocked = { testingUnlocked = true },
            onOpenLicences = { onNavigate(SettingsRoute.Licences) },
        )

        // Hidden until About's Version row is tapped seven times.
        if (testingUnlocked) {
            SettingsGroup(heading = "For testing") {
                SettingsSwitchRow(
                    title = "Show the frame meter",
                    checked = frameMeterOn,
                    onChange = { on ->
                        frameMeterOn = on
                        FrameMeter.setShown(context, on)
                    },
                )
                RowDivider()
                SettingsRow(
                    title = "Share the frame log",
                    titleColor = if (FrameMeter.hasLog(context)) Palette.Ink else Palette.Ink3,
                    chevron = false,
                    onClick = if (FrameMeter.hasLog(context)) ({ FrameMeter.share(context) }) else null,
                )
                RowDivider()
                // Ask's rows, as the iPhone's AskTestingRows (settings/AskModelSettingsScreen.kt).
                AskTestingRows(model = model, onOpenAskModel = { onNavigate(SettingsRoute.AskTesting) })
            }
        }
    }
}

/**
 * Household (the iPad's first Settings page, `WideSettings.swift` HouseholdSettingsPage): one group, with no heading
 * repeating the page's name, of Name, Time zone and First day of the week. Name and Time zone open their own pages
 * (Name's field is focused only once its page opens, never as Settings opens); the day is a menu in place.
 */
@Composable
private fun HouseholdPage(model: HomeModel, onRoute: (SettingsRoute) -> Unit) {
    val state by model.state.collectAsState()
    SettingsPage(title = "Household", onBack = { onRoute(SettingsRoute.Root) }) {
        SettingsGroup {
            SettingsRow(
                title = "Name",
                value = state.household,
                onClick = { onRoute(SettingsRoute.HouseholdName) },
                modifier = Modifier.testTag("settings-household-name"),
            )
            RowDivider()
            SettingsRow(
                title = "Time zone",
                value = SettingsWords.zoneName(state.timeZone.id),
                onClick = { onRoute(SettingsRoute.TimeZone) },
            )
            RowDivider()
            WeekStartsRow(model, state.weekStarts, enabled = true)
        }
    }
}

/** "Sam, on this phone" (or tablet), under the household's name. */
internal fun settingsHeaderLine(me: String): String = "$me, on this ${ThisDevice.word}"

/** First day of the week: Sunday or Monday, a menu as the iPhone's picker. */
@Composable
private fun WeekStartsRow(model: HomeModel, weekStarts: String, enabled: Boolean) {
    val scope = rememberCoroutineScope()
    val editor = rememberHouseholdEditor(model)
    var open by remember { mutableStateOf(false) }
    val label = if (weekStarts == "sunday") "Sunday" else "Monday"
    Box {
        SettingsRow(
            title = "First day of the week",
            value = label,
            chevron = false,
            picker = enabled,
            onClick = if (enabled) ({ open = true }) else null,
            modifier = Modifier.testTag("settings-week-starts"),
        )
        DropdownMenu(expanded = open, onDismissRequest = { open = false }, modifier = Modifier.align(Alignment.TopEnd)) {
            listOf("sunday" to "Sunday", "monday" to "Monday").forEach { (day, name) ->
                DropdownMenuItem(
                    text = { Text(name) },
                    trailingIcon = if (label == name) ({ Icon(Icons.Filled.Check, null, tint = Palette.Ink) }) else null,
                    onClick = {
                        open = false
                        if (label != name) scope.launch {
                            editor.save(HouseholdChange.weekStarts(day), model::showToast)
                        }
                    },
                )
            }
        }
    }
}

/**
 * Reminders (docs/app.md section 20): one switch, "Reminders", and "Each morning at" (greyed while
 * reminders are off). The switch is Homefellow's own: the system's permission is asked the first time a to-do gets a
 * day, so turning it on here asks nothing; the line under says how the permission stands. Reward-reached notices
 * follow it (no switch of their own).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun RemindersSection() {
    val context = LocalContext.current
    var prefs by remember { mutableStateOf(NotificationHelper.loadPreferences(context)) }
    var allowed by remember { mutableStateOf(ReminderPermission.allowed(context)) }
    var picking by remember { mutableStateOf(false) }
    val unconfirmed by NotificationHelper.unconfirmed.collectAsState()
    var exact by remember { mutableStateOf(NotificationHelper.exactAvailable(context)) }
    androidx.lifecycle.compose.LifecycleEventEffect(androidx.lifecycle.Lifecycle.Event.ON_RESUME) {
        allowed = ReminderPermission.allowed(context)
        exact = NotificationHelper.exactAvailable(context)
    }

    fun apply(next: org.homefellow.app.notify.ReminderPreferences) {
        prefs = next
        NotificationHelper.savePreferences(context, next)
    }

    SettingsGroup(heading = "Reminders", footer = SettingsWords.remindersFooter(prefs.dailySummaryEnabled, allowed, unconfirmed, exact)) {
        SettingsSwitchRow(
            title = "Reminders",
            checked = prefs.dailySummaryEnabled,
            onChange = { on -> apply(ReminderPermission.switched(prefs, on)) },
            modifier = Modifier.testTag("settings-reminders"),
        )
        RowDivider()
        SettingsRow(
            title = "Each morning at",
            value = SettingsWords.clock(prefs.morningHour * 60 + prefs.morningMinute),
            titleColor = if (prefs.dailySummaryEnabled) Palette.Ink else Palette.Ink3,
            chevron = false,
            onClick = if (prefs.dailySummaryEnabled) ({ picking = true }) else null,
            modifier = Modifier.testTag("settings-morning"),
        )
    }

    if (picking) {
        val picker = rememberTimePickerState(
            initialHour = prefs.morningHour,
            initialMinute = prefs.morningMinute,
            is24Hour = android.text.format.DateFormat.is24HourFormat(context),
        )
        AlertDialog(
            onDismissRequest = { picking = false },
            containerColor = Palette.Sheet,
            title = { Text("Each morning at", style = Look.lead) },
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
            confirmButton = {
                TextButton(onClick = {
                    picking = false
                    apply(prefs.copy(morningHour = picker.hour, morningMinute = picker.minute))
                }) { Text("Done", style = Look.heading.copy(color = Palette.Ink)) }
            },
            dismissButton = {
                TextButton(onClick = { picking = false }) { Text("Cancel", style = Look.heading.copy(color = Palette.Ink2)) }
            },
        )
    }
}

/**
 * About (iOS `AboutRows`): Version (seven taps show For testing), Build, Last caught up, Copy
 * diagnostics, and Licences. No Catch up now: a phone pulls down to refresh.
 */
@Composable
private fun AboutSection(
    model: HomeModel,
    mailbox: String?,
    devicesKnown: Int,
    onUnlocked: () -> Unit,
    onOpenLicences: () -> Unit,
) {
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var taps by remember { mutableStateOf<List<Long>>(emptyList()) }
    var copied by remember { mutableStateOf(false) }
    val version = AboutWords.version(BuildConfig.VERSION_NAME, BuildConfig.BUILD_LABEL)
    val host = AboutWords.mailboxHost(mailbox ?: BuildConfig.MAILBOX)
    // The real last successful round: kept on this device, so it says the day too and survives a restart.
    val now = java.time.ZonedDateTime.now()
    AboutWords.successfulRound(state.lastSync, now)?.let { LastCaughtUp.record(context, it) }
    val caughtUp = AboutWords.lastCaughtUp(LastCaughtUp.at(context), state.offline, now)

    SettingsGroup(heading = "About") {
        SettingsRow(
            title = "Version",
            value = version,
            chevron = false,
            onClick = {
                val (shows, run) = ForTestingTapTracker.tap(nowMs = System.currentTimeMillis(), earlierMs = taps)
                taps = run
                if (shows && !AskTestingPrefs.isUnlocked(context)) {
                    AskTestingPrefs.setUnlocked(context, true)
                    onUnlocked()
                }
            },
            modifier = Modifier.testTag("about-version"),
        )
        RowDivider()
        SettingsRow(title = "Build", value = BuildConfig.VERSION_CODE.toString())
        RowDivider()
        SettingsRow(title = "Last caught up", value = caughtUp)
        RowDivider()
        SettingsRow(
            title = if (copied) "Copied" else "Copy diagnostics",
            chevron = false,
            onClick = {
                val text = AboutWords.diagnostics(
                    version = version,
                    build = BuildConfig.VERSION_CODE.toString(),
                    address = host,
                    role = state.role,
                    familyScreen = state.familyScreen,
                    devices = devicesKnown,
                    lastCaughtUp = caughtUp,
                )
                val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                cm?.setPrimaryClip(ClipData.newPlainText("Homefellow diagnostics", text))
                copied = true
                scope.launch {
                    delay(2_000)
                    copied = false
                }
            },
            modifier = Modifier.semantics { contentDescription = "Copy diagnostics. ${AboutWords.diagnosticsLine}" },
        )
        RowDivider()
        SettingsRow(title = "Licences", onClick = onOpenLicences)
    }
}

@Composable
private fun HouseholdIdentityPhoto(size: Dp = 56.dp) {
    val context = LocalContext.current
    val density = LocalDensity.current
    val targetPx = with(density) { size.roundToPx().coerceAtLeast(96) }
    val assetPath = "faces/thing-01.jpg"
    val cacheKey = "asset:$assetPath:$targetPx"
    var image by remember(cacheKey) { mutableStateOf(Pictures.cached(cacheKey)) }
    LaunchedEffect(cacheKey) {
        if (image == null) {
            image = Pictures.loadAsset(context, assetPath, targetPx = targetPx)
        }
    }
    Box(
        modifier = Modifier
            .size(size)
            .clip(CircleShape)
            .background(Palette.Night)
            .border(1.5.dp, Palette.Line, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        if (image != null) {
            Image(
                bitmap = image!!,
                contentDescription = null,
                modifier = Modifier.fillMaxSize().clip(CircleShape),
                contentScale = ContentScale.Crop,
            )
        } else {
            Icon(imageVector = Icons.Filled.Home, contentDescription = null, tint = Palette.SkyCream, modifier = Modifier.size(26.dp))
        }
    }
}

/** Licences: each of Ask's models with its maker and licence, then the fonts. */
@Composable
private fun LicencesScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    var gloockLicense by remember { mutableStateOf("") }
    var onestLicense by remember { mutableStateOf("") }

    LaunchedEffect(Unit) {
        withContext(Dispatchers.IO) {
            gloockLicense = runCatching {
                context.assets.open("fonts/OFL-gloock.txt").bufferedReader().use { it.readText() }
            }.getOrDefault("Gloock is licensed under the SIL Open Font License, Version 1.1.")
            onestLicense = runCatching {
                context.assets.open("fonts/OFL-onest.txt").bufferedReader().use { it.readText() }
            }.getOrDefault("Onest is licensed under the SIL Open Font License, Version 1.1.")
        }
    }

    SettingsPage(title = "Licences", onBack = onBack) {
        SectionHeading(title = "Ask's models")
        SmallModel.all.map { it.notice }.distinct().forEach { notice ->
            Text(notice, style = Look.small.copy(color = Palette.Ink2), modifier = Modifier.padding(horizontal = Space.xxs))
        }
        SectionHeading(title = "Fonts")
        Text(gloockLicense, style = Look.small.copy(color = Palette.Ink2))
        Text(onestLicense, style = Look.small.copy(color = Palette.Ink2))
    }
}

/** When this device last caught up with a successful round, kept on this device (iOS `store.lastCaughtUp`). */
internal object LastCaughtUp {
    private const val PREFS = "homefellow_settings"
    private const val KEY = "last_caught_up_ms"

    fun record(context: Context, at: java.time.ZonedDateTime) {
        val ms = at.toInstant().toEpochMilli()
        val p = context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        if (ms > p.getLong(KEY, 0L)) p.edit().putLong(KEY, ms).apply()
    }

    fun at(context: Context): java.time.ZonedDateTime? =
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getLong(KEY, 0L).takeIf { it > 0L }
            ?.let { java.time.Instant.ofEpochMilli(it).atZone(java.time.ZoneId.systemDefault()) }
}
