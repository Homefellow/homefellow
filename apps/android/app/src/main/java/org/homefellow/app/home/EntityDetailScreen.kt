package org.homefellow.app.home

import org.homefellow.app.core.read
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.ui.graphics.Brush
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.Household
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.core.refusalCode
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.Space
import org.homefellow.app.today.EventSheetTarget
import org.homefellow.app.today.completeTodo
import org.homefellow.app.today.TodoWords

/**
 * A page (docs/app.md section 15, iOS `EntityPageScreen.swift`): its picture spread behind as a wash, the picture
 * (112 dp, opening the face tray), the name, one summary line, other names, the next thing (with a repeating to-do's
 * rhythm); then Coming up (three, with See all), who looks after it, a helper's Contact, the details in quiet groups,
 * notes with their writers' faces, and Bring back on a gone page. The name shows in the top row once scrolled under it.
 * Active appliances and providers put the supply and contact ahead of the agenda.
 * A thin page has no empty sections, only a few taps. The glass bar at the foot: Call, Message and Directions when
 * there's contact information, Ask about it, and +. A to-do or an event opens its sheet over the page.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun EntityDetailScreen(
    model: HomeModel,
    entityId: String,
    onBack: () -> Unit,
) {
    val state by model.state.collectAsState()
    val kept = model.presentation.home
    // The rail can replace the page in the same slot. Keep sheets and scroll local to this visit.
    androidx.compose.runtime.key(kept, entityId) {
        EntityDetailContent(model, entityId, onBack, kept)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun EntityDetailContent(model: HomeModel, entityId: String, onBack: () -> Unit, kept: HomeKept) {
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val scope = rememberCoroutineScope()
    val density = LocalDensity.current

    // Opened again, a page shows what it last showed at once (aphone-m07); the first time, the hero shows what Home
    // already knows of it (name, face) and the rest fills in place.
    var page by remember(entityId) { mutableStateOf(kept.pages.get(entityId)) }
    val known = remember(entityId) { kept.lists.value?.let { l -> (l.allActive + l.gone).firstOrNull { it.id == entityId } } }
    var allLists by remember { mutableStateOf(kept.lists.value ?: HomeListsData()) }
    var colourWord by remember(entityId) { mutableStateOf(state.colours[entityId]) }
    // A correction received from another device must start masked, even on an unlocked page.
    val account = page?.detailText("account")
    var accountShown by remember(entityId, account) { mutableStateOf(false) }
    var loading by remember(entityId) { mutableStateOf(true) }
    var error by remember(entityId) { mutableStateOf<String?>(null) }
    var localReload by remember { mutableIntStateOf(0) }
    /** One-off to-dos ticked here, struck until the page reloads without them. */
    var struck by remember(entityId) { mutableStateOf<Set<String>>(emptySet()) }
    /** The next thing just ticked: it stays the next thing, its rhythm emptied, saying when the next is due. */
    var justDone by remember(entityId) { mutableStateOf<Pair<String, String>?>(null) }
    var nameUnderBar by remember { mutableStateOf(false) }
    var barBottom by remember { mutableFloatStateOf(0f) }

    var showEditSheet by remember { mutableStateOf(false) }
    var showFaceTray by remember { mutableStateOf(false) }
    var showMovingOut by remember { mutableStateOf(false) }
    var showGoneSheet by remember { mutableStateOf(false) }
    var repeatWork by remember(entityId) { mutableStateOf<String?>(null) }
    var showService by remember(entityId) { mutableStateOf(false) }
    var editingService by remember(entityId) { mutableStateOf<ServiceRecord?>(null) }
    var editingNote by remember { mutableStateOf<HomeNote?>(null) }
    var showAddNote by remember { mutableStateOf(false) }
    var editingDetail by remember { mutableStateOf<HomeDetail?>(null) }
    var editingFreeDetail by remember { mutableStateOf<HomeFreeDetail?>(null) }
    var showAddDetailChooser by remember { mutableStateOf(false) }
    var showAddFreeDetail by remember { mutableStateOf(false) }
    var showLooksAfterSheet by remember { mutableStateOf(false) }
    var showAllComing by remember { mutableStateOf(false) }
    var showMoreMenu by remember { mutableStateOf(false) }
    var showMerge by remember { mutableStateOf(false) }
    var todayModal by remember { mutableStateOf<HomeTodayModal?>(null) }
    /** A contact detail whose tap couldn't open (no phone to call): Copy and Change. */
    var contactMenu by remember { mutableStateOf<HomeDetail?>(null) }

    // Everyone but a removed phone or a shared screen changes a page; a child's device can't add on one and
    // doesn't manage who belongs (iOS `HomeChildRules`).
    val canEdit = !state.cannotChange && !state.shared
    val childsDevice = state.isChild
    val today = state.today()

    // Leaving the app hides the account number again.
    DisposableEffect(lifecycleOwner, entityId, account) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_STOP) accountShown = false
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    /** Done: the check fills; a repeating next thing's rhythm empties and says when the next is due, with Undo. */
    fun tick(todo: org.homefellow.app.today.DueTodo, next: Boolean) {
        if (!canEdit || todo.id in struck) return
        if (!todo.repeats) struck = struck + todo.id
        scope.launch {
            try {
                val reply = model.save(completeTodo(todo.id, today))
                val entry = reply.entry
                val nextTodo = reply.next
                if (todo.repeats && next) justDone = todo.id to PageComing.doneLine(nextTodo)
                localReload += 1
                val note = TodoWords.doneNote(nextTodo, todo.repeats)
                if (entry != null) {
                    model.showUndo(note) {
                        model.undo(entry)
                        struck = struck - todo.id
                        if (justDone?.first == todo.id) justDone = null
                        localReload += 1
                    }
                } else {
                    model.showToast(note)
                }
            } catch (e: CoreRefusal) {
                struck = struck - todo.id
                model.showToast(homeFailure(e))
            }
        }
    }

    fun removeUse(id: String) {
        scope.launch {
            try {
                val entry = model.save(HomeEdits.unlink(id)).entry
                localReload += 1
                if (entry != null) model.showUndo("Link removed") {
                    model.undo(entry)
                    localReload += 1
                }
            } catch (e: CoreRefusal) {
                localReload += 1
                model.showToast(homeFailure(e))
            }
        }
    }

    fun removeNote(note: HomeNote) {
        scope.launch {
            try {
                val entry = model.save(HomeEdits.removeNote(note)).entry
                localReload += 1
                if (entry != null) {
                    model.showUndo("Removed") {
                        model.undo(entry)
                        localReload += 1
                    }
                }
            } catch (e: CoreRefusal) {
                model.showToast(homeFailure(e))
            }
        }
    }

    fun toggleNotePrivate(note: HomeNote) {
        scope.launch {
            try {
                model.save(HomeEdits.notePrivacy(note, !note.isPrivate))
                localReload += 1
            } catch (e: CoreRefusal) {
                model.showToast(homeFailure(e))
            }
        }
    }

    fun showAccount() {
        if (accountShown) {
            accountShown = false
            return
        }
        authenticateBiometric(
            context = context,
            title = if (page?.isInsurer == true) "Show the policy or member number" else "Show the account number",
            subtitle = "Confirm it's you to see it.",
            onSuccess = { accountShown = true },
            onError = { msg -> model.showToast(msg) },
        )
    }

    /** A detail's tap: Installed, the rough age and Registration renews open Edit, where each has its own picker. */
    fun openDetail(d: HomeDetail) {
        if (!canEdit) return
        if (d.id == "installed_between" || d.id == "installed" || d.id == "registration_expires") {
            showEditSheet = true
            return
        }
        editingDetail = d
    }

    val revision = state.coreRevision
    LaunchedEffect(entityId, revision, localReload, today) {
        loading = page == null
        error = null
        try {
            val core = model.core()
            val loaded = core.entityPage(entity = entityId, today = today)
            ensureActive()
            if (revision != model.state.value.coreRevision) return@LaunchedEffect
            struck = struck.filter { id -> loaded.dueTodos.any { it.id == id && !it.done } }.toSet()
            page = loaded
            kept.pages.put(entityId, loaded)
            val chosen = lookupRead { core.pageColour(entityId) }.getOrNull()
            colourWord = chosen?.word ?: state.colours[entityId]
            val fresh = runCatching { core.read(HomeReads.lists(state.colours)) }.getOrNull()
            ensureActive()
            if (fresh != null && revision == model.state.value.coreRevision && model.presentation.home === kept) {
                kept.removeMissing(model, fresh.removedPagesSince(allLists))
                allLists = fresh
            }
        } catch (e: CoreRefusal) {
            ensureActive()
            val code = e.refusalCode
            if (code == RefusalCode.NotThere || code == RefusalCode.RowNotThere || code == RefusalCode.NoEntity) {
                val now = model.state.value
                if (now.coreRevision == revision && now.openEntityId == entityId && model.presentation.home === kept) {
                    kept.removeMissing(model, setOf(entityId))
                }
            } else {
                error = e.friendlyMessage()
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = "That didn't work. Try again."
        } finally {
            loading = false
        }
    }

    val currentPage = page
    val vehicle = currentPage?.motorVehicle == true
    val lookupFirst = currentPage != null && currentPage.left == null &&
        (vehicle || currentPage.entityType != HomeEntityType.Vehicle)
    val oilInterval = if (state.shared) null else currentPage?.let(HomeDetailRules::oilInterval)
    val parts = currentPage?.let { HomeDetailRules.supplies(it, canEdit && !childsDevice) }.orEmpty()
    val coming = currentPage?.let(PageComing::items).orEmpty()
    val thin = currentPage != null && PageThin.isThin(currentPage) && coming.isEmpty()
    val showLinks = currentPage != null && PageLinks.showLinks(currentPage, thin)
    // The wash: the picture blurred, or the id's own pastel when the picture is a letter (iOS `PageWash`).
    val washTint = remember(currentPage?.id, currentPage?.entityType, currentPage?.picture) {
        when {
            currentPage == null -> Palette.Fills[5]
            VehicleBodyStyle.fromPicture(currentPage.picture) != null || currentPage.entityType == HomeEntityType.Vehicle -> Palette.Fills[5]
            else -> Palette.fillFor(currentPage.id)
        }
    }

    // The page's facts and who looks after it: in the main column on a phone, in a side pane from 760 dp of
    // content width (atab-075, the guide's "a page: content and supporting pane").
    val linksSection: @Composable (HomeEntityPageData) -> Unit = { pg ->
        PageLinksSection(
            page = pg,
            allLists = allLists,
            canEdit = canEdit,
            onOpenEntity = { model.navigation.openEntityPage(it) },
            onRemove = ::removeUse,
            onAdd = { showLooksAfterSheet = true },
        )
    }
    val contactSection: @Composable (HomeEntityPageData, HomeDetailRules.Group?) -> Unit = { pg, only ->
        if (pg.entityType == HomeEntityType.Provider) {
            PageContactSection(
                page = pg,
                canEdit = canEdit,
                only = only,
                accountShown = accountShown,
                onShowAccount = ::showAccount,
                onOpen = { d ->
                    val uri = HomeContact.uri(d.id, d.valueText.orEmpty())
                    when {
                        d.id == "account" -> showAccount()
                        uri != null -> if (!openContact(context, uri)) contactMenu = d
                        else -> openDetail(d)
                    }
                },
                onChange = { d ->
                    if (d.id == "account" && d.hasValue && !accountShown) {
                        authenticateBiometric(
                            context = context,
                            title = "Change the " + HomeFormatter.detailLabel(d, pg).lowercase(),
                            subtitle = "Confirm it's you to change it.",
                            onSuccess = { openDetail(d) },
                            onError = { msg -> model.showToast(msg) },
                        )
                    } else {
                        accountShown = false
                        openDetail(d)
                    }
                },
                onCopy = { d -> copyText(context, d.valueText.orEmpty()) },
                onAddDetail = { showAddDetailChooser = true },
            )
        }
    }
    val detailSection: @Composable (HomeEntityPageData, Boolean) -> Unit = { pg, asRows ->
        PageDetailsSection(
            page = pg,
            featuring = parts,
            interval = oilInterval,
            canEdit = canEdit,
            onAddEnergy = ::openDetail,
            onTapFact = { f ->
                when {
                    f.detail != null -> openDetail(f.detail)
                    f.free != null && canEdit -> {
                        val extra = f.free
                        if (extra.requiresUnlock) {
                            authenticateBiometric(
                                context = context,
                                title = "Review the saved number",
                                subtitle = "Confirm it's you to see it.",
                                onSuccess = { editingFreeDetail = extra },
                                onError = { msg -> model.showToast(msg) },
                            )
                        } else editingFreeDetail = extra
                    }
                }
            },
            onAddDetail = { showAddDetailChooser = true },
            asRows = asRows,
        )
    }

    val nextCard: @Composable (HomeEntityPageData, List<HomeComingItem>) -> Unit = { p, items ->
        if (p.left == null) {
            val done = justDone?.let { (id, _) -> p.dueTodos.firstOrNull { it.id == id } }
            val next = done?.let { HomeComingItem.Todo(it) } ?: items.firstOrNull()
            if (next != null) {
                if (!lookupFirst) Spacer(Modifier.height(Space.l - 4.dp - 6.dp))
                PageNextCard(
                    item = next,
                    today = today,
                    canTick = canEdit,
                    doneLine = justDone?.takeIf { (next as? HomeComingItem.Todo)?.todo?.id == it.first }?.second,
                    struck = (next as? HomeComingItem.Todo)?.todo?.id?.let { it in struck } == true,
                    personName = { state.person(it)?.name },
                    onTick = { tick(it, next = true) },
                    onOpen = { item -> openComingItem(item, p, canEdit, ::openDetail) { todayModal = it } },
                    subjectColour = colourWord?.let { Palette.personColor(it) },
                )
            }
        }
    }

    val visit = remember { state.selectedTab to entityId }
    val position = remember { kept.positions.remove(visit) }
    val pageScroll = rememberScrollState(position?.first ?: 0)
    val sideScroll = rememberScrollState(position?.second ?: 0)
    androidx.compose.runtime.DisposableEffect(visit) {
        onDispose {
            val latest = model.state.value
            fun visited(tab: org.homefellow.app.AppTab, id: String) =
                id in (if (tab == latest.selectedTab) latest.entityStack else latest.tabStacks[tab].orEmpty())
            kept.positions.keys.removeAll { (tab, id) -> !visited(tab, id) }
            if (visited(visit.first, entityId)) kept.positions[visit] = pageScroll.value to sideScroll.value
        }
    }
    // The wash runs up under the top row; once the page is scrolled, the row's own ground comes back.
    val threshold = with(density) { 24.dp.toPx() }
    val scrolled by remember(pageScroll, threshold) { derivedStateOf { pageScroll.value > threshold } }
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize().background(Palette.Cream)) {
    // From 760 dp of content beside the rail: the page and a side pane with its facts and who looks after it.
    val compactHeader = lookupFirst && maxWidth >= 350.dp && density.fontScale <= 1.2f
    val twoColumns = org.homefellow.app.app.LocalWindowTier.current.hasRail && maxWidth >= 760.dp * density.fontScale.coerceAtLeast(1f)
    Row(Modifier.fillMaxSize()) {
    Box(Modifier.weight(1f).fillMaxHeight()) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(pageScroll),
        ) {
            Box(modifier = Modifier.fillMaxWidth()) {
                PageWashBackdrop(
                    picture = currentPage?.picture,
                    washTint = washTint,
                    gone = currentPage?.left != null,
                    modifier = Modifier.matchParentSize(),
                )
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .statusBarsPadding()
                        .padding(top = 56.dp, bottom = 14.dp),
                ) {
                    ReadableColumn(
                        horizontalAlignment = Alignment.Start,
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        val displayName = currentPage?.name ?: known?.name ?: state.person(entityId)?.name ?: ""
                        val portrait: @Composable (androidx.compose.ui.unit.Dp) -> Unit = { size ->
                            Box(
                                modifier = Modifier
                                    .padding(top = 4.dp)
                                    .shadow(4.dp, CircleShape, ambientColor = Palette.Navy)
                                    .clip(CircleShape)
                                    .background(Palette.White)
                                    .padding(4.dp)
                                    .clip(CircleShape)
                                    .clickable(enabled = canEdit, onClickLabel = "Change the picture") { showFaceTray = true },
                                contentAlignment = Alignment.Center,
                            ) {
                                val grey = Modifier.greyed(currentPage?.left != null)
                                if (currentPage != null) {
                                    HomePageHeroPicture(page = currentPage, colourWord = colourWord, size = size, modifier = grey)
                                } else {
                                    PersonAvatar(
                                        id = entityId,
                                        name = displayName,
                                        picture = known?.picture ?: state.person(entityId)?.picture,
                                        colour = colourWord,
                                        size = size,
                                        ringed = false,
                                    )
                                }
                            }
                        }
                        val identity: @Composable () -> Unit = {
                            Text(
                                text = displayName,
                                style = Look.display,
                                modifier = Modifier.onGloballyPositioned { c ->
                                    nameUnderBar = barBottom > 0f && c.positionInRoot().y + c.size.height < barBottom
                                },
                            )
                            currentPage?.let { PageSummary.line(it, today) }?.let { summary ->
                                Text(summary, style = Look.item.copy(fontWeight = FontWeight.Normal, color = Palette.Ink2))
                            }
                        }
                        if (compactHeader) {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                                portrait(64.dp)
                                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) { identity() }
                            }
                        } else {
                            portrait(if (lookupFirst) 64.dp else 112.dp)
                            Spacer(Modifier.height(10.dp))
                            identity()
                        }
                        currentPage?.let { p ->
                            if (p.otherNames.isNotEmpty()) {
                                Text(
                                    "Also called " + HomeWords.list(p.otherNames.map { it.name }),
                                    style = Look.body.copy(color = Palette.Ink2),
                                )
                            }
                            p.left?.let { left ->
                                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                    Text(HomeWords.goneLine(left), style = Look.body.copy(color = Palette.Ink2))
                                    if (canEdit && HomeChildRules.mayLeave(p.entityType, childsDevice)) {
                                        Text(
                                            text = "Change when and why",
                                            style = Look.onest(15.sp, FontWeight.SemiBold, Palette.Accent),
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(8.dp))
                                                .clickable { showGoneSheet = true }
                                                .padding(vertical = 10.dp),
                                        )
                                    }
                                }
                            }

                            if (canEdit) p.nextCarField?.let { field ->
                                val prompt = when (field.id) {
                                    "make" -> "Choose make"
                                    "model" -> "Choose model"
                                    else -> "Add year"
                                }
                                QuestionChoiceCapsule(label = prompt, onClick = { openDetail(field) })
                            }
                            if (canEdit) HomeDetailRules.appliancePrompt(p, parts)?.let { (label, field) ->
                                QuestionChoiceCapsule(label = label, onClick = { openDetail(field) })
                            }
                            if (!lookupFirst && thin && canEdit) {
                                Spacer(Modifier.height(6.dp))
                                FlowRow(
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    verticalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    PageThin.invites(p.entityType).forEach { inv ->
                                        ThinInviteCapsule(
                                            label = PageThin.label(inv, p),
                                            icon = inviteIcon(inv),
                                            onClick = {
                                                when (inv) {
                                                    PageThin.Invite.Picture -> showFaceTray = true
                                                    PageThin.Invite.Helper, PageThin.Invite.LooksAfter -> showLooksAfterSheet = true
                                                    else -> (p.columns + p.typed + p.typedUnfilled)
                                                        .firstOrNull { it.id == inv.detailId }?.let(::openDetail)
                                                }
                                            },
                                        )
                                    }
                                }
                            }

                            if (!lookupFirst) nextCard(p, coming)
                        }
                    }
                }
            }

            ReadableColumn(
                modifier = Modifier.padding(top = Space.l - 14.dp),
                verticalArrangement = Arrangement.spacedBy(Space.m),
            ) {
                if (loading && currentPage == null) {
                    // A wait is said only once it's a real one, never as a flash on every open.
                    var long by remember { mutableStateOf(false) }
                    LaunchedEffect(Unit) { kotlinx.coroutines.delay(800); long = true }
                    if (long) org.homefellow.app.design.CatchingUpLine()
                } else if (error != null && currentPage == null) {
                    AppCard { Text(error!!, style = Look.body.copy(color = Palette.Error)) }
                } else if (currentPage != null) {
                    val done = justDone?.let { (id, _) -> currentPage.dueTodos.firstOrNull { it.id == id } }
                    val rest = if (done != null) coming.filter { it.key != "t:" + done.id } else coming.drop(1)

                    val maintenance: @Composable () -> Unit = {
                        if (!state.shared) currentPage.service?.let { history ->
                            MaintenanceCard(history, currentPage.supplies, currentPage.entityType == HomeEntityType.Animal, vehicle,
                                canEdit && !childsDevice && currentPage.left == null,
                                interval = oilInterval, onInterval = ::openDetail,
                                onRepeat = { work ->
                                    editingService = null
                                    repeatWork = work
                                    showService = true
                                },
                            ) {
                                repeatWork = null
                                editingService = it
                                showService = true
                            }
                        }
                    }
                    val supplyCards: @Composable () -> Unit = {
                        for (supply in parts) {
                            androidx.compose.runtime.key(currentPage.id, supply.detail) {
                                SupplyCard(model, currentPage, supply, state.listsEnabled, ::openDetail) { work ->
                                    editingService = null
                                    repeatWork = work
                                    showService = true
                                }
                            }
                        }
                    }
                    if (!vehicle) supplyCards()
                    if (twoColumns && currentPage.isInsurer) {
                        contactSection(currentPage, HomeDetailRules.Group.Policy)
                    } else if (!twoColumns) {
                        contactSection(currentPage, null)
                    }
                    if (!twoColumns && showLinks) linksSection(currentPage)
                    maintenance()
                    if (vehicle) supplyCards()
                    if (lookupFirst) nextCard(currentPage, coming)
                    if (currentPage.left == null && rest.isNotEmpty()) {
                        PageComingSection(
                            heading = PageComing.heading(currentPage),
                            items = rest,
                            today = today,
                            canTick = canEdit,
                            struck = struck,
                            personName = { state.person(it)?.name },
                            onTick = { tick(it, next = false) },
                            onOpen = { item -> openComingItem(item, currentPage, canEdit, ::openDetail) { todayModal = it } },
                            onSeeAll = { showAllComing = true },
                            subjectColour = colourWord?.let { Palette.personColor(it) },
                        )
                    }

                    if (!twoColumns) detailSection(currentPage, false)

                    if (currentPage.notes.isNotEmpty() || canEdit) {
                        EntityPageNotesSection(
                            notes = currentPage.notes,
                            today = today,
                            canEdit = canEdit,
                            personFor = { state.person(it) },
                            onEditNote = { editingNote = it },
                            onAddNote = { showAddNote = true },
                            onTogglePrivate = ::toggleNotePrivate,
                            onRemove = ::removeNote,
                        )
                    }

                    // A gone page's foot: Bring back.
                    if (currentPage.left != null && canEdit && HomeChildRules.mayLeave(currentPage.entityType, childsDevice)) {
                        org.homefellow.app.design.QuietOutlineButton(
                            text = "Bring back",
                            onClick = {
                                scope.launch {
                                    try {
                                        val reply = model.save(HomeEdits.bringBack(currentPage.id))
                                        val entry = reply.entry
                                        localReload += 1
                                        if (entry != null) {
                                            model.showUndo("Brought back") {
                                                model.undo(entry)
                                                localReload += 1
                                            }
                                        }
                                    } catch (e: CoreRefusal) {
                                        model.showToast(homeFailure(e))
                                    }
                                }
                            },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
            org.homefellow.app.design.ScrollFoot(bar = if (twoColumns) 0.dp else PAGE_BAR_ROOM)
        }

        // The top row over the wash: Back, the name once it has scrolled under, and Edit.
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(if (scrolled) Palette.Cream else androidx.compose.ui.graphics.Color.Transparent)
                .statusBarsPadding()
                .padding(horizontal = 8.dp, vertical = 6.dp)
                .onGloballyPositioned { c -> barBottom = c.positionInRoot().y + c.size.height },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", tint = Palette.Ink)
            }
            Text(
                text = if (nameUnderBar) currentPage?.name.orEmpty() else "",
                style = Look.heading,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f).padding(horizontal = 4.dp),
            )
            // Beside the rail the page's actions are its toolbar's symbols (the guide's page): no floating bar.
            if (twoColumns && currentPage != null) {
                PageToolbarActions(
                    page = currentPage,
                    canChange = canEdit && !childsDevice,
                    onCall = { phone -> HomeContact.uri("phone", phone)?.let { openContact(context, it) } },
                    onMessage = { phone ->
                        val digits = phone.filter { it.isDigit() || it == '+' }
                        if (digits.isNotEmpty()) openContact(context, "smsto:$digits")
                    },
                    onDirections = { addr -> HomeContact.uri("address", addr)?.let { openContact(context, it) } },
                    onAsk = { model.navigation.openAskAbout(currentPage.id, allLists.askSubject(currentPage.id, HomeWords.inSentence(currentPage))) },
                    onAddTodo = { todayModal = HomeTodayModal.TodoEditor(about = listOf(currentPage.id)) },
                    onAddNote = { showAddNote = true },
                    onAddDetail = { showAddDetailChooser = true },
                )
            }
            if (canEdit && currentPage != null) {
                if (twoColumns) {
                    IconButton(onClick = { showEditSheet = true }) {
                        Icon(Icons.Outlined.Edit, contentDescription = "Edit", tint = Palette.Ink)
                    }
                } else {
                    TextButton(onClick = { showEditSheet = true }) {
                        Text("Edit", style = Look.heading.copy(color = Palette.Accent))
                    }
                }
            }
            // A person's page: put a duplicate together with them, on a grown-up's device.
            if (currentPage != null && MergePeople.offered(currentPage, canEdit, childsDevice, allLists.people)) {
                Box {
                    IconButton(onClick = { showMoreMenu = true }) {
                        Icon(Icons.Filled.MoreVert, contentDescription = "More", tint = Palette.Ink)
                    }
                    androidx.compose.material3.DropdownMenu(expanded = showMoreMenu, onDismissRequest = { showMoreMenu = false }, containerColor = Palette.Sheet) {
                        androidx.compose.material3.DropdownMenuItem(
                            text = { Text("Put two people together", style = Look.body) },
                            onClick = {
                                showMoreMenu = false
                                showMerge = true
                            },
                        )
                    }
                }
            }
        }

        if (currentPage != null && !twoColumns) {
            // The page's soft foot (T01): what scrolls fades into the paper under the floating bar, so no row's
            // words show through or around it.
            val navBottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
            Box(
                Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .height(navBottom + PAGE_BAR_ROOM + Space.m)
                    .background(
                        Brush.verticalGradient(
                            0f to Palette.Cream.copy(alpha = 0f),
                            0.3f to Palette.Cream.copy(alpha = 0.94f),
                            0.42f to Palette.Cream,
                            1f to Palette.Cream,
                        ),
                    ),
            )
            PageActionBar(
                page = currentPage,
                canChange = canEdit && !childsDevice,
                onCall = { phone -> HomeContact.uri("phone", phone)?.let { openContact(context, it) } },
                onMessage = { phone ->
                    val digits = phone.filter { it.isDigit() || it == '+' }
                    if (digits.isNotEmpty()) openContact(context, "smsto:$digits")
                },
                onDirections = { addr -> HomeContact.uri("address", addr)?.let { openContact(context, it) } },
                onAsk = { model.navigation.openAskAbout(currentPage.id, allLists.askSubject(currentPage.id, HomeWords.inSentence(currentPage))) },
                onAddTodo = { todayModal = HomeTodayModal.TodoEditor(about = listOf(currentPage.id)) },
                onAddNote = { showAddNote = true },
                onAddDetail = { showAddDetailChooser = true },
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(horizontal = Space.margin, vertical = Space.s),
            )
        }
    }
    if (twoColumns && currentPage != null) {
        androidx.compose.material3.VerticalDivider(color = Palette.Line)
        // On the paper the main column stands on, so its white cards keep their edges (android-tablet-r2n006).
        Box(Modifier.width(org.homefellow.app.app.WideLayout.supportingPane).fillMaxHeight().background(Palette.Cream)) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(sideScroll)
                    .statusBarsPadding()
                    .padding(horizontal = org.homefellow.app.app.WideLayout.margin)
                    .padding(top = 64.dp),
                verticalArrangement = Arrangement.spacedBy(Space.m),
            ) {
                contactSection(currentPage, HomeDetailRules.Group.Contact)
                if (showLinks) linksSection(currentPage)
                detailSection(currentPage, true)
                org.homefellow.app.design.ScrollFoot()
            }
        }
    }
    }

        if (showEditSheet && currentPage != null) {
            // A sync must never move an open draft onto a newer revision.
            val original = remember { currentPage }
            EditEntitySheet(
                model = model,
                page = original,
                todayIso = today.toString(),
                currentColour = colourWord,
                colourChoices = state.colourChoices,
                childsDevice = childsDevice,
                isSelf = currentPage.id == state.thisPersonId,
                allLists = allLists,
                onPickPhoto = {
                    showEditSheet = false
                    showFaceTray = true
                },
                onMovingOut = {
                    showEditSheet = false
                    showMovingOut = true
                },
                onLooksAfter = {
                    showEditSheet = false
                    showLooksAfterSheet = true
                },
                onSaved = {
                    showEditSheet = false
                    localReload += 1
                },
                onGone = {
                    showEditSheet = false
                    onBack()
                },
                onDeleted = {
                    showEditSheet = false
                    kept.removeMissing(model, setOf(entityId))
                },
                onDismiss = { showEditSheet = false },
            )
        }

        if (showFaceTray && currentPage != null) {
            // Sync can refresh the rest of this screen while the camera is open.
            val draft = remember { PortraitDraft(currentPage, state.accessRevision) }
            FaceTraySheet(
                draft = draft,
                colourWord = colourWord,
                isSelf = draft.page.id == state.thisPersonId,
                onSave = {
                    val saved = model.save(draft.request(model.state.value.accessRevision))
                    if (draft.fitted != null) {
                        Household.photosChanged()
                        PhotoOnce.fitted(context)
                    }
                    saved.entry?.let { entry ->
                        model.showUndo("Picture changed") { model.undo(entry) }
                    }
                    showFaceTray = false
                    localReload += 1
                },
                onDismiss = { showFaceTray = false },
            )
        }

        if (showMovingOut) {
            org.homefellow.app.settings.MovingOutScreen(
                model = model,
                onBack = {
                    showMovingOut = false
                    localReload += 1
                },
            )
        }

        if (showGoneSheet && currentPage != null) {
            GoneEditorSheet(
                model = model,
                page = currentPage,
                todayIso = today.toString(),
                changing = currentPage.left != null,
                onSaved = {
                    showGoneSheet = false
                    localReload += 1
                },
                onMoved = {
                    showGoneSheet = false
                    onBack()
                },
                onDismiss = { showGoneSheet = false },
            )
        }

        if (showService && canEdit && !childsDevice && currentPage != null && currentPage.left == null) {
            MaintenanceEditor(
                model, currentPage, editingService, repeatWork, today,
                onSaved = { showService = false; localReload += 1 },
                onDismiss = { showService = false },
            )
        }

        if ((showAddNote || editingNote != null) && currentPage != null) {
            NoteEditorSheet(
                model = model,
                entityId = currentPage.id,
                existing = editingNote,
                todayIso = today.toString(),
                onSaved = {
                    showAddNote = false
                    editingNote = null
                    localReload += 1
                },
                onDismiss = {
                    showAddNote = false
                    editingNote = null
                },
            )
        }

        if (showAddDetailChooser && currentPage != null) {
            AddDetailChooserSheet(
                page = currentPage,
                onPickTyped = { d ->
                    showAddDetailChooser = false
                    openDetail(d)
                },
                onPickCustom = {
                    showAddDetailChooser = false
                    showAddFreeDetail = true
                },
                onDismiss = { showAddDetailChooser = false },
            )
        }

        if ((editingDetail != null || editingFreeDetail != null || showAddFreeDetail) && currentPage != null) {
            DetailEditorSheet(
                model = model,
                page = currentPage,
                detail = editingDetail,
                freeDetail = editingFreeDetail,
                today = today,
                onAddTodo = { day, title ->
                    editingDetail = null
                    todayModal = HomeTodayModal.TodoEditor(day = day, about = listOf(currentPage.id), title = title)
                },
                onSaved = {
                    editingDetail = null
                    editingFreeDetail = null
                    showAddFreeDetail = false
                    localReload += 1
                },
                onDismiss = {
                    editingDetail = null
                    editingFreeDetail = null
                    showAddFreeDetail = false
                },
            )
        }

        if (showLooksAfterSheet && currentPage != null) {
            LooksAfterSheet(
                model = model,
                page = currentPage,
                allLists = allLists,
                onSaved = {
                    showLooksAfterSheet = false
                    localReload += 1
                },
                onDismiss = { showLooksAfterSheet = false },
            )
        }

        if (showAllComing && currentPage != null) {
            ModalSheetOverlay(onDismiss = { showAllComing = false }) {
                org.homefellow.app.design.AppSheetContainer(title = "Coming up", onDismiss = { showAllComing = false }) {
                    Column(Modifier.verticalScroll(rememberScrollState())) {
                        val all = coming.drop(1)
                        all.forEach { item ->
                            PageComingRow(
                                item = item,
                                today = today,
                                canTick = false,
                                done = false,
                                personName = { state.person(it)?.name },
                                onTick = {},
                                onOpen = {
                                    showAllComing = false
                                    openComingItem(item, currentPage, canEdit, ::openDetail) { todayModal = it }
                                },
                                subjectColour = colourWord?.let { Palette.personColor(it) },
                            )
                        }
                    }
                }
            }
        }

        contactMenu?.let { d ->
            org.homefellow.app.design.ConfirmAlertDialog(
                title = d.valueText.orEmpty(),
                message = "This device can't open it.",
                confirmLabel = "Copy",
                dismissLabel = if (canEdit) "Change" else "Cancel",
                onConfirm = {
                    copyText(context, d.valueText.orEmpty())
                    contactMenu = null
                },
                onDismiss = {
                    contactMenu = null
                    if (canEdit) openDetail(d)
                },
            )
        }

        if (showMerge && currentPage != null) {
            MergePersonSheet(
                model = model,
                target = currentPage,
                others = allLists.people.filter { it.id != currentPage.id },
                onDone = {
                    showMerge = false
                    localReload += 1
                },
                onDismiss = { showMerge = false },
            )
        }

        HomeTodaySheets(model = model, modal = todayModal, onModal = { todayModal = it })
    }
}

/** Opens what's coming up: its event's or to-do's sheet over the page; a birthday changes on the birthday itself. */
private fun openComingItem(
    item: HomeComingItem,
    page: HomeEntityPageData,
    canEdit: Boolean,
    openDetail: (HomeDetail) -> Unit,
    show: (HomeTodayModal) -> Unit,
) {
    when (item) {
        is HomeComingItem.Event -> show(HomeTodayModal.EventDetail(EventSheetTarget(item.event.eventId, item.event.originalStart)))
        is HomeComingItem.Todo -> show(HomeTodayModal.TodoDetail(item.todo.id))
        is HomeComingItem.Birthday -> if (canEdit) page.columns.firstOrNull { it.id == "birthday" }?.let(openDetail)
    }
}

/** A failed save in the iPhone's words: the core's reason, or "That didn't work. Try again." */
internal fun homeFailure(e: CoreRefusal): String {
    val words = e.friendlyMessage()
    return if (words == "Something didn't go through. Try again.") "That didn't work. Try again." else words
}

/** "Photos stay on your family's phones." is said once, the first time a photo is fitted. */
internal object PhotoOnce {
    private const val PREFS = "homefellow_home"
    private const val KEY = "photoFittedOnce"

    fun wasFitted(context: android.content.Context): Boolean =
        context.getSharedPreferences(PREFS, android.content.Context.MODE_PRIVATE).getBoolean(KEY, false)

    fun fitted(context: android.content.Context) {
        context.getSharedPreferences(PREFS, android.content.Context.MODE_PRIVATE).edit().putBoolean(KEY, true).apply()
    }
}

/** The floating bar's room at the page's foot: its 50 dp capsules and 12 dp above and below. */
internal val PAGE_BAR_ROOM = 74.dp
