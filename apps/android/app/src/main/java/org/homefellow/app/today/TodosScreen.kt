package org.homefellow.app.today

import org.homefellow.app.design.PageHeading
import org.homefellow.app.design.PageAdd
import org.homefellow.app.design.CountChip
import org.homefellow.app.design.Space
import org.homefellow.app.design.Hairline
import androidx.compose.ui.draw.drawBehind
import org.homefellow.app.design.Ground
import org.homefellow.app.design.LocalGround
import org.homefellow.app.design.Motion
import org.homefellow.app.design.rememberReduceMotion
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.key
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.fadeOut
import kotlinx.coroutines.delay
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.homefellow.app.HomeState
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.EmptyState
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.SectionHeading

/**
 * All to-dos (iOS `TodosScreen`): "Today", "This week", "Later", "Anytime", and "Done lately" folded at the bottom.
 * Every to-do in the household is listed, whoever is doing it. `+` adds one; search is the app's own, as Today's
 * (no list filter, quick-add field or person chips here). Pull down to ask the other phones.
 */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun TodosScreen(
    homeState: HomeState,
    uiState: TodayUiState,
    controller: TodayController,
    onBack: () -> Unit,
    onOpenTodo: (String) -> Unit,
    onAddTodo: () -> Unit,
    onSearch: () -> Unit = {},
    onRefresh: () -> Unit = {},
    /** Beside its item (a tablet): the to-do shown in the item pane, marked on the selection's wash. */
    chosenId: String? = null,
) {
    // On the paper: the phone's tab bar takes it too (anc-001).
    org.homefellow.app.design.BarGround.Say(org.homefellow.app.design.Ground.Paper)
    val scope = rememberCoroutineScope()
    val today = homeState.today()
    val canChange = !homeState.cannotChange
    val peopleById = remember(homeState.people, uiState.animals) {
        uiState.everyone(homeState.people).associateBy { it.id }
    }

    var doneExpanded by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(false) }
    var doneLately by remember { mutableStateOf<List<TodoSheet>>(emptyList()) }

    LaunchedEffect(doneExpanded, homeState.coreRevision) {
        if (doneExpanded) {
            doneLately = controller.loadDoneLately()
        }
    }

    val groups = remember(uiState.allTodos, today, uiState.weekStarts) {
        TodoGroups.group(uiState.allTodos, today, uiState.weekStarts)
    }

    // Done: a row is struck and dims, holds where it was, then the list closes over it (docs/app.md, "Motion"),
    // even though the core's list no longer has it.
    val reduceMotion = rememberReduceMotion()
    val held = remember { mutableStateMapOf<String, HeldDone>() }
    val shownGroups = remember(groups, held.toMap()) { HeldDone.merge(groups, held.values.toList()) }
    val markDone: (DueTodo, TodoGroup, Int, String?) -> Unit = { t, group, index, doneBy ->
        if (t.id !in held) {
            held[t.id] = HeldDone(t, group, index)
            controller.tickTodo(t, doneBy = doneBy)
            scope.launch {
                delay((Motion.DONE_STRIKE + Motion.DONE_HOLD).toLong())
                // Undone meanwhile: it simply stays, not struck.
                if (t.id in controller.ui.value.struckTodoIds) {
                    held[t.id]?.let { held[t.id] = it.copy(closing = true) }
                    delay((if (reduceMotion) Motion.REDUCED else Motion.DONE_CLOSE).toLong())
                }
                held.remove(t.id)
            }
        }
    }

    val todosScroll = rememberScrollState()
    val summary = remember(uiState.allTodos, today) { todoSummary(uiState.allTodos, today) }
    CompositionLocalProvider(LocalGround provides Ground.Paper) {
    Column(Modifier.fillMaxSize().background(Palette.Cream).statusBarsPadding()) {
        PageHeading("To-dos", summary.takeIf { uiState.loaded }, onBack) { roomy ->
            IconButton(onClick = onSearch) {
                Icon(Icons.Outlined.Search, contentDescription = "Search", tint = Palette.Ink)
            }
            if (canChange) PageAdd("New to-do", onAddTodo, roomy)
        }

        androidx.compose.material3.pulltorefresh.PullToRefreshBox(
            isRefreshing = uiState.refreshing,
            onRefresh = onRefresh,
            modifier = Modifier.fillMaxSize(),
        ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(todosScroll),
        ) {
            ReadableColumn(
                modifier = Modifier.padding(top = Space.s, bottom = Space.xs),
                verticalArrangement = Arrangement.spacedBy(Space.s),
            ) {
                // Open to-do groups
                if (uiState.loaded && shownGroups.isEmpty()) {
                    AppCard { EmptyState(title = "All caught up") }
                } else {
                    shownGroups.forEach { (group, todos) ->
                        AppCard(contentPadding = PaddingValues(horizontal = Space.m, vertical = 0.dp)) {
                            SectionHeading(title = group.title, action = { CountChip(todos.size) })
                            Hairline()
                            Column {
                                todos.forEachIndexed { idx, t ->
                                    key(t.id) {
                                        val holding = held[t.id]
                                        val closing = holding?.closing == true
                                        // With Reduce Motion the struck row fades out where it is (0.2 s; at once with
                                        // Remove animations, the system's setting honoured), then goes without sliding.
                                        val stillFade = remember { androidx.compose.animation.core.Animatable(1f) }
                                        var faded by remember { mutableStateOf(false) }
                                        LaunchedEffect(closing, reduceMotion) {
                                            if (closing && reduceMotion) {
                                                stillFade.animateTo(0f, Motion.reduced())
                                                faded = true
                                            }
                                        }
                                        AnimatedVisibility(
                                            visible = if (reduceMotion) !(closing && faded) else !closing,
                                            enter = EnterTransition.None,
                                            // The list closes over the row from its foot: its struck words stay where
                                            // they are as it fades, never sliding up under the row above (aphone-m10).
                                            exit = if (reduceMotion) androidx.compose.animation.ExitTransition.None else
                                                shrinkVertically(Motion.doneClose(), shrinkTowards = Alignment.Top) + fadeOut(Motion.doneClose()),
                                        ) {
                                            // The chosen row's wash runs to the card's edges, not a box inside it.
                                            Column(
                                                Modifier.graphicsLayer { alpha = stillFade.value }.drawBehind {
                                                    if (t.id == chosenId) {
                                                        val bleed = Space.m.toPx()
                                                        drawRect(
                                                            Palette.Selection,
                                                            topLeft = androidx.compose.ui.geometry.Offset(-bleed, 0f),
                                                            size = androidx.compose.ui.geometry.Size(size.width + 2 * bleed, size.height),
                                                        )
                                                    }
                                                },
                                            ) {
                                                TodoItemRow(
                                                    todo = t,
                                                    subtitle = uiState.todoLine(t, today),
                                                    assignee = t.who?.let { peopleById[it] },
                                                    struck = holding != null && t.id in uiState.struckTodoIds,
                                                    canChange = canChange,
                                                    onCheck = { markDone(t, group, idx, null) },
                                                    onClick = { onOpenTodo(t.id) },
                                                    onSkip = { scope.launch { controller.skipTodo(t) } },
                                                    onNotNeeded = { scope.launch { controller.markNotNeeded(t.id) } },
                                                    onDoneBy = { personId -> markDone(t, group, idx, personId) },
                                                    people = homeState.people,
                                                    currentPersonId = homeState.thisPersonId,
                                                    flashTrigger = uiState.flashToken(t.id),
                                                    selected = t.id == chosenId,
                                                )
                                                if (idx < todos.lastIndex) {
                                                    org.homefellow.app.design.RowSeparator(start = if (canChange) org.homefellow.app.design.TODO_TEXT_INSET else 0.dp, endBleed = Space.m)
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Done lately: a group heading like the others, its disclosure beside it, its rows in a card beneath
                // once opened (T37), never a lone card of its own.
                SectionHeading(
                    title = "Done lately",
                    modifier = Modifier.heightIn(min = 48.dp).clickable(onClickLabel = if (doneExpanded) "Collapse" else "Expand") { doneExpanded = !doneExpanded },
                    action = {
                        Icon(
                            imageVector = if (doneExpanded) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore,
                            contentDescription = null,
                            tint = Palette.Ink2,
                        )
                    },
                )
                if (doneExpanded) AppCard(contentPadding = PaddingValues(horizontal = Space.m, vertical = 0.dp)) {
                    run {
                        val filteredDone = doneLately
                        if (filteredDone.isEmpty()) {
                            Text(
                                "Nothing done in the last two weeks.",
                                style = Look.body.copy(color = Palette.Ink2),
                                modifier = Modifier.padding(vertical = Space.s),
                            )
                        } else {
                            filteredDone.forEachIndexed { idx, s ->
                                val lastTick = s.ticks.firstOrNull { !it.skipped }
                                val sub = lastTick?.let { tk ->
                                    TodoWords.history(tk) { id -> id?.let { peopleById[it]?.name } }
                                }
                                val syntheticDue = s.due ?: DueTodo(
                                    id = s.id,
                                    title = s.title,
                                    who = s.who,
                                    done = true,
                                    repeats = s.timing.isRepeating,
                                    isPrivate = s.isPrivate,
                                )
                                TodoItemRow(
                                    todo = syntheticDue.copy(done = true),
                                    subtitle = sub,
                                    assignee = s.who?.let { peopleById[it] },
                                    struck = true,
                                    canChange = canChange,
                                    onCheck = {
                                        scope.launch {
                                            controller.untickTodo(s)
                                            doneLately = controller.loadDoneLately()
                                        }
                                    },
                                    onClick = { onOpenTodo(s.id) },
                                    onUntick = {
                                        scope.launch {
                                            controller.untickTodo(s)
                                            doneLately = controller.loadDoneLately()
                                        }
                                    },
                                    untickLabel = if (s.timing.isRepeating && s.ticks.firstOrNull()?.skipped == true) "Not skipped after all" else "Not done after all",
                                )
                                if (idx < filteredDone.lastIndex) {
                                    org.homefellow.app.design.RowSeparator(start = org.homefellow.app.design.TODO_TEXT_INSET)
                                }
                            }
                        }
                    }
                }
            }
            org.homefellow.app.design.ScrollFoot()
        }
        }
    }
    }
}

/**
 * A done row held in All to-dos: the to-do as it was, the group and place it was in, and whether its hold is over
 * and the list is closing over it.
 */
internal data class HeldDone(
    val todo: DueTodo,
    val group: TodoGroup,
    val index: Int,
    val closing: Boolean = false,
) {
    companion object {
        /** The core's groups with the held rows put back where they were. */
        fun merge(
            groups: List<Pair<TodoGroup, List<DueTodo>>>,
            held: List<HeldDone>,
        ): List<Pair<TodoGroup, List<DueTodo>>> {
            if (held.isEmpty()) return groups
            val byGroup = LinkedHashMap<TodoGroup, MutableList<DueTodo>>()
            groups.forEach { (g, todos) -> byGroup[g] = todos.toMutableList() }
            val present = groups.flatMap { it.second }.map { it.id }.toHashSet()
            held.sortedBy { it.index }.forEach { h ->
                if (h.todo.id in present) return@forEach
                val list = byGroup.getOrPut(h.group) { mutableListOf() }
                list.add(h.index.coerceIn(0, list.size), h.todo)
            }
            return TodoGroup.entries.mapNotNull { g -> byGroup[g]?.takeIf { it.isNotEmpty() }?.let { g to it.toList() } }
        }
    }
}

/** Summarise only the open items in this device's own result. */
internal fun todoSummary(todos: List<DueTodo>, today: java.time.LocalDate): String {
    val open = todos.filter { !it.done }
    if (open.isEmpty()) return "All caught up"
    val overdue = open.count { it.due?.isBefore(today) == true }
    return "${open.size} open" + if (overdue > 0) " · $overdue overdue" else ""
}
