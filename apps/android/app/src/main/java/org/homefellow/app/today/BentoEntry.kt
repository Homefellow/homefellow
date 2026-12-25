package org.homefellow.app.today

import org.homefellow.app.family.PendingListItem
import org.homefellow.app.settings.DeviceRequests
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.time.ZonedDateTime
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import org.homefellow.app.AppTab
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.core.WeatherClient
import org.homefellow.app.core.WeatherConfig
import org.homefellow.app.core.WeatherForecast
import org.homefellow.app.design.*
import org.homefellow.app.family.ChoresActions
import org.homefellow.app.family.ChoresDay
import org.homefellow.app.family.ListsActions
import org.homefellow.app.family.ListsWords
import org.homefellow.app.home.AddToHomeWizardSheet
import org.homefellow.app.photos.PhotoPick
import org.homefellow.app.photos.PhotosCalls
import org.homefellow.app.photos.photosDoor
import org.homefellow.app.screen.ScreenChore
import org.homefellow.app.screen.ScreenEvent
import org.homefellow.app.screen.ScreenItem
import org.homefellow.app.screen.ScreenTodo
import org.homefellow.app.settings.DeviceInfoItem
import org.homefellow.app.setup.SetupInvitations
import org.homefellow.app.setup.SetupParityLogic
import org.homefellow.app.setup.SetupPrefs

/** Personal actions stay attached to the existing Today controller, sheets and undo banner. */
@Composable
internal fun PersonalBento(
    model: HomeModel,
    state: HomeState,
    ui: TodayUiState,
    openEvent: (AgendaItem) -> Unit,
    openTodo: (String) -> Unit,
    tickTodo: (DueTodo) -> Unit,
    allTodos: () -> Unit,
    addEvent: () -> Unit,
    addTodo: () -> Unit,
    offer: @Composable () -> Unit,
    choresSlot: @Composable () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val today = state.today()
    val key = PersonalBoardKey.of(state, today)
    val kept = model.presentation
    val owner = kept.today
    val cached = owner.lastBoard?.takeIf { it.key == key }
    var board by remember(owner, state.deviceApps.active, state.householdId, state.thisDeviceId, state.thisPersonId, state.role) { mutableStateOf(cached?.board) }
    var list by remember(owner, state.deviceApps.active, state.householdId, state.thisDeviceId, state.thisPersonId, state.role) { mutableStateOf(cached?.list) }
    var chart by remember(owner, state.deviceApps.active, state.householdId, state.thisDeviceId, state.thisPersonId, state.role) { mutableStateOf(cached?.chart ?: ChoresDay.Empty) }
    var failure by remember { mutableStateOf(false) }
    var retry by remember { mutableIntStateOf(0) }
    var pick by remember(owner, state.deviceApps.active, state.householdId, state.thisDeviceId, state.thisPersonId, state.role) { mutableStateOf(cached?.photo) }
    val config = WeatherConfig.from(state.weatherPlace, state.weatherLat, state.weatherLon, state.weatherUnit)
    val weather by produceState<WeatherForecast?>(null, config) {
        value = null
        if (config != null) while (true) {
            value = WeatherClient.forecast(config)
            delay(1_800_000)
        }
    }
    LaunchedEffect(owner, key, state.phase, today, retry) {
        if (cached != null && retry == 0) return@LaunchedEffect
        owner.lastBoard = null
        if (state.phase != HomeState.Phase.Member && !state.readOnlyBrowse) return@LaunchedEffect
        failure = false
        val layout = runCatching { model.coreOrNull()?.todayBoard(state.thisDeviceId) }.getOrNull()
        currentCoroutineContext().ensureActive()
        if (layout == null) {
            failure = true
            return@LaunchedEffect
        }
        val shown = layout.active.map { it.id }
        var complete = true
        if (state.choresEnabled && "chores" in shown) {
            val result = runCatching { ChoresActions.loadChores(model, today) }
            currentCoroutineContext().ensureActive()
            result.onSuccess { chart = it; kept.chores.chart.value = it }
                .onFailure { complete = false }
        } else chart = ChoresDay.Empty
        if (state.listsEnabled && "groceries" in shown) {
            runCatching {
                val all = ListsActions.loadLists(model)
                currentCoroutineContext().ensureActive()
                kept.lists.summaries.value = all
                val grocery = all.firstOrNull { it.groceries } ?: return@runCatching null
                ListsActions.loadList(model, grocery.id)
            }.onSuccess { fresh ->
                currentCoroutineContext().ensureActive()
                list = fresh
                if (fresh != null) kept.lists.views[fresh.id] = fresh
            }.onFailure { complete = false }
        } else list = null
        currentCoroutineContext().ensureActive()
        board = layout
        val photo = if (state.photosEnabled && "photo" in shown) {
            runCatching {
                val photos = PhotosCalls(model.photosDoor())
                val albums = photos.collections()
                val album = albums.firstOrNull { it.isFrame } ?: albums.firstOrNull()
                album?.let { photos.collection(it.id).picksWithProof.firstOrNull() }
            }.onFailure { complete = false }.getOrNull()
        } else null
        currentCoroutineContext().ensureActive()
        pick = photo
        if (complete && key != null && layout.device == key.device) {
            owner.lastBoard = PersonalBoardRead(key, layout, chart, list, photo)
        }
    }
    val snapshot = remember(
        state.people, state.colours, state.timeZone, state.choresEnabled, state.listsEnabled,
        state.photosEnabled, today, ui, chart, list,
    ) { personalSnapshot(state, ui, today, chart, list) }
    var selected by rememberSaveable(state.householdId, state.thisPersonId) { mutableStateOf<String?>(null) }
    val filtered = selected?.takeIf { snapshot.person(it) != null }
    val busy = remember { mutableStateListOf<String>() }
    fun save(key: String, action: suspend () -> Unit) {
        if (key in busy || state.cannotChange) return
        busy.add(key)
        scope.launch {
            try { action() }
            catch (e: Exception) { model.showToast("Couldn’t save that. Try again.") }
            finally { busy.remove(key) }
        }
    }
    val current = board
    if (current == null) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            if (failure) TextButton(onClick = { retry++ }) { Text("Try again") }
            else androidx.compose.material3.CircularProgressIndicator(color = Palette.Ink)
        }
        return
    }
    val now by produceState(ZonedDateTime.now(state.timeZone), state.timeZone) {
        while (true) {
            value = ZonedDateTime.now(state.timeZone)
            delay((60L - value.second) * 1000L)
        }
    }
    // Use the same chooser as Home, without leaving Today or disturbing Home’s back stack.
    val homeLists = if (!state.cannotChange && !state.shared) kept.home.lists.value else null
    var addingHome by remember(model) { mutableStateOf(false) }
    if (addingHome && homeLists != null) {
        AddToHomeWizardSheet(
            model = model, revision = state.coreRevision, lists = homeLists, today = today,
            onAdded = { id ->
                addingHome = false
                if (id != null) model.navigation.openEntityPage(id)
            },
            onDismiss = { addingHome = false },
        )
    }
    val actions = BoardActions(
        canChange = !state.cannotChange,
        addEvent = addEvent.takeUnless { state.cannotChange },
        addTodo = addTodo,
        addHome = if (homeLists != null) ({ addingHome = true }) else null,
        choose = { selected = it },
        openCalendar = { model.navigation.navigateToTab(AppTab.Planner) },
        openEvent = { e -> ui.onDay(e.day).firstOrNull { it.id == e.id }?.let(openEvent) },
        openTodo = openTodo,
        tickTodo = { t -> ui.todayTodos.firstOrNull { it.id == t.id }?.let(tickTodo) },
        allTodos = allTodos,
        chores = { model.navigation.openChoresScreen() },
        chore = { task ->
            if (task.doneAt == null) save(task.key) {
                val outcome = ChoresActions.tickChore(model, task.target(), task.child, today)
                model.buzzSuccess()
                ListsActions.showUndoOrToast(model, state.isChild, "Star earned", outcome.entry)
            }
        },
        openList = {
            kept.lists.openList.value = list?.id
            model.navigation.navigateToPlace(org.homefellow.app.app.RailPlace.Lists)
        },
        tickItem = { item ->
            save(item.id) {
                ListsActions.tickItem(model, item.id, ticked = true)
                model.buzzSuccess()
            }
        },
        draft = list?.let { model.drafts.list(it.id) },
        addItem = list?.let { grocery -> { retry -> model.submitItem(grocery.id, retry) } },
        photos = model.navigation::openPhotosScreen,
        settings = model.navigation::openSettingsScreen,
        search = model.navigation::openSearch,
        save = { edit, _ -> model.saveTodayBoard(edit, current.device); retry++ },
    )
    BentoPage(current, snapshot, actions, now, weather, filtered, pick, state.tabRetapNonce, offer = { FirstDayOffer(model, state, ui, addEvent, addTodo, offer) },
        childChores = if (state.isChild) ({
            if (filtered == null || filtered == state.thisPersonId) choresSlot()
            else Quiet("No chores today.", wall = false)
        }) else null,
    )
}

internal class BoardActions(
    val wall: Boolean = false,
    val canChange: Boolean,
    val addEvent: (() -> Unit)?,
    val addTodo: () -> Unit = {},
    val addHome: (() -> Unit)? = null,
    val choose: (String?) -> Unit,
    val openCalendar: () -> Unit,
    val openEvent: (ScreenEvent) -> Unit,
    val openTodo: ((String) -> Unit)? = null,
    val tickTodo: (ScreenTodo) -> Unit,
    val allTodos: (() -> Unit)? = null,
    val chores: () -> Unit,
    val chore: (ScreenChore) -> Unit,
    val openList: () -> Unit,
    val tickItem: (ScreenItem) -> Unit,
    val draft: org.homefellow.app.family.ListEntryDraft? = null,
    val addItem: ((PendingListItem?) -> Unit)? = null,
    val type: () -> Unit = {},
    val listen: (() -> Unit)? = null,
    val photos: (() -> Unit)? = null,
    val settings: () -> Unit,
    val search: () -> Unit = {},
    val leave: () -> Unit = {},
    val save: suspend (TodayEdit, String?) -> Unit,
    val checkCode: suspend (String) -> Unit = {},
    val touched: () -> Unit = {},
)

internal fun withinFirstWeek(started: java.time.LocalDate?, today: java.time.LocalDate): Boolean =
    started != null && today >= started && today < started.plusDays(7)

@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun FirstDayOffer(
    model: HomeModel, state: HomeState, ui: TodayUiState, addEvent: () -> Unit, addTodo: () -> Unit,
    regular: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val today = state.today()
    var started by remember(state.thisDeviceId) { mutableStateOf(SetupPrefs.firstDay(context, state.thisDeviceId)) }
    var putAway by rememberSaveable(state.thisDeviceId, today) { mutableStateOf(false) }
    // Account for a missing copy or a duplicate person before offering any invitations.
    if (state.hasCopyBanner || SetupParityLogic.duplicatePersonName(state.people.filter { !it.gone }.map { it.name },
            SetupPrefs.addedBeforeCopyName(context)) != null) {
        regular()
        return
    }
    if (putAway) return
    if (!ui.loaded || state.cannotChange || state.familyScreen || state.shared || state.role != "adult" ||
        !withinFirstWeek(started, today)) {
        regular()
        return
    }
    val people = SetupPrefs.people(context, state)
    var active by remember { mutableStateOf<List<DeviceInfoItem>?>(null) }
    LaunchedEffect(state.coreRevision) {
        runCatching { model.read(DeviceRequests.devices).filter { it.isActive } }.onSuccess { active = it }
    }
    val devices = active ?: return
    val missing = people.filter { p -> p.kind == "adult" && p.id != state.thisPersonId && devices.none { it.person == p.id } }
    val add = devices.size <= 1 && state.thisPersonId != null
    val connect = ui.calendars.isEmpty() && !DeviceCalendarPrefs.hasAnyConnected(context) && (missing.isEmpty() || !add)
    if (today != started && !add && !connect && missing.isEmpty()) return
    var dialog by rememberSaveable { mutableStateOf<String?>(null) }
    var target by rememberSaveable { mutableStateOf<String?>(null) }
    val firstEntry = today == started && ui.items.isEmpty() && ui.allTodos.isEmpty() && ui.calendars.isEmpty()
    val name = state.household.trim().replace(Regex("^the ", RegexOption.IGNORE_CASE), "")
    FlowRow(Modifier.fillMaxWidth().cardSurface().padding(12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy((-5).dp)) {
            (people + ui.animals).take(6).forEach { PersonAvatar(it, 34.dp, ringed = true) }
        }
        Text(if (firstEntry) "What’s coming up first?" else if (name.isBlank()) "Welcome home." else "Welcome home, $name.", style = Look.lead,
            modifier = Modifier.semantics { heading() })
        if (firstEntry) {
            org.homefellow.app.design.PrimarySunButton("Add an event", addEvent, compact = true)
            QuietOutlineButton("Add a to-do", onClick = addTodo)
        } else if (missing.isNotEmpty()) QuietOutlineButton(
            missing.singleOrNull()?.let { "Invite ${it.name}" } ?: "Invite family",
            onClick = { target = missing.singleOrNull()?.id; dialog = "invite" },
        )
        if (!firstEntry && add) QuietOutlineButton("Add another device", onClick = { target = state.thisPersonId; dialog = "invite" })
        if (!firstEntry && connect) QuietOutlineButton("Connect calendars", onClick = { dialog = "calendar" })
        TextButton(onClick = {
            SetupPrefs.dismissFirstDay(context)
            SetupPrefs.dismissInviteOffer(context, today)
            putAway = true
            TodayOffers.Offer.entries.forEach { TodayPrefs.hideOffer(context, it, today) }
            started = null
        }) { Text("Not now", style = Look.item) }
    }
    if (dialog != null) {
        AdaptiveSheet(onDismissRequest = { dialog = null }, sheetState = rememberAdaptiveSheetState(), containerColor = Palette.Cream) {
            if (dialog == "invite") SetupInvitations(state, model, target) { dialog = null }
            else Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp)) {
                CalendarConnectFlow(model, onDone = { dialog = null }, inSheet = true, asksWhereNewEventsGo = false)
            }
        }
    }
}
