package org.homefellow.app.family

import org.homefellow.app.design.PageHeading
import org.homefellow.app.design.PageAdd
import org.homefellow.app.design.PageLayout
import org.homefellow.app.design.indexRow
import org.homefellow.app.design.CountChip
import org.homefellow.app.design.scrollFoot
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.adaptive.layout.AnimatedPane
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffold
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffoldRole
import androidx.compose.material3.adaptive.layout.ThreePaneScaffoldDestinationItem
import androidx.compose.material3.adaptive.navigation.rememberListDetailPaneScaffoldNavigator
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.homefellow.app.AppTab
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.ReadableColumn

/** The index owns New list. A wide window keeps the selected list beside the index. */
@OptIn(ExperimentalMaterial3Api::class, androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)
@Composable
fun ListsTabHost(model: HomeModel) {
    val state by model.state.collectAsState()
    val kept = model.presentation.lists
    val scope = rememberCoroutineScope()

    val canMakeLists = !state.isChild && !state.cannotChange

    // Kept with the place (atab-m03): coming back, the lists and the open list are there at once, never "Choose a
    // list" or a blank pane while they're read again.
    var knownLists by kept.summaries
    val lists = knownLists.orEmpty()
    val listsLoaded = knownLists != null
    // The open list survives a trip to another tab. An explicit launch chooses its starting list.
    var selectedListId by kept.openList
    var refreshing by remember { mutableStateOf(false) }
    var showNewList by remember { mutableStateOf(false) }

    // A phone's Lists shows each list's first few things to get under its name (aphone-017): the page sized to its
    // own content, not three rows over empty paper.
    var previews by remember {
        mutableStateOf(kept.summaries.value.orEmpty().associate { l -> l.id to kept.views[l.id]?.toGet?.map { it.text }.orEmpty() })
    }
    val indexScroll = androidx.compose.foundation.lazy.rememberLazyListState()
    val detailState = androidx.compose.runtime.saveable.rememberSaveableStateHolder()

    suspend fun loadLists() {
        if (state.phase != HomeState.Phase.Member) return
        // A read that fails keeps the lists last shown and says nothing, as the iPhone.
        runCatching { ListsActions.loadLists(model) }.onSuccess { knownLists = it }
        // Each list read ahead, so choosing one in the list-detail layout shows it straight away.
        val views = knownLists.orEmpty().mapNotNull { l -> runCatching { ListsActions.loadList(model, l.id) }.getOrNull()?.let { l.id to it } }
        views.forEach { (id, v) -> kept.views[id] = v }
        if (knownLists != null) {
            previews = knownLists.orEmpty().associate { l ->
                l.id to (kept.views[l.id]?.toGet?.map { it.text } ?: previews[l.id].orEmpty())
            }
        }
    }

    LaunchedEffect(state.coreRevision, state.phase) {
        loadLists()
    }

    androidx.compose.foundation.layout.BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .background(Palette.Cream),
    ) {
        val tier = org.homefellow.app.app.LocalWindowTier.current
        val isTwoPane = tier.hasRail && PageLayout.split(
            maxWidth, androidx.compose.ui.platform.LocalDensity.current.fontScale,
            org.homefellow.app.app.PanePlan.listWidth(tier, maxWidth),
        )
        val summary = if (listsLoaded) ListsWords.summary(lists) else null
        // New list from the expanded rail.
        val newListAsked by kept.newList
        LaunchedEffect(newListAsked) {
            if (newListAsked) {
                kept.newList.value = false
                if (canMakeLists) showNewList = true
            }
        }

        val index: @Composable (String?) -> Unit = { chosen ->
            Column(Modifier.fillMaxSize().statusBarsPadding()) {
                PageHeading("Lists", summary, onBack = { model.navigation.navigateToTab(AppTab.Apps) }) { roomy ->
                    if (canMakeLists) PageAdd("New list", { showNewList = true }, roomy)
                }
                PullToRefreshBox(
                    isRefreshing = refreshing,
                    onRefresh = {
                        scope.launch {
                            refreshing = true
                            try {
                                model.sync()
                                loadLists()
                            } finally {
                                refreshing = false
                            }
                        }
                    },
                    modifier = Modifier.weight(1f),
                ) {
                    ListsIndexContent(
                        lists = lists,
                        state = state,
                        selectedId = chosen,
                        scroll = indexScroll,
                        onSelect = { selectedListId = it.id },
                        compactPane = isTwoPane,
                        previews = if (isTwoPane) emptyMap() else previews,
                    )
                }
            }
        }
        val detail: @Composable (String) -> Unit = { id ->
            detailState.SaveableStateProvider(id) {
                ListDetailScreen(
                    model = model,
                    listId = id,
                    showBackButton = !isTwoPane,
                    onBack = { selectedListId = null },
                    onListDeleted = {
                        detailState.removeState(id)
                        if (!isTwoPane) selectedListId = null
                        scope.launch { loadLists() }
                    },
                )
            }
        }

        val pushed = selectedListId
        if (isTwoPane) {
            val activeId = pushed?.takeIf { id -> lists.any { it.id == id } } ?: lists.firstOrNull()?.id
            LaunchedEffect(activeId, pushed) {
                if (activeId != null && pushed != activeId) selectedListId = activeId
            }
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
                            Box(Modifier.weight(1f)) { index(activeId) }
                            VerticalDivider(color = Palette.Line)
                        }
                    }
                },
                detailPane = {
                    AnimatedPane {
                        Box(Modifier.fillMaxSize().background(Palette.White), contentAlignment = Alignment.Center) {
                            if (activeId != null) {
                                val reduce = org.homefellow.app.design.rememberReduceMotion()
                                androidx.compose.animation.AnimatedContent(
                                    targetState = activeId,
                                    transitionSpec = { org.homefellow.app.design.Transitions.fadeThrough(reduce) },
                                    label = "listDetail",
                                ) { shownId -> detail(shownId) }
                            } else if (listsLoaded) {
                                Text("Choose a list", style = Look.body.copy(color = Palette.Ink2))
                            }
                        }
                    }
                },
            )
        } else if (pushed != null) {
            BackHandler { selectedListId = null }
            detail(pushed)
        } else {
            index(null)
        }
    }

    if (showNewList && canMakeLists) {
        NewListSheet(
            model = model,
            onDismiss = { showNewList = false },
            onCreated = { newId ->
                showNewList = false
                scope.launch {
                    loadLists()
                    if (newId != null) {
                        selectedListId = newId
                    }
                }
            },
        )
    }
}

@Composable
private fun ListsIndexContent(
    lists: List<ListSummary>,
    state: HomeState,
    selectedId: String?,
    scroll: androidx.compose.foundation.lazy.LazyListState,
    onSelect: (ListSummary) -> Unit,
    compactPane: Boolean,
    previews: Map<String, List<String>> = emptyMap(),
) {
    LazyColumn(
        state = scroll,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        items(lists.size, key = { lists[it].id }) { i ->
            val summary = lists[i]
            ReadableColumn(horizontalPadding = 12.dp) {
                UnifiedListRow(
                    summary = summary,
                    state = state,
                    pushes = !compactPane,
                    selected = summary.id == selectedId,
                    onClick = { onSelect(summary) },
                    preview = previews[summary.id].orEmpty(),
                )
            }
        }
        scrollFoot()
    }
}

@Composable
private fun UnifiedListRow(
    summary: ListSummary,
    state: HomeState,
    pushes: Boolean,
    selected: Boolean,
    onClick: () -> Unit,
    /** The first things to get, under the name (a phone, aphone-017). */
    preview: List<String> = emptyList(),
) {
    val avatarBorder = Palette.White

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .indexRow(selected)
            .clickable(onClick = onClick)
            .heightIn(min = 62.dp)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        ListIconTile(
            icon = summary.icon,
            groceries = summary.groceries,
            warmAccent = false,
            selected = selected,
            size = 40.dp,
        )

        Column(Modifier.weight(1f)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                Text(
                    text = summary.name,
                    style = Look.item,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (summary.isPrivate) {
                    Icon(
                        imageVector = Icons.Filled.Lock,
                        contentDescription = "Private",
                        tint = Palette.Ink2,
                        modifier = Modifier.size(14.dp),
                    )
                }
            }
            Spacer(Modifier.height(1.dp))
            if (pushes || summary.toGet == 0) {
                Text(ListsWords.toGet(summary.toGet), style = Look.body, color = Palette.Ink2)
            }
            if (preview.isNotEmpty()) {
                // The first of what's to get, as one quiet line under the count that ends at a whole thing, at the
                // count's own leading (android-phone-r3n001).
                androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth()) {
                    val style = Look.body.copy(color = Palette.Ink2)
                    val measurer = androidx.compose.ui.text.rememberTextMeasurer()
                    val max = constraints.maxWidth
                    val line = remember(preview, max, style) {
                        ListsWords.previewFitting(preview, max) { measurer.measure(it, style, maxLines = 1, softWrap = false).size.width }
                    }
                    Text(text = line, style = style, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }

        if (summary.toGet > 0 && !pushes) CountChip(summary.toGet, lit = selected)

        // Overlapping avatars of who added open items (up to 3)
        // Who else added what's open, never you (T35).
        val adders = summary.addedBy.filter { it != state.thisPersonId }.mapNotNull { state.person(it) }.take(3)
        if (adders.isNotEmpty() && androidx.compose.ui.platform.LocalDensity.current.fontScale < 1.35f) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                adders.forEachIndexed { idx, person ->
                    Box(
                        modifier = Modifier
                            .offset(x = (-6 * idx).dp)
                            .border(1.5.dp, avatarBorder, CircleShape),
                    ) {
                        PersonAvatar(person = person, size = 24.dp)
                    }
                }
            }
        }

        if (pushes) {
            Icon(
                imageVector = Icons.Filled.ChevronRight,
                contentDescription = null,
                tint = Palette.Ink3,
                modifier = Modifier.size(20.dp),
            )
        }
    }
}
