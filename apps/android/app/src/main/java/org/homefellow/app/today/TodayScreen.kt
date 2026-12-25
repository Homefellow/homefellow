package org.homefellow.app.today

import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.PageHeading
import org.homefellow.app.design.raisedCard
import org.homefellow.app.design.PageLayout
import org.homefellow.app.design.scrollFoot
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.heading
import androidx.compose.runtime.key
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.WindowInsets
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.outlined.Today
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.app.CopyStateBanner
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.EmptyLine
import org.homefellow.app.design.Hairline
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.Space

private sealed class TodaySubPage {
    data class Day(val date: LocalDate) : TodaySubPage()
    data object AllTodos : TodaySubPage()
}

private sealed class TodayModal {
    data class EventDetail(val target: EventSheetTarget) : TodayModal()
    data class EventEditor(val initialDay: LocalDate, val opening: EventView? = null) : TodayModal()
    data class TodoDetail(val todoId: String) : TodayModal()
    data class TodoEditor(
        val editing: TodoSheet? = null,
        val initialDay: LocalDate? = null,
        val beforeEvent: AgendaItem? = null,
    ) : TodayModal()
    data object ConnectCalendars : TodayModal()
    data object InviteOtherParent : TodayModal()

    /** Something opened to read (an event or a to-do), as against a form or a flow. */
    val isDetail: Boolean get() = this is EventDetail || this is TodoDetail
}

/** Today and Calendar share the same agenda, event and to-do sheets, routes, and supporting pane. */
@OptIn(ExperimentalMaterial3Api::class, androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
fun TodayScreen(
    model: HomeModel,
    choresSlot: @Composable () -> Unit,
) {
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
        PersonalPages(model, choresSlot, maxWidth, maxHeight)
    }
}

@OptIn(ExperimentalMaterial3Api::class, androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
private fun PersonalPages(
    model: HomeModel,
    choresSlot: @Composable () -> Unit,
    room: androidx.compose.ui.unit.Dp,
    height: androidx.compose.ui.unit.Dp,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val homeState by model.state.collectAsState()
    // Kept across tabs and pages: Today comes back as it was last drawn (aphone-m01).
    val controller = model.todayController
    val uiState by controller.ui.collectAsState()
    val tier = org.homefellow.app.app.LocalWindowTier.current
    // The window tier determines the host for details and Calendar. Today sizes to the remaining space.
    val board = tier.hasRail

    val today = homeState.today()
    val canChange = !homeState.cannotChange

    // One selection across the compact and wide views. A resize never changes the date used by Add.
    val calendarOpen = homeState.openCalendar
    val fontScale = androidx.compose.ui.platform.LocalDensity.current.fontScale.coerceAtLeast(1f)
    val gridCalendar = board && room >= 560.dp * fontScale && height >= 450.dp
    val calendarPane = gridCalendar && tier.hasSupportingPane && room >= 920.dp * fontScale
    val todoPane = tier.showsListBesideDetail && PageLayout.split(room, fontScale, tier.listPaneWidth)
    var mode by rememberSaveable { mutableStateOf(TodayViewMode.Week) }
    var calDay by rememberSaveable(today) { mutableStateOf(today) }
    var stripAnchorDay by rememberSaveable(today) { mutableStateOf(today) }
    var chosenAgendaDay by rememberSaveable(today) { mutableStateOf<LocalDate?>(today) }
    val weekAnchor = calDay
    val monthYear = calDay.year
    val monthNum = calDay.monthValue
    val weather = if (calendarOpen && mode == TodayViewMode.Week) calendarForecast(homeState) else null

    var subPage by remember { mutableStateOf<TodaySubPage?>(null) }
    var modal by remember { mutableStateOf<TodayModal?>(null) }
    val holding = remember { DoneHolding() }
    var controlsHeight by remember { mutableIntStateOf(0) }

    val listState = rememberLazyListState()
    fun selectDay(day: LocalDate) {
        calDay = day
        chosenAgendaDay = day
        stripAnchorDay = day
    }
    fun openDay(day: LocalDate) {
        if (calendarOpen) selectDay(day)
        subPage = TodaySubPage.Day(day)
    }
    fun moveMonth(delta: Int) {
        val (year, month) = TodayDays.addMonths(monthYear, monthNum, delta)
        selectDay(MonthChoice.day(year, month, today))
    }
    fun moveWeek(delta: Int) {
        val next = TodayDays.week(calDay.plusWeeks(delta.toLong()), uiState.weekStarts)
        selectDay(if (today in next) today else next.first())
    }
    val peopleById = remember(homeState.people, uiState.animals, uiState.otherEntities) {
        uiState.allEntities(homeState.people).associateBy { it.id }
    }

    LaunchedEffect(homeState.coreRevision, today, homeState.phase, homeState.readOnlyBrowse) {
        controller.load()
    }
    // The chores are read with the rest, so Today's rows show once, the chores among them (aphone-m01).
    LaunchedEffect(homeState.phase, homeState.choresEnabled) {
        if (homeState.phase == org.homefellow.app.HomeState.Phase.Member && homeState.choresEnabled) {
            model.presentation.chores.warm(model)
        }
    }
    // On a board the Groceries panel is read ahead too, so the panels show together.
    LaunchedEffect(homeState.phase, homeState.listsEnabled, board) {
        if (board && homeState.phase == org.homefellow.app.HomeState.Phase.Member && homeState.listsEnabled) {
            model.presentation.lists.warm(model)
        }
    }
    val choresRead = (!homeState.choresEnabled || model.presentation.chores.tried.value ||
        model.presentation.chores.loaded.value) &&
        (!board || !homeState.listsEnabled || model.presentation.lists.tried.value)
    // Launch: once the first read's rows are composed and drawn beneath the splash (and the faces among them
    // decoded), the splash may go, in one fade (aphone-mr001, atab-mr001).
    val rowsShown = TodayHold.shows(uiState, choresRead)
    LaunchedEffect(rowsShown) {
        if (rowsShown && !org.homefellow.app.LaunchReveal.todayDrawn) {
            // Then the app settles: a run of on-time frames, so the fade isn't drawn over work still under way.
            var last = androidx.compose.runtime.withFrameNanos { it }
            val began = last
            var smooth = 0
            while (smooth < org.homefellow.app.LaunchReveal.SETTLED_FRAMES &&
                last - began < org.homefellow.app.LaunchReveal.SETTLE_MAX_MS * 1_000_000L
            ) {
                val now = androidx.compose.runtime.withFrameNanos { it }
                smooth = if (now - last < 24_000_000L) smooth + 1 else 0
                last = now
            }
            org.homefellow.app.LaunchReveal.todayDrawn = true
        }
    }

    // Re-tapping the Today tab scrolls smoothly back to top and exits any open sub-page.
    LaunchedEffect(homeState.tabRetapNonce) {
        if (homeState.tabRetapNonce > 0 && homeState.selectedTab == org.homefellow.app.AppTab.Today) {
            subPage = null
            selectDay(today)
            if (calendarOpen) listState.animateScrollToItem(0)
        }
    }

    // Consume deep-link / Ask lookup / notification navigation requests targeting Today.
    LaunchedEffect(
        homeState.pendingTodayDay,
        homeState.pendingTodayAllTodos,
        homeState.pendingTodayTodoId,
    ) {
        when {
            homeState.pendingTodayDay != null -> {
                subPage = TodaySubPage.Day(homeState.pendingTodayDay!!)
                model.navigation.consumeTodayNavigation()
            }
            homeState.pendingTodayAllTodos -> {
                subPage = TodaySubPage.AllTodos
                model.navigation.consumeTodayNavigation()
            }
            !homeState.pendingTodayTodoId.isNullOrBlank() -> {
                modal = TodayModal.TodoDetail(homeState.pendingTodayTodoId!!)
                model.navigation.consumeTodayNavigation()
            }
        }
    }

    BackHandler(enabled = subPage != null) {
        subPage = null
    }

    // Back after a while away (ten minutes): Today's own top, not a page left open (iOS `TodayScreen`).
    var leftAt by remember { mutableStateOf<Long?>(null) }
    var calendarRefused by remember { mutableStateOf(TodayPrefs.calendarRefused(context)) }
    val lifecycleOwner = androidx.lifecycle.compose.LocalLifecycleOwner.current
    androidx.compose.runtime.DisposableEffect(lifecycleOwner) {
        val observer = androidx.lifecycle.LifecycleEventObserver { _, event ->
            when (event) {
                androidx.lifecycle.Lifecycle.Event.ON_STOP -> leftAt = System.currentTimeMillis()
                androidx.lifecycle.Lifecycle.Event.ON_START -> {
                    val away = leftAt
                    if (away != null && System.currentTimeMillis() - away > 600_000L) {
                        subPage = null
                        selectDay(today)
                        if (calendarOpen) scope.launch { listState.scrollToItem(0) }
                    }
                    leftAt = null
                    // Access allowed in Settings meanwhile: the refusal is over.
                    if (AndroidCalendarProvider.hasReadPermission(context)) TodayPrefs.setCalendarRefused(context, false)
                    calendarRefused = TodayPrefs.calendarRefused(context)
                }
                else -> Unit
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    val calendarAdd: @Composable () -> Unit = {
        if (canChange) TodayAddMenu(
            addEvent = { modal = TodayModal.EventEditor(initialDay = calDay) },
            addTodo = { modal = TodayModal.TodoEditor(initialDay = calDay) },
        )
    }

    // An event chosen elsewhere (search): its sheet opens over Today.
    LaunchedEffect(TodayNav.pendingEvent) {
        TodayNav.pendingEvent?.let { target ->
            TodayNav.pendingEvent = null
            modal = TodayModal.EventDetail(target)
        }
    }

    // Lazy 365-day agenda entries ("Later" + named month headers beyond 35 days).
    // Each event once, on its first day (or today if it began before), never repeated across its days.
    val agendaDays = remember(today, uiState.agendaByDay, uiState.todosOnDay) {
        AgendaBreaks.agendaDays(today, uiState.agendaByDay, uiState.todosOnDay)
    }
    val agendaEntries = remember(agendaDays, today) {
        AgendaBreaks.layout(agendaDays, today)
    }

    // Track the top visible agenda day while scrolling so WeekStrip follows the scrolled week.
    val visibleAgendaDay by remember {
        derivedStateOf {
            listState.layoutInfo.visibleItemsInfo
                .mapNotNull { info ->
                    val k = info.key as? String ?: return@mapNotNull null
                    if (k.startsWith("day-")) runCatching { LocalDate.parse(k.removePrefix("day-")) }.getOrNull() else null
                }
                .firstOrNull()
        }
    }
    // Scrolling moves the strip's week, never the day chosen on it (which is the one tapped).
    LaunchedEffect(visibleAgendaDay) {
        val d = visibleAgendaDay ?: return@LaunchedEffect
        if (TodayDays.weekStart(d, uiState.weekStarts) != TodayDays.weekStart(stripAnchorDay, uiState.weekStarts)) {
            stripAnchorDay = d
        }
    }

    /** Scrolls the agenda to a day, or the next day with something on it, its heading just under the pinned strip. */
    fun scrollAgendaTo(d: LocalDate) {
        val targetDay = agendaDays.firstOrNull { !it.isBefore(d) } ?: return
        val entryIdx = agendaEntries.indexOfFirst { it is AgendaBreakEntry.Day && it.date == targetDay }
        if (entryIdx < 0) return
        val visible = listState.layoutInfo.visibleItemsInfo.firstOrNull { it.key == "day-$targetDay" }?.index
        val prefixCount = listState.layoutInfo.totalItemsCount - agendaEntries.size
        val index = visible ?: (prefixCount + entryIdx).takeIf { prefixCount >= 0 } ?: return
        scope.launch { listState.animateScrollToItem(index, -controlsHeight) }
    }

    // Week and Month open at their top, under the pinned controls, as the iPhone and iPad do (iOS
    // `TodayScreen.onChange(of: view)`), so their rows aren't left under the chores and to-dos above.
    LaunchedEffect(mode) {
        if (mode == TodayViewMode.Agenda) return@LaunchedEffect
        if (listState.firstVisibleItemIndex == 0 && listState.firstVisibleItemScrollOffset == 0) return@LaunchedEffect
        kotlinx.coroutines.delay(120)
        val controls = listState.layoutInfo.visibleItemsInfo.firstOrNull { it.key == "mode-controls" } ?: return@LaunchedEffect
        listState.animateScrollToItem(controls.index)
    }

    // Scroll to an added event only when the calendar agenda owns the list.
    LaunchedEffect(uiState.justAdded?.token) {
        val day = uiState.justAdded?.day ?: return@LaunchedEffect
        if (!calendarOpen || mode != TodayViewMode.Agenda) return@LaunchedEffect
        kotlinx.coroutines.delay(450)
        scrollAgendaTo(if (day.isBefore(today)) today else day)
    }

    // What a modal shows: a sheet over Today, or (an event or a to-do, on a tablet's board) the supporting pane.
    val modalContent: @Composable (TodayModal) -> Unit = { activeModal ->
        when (activeModal) {
            is TodayModal.EventDetail -> {
                EventDetailSheet(
                    target = activeModal.target,
                    homeState = homeState,
                    uiState = uiState,
                    controller = controller,
                    onDismiss = { modal = null },
                    onEditOwn = { review ->
                        modal = TodayModal.EventEditor(initialDay = review.item.startTime?.day ?: today, opening = review)
                    },
                    onOpenTodo = { id -> modal = TodayModal.TodoDetail(id) },
                    onAddTodoForEvent = { item -> modal = TodayModal.TodoEditor(beforeEvent = item) },
                )
            }
            is TodayModal.EventEditor -> {
                EventEditorSheet(
                    initialDay = activeModal.initialDay,
                    opening = activeModal.opening,
                    homeState = homeState,
                    uiState = uiState,
                    controller = controller,
                    onDismiss = { modal = null },
                )
            }
            is TodayModal.TodoDetail -> {
                TodoDetailSheet(
                    todoId = activeModal.todoId,
                    homeState = homeState,
                    uiState = uiState,
                    controller = controller,
                    onDismiss = { modal = null },
                    onEdit = { s -> modal = TodayModal.TodoEditor(editing = s) },
                )
            }
            is TodayModal.TodoEditor -> {
                TodoEditorSheet(
                    editing = activeModal.editing,
                    initialDay = activeModal.initialDay,
                    beforeEvent = activeModal.beforeEvent,
                    homeState = homeState,
                    uiState = uiState,
                    controller = controller,
                    onDismiss = { modal = null },
                )
            }
            TodayModal.ConnectCalendars -> {
                // At half height once choosing, so the week behind fills in as each switch turns on.
                val sheetState = rememberAdaptiveSheetState(skipPartiallyExpanded = false)
                AdaptiveSheet(
                    onDismissRequest = { modal = null },
                    sheetState = sheetState,
                    containerColor = Palette.Cream,
                ) {
                    AppSheetContainer(
                        title = "Connect your calendars",
                        onDismiss = { modal = null },
                    ) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .verticalScroll(rememberScrollState())
                                .navigationBarsPadding()
                                .padding(bottom = 16.dp),
                        ) {
                            CalendarConnectFlow(
                                model = model,
                                onDone = {
                                    modal = null
                                    calendarRefused = TodayPrefs.calendarRefused(context)
                                    scope.launch { controller.load(force = true) }
                                },
                                inSheet = true,
                                // From Today, asked only while the household hasn't said where new events go.
                                asksWhereNewEventsGo = uiState.newEventsCalendarId == null,
                                readsOnSwitch = true,
                                onSaid = { model.showToast(it) },
                                withPainting = true,
                            )
                        }
                    }
                }
            }
            TodayModal.InviteOtherParent -> {
                org.homefellow.app.settings.InviteLinkDialog(
                    model = model,
                    context = context,
                    allowChildToggle = false,
                    onSideBySide = {
                        modal = null
                        model.navigation.openDevicesInSettings()
                    },
                    onDismiss = { modal = null },
                )
            }
        }
    }

    // Today's board on a tablet: from expanded up, an opened event or to-do takes
    // the supporting pane beside the board, as Google Calendar keeps an event beside the month.
    val detailInPane = when (subPage) {
        TodaySubPage.AllTodos -> todoPane
        null -> if (calendarOpen) calendarPane else board && tier.hasSupportingPane
        else -> false
    }
    // At medium (a tablet upright) there's no supporting pane: an event or a to-do takes the whole pane, with the way
    // back at its top (atab-107, the guide's "Android medium: the whole pane").
    val detailFillsPane = board && !detailInPane && subPage == null
    BackHandler(enabled = modal?.isDetail == true && (detailInPane || detailFillsPane)) { modal = null }

    // Sub-screens pushed from Today
    when (val page = subPage) {
        is TodaySubPage.Day -> {
            DayScreen(
                day = page.date,
                today = today,
                timeZone = homeState.timeZone,
                uiState = uiState,
                peopleById = peopleById,
                colourMap = homeState.colours,
                canChange = canChange,
                onChangeDay = ::openDay,
                onBack = { subPage = null },
                onOpenEvent = { ev -> modal = TodayModal.EventDetail(EventSheetTarget(ev.event, ev.occurrence)) },
                onOpenTodo = { t -> modal = TodayModal.TodoDetail(t.id) },
                onTickTodo = { t -> controller.tickTodo(t) },
                onAddEvent = { d -> modal = TodayModal.EventEditor(initialDay = d) },
                onAddTodo = { d -> modal = TodayModal.TodoEditor(initialDay = d) },
                onEnsureRange = { f, l -> controller.ensureRange(f, l) },
                onSkipTodo = { t -> scope.launch { controller.skipTodo(t) } },
                onNotNeededTodo = { t -> scope.launch { controller.markNotNeeded(t.id) } },
                onDoneByTodo = { t, by -> controller.tickTodo(t, doneBy = by) },
                people = homeState.people,
                currentPersonId = homeState.thisPersonId,
            )
        }
        TodaySubPage.AllTodos -> if (todoPane) {
            // All to-dos as list and item (atab-100, the guide's "the list 360, the to-do"): the chosen to-do beside
            // the list, the first chosen to begin with.
            val chosenTodo = (modal as? TodayModal.TodoDetail)?.todoId
            LaunchedEffect(uiState.loaded, uiState.allTodos.size) {
                if (modal == null && uiState.loaded) {
                    TodoGroups.group(uiState.allTodos, today, uiState.weekStarts).firstOrNull()?.second?.firstOrNull()
                        ?.let { modal = TodayModal.TodoDetail(it.id) }
                }
            }
            Row(Modifier.fillMaxSize().background(Palette.Cream)) {
                Box(Modifier.width(tier.listPaneWidth).fillMaxHeight()) {
                    TodosScreen(
                        homeState = homeState,
                        uiState = uiState,
                        controller = controller,
                        onBack = { subPage = null; modal = null },
                        onOpenTodo = { id -> modal = TodayModal.TodoDetail(id) },
                        onAddTodo = { modal = TodayModal.TodoEditor() },
                        onSearch = { model.navigation.openSearch() },
                        onRefresh = { controller.refreshWithSync() },
                        chosenId = chosenTodo,
                    )
                }
                androidx.compose.material3.VerticalDivider(color = Palette.Line)
                Box(Modifier.weight(1f).fillMaxHeight().background(Palette.White).statusBarsPadding()) {
                    val active = modal
                    if (active != null && active.isDetail) {
                        CompositionLocalProvider(LocalSheetInPane provides true) {
                            key(active) { modalContent(active) }
                        }
                    }
                }
            }
        } else {
            TodosScreen(
                homeState = homeState,
                uiState = uiState,
                controller = controller,
                onBack = { subPage = null },
                onOpenTodo = { id -> modal = TodayModal.TodoDetail(id) },
                onAddTodo = { modal = TodayModal.TodoEditor() },
                onSearch = { model.navigation.openSearch() },
                onRefresh = { controller.refreshWithSync() },
            )
        }
        null -> {
            val hasDeviceCalendarsConnected = remember(homeState.coreRevision, uiState.calendars) {
                DeviceCalendarPrefs.hasAnyConnected(context) || uiState.calendars.any { it.sentHere }
            }
            val refused = calendarRefused && !AndroidCalendarProvider.hasReadPermission(context)
            // The agenda's own invitation to connect stands in for an empty week; then the offer row doesn't say it too.
            val showsInvitation = TodayOffers.showsInvitation(
                agenda = mode == TodayViewMode.Agenda,
                loaded = uiState.loaded,
                householdHasCalendars = uiState.calendars.isNotEmpty(),
                canChange = canChange,
                refused = refused,
                nothingToConnect = hasDeviceCalendarsConnected,
            )
            var offersTick by remember { mutableIntStateOf(0) }
            var inviteOfferDismissed by remember {
                mutableStateOf(org.homefellow.app.setup.SetupPrefs.isInviteOfferDismissed(context))
            }
            var otherGrownUpWithoutPhone by remember { mutableStateOf<String?>(null) }
            LaunchedEffect(homeState.coreRevision, homeState.people, inviteOfferDismissed, homeState.isChild, canChange) {
                if (inviteOfferDismissed || homeState.isChild || !canChange) {
                    otherGrownUpWithoutPhone = null
                    return@LaunchedEffect
                }
                val otherAdults = homeState.people.filter { !it.gone && it.kind != "child" && it.id != homeState.thisPersonId }
                if (otherAdults.isEmpty()) {
                    otherGrownUpWithoutPhone = null
                    return@LaunchedEffect
                }
                val activeDeviceOwners = runCatching {
                    model.read(DeviceRequests.devices)
                        .filter { it.isActive }
                        .mapNotNull { it.person }
                        .toSet()
                }.getOrDefault(emptySet())
                val uninvited = otherAdults.filter { it.id !in activeDeviceOwners }
                otherGrownUpWithoutPhone = when {
                    uninvited.isEmpty() -> null
                    uninvited.size == 1 -> uninvited.first().name
                    else -> ""
                }
            }

            // Done on Today: the row is struck, dims and stays where it was until Today is left (docs/app.md,
            // "Motion"); its circle takes the tick back.
            val toggleTodo: (DueTodo, List<DueTodo>, String) -> Unit = { t, shown, list ->
                if (t.id in uiState.struckTodoIds) {
                    holding.release(t.id)
                    controller.untickById(t.id)
                } else {
                    holding.hold(t, shown, list)
                    controller.tickTodo(t)
                }
            }
            val doneBy: (DueTodo, String, List<DueTodo>, String) -> Unit = { t, by, shown, list ->
                holding.hold(t, shown, list)
                controller.tickTodo(t, doneBy = by)
            }

            @Suppress("UNUSED_VARIABLE") val tick = offersTick
            val offer = TodayOffers.pick(
                canChange = canChange,
                loaded = uiState.loaded,
                refused = refused,
                nothingToConnect = hasDeviceCalendarsConnected,
                showsInvitation = calendarOpen && showsInvitation,
                calendarHidden = TodayPrefs.offerHidden(context, TodayOffers.Offer.Calendars, today),
                accessHidden = TodayPrefs.offerHidden(context, TodayOffers.Offer.CalendarAccess, today),
                inviteWho = otherGrownUpWithoutPhone,
                isChild = homeState.isChild,
                inviteHidden = inviteOfferDismissed,
            )
            val offerContent: @Composable (TodayOffers.Offer) -> Unit = { offer ->
                            when (offer) {
                                TodayOffers.Offer.CalendarAccess -> BentoOffer(
                                    text = "Homefellow can't see your calendars",
                                    button = "Open Settings",
                                    onClick = {
                                        val intent = android.content.Intent(
                                            android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                                            android.net.Uri.fromParts("package", context.packageName, null),
                                        )
                                        runCatching { context.startActivity(intent) }
                                    },
                                    secondary = "Not now",
                                    onSecondary = {
                                        TodayPrefs.hideOffer(context, TodayOffers.Offer.CalendarAccess, today)
                                        offersTick++
                                    },
                                )
                                TodayOffers.Offer.Calendars -> BentoOffer(
                                    text = "Connect your calendars",
                                    button = "Connect",
                                    onClick = { modal = TodayModal.ConnectCalendars },
                                    secondary = "Not now",
                                    onSecondary = {
                                        TodayPrefs.hideOffer(context, TodayOffers.Offer.Calendars, today)
                                        offersTick++
                                    },
                                )
                                TodayOffers.Offer.Invite -> {
                                    val personName = otherGrownUpWithoutPhone?.takeIf { it.isNotBlank() }
                                    BentoOffer(
                                        text = if (personName != null) "Invite $personName" else "Invite someone",
                                        button = "Invite",
                                        onClick = { modal = TodayModal.InviteOtherParent },
                                        secondary = "Not now",
                                        onSecondary = {
                                            org.homefellow.app.setup.SetupPrefs.dismissInviteOffer(context)
                                            inviteOfferDismissed = true
                                        },
                                    )
                                }
                            }
            }
            // Compact Calendar owns its toolbar. The view switcher stays pinned below it.
            val calendarItems: androidx.compose.foundation.lazy.LazyListScope.(Boolean) -> Unit = { inPane ->
                if (!inPane) stickyHeader(key = "mode-controls") {
                    Box(Modifier.fillMaxWidth().background(Palette.Cream)
                        .onSizeChanged { controlsHeight = it.height }.padding(bottom = Space.xs)) {
                        ReadableColumn(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                            TodayModeBar(mode, onModeChange = { mode = it }, onOpenDay = { openDay(calDay) })
                            if (mode == TodayViewMode.Agenda) {
                                // The strip's heading as Week's (T47): its month, or its span across two, in one style.
                                Text(
                                    text = WeekHeading.title(TodayDays.week(stripAnchorDay, uiState.weekStarts)),
                                    style = Look.lead,
                                )
                                WeekStrip(
                                    anchorDay = stripAnchorDay,
                                    today = today,
                                    activeDay = chosenAgendaDay,
                                    weekStarts = uiState.weekStarts,
                                    uiState = uiState,
                                    colourMap = homeState.colours,
                                    // A tap chooses the day and scrolls the agenda to it (or the next with something on
                                    // it); a long press opens it.
                                    onSelectDay = { d ->
                                        selectDay(d)
                                        scrollAgendaTo(d)
                                    },
                                    onOpenDay = { d -> subPage = TodaySubPage.Day(d) },
                                    // A swipe moves a week and brings the agenda to it; never before this week.
                                    onMoveWeek = { delta ->
                                        val next = StripWeek.move(stripAnchorDay, delta, today, uiState.weekStarts)
                                        if (next != null) {
                                            selectDay(if (next < today) today else next)
                                            scrollAgendaTo(if (next.isBefore(today)) today else next)
                                        }
                                    },
                                )
                            }
                        }
                    }
                }

                // Order 6: Active calendar view (Agenda 365-day lazy list / Week / Month)
                when (mode) {
                    TodayViewMode.Agenda -> {
                        if (uiState.cutShort || uiState.notWorkedOutCount > 0) {
                            item(key = "cut-short") {
                                ReadableColumn(modifier = Modifier.padding(top = Space.s, bottom = 8.dp)) {
                                    Text(
                                        text = if (uiState.cutShort) {
                                            "There's more on the calendar than this list can show."
                                        } else {
                                            "Some repeating events couldn't be worked out, so they aren't shown."
                                        },
                                        style = Look.small,
                                    )
                                }
                            }
                        }
                        if (showsInvitation) {
                            // The agenda's invitation to connect, once, before whatever is already on it.
                            item(key = "agenda-invitation") {
                                ReadableColumn(
                                    modifier = Modifier.padding(vertical = Space.l),
                                    verticalArrangement = Arrangement.spacedBy(Space.m),
                                ) {
                                    EmptyLine(text = "Your week fills in when you connect your calendars.")
                                    PrimarySunButton(
                                        text = "Connect calendars",
                                        onClick = { modal = TodayModal.ConnectCalendars },
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                }
                            }
                        }
                        if (uiState.loaded && agendaEntries.isEmpty()) {
                            if (uiState.calendars.isNotEmpty()) {
                                item(key = "agenda-empty") {
                                    ReadableColumn(modifier = Modifier.padding(vertical = Space.l)) {
                                        EmptyLine(text = "Nothing coming up.")
                                    }
                                }
                            }
                        } else {
                            items(
                                items = agendaEntries,
                                key = { entry ->
                                    when (entry) {
                                        AgendaBreakEntry.Later -> "later"
                                        is AgendaBreakEntry.Month -> "month-${entry.year}-${entry.month}"
                                        is AgendaBreakEntry.Day -> "day-${entry.date}"
                                    }
                                },
                            ) { entry ->
                                when (entry) {
                                    AgendaBreakEntry.Later -> {
                                        ReadableColumn(modifier = Modifier.padding(top = Space.xl)) {
                                            Text(
                                                text = "Later",
                                                style = Look.lead.copy(color = Palette.Ink2),
                                            )
                                        }
                                    }
                                    is AgendaBreakEntry.Month -> {
                                        ReadableColumn(modifier = Modifier.padding(top = Space.s)) {
                                            Text(
                                                text = entry.title,
                                                style = Look.heading.copy(color = Palette.Ink2),
                                            )
                                        }
                                    }
                                    is AgendaBreakEntry.Day -> {
                                        val d = entry.date
                                        val dayEvents = uiState.agendaOn(d)
                                        val topEvents = dayEvents.filter { AgendaPlacing.isTopOfDay(it, d) }
                                        val timedEvents = dayEvents.filter { !AgendaPlacing.isTopOfDay(it, d) }
                                        val dayTodosNow = uiState.todosOnDay[d].orEmpty()
                                        val dayTodos = holding.list(dayTodosNow, "day-$d", uiState.struckTodoIds)
                                        ReadableColumn(modifier = Modifier.padding(top = Space.s)) {
                                            AppCard(contentPadding = PaddingValues(horizontal = Space.s, vertical = Space.xs)) {
                                                Row(
                                                    modifier = Modifier
                                                        .fillMaxWidth()
                                                        .heightIn(min = 48.dp)
                                                        .clickable(onClickLabel = "Open ${TodayWords.longDay(d)}") {
                                                            openDay(d)
                                                        }
                                                        .padding(bottom = Space.xs),
                                                    verticalAlignment = Alignment.CenterVertically,
                                                ) {
                                                    Text(
                                                        text = TodayWords.dayHeading(d, today),
                                                        style = Look.heading,
                                                        modifier = Modifier.weight(1f),
                                                    )
                                                }
                                                Hairline()
                                                topEvents.forEachIndexed { idx, ev ->
                                                    AgendaEventRow(
                                                        item = ev,
                                                        day = d,
                                                        peopleById = peopleById,
                                                        colourMap = homeState.colours,
                                                        onClick = { modal = TodayModal.EventDetail(EventSheetTarget(ev.event, ev.occurrence)) },
                                                        flashTrigger = uiState.flashToken(ev.event),
                                                    )
                                                    if (idx < topEvents.lastIndex || dayTodos.isNotEmpty() || timedEvents.isNotEmpty()) {
                                                        Hairline()
                                                    }
                                                }
                                                dayTodos.forEachIndexed { idx, t ->
                                                    key(t.id) {
                                                    TodoItemRow(
                                                        todo = t,
                                                        inAgenda = true,
                                                        subtitle = uiState.todoLine(t, today),
                                                        assignee = t.who?.let { peopleById[it] },
                                                        struck = t.id in uiState.struckTodoIds,
                                                        canChange = canChange,
                                                        onCheck = { toggleTodo(t, dayTodos, "day-$d") },
                                                        onClick = { modal = TodayModal.TodoDetail(t.id) },
                                                        onSkip = { scope.launch { controller.skipTodo(t) } },
                                                        onNotNeeded = { scope.launch { controller.markNotNeeded(t.id) } },
                                                        onDoneBy = { by -> doneBy(t, by, dayTodos, "day-$d") },
                                                        people = homeState.people,
                                                        currentPersonId = homeState.thisPersonId,
                                                        flashTrigger = uiState.flashToken(t.id),
                                                    )
                                                    }
                                                    if (idx < dayTodos.lastIndex || timedEvents.isNotEmpty()) {
                                                        Hairline()
                                                    }
                                                }
                                                timedEvents.forEachIndexed { idx, ev ->
                                                    AgendaEventRow(
                                                        item = ev,
                                                        day = d,
                                                        peopleById = peopleById,
                                                        colourMap = homeState.colours,
                                                        onClick = { modal = TodayModal.EventDetail(EventSheetTarget(ev.event, ev.occurrence)) },
                                                        flashTrigger = uiState.flashToken(ev.event),
                                                    )
                                                    if (idx < timedEvents.lastIndex) {
                                                        Hairline()
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    TodayViewMode.Week -> {
                        item(key = "week-view") {
                            // The week's seven days share the screen under the pinned controls (aphone-049): taller
                            // rows rather than a band of empty paper under Saturday.
                            val viewportPx by remember { derivedStateOf { listState.layoutInfo.viewportSize.height } }
                            val density = androidx.compose.ui.platform.LocalDensity.current
                            val dayRowMin = with(density) {
                                WeekFill.rowMin(viewportPx.toDp(), controlsHeight.toDp())
                            }
                            ReadableColumn {
                                TodayWeekView(
                                    rowMin = dayRowMin,
                                    anchorDay = weekAnchor,
                                    today = today,
                                    uiState = uiState,
                                    colourMap = homeState.colours,
                                    onChangeWeek = ::moveWeek,
                                    onThisWeek = { selectDay(today) },
                                    weather = weather,
                                    onOpenDay = ::openDay,
                                    onEnsureRange = { f, l -> controller.ensureRange(f, l) },
                                )
                            }
                        }
                        // Room enough at the foot for the week to sit under the pinned controls (iOS `week`'s foot).
                        item(key = "week-foot") { ViewFoot(listState) }
                    }
                    TodayViewMode.Month -> {
                        item(key = "month-view") {
                            ReadableColumn {
                                TodayMonthView(
                                    year = monthYear,
                                    month = monthNum,
                                    selectedDay = calDay,
                                    today = today,
                                    uiState = uiState,
                                    peopleById = peopleById,
                                    colourMap = homeState.colours,
                                    canChange = canChange,
                                    onChangeMonth = ::moveMonth,
                                    onSelectDay = ::selectDay,
                                    onOpenDay = ::openDay,
                                    onOpenEvent = { ev -> modal = TodayModal.EventDetail(EventSheetTarget(ev.event, ev.occurrence)) },
                                    onOpenTodo = { t -> modal = TodayModal.TodoDetail(t.id) },
                                    onTickTodo = { t -> controller.tickTodo(t) },
                                    onAddEventForDay = { d -> modal = TodayModal.EventEditor(initialDay = d) },
                                    onEnsureRange = { f, l -> controller.ensureRange(f, l) },
                                    onSkipTodo = { t -> scope.launch { controller.skipTodo(t) } },
                                    onNotNeededTodo = { t -> scope.launch { controller.markNotNeeded(t.id) } },
                                    onDoneByTodo = { t, by -> controller.tickTodo(t, doneBy = by) },
                                    people = homeState.people,
                                    currentPersonId = homeState.thisPersonId,
                                )
                            }
                        }
                        // The month too: without room at the foot, a short month can't reach the pinned controls and
                        // the chores' goal tracks above it are left showing under the status bar.
                        item(key = "month-foot") { ViewFoot(listState) }
                    }
                }
                }

            val pullState = androidx.compose.material3.pulltorefresh.rememberPullToRefreshState()
            if (detailFillsPane && modal?.isDetail == true) {
                val active = modal!!
                // Upright, the item is a card on the paper held to a reading width and as tall as what it holds
                // (android-tablet-r2n012): labels, chevrons and switches together, and no pane-tall white field
                // with its lower half empty.
                Box(
                    Modifier.fillMaxSize().background(Palette.Cream).statusBarsPadding()
                        .padding(horizontal = org.homefellow.app.app.WideLayout.margin)
                        .padding(top = org.homefellow.app.app.WideLayout.margin, bottom = Space.l),
                    contentAlignment = Alignment.TopCenter,
                ) {
                    // The bars are the pane's, not the card's: no gesture-bar room inside it.
                    Box(Modifier.widthIn(max = 560.dp).consumeWindowInsets(androidx.compose.foundation.layout.WindowInsets.navigationBars)) {
                        CompositionLocalProvider(LocalSheetInPane provides true, LocalSheetHugsContent provides true) {
                            key(active) { modalContent(active) }
                        }
                    }
                }
            } else if (gridCalendar && calendarOpen) {
                // The Calendar place (atab-061, atab-062): the view across the content pane, the chosen day (or what's
                // opened from it) in the supporting pane.
                val calMargin = org.homefellow.app.app.WideLayout.margin
                val weekDays = TodayDays.week(weekAnchor, uiState.weekStarts)
                LaunchedEffect(mode, weekAnchor, monthYear, monthNum) {
                    when (mode) {
                        TodayViewMode.Week -> controller.ensureRange(weekDays.first(), weekDays.last().plusDays(6))
                        TodayViewMode.Month -> {
                            val f = java.time.LocalDate.of(monthYear, monthNum, 1)
                            controller.ensureRange(TodayDays.weekStart(f, uiState.weekStarts), f.plusMonths(1).plusDays(7))
                        }
                        TodayViewMode.Agenda -> Unit
                    }
                }
                val thisWeek = weekDays.first() == TodayDays.weekStart(today, uiState.weekStarts)
                val calTitle = when (mode) {
                    TodayViewMode.Week -> if (thisWeek) "This week" else WeekHeading.title(weekDays)
                    TodayViewMode.Month -> TodayWords.monthTitle(monthYear, monthNum)
                    TodayViewMode.Agenda -> "Agenda"
                }
                fun step(delta: Int) {
                    modal = null
                    when (mode) {
                        TodayViewMode.Week -> moveWeek(delta)
                        TodayViewMode.Month -> moveMonth(delta)
                        TodayViewMode.Agenda -> Unit
                    }
                }
                fun choose(day: LocalDate) {
                    modal = null
                    if (calendarPane) selectDay(day) else openDay(day)
                }
                Row(Modifier.fillMaxSize().background(Palette.Cream)) {
                    Column(Modifier.weight(1f).fillMaxHeight().statusBarsPadding()) {
                        PageHeading(calTitle, TodayWords.longDay(calDay)) {
                            androidx.compose.material3.IconButton(onClick = { subPage = TodaySubPage.AllTodos }) {
                                Icon(Icons.Outlined.Checklist, "To-dos", tint = Palette.Ink)
                            }
                            androidx.compose.material3.IconButton(onClick = {
                                selectDay(today)
                                modal = null
                                if (mode == TodayViewMode.Agenda) scope.launch { listState.scrollToItem(0) }
                            }) {
                                Icon(Icons.Outlined.Today, contentDescription = "Today", tint = Palette.Ink)
                            }
                            androidx.compose.material3.IconButton(onClick = model.navigation::openSearch) {
                                Icon(Icons.Outlined.Search, contentDescription = "Search", tint = Palette.Ink)
                            }
                            calendarAdd()
                        }
                        Row(
                            Modifier.fillMaxWidth().padding(horizontal = calMargin),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            TodayModeBar(mode, onModeChange = { mode = it; modal = null },
                                onOpenDay = { modal = null; openDay(calDay) }, modifier = Modifier.weight(1f))
                            if (mode != TodayViewMode.Agenda) {
                                androidx.compose.material3.IconButton(onClick = { step(-1) }) {
                                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, "Previous ${mode.label}", tint = Palette.Ink)
                                }
                                androidx.compose.material3.IconButton(onClick = { step(1) }) {
                                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, "Next ${mode.label}", tint = Palette.Ink)
                                }
                            }
                        }
                        Spacer(Modifier.height(Space.s))
                        val viewModifier = Modifier
                            .weight(1f)
                            .fillMaxWidth()
                            .padding(start = calMargin, end = if (calendarPane) Space.m else calMargin, bottom = Space.m)
                            .raisedCard()
                            .padding(vertical = Space.xs, horizontal = Space.xxs)
                        when (mode) {
                            TodayViewMode.Week -> CalendarWeekGrid(
                                days = weekDays,
                                today = today,
                                chosen = calDay,
                                uiState = uiState,
                                colourMap = homeState.colours,
                                onChooseDay = ::choose,
                                onOpenEvent = { day, ev ->
                                    selectDay(day)
                                    modal = TodayModal.EventDetail(EventSheetTarget(ev.event, ev.occurrence))
                                },
                                weather = weather,
                                modifier = viewModifier,
                                zone = homeState.timeZone,
                            )
                            TodayViewMode.Month -> CalendarMonthGrid(
                                year = monthYear,
                                month = monthNum,
                                today = today,
                                chosen = calDay,
                                uiState = uiState,
                                colourMap = homeState.colours,
                                onChooseDay = ::choose,
                                onOpenEvent = { day, ev ->
                                    selectDay(day)
                                    modal = TodayModal.EventDetail(EventSheetTarget(ev.event, ev.occurrence))
                                },
                                modifier = viewModifier.padding(bottom = org.homefellow.app.design.gestureBarHeight() + Space.xs),
                            )
                            TodayViewMode.Agenda -> Box(Modifier.weight(1f).fillMaxWidth()) {
                                LazyColumn(
                                    state = listState,
                                    modifier = Modifier.fillMaxSize(),
                                    contentPadding = PaddingValues(bottom = Space.xs),
                                ) {
                                    calendarItems(true)
                                    scrollFoot()
                                }
                            }
                        }
                    }
                    if (calendarPane) Box(
                        Modifier
                            .width(org.homefellow.app.app.WideLayout.supportingPane + calMargin)
                            .fillMaxHeight().statusBarsPadding()
                            .padding(end = calMargin, top = Space.s, bottom = Space.m)
                            .raisedCard(),
                    ) {
                        val paneShows = modal?.takeIf { detailInPane && it.isDetail }
                        // The pane changes from This week to a to-do or an event, and back, by Material's fade-through (atab-m08).
                        val paneReduce = org.homefellow.app.design.rememberReduceMotion()
                        androidx.compose.animation.AnimatedContent(
                            targetState = paneShows,
                            transitionSpec = { org.homefellow.app.design.Transitions.fadeThrough(paneReduce) },
                            label = "supportingPane",
                        ) { active ->
                        if (active != null) {
                            Box(Modifier.statusBarsPadding()) {
                                CompositionLocalProvider(LocalSheetInPane provides true) {
                                    key(active) { modalContent(active) }
                                }
                            }
                        } else {
                            CalendarDayPane(
                                day = calDay,
                                today = today,
                                uiState = uiState,
                                peopleById = peopleById,
                                colourMap = homeState.colours,
                                canChange = canChange,
                                onOpenEvent = { ev -> modal = TodayModal.EventDetail(EventSheetTarget(ev.event, ev.occurrence)) },
                                onOpenTodo = { t -> modal = TodayModal.TodoDetail(t.id) },
                                onTickTodo = { t -> controller.tickTodo(t) },
                                onAddEventForDay = { d -> modal = TodayModal.EventEditor(initialDay = d) },
                                people = homeState.people,
                                currentPersonId = homeState.thisPersonId,
                                modifier = Modifier
                                    .fillMaxSize()
                                    .statusBarsPadding()
                                    .padding(horizontal = calMargin)
                                    .padding(top = Space.l),
                                readsOn = true,
                            )
                        }
                        }
                    }
                }
            } else if (!calendarOpen) {
                val detail = modal?.takeIf { detailInPane && it.isDetail }
                Row(Modifier.fillMaxSize().background(Palette.Cream)) {
                    Box(Modifier.weight(1f).fillMaxHeight()) {
                        PullToRefreshBox(
                            isRefreshing = uiState.refreshing, onRefresh = { controller.refreshWithSync() },
                            state = pullState, modifier = Modifier.fillMaxSize(),
                        ) {
                            PersonalBento(
                                model, homeState, uiState,
                                openEvent = { modal = TodayModal.EventDetail(EventSheetTarget(it.event, it.occurrence)) },
                                openTodo = { modal = TodayModal.TodoDetail(it) },
                                tickTodo = { controller.tickTodo(it) },
                                allTodos = { subPage = TodaySubPage.AllTodos },
                                addEvent = { modal = TodayModal.EventEditor(initialDay = today) },
                                addTodo = { modal = TodayModal.TodoEditor() },
                                offer = {
                                    val duplicate = org.homefellow.app.setup.SetupParityLogic.duplicatePersonName(
                                        peopleNames = homeState.people.filter { !it.gone }.map { it.name },
                                        addedName = org.homefellow.app.setup.SetupPrefs.addedBeforeCopyName(context),
                                    ) != null
                                    if (homeState.hasCopyBanner || duplicate) CopyStateBanner(state = homeState, model = model)
                                    if (offer != null) offerContent(offer)
                                },
                                choresSlot = choresSlot,
                            )
                        }
                    }
                    if (detail != null) {
                        androidx.compose.material3.VerticalDivider(color = Palette.Line)
                        Box(Modifier.width(org.homefellow.app.app.WideLayout.supportingPane).fillMaxHeight().background(Palette.Sheet).statusBarsPadding()) {
                            CompositionLocalProvider(LocalSheetInPane provides true) {
                                key(detail) { modalContent(detail) }
                            }
                        }
                    }
                }
            } else {
                // Compact Calendar keeps its own view switcher and week strip.
                Column(Modifier.fillMaxSize().background(Palette.Cream).statusBarsPadding()) {
                    PageHeading("Planner") {
                        androidx.compose.material3.IconButton(onClick = { subPage = TodaySubPage.AllTodos }) {
                            Icon(Icons.Outlined.Checklist, "To-dos", tint = Palette.Ink)
                        }
                        androidx.compose.material3.IconButton(onClick = model.navigation::openSearch) {
                            Icon(Icons.Outlined.Search, "Search", tint = Palette.Ink)
                        }
                        calendarAdd()
                    }
                    LazyColumn(state = listState, modifier = Modifier.fillMaxSize()) {
                        calendarItems(false)
                        scrollFoot()
                    }
                }
            }
        }
    }

    // Modal sheets (can open from Today, Week, Month, DayScreen, or TodosScreen). On a tablet's board an event or a
    // to-do opened from Today shows in the supporting pane instead (drawn there, not here).
    SheetHost(modal?.takeIf { !((detailInPane || detailFillsPane) && it.isDetail) }) { activeModal -> modalContent(activeModal) }

    // "Is this the same calendar?" deduplication modal triggered during calendar sync.
    uiState.sameCalendarQuestion?.let { question ->
        SameCalendarSheet(
            question = question,
            onSameCalendar = { controller.answerSameCalendar(context, question, same = true) },
            onKeepSeparate = { controller.answerSameCalendar(context, question, same = false) },
            onDismiss = { controller.dismissSameCalendar() },
        )
    }
}

/** The room Today's pinned controls keep above them: the status bar's height, less how far below the top they are. */
internal object PinnedControls {
    fun topRoom(offset: Int?, statusBar: Int): Int = if (offset == null) statusBar else (statusBar - offset).coerceIn(0, statusBar)
}

/** Size the calendar week to the space under the view switcher. */
object WeekFill {
    /** The week's heading, its gap and rule above the first day. */
    private val HEADING = 64.dp
    val MIN = 52.dp
    val MAX = 104.dp

    fun rowMin(viewport: androidx.compose.ui.unit.Dp, controls: androidx.compose.ui.unit.Dp): androidx.compose.ui.unit.Dp {
        if (viewport <= 0.dp) return MIN
        val room = viewport - controls - HEADING - Space.l
        return (room / 7).coerceIn(MIN, MAX)
    }
}

/**
 * Room enough at the foot of Week and Month for the view to sit under the pinned controls (iOS `week`'s foot), so
 * opening one never leaves the rows above it peeking under the status bar.
 */
@Composable
private fun ViewFoot(listState: androidx.compose.foundation.lazy.LazyListState) {
    val height by remember(listState) { derivedStateOf { listState.layoutInfo.viewportSize.height } }
    val viewport = with(androidx.compose.ui.platform.LocalDensity.current) { height.toDp() }
    Spacer(Modifier.height(maxOf(320.dp, viewport * 0.5f)))
}
