package org.homefellow.app.family

import org.homefellow.app.design.earnedStar

import org.homefellow.app.design.AppCard
import org.homefellow.app.design.CardHeading
import org.homefellow.app.design.PageHeading
import org.homefellow.app.design.PageAdd
import org.homefellow.app.design.PageLayout
import org.homefellow.app.design.Space
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.scrollFoot
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.CardGiftcard
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.foundation.layout.width
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.design.ConfirmAlertDialog
import org.homefellow.app.design.Look
import org.homefellow.app.design.Motion
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.ReadableColumn

private const val GOALS_ANCHOR_KEY = "goals_anchor"

/** One entry in the unified `"Saving for"` rewards section (a child's personal reward or the family goal). */
internal data class SavingForEntry(
    val goal: ChoreGoal,
    val ownerName: String?,
    val ownerChild: ChildChores?,
)

/** Builds the ordered `"Saving for"` list: each child's personal reward first, then the family goal. */
internal fun buildSavingForEntries(chart: ChoresDay): List<SavingForEntry> {
    val personal = chart.children.mapNotNull { c ->
        c.goal?.let { SavingForEntry(goal = it, ownerName = c.name, ownerChild = c) }
    }
    val family = chart.family?.let { listOf(SavingForEntry(goal = it, ownerName = null, ownerChild = null)) }.orEmpty()
    return personal + family
}

/**
 * Full Chores & Rewards screen matching iOS `ChoresScreen.swift`:
 * - Clean header with back button, `"Chores"` Gloock title + weekday, and `+` dropdown menu (`Add a chore` / `Add a reward`).
 * - Per-child sections (eldest first) with ringed avatar, remaining count, star count, and today's chores
 *   (tapping a filled check circle on a grown-up device asks to take back the star — no inline red text!).
 * - Unified `"Saving for"` section grouping each child's reward + the family goal (tapping edits/removes;
 *   `"Mark given"` when reached; `+ Add a reward` row at bottom for grown-ups).
 * - Clean `"All chores"` grouped card underneath for grown-ups.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChoresScreen(
    model: HomeModel,
    scrollToGoals: Boolean,
    onBack: () -> Unit,
) {
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val context = androidx.compose.ui.platform.LocalContext.current
    val listState = rememberLazyListState()

    val canChange = !state.cannotChange
    val grownUp = canChange && !state.isChild
    val today = state.today()
    // "Chores" with the weekday alone under it, as the iPhone.
    val dayLabel = ChoresWords.weekday(today)

    var chart by remember { mutableStateOf(ChoresDay.Empty) }
    var loaded by remember { mutableStateOf(false) }
    var refreshing by remember { mutableStateOf(false) }
    var tickingKeys by remember { mutableStateOf(emptySet<String>()) }
    var failure by remember { mutableStateOf<String?>(null) }

    // Menus, sheets & confirmations
    var showNewChore by remember { mutableStateOf(false) }
    var editingChore by remember { mutableStateOf<ChoreDefinition?>(null) }
    var showNewReward by remember { mutableStateOf(false) }
    var editingReward by remember { mutableStateOf<ChoreGoal?>(null) }
    var takingBackTarget by remember { mutableStateOf<Pair<ChoreToday, ChildChores>?>(null) }
    var celebrationQueue by remember { mutableStateOf<List<ReachedCelebration>>(emptyList()) }
    var didAutoScroll by remember { mutableStateOf(false) }
    // A chore just added or saved flashes where it lands.
    var flashedChore by remember { mutableStateOf<String?>(null) }

    val savingForEntries = remember(chart) { buildSavingForEntries(chart) }

    suspend fun load(): ChoresDay {
        if (state.phase != HomeState.Phase.Member) return chart
        return try {
            val fresh = ChoresActions.loadChores(model, state.today())
            chart = fresh
            loaded = true
            fresh
        } catch (_: Exception) {
            // A read that fails keeps the chart last shown and says nothing, as the iPhone. Refused changes still say why.
            chart
        }
    }

    LaunchedEffect(state.coreRevision, state.phase, state.timeZone) {
        load()
    }

    LaunchedEffect(flashedChore) {
        if (flashedChore != null) {
            delay(Motion.ADDED_FLASH + 300L)
            flashedChore = null
        }
    }

    fun tickChore(chore: ChoreToday, child: ChildChores) {
        if (!canChange || chore.done != null) return
        val key = "${chore.chore}|${child.child}"
        if (key in tickingKeys) return
        val before = chart
        scope.launch {
            tickingKeys = tickingKeys + key
            try {
                val outcome = ChoresActions.tickChore(model, chore.target(), child.child, state.today())
                failure = null
                haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                val mine = state.thisPersonId == child.child
                val text = if (mine) "You got ${ChoresWords.stars(chore.stars)}" else "Ticked for ${child.name}"
                ListsActions.showUndoOrToast(
                    model = model,
                    isChild = state.isChild,
                    message = text,
                    entry = outcome.entry,
                    onAfterUndo = { load() },
                )
                val after = load()
                // What this tick reached is told here, by the moment: record it so the notice doesn't follow it.
                org.homefellow.app.notify.RewardsTold.recordAndDiff(context, RewardNotices.reached(after).keys)
                val reached = GoalDetection.detectNewlyReached(before, after, child.child)
                if (reached.isNotEmpty()) {
                    celebrationQueue = celebrationQueue + reached
                }
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            } finally {
                tickingKeys = tickingKeys - key
            }
        }
    }

    fun takeBack(chore: ChoreToday, child: ChildChores) {
        val tick = chore.done ?: return
        if (!grownUp) return
        scope.launch {
            try {
                ChoresActions.takeBackStar(model, tick)
                val word = if (tick.stars > 1) "stars" else "star"
                model.showToast("Took back ${ChoresWords.possessive(child.name)} $word")
                load()
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            }
        }
    }

    fun removeChoreNow(target: ChoreTarget) {
        if (!grownUp) return
        scope.launch {
            try {
                val outcome = ChoresActions.removeChore(model, target)
                ListsActions.showUndoOrToast(
                    model = model,
                    isChild = false,
                    message = ChoresWords.REMOVED_CHORE,
                    entry = outcome.entry,
                    onAfterUndo = { load() },
                )
                load()
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            }
        }
    }

    fun removeRewardNow(goal: ChoreGoal) {
        if (!grownUp) return
        scope.launch {
            try {
                val outcome = ChoresActions.removeReward(model, goal)
                ListsActions.showUndoOrToast(
                    model = model,
                    isChild = false,
                    message = ChoresWords.REMOVED_REWARD,
                    entry = outcome.entry,
                    onAfterUndo = { load() },
                )
                load()
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            }
        }
    }

    fun giveReward(goal: ChoreGoal, childName: String?) {
        if (!grownUp) return
        scope.launch {
            try {
                val outcome = ChoresActions.giveReward(model, goal, state.today())
                haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                ListsActions.showUndoOrToast(
                    model = model,
                    isChild = false,
                    message = ChoresWords.givenNote(goal, childName),
                    entry = outcome.entry,
                    onAfterUndo = { load() },
                )
                load()
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Palette.Cream)
            .statusBarsPadding(),
    ) {
        PageHeading(
            title = "Chores", subtitle = dayLabel,
            onBack = onBack.takeUnless { org.homefellow.app.app.LocalWindowTier.current.railExpanded },
        ) { roomy ->
            if (grownUp) {
                if (roomy) {
                    QuietOutlineButton(ChoresWords.NEW_REWARD, onClick = { showNewReward = true })
                    Spacer(Modifier.width(Space.xs))
                } else {
                    IconButton(onClick = { showNewReward = true }) {
                        Icon(Icons.Filled.CardGiftcard, ChoresWords.NEW_REWARD, tint = Palette.Ink)
                    }
                }
                PageAdd(ChoresWords.NEW_CHORE, { showNewChore = true }, roomy)
            }
        }

        PullToRefreshBox(
            isRefreshing = refreshing,
            onRefresh = {
                scope.launch {
                    refreshing = true
                    model.sync()
                    load()
                    refreshing = false
                }
            },
            modifier = Modifier.weight(1f),
        ) {
            androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
                val columns = PageLayout.columns(
                    minOf(maxWidth, 1200.dp) - Space.margin * 2, androidx.compose.ui.platform.LocalDensity.current.fontScale,
                )
                val rows = chart.children.chunked(columns)
                val reduceMotion = org.homefellow.app.design.rememberReduceMotion()
                LaunchedEffect(scrollToGoals, loaded, columns) {
                    if (scrollToGoals && loaded && !didAutoScroll) {
                        delay(180L)
                        val beforeGoals = 1 + rows.size.coerceAtLeast(1) +
                            (if (chart.children.isNotEmpty() && chart.chores.isEmpty() && grownUp) 1 else 0)
                        val target = minOf(beforeGoals, (listState.layoutInfo.totalItemsCount - 1).coerceAtLeast(0))
                        if (reduceMotion) listState.scrollToItem(target) else listState.animateScrollToItem(target)
                        didAutoScroll = true
                    }
                }
                LazyColumn(
                    state = listState,
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(top = Space.xs, bottom = Space.xs),
                ) {
                    item(key = "status_header") {
                        ReadableColumn {
                            failure?.let { msg ->
                                Text(
                                    text = msg,
                                    style = Look.body.copy(color = Palette.Error),
                                    modifier = Modifier.padding(bottom = 10.dp),
                                )
                            }
                        }
                    }

                    // Empty household without children
                    if (chart.children.isEmpty()) {
                        item(key = "no_children") {
                            ReadableColumn {
                                if (loaded) AppCard(contentPadding = PaddingValues(0.dp)) {
                                    Text(
                                        text = ChoresWords.NO_CHILDREN,
                                        style = Look.body.copy(color = Palette.Ink2),
                                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 14.dp),
                                    )
                                }
                            }
                        }
                    } else {
                        // Today's chart per child (eldest first) — clean header + unified white card of chores
                        val section: @Composable (ChildChores) -> Unit = { child ->
                            ChildChoresSection(
                                child = child,
                                state = state,
                                canChange = canChange,
                                grownUp = grownUp,
                                tickingKeys = tickingKeys,
                                flashedChore = flashedChore,
                                onTick = { chore -> tickChore(chore, child) },
                                onTakeBack = { chore -> takingBackTarget = chore to child },
                                onEdit = { chore -> chart.chores.firstOrNull { it.id == chore.chore }?.let { editingChore = it } },
                                onRemove = { chore -> removeChoreNow(chore.target()) },
                            )
                        }
                        items(rows, key = { group -> "children_${group.first().child}" }) { group ->
                            ReadableColumn(maxWidth = 1200.dp) {
                                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.m)) {
                                    group.forEach { child -> Box(Modifier.weight(1f)) { section(child) } }
                                }
                                Spacer(Modifier.height(Space.m))
                            }
                        }

                        if (chart.chores.isEmpty() && grownUp) {
                            item(key = "first_chore_cta") {
                                ReadableColumn {
                                    AppCard(
                                        onClick = { showNewChore = true },
                                        contentPadding = PaddingValues(0.dp),
                                    ) {
                                        Row(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .heightIn(min = 54.dp)
                                                .padding(horizontal = 16.dp, vertical = 12.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                                        ) {
                                            Icon(Icons.Filled.Add, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(20.dp))
                                            Text(ChoresWords.NEW_CHORE, style = Look.item)
                                        }
                                    }
                                    Spacer(Modifier.height(16.dp))
                                }
                            }
                        }
                    }

                    // "Saving for": each child's own reward, then the family's. On a child's device with nothing being saved
                    // for, nothing is said.
                    if ((chart.children.isNotEmpty() || savingForEntries.isNotEmpty()) && (grownUp || savingForEntries.isNotEmpty())) {
                        item(key = GOALS_ANCHOR_KEY) {
                            // The same width as the children's columns above (atab-031): one page, one edge.
                            ReadableColumn(maxWidth = 1200.dp) {
                                AppCard(contentPadding = PaddingValues(0.dp)) {
                                    CardHeading("Saving for", savingForEntries.size)
                                    Column(Modifier.fillMaxWidth()) {
                                        run {
                                            savingForEntries.forEachIndexed { idx, entry ->
                                                SavingForRow(
                                                    entry = entry,
                                                    grownUp = grownUp,
                                                    onMarkGiven = { giveReward(entry.goal, entry.ownerName) },
                                                    onEdit = { editingReward = entry.goal },
                                                    onRemove = { removeRewardNow(entry.goal) },
                                                )
                                                if (idx == savingForEntries.lastIndex && grownUp) {
                                                    // From the text edge to the card's own edge (android-phone-r2n003).
                                                    HorizontalDivider(
                                                        color = Palette.Line,
                                                        modifier = Modifier.padding(start = 16.dp),
                                                    )
                                                }
                                            }
                                            if (grownUp) {
                                                Row(
                                                    modifier = Modifier
                                                        .fillMaxWidth()
                                                        .heightIn(min = 54.dp)
                                                        .clickable { showNewReward = true }
                                                        .padding(horizontal = 16.dp, vertical = 12.dp),
                                                    verticalAlignment = Alignment.CenterVertically,
                                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                                ) {
                                                    Icon(Icons.Filled.Add, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(20.dp))
                                                    Text(ChoresWords.NEW_REWARD, style = Look.item)
                                                }
                                            }
                                        }
                                    }
                                }
                                Spacer(Modifier.height(16.dp))
                            }
                        }
                    }

                    // All Chores management section (grown-ups only, cleanly grouped in one white card)
                    if (grownUp && chart.chores.isNotEmpty()) {
                        item(key = "all_chores_section") {
                            ReadableColumn(maxWidth = 1200.dp) {
                                AppCard(contentPadding = PaddingValues(0.dp)) {
                                    CardHeading("All chores", chart.chores.size)
                                    Column(Modifier.fillMaxWidth()) {
                                        chart.chores.forEachIndexed { idx, chore ->
                                            AllChoreGroupedRow(
                                                chore = chore,
                                                children = chart.children,
                                                onClick = { editingChore = chore },
                                                onRemove = { removeChoreNow(chore.target()) },
                                            )
                                            if (idx < chart.chores.lastIndex) {
                                                HorizontalDivider(
                                                    color = Palette.Line,
                                                    modifier = Modifier.padding(start = 64.dp),
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    scrollFoot()
                }
            }
        }
    }

    // Add Chore sheet
    if (showNewChore && grownUp) {
        ChoreEditorSheet(
            model = model,
            children = chart.children,
            today = today,
            editing = null,
            onDismiss = { showNewChore = false },
            onSaved = { id, dueToday ->
                showNewChore = false
                model.showToast(ChoresWords.addedChore(dueToday))
                scope.launch {
                    load()
                    flashedChore = id
                }
            },
        )
    }

    // Edit Chore sheet
    editingChore?.let { chore ->
        if (grownUp) {
            ChoreEditorSheet(
                model = model,
                children = chart.children,
                today = today,
                editing = chore,
                onDismiss = { editingChore = null },
                onSaved = { id, _ ->
                    editingChore = null
                    model.showToast(ChoresWords.SAVED)
                    scope.launch {
                        load()
                        flashedChore = id
                    }
                },
                onRemoved = { entry ->
                    editingChore = null
                    ListsActions.showUndoOrToast(
                        model = model,
                        isChild = false,
                        message = ChoresWords.REMOVED_CHORE,
                        entry = entry,
                        onAfterUndo = { load() },
                    )
                    scope.launch { load() }
                },
            )
        }
    }

    // Add Reward sheet
    if (showNewReward && grownUp) {
        RewardEditorSheet(
            model = model,
            children = chart.children,
            familyGoal = chart.family,
            editing = null,
            onDismiss = { showNewReward = false },
            onSaved = {
                showNewReward = false
                model.showToast(ChoresWords.ADDED_REWARD)
                scope.launch { load() }
            },
        )
    }

    // Edit / Remove Reward sheet
    editingReward?.let { goal ->
        if (grownUp) {
            RewardEditorSheet(
                model = model,
                children = chart.children,
                familyGoal = chart.family,
                editing = goal,
                onDismiss = { editingReward = null },
                onSaved = {
                    editingReward = null
                    model.showToast(ChoresWords.SAVED)
                    scope.launch { load() }
                },
                onRemoved = { entry ->
                    editingReward = null
                    ListsActions.showUndoOrToast(
                        model = model,
                        isChild = false,
                        message = ChoresWords.REMOVED_REWARD,
                        entry = entry,
                        onAfterUndo = { load() },
                    )
                    scope.launch { load() }
                },
            )
        }
    }

    // Confirm take back star dialog (grown-ups, triggered by tapping filled check circle)
    takingBackTarget?.let { (chore, child) ->
        // The message is the done line alone ("Done at 7:38 am, ticked by Sam"), as the iPhone's.
        val detail = chore.done?.let {
            ChoresWords.done(it, child.child, it.by?.let { by -> state.person(by)?.name }, state.timeZone)
        } ?: chore.title
        ConfirmAlertDialog(
            title = ChoresWords.takeBackTitle(child.name, chore.stars),
            message = detail,
            confirmLabel = "Take back",
            destructive = true,
            onDismiss = { takingBackTarget = null },
            onConfirm = {
                takingBackTarget = null
                takeBack(chore, child)
            },
        )
    }

    // Warm celebration overlay (handles single or simultaneous personal + family goals)
    RewardCelebrationOverlay(
        celebration = celebrationQueue.firstOrNull(),
        onDismiss = { celebrationQueue = celebrationQueue.drop(1) },
    )
}

/** Per-child header (ringed face, name, "2 to do" or "All done today", stars) over today's chores. */
@Composable
private fun ChildChoresSection(
    child: ChildChores,
    state: HomeState,
    canChange: Boolean,
    grownUp: Boolean,
    tickingKeys: Set<String>,
    flashedChore: String?,
    onTick: (ChoreToday) -> Unit,
    onTakeBack: (ChoreToday) -> Unit,
    onEdit: (ChoreToday) -> Unit,
    onRemove: (ChoreToday) -> Unit,
) {
    val accent = Palette.personColor(child.colour)

    AppCard(contentPadding = PaddingValues(0.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(accent.copy(alpha = 0.10f))
                .padding(horizontal = Space.m, vertical = Space.s)
                .semantics(mergeDescendants = true) { heading() },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Box(
                modifier = Modifier
                    .border(2.5.dp, accent, CircleShape)
                    .padding(2.dp),
            ) {
                PersonAvatar(
                    id = child.child,
                    name = child.name,
                    picture = child.picture,
                    colour = child.colour,
                    size = 42.dp,
                )
            }
            Column(Modifier.weight(1f)) {
                Text(child.name, style = Look.lead)
                Text(ChoresWords.left(child.left), style = Look.small)
            }
            Row(
                modifier = Modifier.background(Palette.SunPale, CircleShape).padding(horizontal = Space.s, vertical = Space.xxs),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Icon(
                    imageVector = Icons.Filled.Star,
                    contentDescription = null,
                    tint = Palette.Gold,
                    modifier = Modifier.size(18.dp).earnedStar(child.child, child.stars),
                )
                Text("${child.stars}", style = Look.lead)
            }
        }

        HorizontalDivider(color = accent.copy(alpha = 0.30f))
        Column(Modifier.fillMaxWidth()) {
            if (child.chores.isEmpty()) {
                Text(
                    text = ChoresWords.NO_CHORES_TODAY,
                    style = Look.body.copy(color = Palette.Ink2),
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 14.dp),
                )
            } else {
                child.chores.forEachIndexed { idx, chore ->
                    if (idx > 0) {
                        HorizontalDivider(
                            color = Palette.Line,
                            modifier = Modifier.padding(start = 66.dp),
                        )
                    }
                    ChoreTodayRow(
                        chore = chore,
                        child = child,
                        state = state,
                        ticking = "${chore.chore}|${child.child}" in tickingKeys,
                        canTakeBack = grownUp,
                        readOnly = !canChange,
                        flashed = flashedChore == chore.chore,
                        onTick = { onTick(chore) },
                        onTakeBack = { onTakeBack(chore) },
                        // A grown-up's long press: Edit chore, Remove chore (the iPhone's context menu).
                        menu = if (grownUp) {
                            listOf("Edit chore" to { onEdit(chore) }, "Remove chore" to { onRemove(chore) })
                        } else {
                            emptyList()
                        },
                        modifier = Modifier.padding(horizontal = 14.dp),
                    )
                }
            }
        }
    }
}

/**
 * One reward in Saving for: the child's face (or the reward's picture for the family's), the reward, "Nora. 16 of 20
 * stars. 4 more to go.", a pencil until it's reached and then Mark given, and the stars as a track. A grown-up's long
 * press offers Edit reward and Remove reward (removed at once, with Undo).
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun SavingForRow(
    entry: SavingForEntry,
    grownUp: Boolean,
    onMarkGiven: () -> Unit,
    onEdit: () -> Unit,
    onRemove: () -> Unit,
) {
    val goal = entry.goal
    var menuOpen by remember(goal.reward) { mutableStateOf(false) }
    Box {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = Space.s, vertical = Space.xxs)
                .clip(RoundedCornerShape(12.dp))
                .background(if (goal.reached) Palette.SunPale else Palette.Cream.copy(alpha = 0.7f))
                .then(
                    if (grownUp) {
                        Modifier.combinedClickable(
                            onClick = {},
                            onLongClick = { menuOpen = true },
                            onLongClickLabel = "Edit or remove",
                        )
                    } else {
                        Modifier
                    },
                )
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (entry.ownerChild != null) {
                    PersonAvatar(
                        id = entry.ownerChild.child,
                        name = entry.ownerChild.name,
                        picture = entry.ownerChild.picture,
                        colour = entry.ownerChild.colour,
                        size = 38.dp,
                    )
                } else {
                    Box(
                        modifier = Modifier
                            .size(38.dp)
                            .clip(CircleShape)
                            .background(Palette.IconDisc),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = ChoreIcons.rewardVector(goal.icon),
                            contentDescription = null,
                            tint = Palette.Ink,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
                Column(Modifier.weight(1f)) {
                    Text(
                        text = goal.title,
                        style = Look.item,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val prefix = if (entry.ownerName != null) "${entry.ownerName}. " else "Everyone's stars. "
                    Text(
                        text = prefix + ChoresWords.goalProgress(goal),
                        style = Look.small,
                    )
                }
                if (goal.reached && grownUp) {
                    Surface(
                        onClick = onMarkGiven,
                        shape = RoundedCornerShape(50),
                        color = Palette.Accent,
                    ) {
                        Text(
                            text = "Mark given",
                            style = Look.onest(13.sp, FontWeight.SemiBold, Palette.OnAccent),
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                        )
                    }
                } else if (grownUp) {
                    IconButton(onClick = onEdit) {
                        Icon(
                            imageVector = Icons.Filled.Edit,
                            contentDescription = "Edit ${goal.title}",
                            tint = Palette.Ink2,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }
            StarTrack(have = goal.have, need = goal.stars)
        }
        DropdownMenu(
            expanded = menuOpen,
            onDismissRequest = { menuOpen = false },
            containerColor = Palette.Sheet,
        ) {
            DropdownMenuItem(
                text = { Text("Edit reward", style = Look.body) },
                leadingIcon = { Icon(Icons.Filled.Edit, contentDescription = null, tint = Palette.Ink) },
                onClick = {
                    menuOpen = false
                    onEdit()
                },
            )
            DropdownMenuItem(
                text = { Text("Remove reward", style = Look.body.copy(color = Palette.Error)) },
                leadingIcon = { Icon(Icons.Filled.Delete, contentDescription = null, tint = Palette.Error) },
                onClick = {
                    menuOpen = false
                    onRemove()
                },
            )
        }
    }
}

/** One of All chores: picture, title, "Every day · Eli, Nora", stars; a tap edits, a swipe removes at once (with Undo). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AllChoreGroupedRow(
    chore: ChoreDefinition,
    children: List<ChildChores>,
    onClick: () -> Unit,
    onRemove: () -> Unit,
) {
    val assigned = chore.forWhom.mapNotNull { id -> children.firstOrNull { it.child == id } }
    val dismissState = rememberSwipeToDismissBoxState()
    LaunchedEffect(dismissState.currentValue) {
        if (dismissState.currentValue == SwipeToDismissBoxValue.EndToStart) {
            onRemove()
            dismissState.snapTo(SwipeToDismissBoxValue.Settled)
        }
    }
    SwipeToDismissBox(
        state = dismissState,
        enableDismissFromStartToEnd = false,
        enableDismissFromEndToStart = true,
        backgroundContent = {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Palette.Error)
                    .padding(horizontal = 20.dp),
                contentAlignment = Alignment.CenterEnd,
            ) {
                Icon(imageVector = Icons.Filled.Delete, contentDescription = "Remove", tint = Palette.White)
            }
        },
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(Palette.White)
                .clickable(onClick = onClick)
                .heightIn(min = 58.dp)
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .background(Palette.IconDisc),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = ChoreIcons.choreVector(chore.icon),
                    contentDescription = null,
                    tint = Palette.Ink,
                    modifier = Modifier.size(19.dp),
                )
            }
            Column(Modifier.weight(1f)) {
                Text(
                    text = chore.title,
                    style = Look.item,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                val whoNames = assigned.joinToString(", ") { it.name }
                val sub = listOfNotNull(
                    ChoreSchedule.formatDays(chore.days),
                    whoNames.takeIf { it.isNotBlank() },
                ).joinToString(" · ")
                Text(
                    text = sub,
                    style = Look.small,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(1.dp)) {
                repeat(chore.stars) {
                    Icon(
                        imageVector = Icons.Filled.Star,
                        contentDescription = null,
                        tint = Palette.Gold,
                        modifier = Modifier.size(12.dp),
                    )
                }
            }
            Icon(
                imageVector = Icons.Filled.ChevronRight,
                contentDescription = "Edit ${chore.title}",
                tint = Palette.Ink3,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}
