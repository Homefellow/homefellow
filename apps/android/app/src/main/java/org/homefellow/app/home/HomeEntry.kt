package org.homefellow.app.home

import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Board
import org.homefellow.app.design.PageLayout
import org.homefellow.app.design.Motion
import org.homefellow.app.design.rememberReduceMotion
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.relocation.bringIntoViewRequester
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.homefellow.app.AppTab
import org.homefellow.app.HomeModel
import org.homefellow.app.contacts.AddressBookRow
import org.homefellow.app.contacts.ContactsAccess
import org.homefellow.app.photos.PhotosAccess
import org.homefellow.app.photos.PhotosRow
import androidx.compose.runtime.CompositionLocalProvider
import org.homefellow.app.design.Ground
import org.homefellow.app.design.LocalGround
import org.homefellow.app.design.Space
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.ReadableColumn

// One state per request. A cancelled read can never put rows back under a different query.
@Composable
internal fun savedLookup(
    model: HomeModel,
    query: String,
    revision: Long,
    retry: Int,
    limit: Int,
): Result<List<HomeSearchHit>>? {
    val key = remember(model, query, revision, retry, limit) { Any() }
    var response by remember(key) { mutableStateOf<Result<List<HomeSearchHit>>?>(null) }
    LaunchedEffect(key) {
        if (query.isBlank()) return@LaunchedEffect
        delay(150L)
        response = lookupRead { model.core().findHome(query, limit) }
    }
    return response
}

/** The family portrait row, areas and personal Later shortcuts, with guided questions on demand. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeTabScreen(model: HomeModel) {
    // On the paper: the phone's tab bar takes it too (anc-001).
    org.homefellow.app.design.BarGround.Say(org.homefellow.app.design.Ground.Paper)
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val today = state.today()

    // Kept across tabs and pages (aphone-m02): Home opens whole, as it was last drawn, never an empty household that
    // rebuilds in jumps; the first visit waits for one read of the lists and the questions together.
    val kept = model.presentation.home
    val lists = kept.lists.value ?: HomeListsData()
    val homeLoaded = kept.lists.value != null
    val questions = kept.questions.value
    var questionMemory by remember { mutableStateOf(HomeQuestionMemoryStore.load(context)) }
    var showMoreQuestions by remember { mutableStateOf(false) }

    val returning = remember(kept, state.householdReset) {
        kept.searchReturn?.takeIf { it.reset == state.householdReset }
    }
    var searchMode by rememberSaveable(kept, state.householdReset) { mutableStateOf(returning != null) }
    var searchQuery by rememberSaveable(kept, state.householdReset) { mutableStateOf(returning?.query.orEmpty()) }
    LaunchedEffect(kept, state.householdReset) { kept.searchReturn = null }
    val q = if (searchMode) searchQuery.trim() else ""
    var retry by remember { mutableIntStateOf(0) }
    val saved = savedLookup(model, q, state.coreRevision, retry, limit = 20)
    val found = saved?.getOrNull().orEmpty()
    val request = remember(q, state.coreRevision, retry) { Any() }
    var phoneByEntityId by remember(request) { mutableStateOf<Map<String, String>>(emptyMap()) }
    var calendar by remember(request) { mutableStateOf<CalendarMatches?>(null) }
    val searched = calendar != null
    val partial = calendar?.partial == true
    var copyNumber by remember { mutableStateOf<String?>(null) }
    var todayModal by remember { mutableStateOf<HomeTodayModal?>(null) }
    var refreshing by remember { mutableStateOf(false) }
    var addWizardStart by rememberSaveable(kept) { mutableStateOf<AddWizardStart?>(null) }
    var shortcut by rememberSaveable(kept) { mutableStateOf<AddSearchAction?>(null) }
    var subject by rememberSaveable(kept) { mutableStateOf<String?>(null) }
    var addArea by rememberSaveable(kept) { mutableStateOf<HouseholdArea?>(null) }
    fun start(action: AddSearchAction, forWhom: String?, origin: HouseholdArea? = null) {
        addArea = origin
        shortcut = action
        subject = forWhom
        addWizardStart = when (action) {
            is AddSearchAction.Vehicle -> AddWizardStart.Vehicle
            is AddSearchAction.Appliance -> AddWizardStart.Appliance
            AddSearchAction.AirFilter -> AddWizardStart.AirFilter
            is AddSearchAction.Helper -> AddWizardStart.Helper
            is AddSearchAction.PetOf, AddSearchAction.Pet -> AddWizardStart.Pet
            AddSearchAction.Person -> AddWizardStart.Person
            is AddSearchAction.OpenExisting -> null
        }
    }
    fun closeWizard() {
        addWizardStart = null
        addArea = null
        shortcut = null
        subject = null
    }
    val coverage = remember(context) { org.homefellow.app.core.AssetLists.providers(context).profiles["insurer"].orEmpty() }
    val homePrefs = remember { context.getSharedPreferences("homefellow_home", android.content.Context.MODE_PRIVATE) }
    var showGone by remember { mutableStateOf(false) }
    var localReload by remember { mutableIntStateOf(0) }
    var pendingAdded by remember(kept) { mutableStateOf<Pair<HouseholdArea, String>?>(null) }
    var justAdded by remember(kept) { mutableStateOf<Pair<HouseholdArea, JustAddedRow>?>(null) }
    // A new query starts at the top. Late phone numbers and calendar rows keep the current scroll.
    val resultsScroll = androidx.compose.runtime.key(kept, q) { rememberScrollState() }
    fun openRecord(id: String) {
        if (searchMode) kept.searchReturn = HomeKept.SearchReturn(searchQuery, resultsScroll.value, state.householdReset)
        model.navigation.openEntityPage(id)
    }
    val homeScrollState = androidx.compose.runtime.key(kept) { rememberScrollState(if (kept.lastReset == state.householdReset) kept.scroll else 0) }
    // Back from a page, Home is where it was left.
    androidx.compose.runtime.DisposableEffect(homeScrollState) { onDispose { kept.scroll = homeScrollState.value } }
    val goneBringIntoView = remember { androidx.compose.foundation.relocation.BringIntoViewRequester() }
    val revealGone by kept.revealGone.collectAsState()
    // "See it under No longer here" from the note: the group opens and comes into view.
    LaunchedEffect(revealGone) {
        if (revealGone > 0) {
            showGone = true
            delay(350)
            goneBringIntoView.bringIntoView()
            kept.revealGone.compareAndSet(revealGone, 0)
        }
    }

    // Only a removed phone looking at what it holds, and a shared screen, can't add: a child's device adds like a
    // grown-up's (iOS `HomeStore.cannotChange`).
    val canEdit = !state.cannotChange && !state.shared
    val membership = state.householdId.orEmpty() + "." + state.thisPersonId.orEmpty()
    val reviews = remember(membership) { AreaReviews(homePrefs, membership) }
    val householdTitle = state.household.takeIf { it.isNotBlank() } ?: "Home"

    val reduceMotion = rememberReduceMotion()
    LaunchedEffect(kept, state.householdReset) {
        if (state.householdReset != kept.lastReset) {
            kept.lastReset = state.householdReset
            if (reduceMotion) homeScrollState.scrollTo(0) else homeScrollState.animateScrollTo(0)
        }
    }

    LaunchedEffect(state.coreRevision, localReload, kept, canEdit) {
        val loaded = kept.load(model, canEdit)
        if (loaded != null) {
            // The first time something is in No longer here, the folded group opens by itself.
            if (loaded.gone.isNotEmpty() && !homePrefs.getBoolean("goneShownOnce", false)) {
                homePrefs.edit().putBoolean("goneShownOnce", true).apply()
                showGone = true
            }
            pendingAdded?.let { (area, id) ->
                if (area.records(loaded).any { it.id == id }) {
                    pendingAdded = null
                    justAdded = area to JustAddedRow(id)
                }
            }
        }
    }

    LaunchedEffect(request, saved) {
        if (saved == null) return@LaunchedEffect
        calendar = lookupRead {
            val core = model.core()
            phoneByEntityId = core.providerPhones(found, today)
            core.calendarMatches(today, state.timeZone, q)
        }.getOrElse { CalendarMatches(partial = true) }
    }

    val moreCards = remember(questions, lists) { HomeQuestionsLogic.cards(questions, lists) }

    androidx.activity.compose.BackHandler(searchMode && addWizardStart == null) {
        searchMode = false
        searchQuery = ""
    }
    val board = org.homefellow.app.app.LocalWindowTier.current.hasRail
    val ground = Board.ground
    CompositionLocalProvider(LocalGround provides Ground.Paper) {
    Box(Modifier.fillMaxSize().background(ground)) {
        if (searchMode) {
            val searchFocus = remember { FocusRequester() }
            var restoreOffset by remember { mutableStateOf(returning?.offset) }
            LaunchedEffect(searchFocus) {
                if (searchQuery.isEmpty()) searchFocus.requestFocus()
            }
            LaunchedEffect(q, searched) {
                if (q != returning?.query?.trim()) {
                    restoreOffset = null
                } else if (searched) {
                    restoreOffset?.let { resultsScroll.scrollTo(it) }
                    restoreOffset = null
                }
            }
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Palette.Cream)
                    .statusBarsPadding(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = Space.xxs, end = Space.margin, top = Space.xs, bottom = Space.xs),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Space.xxs),
                ) {
                    IconButton(
                        onClick = {
                            searchMode = false
                            searchQuery = ""
                        },
                    ) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Close search", tint = Palette.Ink)
                    }
                    OutlinedTextField(
                        value = searchQuery,
                        onValueChange = { searchQuery = it },
                        placeholder = {
                            Text(
                                HomeSearchWords.prompt(householdTitle),
                                style = Look.body.copy(color = Palette.Ink3),
                            )
                        },
                        leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null, tint = Palette.Ink2) },
                        trailingIcon = {
                            if (searchQuery.isNotEmpty()) {
                                IconButton(onClick = {
                                    searchQuery = ""
                                    searchFocus.requestFocus()
                                }) {
                                    Icon(Icons.Filled.Close, contentDescription = "Clear", tint = Palette.Ink2)
                                }
                            }
                        },
                        singleLine = true,
                        shape = RoundedCornerShape(16.dp),
                        colors = org.homefellow.app.design.fieldColors(),
                        modifier = Modifier.weight(1f).focusRequester(searchFocus),
                    )
                }
                HorizontalDivider(color = Palette.Line)
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(resultsScroll)
                        .padding(vertical = 12.dp),
                ) {
                    ReadableColumn {
                        if (searchQuery.isBlank()) {
                            Text("Try a room and item, like “kitchen fridge”, or a job, like “mechanic”.", style = Look.body.copy(color = Palette.Ink2))
                        } else {
                            val addResults = remember(searchQuery, canEdit, saved != null) {
                                if (canEdit && saved != null) AddSearchEngine.search(searchQuery, context = context).filterNot { it.isExisting }.take(4)
                                else emptyList()
                            }
                            SearchResultsSection(
                                query = searchQuery.trim(),
                                found = found,
                                allLists = lists,
                                phones = phoneByEntityId,
                                todos = calendar?.todos.orEmpty(),
                                events = calendar?.events.orEmpty(),
                                searched = searched && saved?.isSuccess == true && !partial && addResults.isEmpty(),
                                today = today,
                                todoLine = { org.homefellow.app.today.TodoWords.line(it, today = today) },
                                onCallPhone = { phone ->
                                    val uri = HomeContact.uri("phone", phone)
                                    if (uri == null || !openContact(context, uri)) copyNumber = phone
                                },
                                onOpenEntity = ::openRecord,
                                onOpenEvent = { ev ->
                                    todayModal = HomeTodayModal.EventDetail(
                                        org.homefellow.app.today.EventSheetTarget(ev.event, ev.occurrence),
                                    )
                                },
                                onOpenTodo = { todoId -> todayModal = HomeTodayModal.TodoDetail(todoId) },
                            )
                            if (saved?.isFailure == true || partial) {
                                androidx.compose.material3.TextButton(onClick = { retry++ }) {
                                    Text(if (saved?.isFailure == true) "Couldn’t search saved items. Try again" else "Some calendar results are missing. Try again")
                                }
                            }
                            if (addResults.isNotEmpty()) {
                                AppCard {
                                    Text("Add new", style = Look.small)
                                    for (item in addResults) {
                                        androidx.compose.material3.TextButton(onClick = { start(item.action, null) }) {
                                            Text(item.title + " · " + item.detail)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            PullToRefreshBox(
                isRefreshing = refreshing,
                onRefresh = {
                    scope.launch {
                        refreshing = true
                        runCatching { model.sync() }
                        localReload += 1
                        refreshing = false
                    }
                },
                modifier = Modifier.fillMaxSize().statusBarsPadding(),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(homeScrollState),
                ) {
                    HomeFamilyHeader(
                        householdTitle = householdTitle,
                        residentFamily = lists.residentFamily,
                        showingFamily = kept.showingFamily,
                        // Until the first read lands, no Add circle stands alone in an empty household.
                        canEdit = canEdit && homeLoaded,
                        onOpenAdd = { addWizardStart = AddWizardStart.Chooser },
                        onOpenAddPerson = { addWizardStart = AddWizardStart.Person },
                        onOpenAddPet = { addWizardStart = AddWizardStart.Pet },
                        onOpenSearch = { searchMode = true },
                        onOpenSettings = { model.navigation.openSettingsScreen() },
                        onOpenEntity = { model.navigation.openEntityPage(it) },
                        wide = board,
                    )

                    val onBoard = board
                    ReadableColumn(
                        modifier = Modifier.padding(top = Space.m, bottom = Space.xs),
                        verticalArrangement = Arrangement.spacedBy(Space.m),
                        maxWidth = 1560.dp,
                        horizontalPadding = if (onBoard) org.homefellow.app.app.WideLayout.margin else Space.margin,
                    ) {
                        // At the top of Home's sheet, as on Today, once a change hasn't gone out for 30 seconds.
                        org.homefellow.app.app.NotConnectedLine(state.offlineSince)
                        // The calm line about keeping up to date (update, paused, no longer kept), as on Today.
                        state.versionSkewNotice?.let { org.homefellow.app.app.KeepingUpLine(it) }
                        val areas = if (!homeLoaded) emptyList() else HouseholdArea.entries.mapNotNull { area ->
                            val progress = reviews[area]
                            val systemBookmarks = if (area == HouseholdArea.Kitchen) reviews[HouseholdArea.Systems].later else emptySet()
                            remember(area, lists, coverage, progress, canEdit, systemBookmarks) {
                                if (!area.visible(lists)) null else AreaContent(area, lists, coverage, progress, canEdit, systemBookmarks)
                                    .takeIf { canEdit || it.rows.isNotEmpty() }
                            }
                        }
                        if (areas.isNotEmpty() && areas.all { it.rows.isEmpty() }) {
                            Text("Pick an area to start. Save a filter size or your vet’s number so it’s easy to find later.", style = Look.body.copy(color = Palette.Ink2))
                        }
                        androidx.compose.runtime.key(membership) {
                            HouseholdLaterCard(AreaLater.groups(areas), kept.showingLater, { model.navigation.openEntityPage(it) }, ::start)
                        }
                        val areaPanels = mutableListOf<@Composable () -> Unit>()
                        for (content in areas) {
                            areaPanels.add {
                                androidx.compose.runtime.key(membership, content.area) {
                                    HouseholdAreaPanel(content, reviews, kept.areas.getValue(content.area),
                                        justAdded?.takeIf { it.first == content.area }?.second, ::openRecord,
                                        { action, who -> start(action, who, content.area) }) {
                                        addArea = content.area
                                        addWizardStart = AddWizardStart.Chooser
                                    }
                                }
                            }
                        }
                        val awaySection: @Composable () -> Unit = {
                        if (lists.awayFamily.isNotEmpty()) {
                            HomeBinderSection(
                                heading = "Family who don't live here",
                                items = lists.awayFamily,
                                addRowLabel = null,
                                onOpenEntity = { model.navigation.openEntityPage(it.id) },
                                onAdd = null,
                            )
                        }
                        }
                        androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth()) {
                            val fit = PageLayout.columns(maxWidth, androidx.compose.ui.platform.LocalDensity.current.fontScale)
                            val shown = areaPanels.size + if (lists.awayFamily.isNotEmpty()) 1 else 0
                            BoardMasonry(
                                columns = BoardMasonryPlan.columns(fit = fit, panels = shown),
                                gutter = Space.m,
                                panels = areaPanels + listOf(awaySection),
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }

                        // Beside the rail, the address book and Photos are the rail's own places.
                        if (ContactsAccess.shown(state) && !onBoard) {
                            AddressBookRow(onClick = { model.navigation.openContactsScreen() })
                        }

                        if (PhotosAccess.shown(state) && !onBoard) {
                            PhotosRow(onClick = { model.navigation.openPhotosScreen() })
                        }

                        if (lists.gone.isNotEmpty()) {
                            AppCard(
                                contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp),
                                modifier = Modifier.bringIntoViewRequester(goneBringIntoView),
                            ) {
                                val chevronAngle by animateFloatAsState(
                                    targetValue = if (showGone) 90f else 0f,
                                    animationSpec = Motion.or(Motion.rowRoom(), rememberReduceMotion()),
                                    label = "goneChevron",
                                )
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .clickable { showGone = !showGone }
                                        .heightIn(min = 48.dp).padding(horizontal = Space.m, vertical = Space.xs),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = "No longer here",
                                        style = Look.heading.copy(color = Palette.Ink),
                                        modifier = Modifier.weight(1f),
                                    )
                                    Icon(
                                        imageVector = Icons.Filled.ChevronRight,
                                        contentDescription = if (showGone) "Hide" else "Show",
                                        tint = Palette.Ink2,
                                        modifier = Modifier
                                            .size(20.dp)
                                            .rotate(chevronAngle),
                                    )
                                }
                                if (showGone) {
                                    HomeBinderRows(
                                        items = lists.gone,
                                        addRowLabel = null,
                                        onOpenEntity = { model.navigation.openEntityPage(it.id) },
                                        onAdd = null,
                                    )
                                }
                            }
                        }

                        if (canEdit && moreCards.isNotEmpty()) {
                            AppCard(
                                onClick = { showMoreQuestions = true },
                                contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp),
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = 54.dp)
                                        .padding(horizontal = 16.dp, vertical = 12.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = "More questions",
                                        style = Look.item,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Icon(
                                        imageVector = Icons.Filled.ChevronRight,
                                        contentDescription = null,
                                        tint = Palette.Ink3,
                                        modifier = Modifier.size(20.dp),
                                    )
                                }
                            }
                        }
                    }
                    org.homefellow.app.design.ScrollFoot()
                }
            }
        }

        addWizardStart?.let { start ->
            AddToHomeWizardSheet(
                model = model,
                revision = state.coreRevision,
                lists = lists,
                today = today,
                start = start,
                shortcut = shortcut,
                subject = subject,
                onAdded = { existing ->
                    closeWizard()
                    existing?.let(::openRecord)
                    localReload += 1
                },
                onSaved = { savedItem ->
                    val origin = addArea
                    val id = savedItem.id
                    closeWizard()
                    localReload += 1
                    when {
                        origin == null -> savedItem.finish(model) { it?.let(::openRecord) }
                        savedItem.appearsIn(origin) -> {
                            pendingAdded = origin to id
                            showAdded(model, savedItem.reply.entry, savedItem.note)
                        }
                        else -> {
                            val where = savedItem.destination?.title ?: "Household"
                            showAdded(model, savedItem.reply.entry, savedItem.note + " in " + where) { model.navigation.openEntityPage(id) }
                        }
                    }
                },
                onDismiss = ::closeWizard,
            )
        }

        HomeTodaySheets(model = model, modal = todayModal, onModal = { todayModal = it })

        copyNumber?.let { number ->
            org.homefellow.app.design.ConfirmAlertDialog(
                title = number,
                message = "This device can't make the call.",
                confirmLabel = "Copy",
                onConfirm = {
                    copyText(context, number)
                    copyNumber = null
                },
                onDismiss = { copyNumber = null },
            )
        }

        if (showMoreQuestions) {
            MoreQuestionsSheet(
                cards = moreCards,
                lists = lists,
                model = model,
                onOpenAddWizard = { wizard ->
                    showMoreQuestions = false
                    addWizardStart = wizard
                },
                onAnswered = { card ->
                    val updated = questionMemory.withAnswered(card.id, today)
                    questionMemory = updated
                    HomeQuestionMemoryStore.save(context, updated)
                    localReload += 1
                },
                onDismiss = { showMoreQuestions = false },
            )
        }
    }
    }
}
