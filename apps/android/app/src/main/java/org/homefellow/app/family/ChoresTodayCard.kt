package org.homefellow.app.family

import org.homefellow.app.design.Hairline
import org.homefellow.app.design.Space
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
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
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.Look
import org.homefellow.app.design.addedFlash
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar

/**
 * Compact Chores & Stars section rendered inside Today (matching iOS `ChoresToday.swift`):
 * - Child devices (`state.isChild`): "Your chores" with their stars (opening the chart), today's chores ticked by
 *   their checks, and a line each for what they're saving for, their own and the family's.
 * - Grown-up devices: compact horizontal Chores row (`"Chores"` left, `"Stars"` right, horizontal row
 *   of children's ringed faces with name + `★ count` + remaining underneath; tapping anywhere opens `ChoresFullScreen`).
 */
@Composable
fun ChoresTodaySection(model: HomeModel) {
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current

    // Kept with Today (aphone-m01): coming back, the chores are there at once, never arriving after the rest.
    var chart by model.presentation.chores.chart
    var loaded by model.presentation.chores.loaded
    var tickingKeys by remember { mutableStateOf(emptySet<String>()) }
    var celebrationQueue by remember { mutableStateOf<List<ReachedCelebration>>(emptyList()) }

    val canChange = !state.cannotChange
    val grownUp = canChange && !state.isChild

    suspend fun load(): ChoresDay {
        if (state.phase != HomeState.Phase.Member) return chart
        return try {
            val fresh = ChoresActions.loadChores(model, state.today())
            chart = fresh
            loaded = true
            fresh
        } catch (_: Exception) {
            chart
        }
    }

    LaunchedEffect(state.coreRevision, state.phase, state.timeZone) {
        load()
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
                haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                val mine = state.thisPersonId == child.child
                val message = if (mine) {
                    "You got ${ChoresWords.stars(chore.stars)}"
                } else {
                    "Ticked for ${child.name}"
                }
                ListsActions.showUndoOrToast(
                    model = model,
                    isChild = state.isChild,
                    message = message,
                    entry = outcome.entry,
                    onAfterUndo = { load() },
                )
                val after = load()
                val reached = GoalDetection.detectNewlyReached(before, after, child.child)
                if (reached.isNotEmpty()) {
                    celebrationQueue = celebrationQueue + reached
                }
            } catch (_: CoreRefusal) {
                // A refused tick on a child's Today says nothing and the check stays empty, as the iPhone's.
            } finally {
                tickingKeys = tickingKeys - key
            }
        }
    }

    if (state.isChild) {
        val mine = chart.children.firstOrNull { it.child == state.thisPersonId }
        if (mine == null || (mine.chores.isEmpty() && mine.goal == null && chart.family == null)) {
            return
        }
        ChildTodayChoresCard(
            child = mine,
            familyGoal = chart.family,
            readOnly = !canChange,
            tickingKeys = tickingKeys,
            state = state,
            onTick = { chore -> tickChore(chore, mine) },
            onOpenChores = { model.navigation.openChoresScreen() },
        )
    } else {
        if (!loaded && state.people.none { it.kind == "child" && !it.gone }) return
        if (chart.children.isEmpty()) return
        GrownUpTodayChoresFacesRow(
            chart = chart,
            onOpenChores = { model.navigation.openChoresScreen() },
        )
    }

    RewardCelebrationOverlay(
        celebration = celebrationQueue.firstOrNull(),
        onDismiss = { celebrationQueue = celebrationQueue.drop(1) },
    )
}

/**
 * Compact grown-up Today chores section matching iOS `ChoresToday.swift`:
 * `"Chores"` left, `"Stars"` right, horizontal row of children's ringed faces with name + `★ count`
 * (and remaining count when chores exist); tapping anywhere opens `ChoresFullScreen`.
 */
@Composable
private fun GrownUpTodayChoresFacesRow(
    chart: ChoresDay,
    onOpenChores: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .clickable(onClick = onOpenChores, onClickLabel = "Open the chores"),
    ) {
        // The heading over a hairline, as What needs you's, its way in at the trailing end in the same style as
        // "All to-dos ›" (T20): words in ink 2 and a chevron, never a grey caption.
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = Space.tapTarget)
                .padding(bottom = Space.xs),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Chores",
                style = Look.heading.copy(color = Palette.Ink),
                modifier = Modifier.weight(1f).semantics { heading() },
            )
            Text(text = "Stars", style = Look.body.copy(color = Palette.Ink2))
            Icon(
                imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                contentDescription = null,
                tint = Palette.Ink3,
                modifier = Modifier.size(18.dp),
            )
        }
        Hairline()
        if (chart.children.size <= BESIDE_UP_TO) {
            // A few children: each one's face, name, stars, what's left and what they're saving for, side by side
            // across the width, faces on the margin (the iPhone's `ChildBeside`), so the row is never two faces in a void.
            // In a board's narrow panel each child takes a row of their own instead, so nothing is cut short.
            // (No BoxWithConstraints here: the board measures this panel's intrinsic height beside Groceries'.)
            run {
                val beside = !org.homefellow.app.app.LocalWindowTier.current.hasRail
                if (beside) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = Space.s, bottom = Space.xs),
                        horizontalArrangement = Arrangement.spacedBy(Space.m),
                        verticalAlignment = Alignment.Top,
                    ) {
                        chart.children.forEach { child ->
                            ChildBeside(child = child, chores = chart.chores.isNotEmpty(), modifier = Modifier.weight(1f))
                        }
                    }
                } else {
                    Column(
                        modifier = Modifier.fillMaxWidth().padding(top = Space.s, bottom = Space.xs),
                        verticalArrangement = Arrangement.spacedBy(Space.m),
                    ) {
                        chart.children.forEach { child ->
                            ChildBeside(child = child, chores = chart.chores.isNotEmpty(), modifier = Modifier.fillMaxWidth())
                        }
                    }
                }
            }
        } else {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(top = Space.s, bottom = Space.xs),
                horizontalArrangement = Arrangement.spacedBy(Space.m),
                verticalAlignment = Alignment.Top,
            ) {
                chart.children.forEach { child -> ChildFace(child = child, chores = chart.chores.isNotEmpty()) }
            }
        }
    }
}

/** Up to this many children sit side by side with their words; more scroll as faces (iOS `ChoresTodayLayout`). */
private const val BESIDE_UP_TO = 3

/** One child beside the others on Today: their face ringed in their colour, then name, stars, what's left and goal. */
@Composable
private fun ChildBeside(child: ChildChores, chores: Boolean, modifier: Modifier = Modifier) {
    val ring = Palette.personColor(child.colour)
    Row(modifier = modifier, horizontalArrangement = Arrangement.spacedBy(Space.s), verticalAlignment = Alignment.Top) {
        Box(Modifier.border(2.dp, ring, CircleShape).padding(2.dp)) {
            PersonAvatar(id = child.child, name = child.name, picture = child.picture, colour = child.colour, size = 40.dp)
        }
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(child.name, style = Look.item, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.xxs)) {
                Icon(Icons.Filled.Star, contentDescription = null, tint = Palette.Gold, modifier = Modifier.size(13.dp))
                Text(
                    text = "${child.stars}" + if (chores) " · ${ChoresWords.left(child.left)}" else "",
                    style = Look.body.copy(color = Palette.Ink2),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            child.goal?.let { g ->
                Text(g.title, style = Look.small, maxLines = 2, overflow = TextOverflow.Ellipsis)
                GoalTrack(goal = g)
            }
        }
    }
}

/** A goal's progress: a thin sun track on a hairline, so how close they are reads at a glance (iOS `GoalTrack`). */
@Composable
private fun GoalTrack(goal: ChoreGoal) {
    val fraction = (goal.have.toFloat() / goal.stars.coerceAtLeast(1)).coerceIn(0f, 1f)
    Box(
        Modifier
            .padding(top = Space.xxs)
            .widthIn(max = 120.dp)
            .fillMaxWidth()
            .height(4.dp)
            .clip(RoundedCornerShape(50))
            .background(Palette.Line)
            .semantics { contentDescription = ChoresWords.goalProgress(goal) },
    ) {
        Box(Modifier.fillMaxWidth(fraction).height(4.dp).background(Palette.Sun))
    }
}

/** One child in a scrolling row of more than three: face, name, stars and what's left. */
@Composable
private fun ChildFace(child: ChildChores, chores: Boolean) {
    val ring = Palette.personColor(child.colour)
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(2.dp),
        modifier = Modifier.widthIn(min = 68.dp),
    ) {
        Box(modifier = Modifier.border(2.5.dp, ring, CircleShape).padding(3.dp)) {
            PersonAvatar(id = child.child, name = child.name, picture = child.picture, colour = child.colour, size = 44.dp)
        }
        Spacer(Modifier.height(2.dp))
        Text(child.name, style = Look.small.copy(color = Palette.Ink, fontWeight = FontWeight.Medium), maxLines = 1, overflow = TextOverflow.Ellipsis)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
            Icon(Icons.Filled.Star, contentDescription = null, tint = Palette.Gold, modifier = Modifier.size(13.dp))
            Text("${child.stars}", style = Look.small.copy(color = Palette.Ink))
        }
        if (chores) {
            Text(ChoresWords.left(child.left), style = Look.onest(12.sp, FontWeight.Normal, Palette.Ink2), maxLines = 1, textAlign = TextAlign.Center)
        }
    }
}

/**
 * A child's own Today, first: "Your chores" with their star count at the right (the heading opens the chart), each of
 * today's chores as a row (picture, title, how often and stars, a check in their colour), then what they're saving for
 * as a line each: their own and the family's. The iPhone's `ChoresOnToday.childRows`.
 */
@Composable
private fun ChildTodayChoresCard(
    child: ChildChores,
    familyGoal: ChoreGoal?,
    readOnly: Boolean,
    tickingKeys: Set<String>,
    state: HomeState,
    onTick: (ChoreToday) -> Unit,
    onOpenChores: () -> Unit,
) {
    Column(modifier = Modifier.padding(bottom = Space.s)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = Space.tapTarget)
                .clickable(onClickLabel = "Opens the chores", onClick = onOpenChores)
                .padding(bottom = Space.xs),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = ChoresWords.YOUR_CHORES,
                style = Look.heading.copy(color = Palette.Ink),
                modifier = Modifier
                    .weight(1f)
                    .semantics { heading() },
            )
            Row(
                modifier = Modifier.semantics(mergeDescendants = true) { contentDescription = "${child.stars} stars" },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Icon(
                    imageVector = Icons.Filled.Star,
                    contentDescription = null,
                    tint = Palette.Gold,
                    modifier = Modifier.size(16.dp),
                )
                Text(text = "${child.stars}", style = Look.small.copy(color = Palette.Ink))
                Icon(
                    imageVector = Icons.Filled.ChevronRight,
                    contentDescription = null,
                    tint = Palette.Ink3,
                    modifier = Modifier.size(18.dp),
                )
            }
        }

        child.chores.forEach { chore ->
            Hairline()
            ChoreTodayRow(
                chore = chore,
                child = child,
                state = state,
                ticking = "${chore.chore}|${child.child}" in tickingKeys,
                canTakeBack = false,
                readOnly = readOnly,
                flashed = false,
                onTick = { onTick(chore) },
                onTakeBack = {},
            )
        }

        child.goal?.let { g ->
            Text(
                text = ChoresWords.ownGoalLine(g),
                style = Look.body.copy(color = Palette.Ink2),
                modifier = Modifier.padding(top = Space.xs),
            )
        }
        familyGoal?.let { f ->
            Text(
                text = ChoresWords.familyGoalLine(f),
                style = Look.body.copy(color = Palette.Ink2),
                modifier = Modifier.padding(top = Space.xxs),
            )
        }
    }
}

/**
 * One chore for one child, on the chart and on a child's Today: its picture in a tile in the child's colour (filled once
 * ticked), its title, how often and its stars (or once ticked "Done at 7:38 am"), and the check. Only the check ticks; a
 * grown-up taps a ticked one to take the star back. [menu] is a grown-up's long press (Edit chore, Remove chore).
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun ChoreTodayRow(
    chore: ChoreToday,
    child: ChildChores,
    state: HomeState,
    ticking: Boolean,
    canTakeBack: Boolean,
    readOnly: Boolean,
    flashed: Boolean,
    onTick: () -> Unit,
    onTakeBack: () -> Unit,
    modifier: Modifier = Modifier,
    menu: List<Pair<String, () -> Unit>> = emptyList(),
) {
    val accent = Palette.personColor(child.colour)
    val isDone = chore.done != null || ticking
    var menuOpen by remember(chore.chore) { mutableStateOf(false) }
    Box {
        Row(
            modifier = modifier
                .fillMaxWidth()
                .then(
                    if (menu.isNotEmpty()) {
                        Modifier.combinedClickable(
                            onClick = {},
                            onLongClick = { menuOpen = true },
                            onLongClickLabel = "Edit or remove",
                        )
                    } else {
                        Modifier
                    },
                )
                .heightIn(min = 60.dp)
                .padding(vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .background(if (isDone) accent else Palette.IconDisc),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = ChoreIcons.choreVector(chore.icon),
                    contentDescription = null,
                    tint = if (isDone) Palette.White else accent,
                    modifier = Modifier.size(20.dp),
                )
            }
            Column(Modifier.weight(1f)) {
                Text(chore.title, style = Look.item, modifier = Modifier.addedFlash(if (flashed) chore.chore else null))
                if (chore.done != null) {
                    Text(
                        text = ChoresWords.done(
                            tick = chore.done,
                            childId = child.child,
                            byName = chore.done.by?.let { state.person(it)?.name },
                            zone = state.timeZone,
                        ),
                        style = Look.small,
                    )
                } else {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(ChoreSchedule.formatDays(chore.days), style = Look.small)
                        Row(horizontalArrangement = Arrangement.spacedBy(1.dp)) {
                            repeat(chore.stars) {
                                Icon(
                                    imageVector = Icons.Filled.Star,
                                    contentDescription = null,
                                    tint = Palette.Gold,
                                    modifier = Modifier.size(13.dp),
                                )
                            }
                        }
                    }
                }
            }
            ChoreCheckCircle(
                done = isDone,
                accent = accent,
                enabled = !readOnly && (!isDone || (chore.done != null && canTakeBack)),
                onClick = { if (chore.done == null) onTick() else if (canTakeBack) onTakeBack() },
                label = when {
                    chore.done == null -> "Tick ${chore.title} for ${child.name}"
                    canTakeBack -> "Take back ${chore.title} for ${child.name}"
                    else -> "${chore.title}, done"
                },
            )
        }
        if (menu.isNotEmpty()) {
            DropdownMenu(
                expanded = menuOpen,
                onDismissRequest = { menuOpen = false },
                containerColor = Palette.Sheet,
            ) {
                menu.forEachIndexed { idx, (label, action) ->
                    val destructive = idx == menu.lastIndex
                    DropdownMenuItem(
                        text = { Text(label, style = Look.body.copy(color = if (destructive) Palette.Error else Palette.Ink)) },
                        leadingIcon = {
                            Icon(
                                imageVector = if (destructive) Icons.Filled.Delete else Icons.Filled.Edit,
                                contentDescription = null,
                                tint = if (destructive) Palette.Error else Palette.Ink,
                            )
                        },
                        onClick = {
                            menuOpen = false
                            action()
                        },
                    )
                }
            }
        }
    }
}

/** Shared big friendly chore check circle (`48.dp` touch target). */
@Composable
fun ChoreCheckCircle(
    done: Boolean,
    accent: Color,
    enabled: Boolean,
    onClick: () -> Unit,
    label: String? = null,
) {
    Box(
        modifier = Modifier
            .size(48.dp)
            .clip(CircleShape)
            .clickable(enabled = enabled, onClick = onClick)
            .then(if (label != null) Modifier.semantics { contentDescription = label } else Modifier),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .size(30.dp)
                .clip(CircleShape)
                .background(if (done) accent else Color.Transparent)
                .border(2.2.dp, accent, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            if (done) {
                Icon(
                    imageVector = Icons.Filled.Check,
                    contentDescription = "Done",
                    tint = Palette.White,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}
