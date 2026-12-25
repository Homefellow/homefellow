package org.homefellow.app.family

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.AnchoredDraggableState
import androidx.compose.foundation.gestures.DraggableAnchors
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.anchoredDraggable
import androidx.compose.foundation.gestures.animateTo
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Mic
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.StopCircle
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.LockOpen
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.Tablet
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.design.CardHeading
import org.homefellow.app.design.ConfirmAlertDialog
import org.homefellow.app.design.CountChip
import org.homefellow.app.design.Hairline
import org.homefellow.app.design.Look
import org.homefellow.app.design.Motion
import org.homefellow.app.design.PageHeading
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.Space
import org.homefellow.app.design.rememberReduceMotion
import org.homefellow.app.design.scrollFoot
import org.homefellow.app.screen.Listening
import org.homefellow.app.screen.rememberMicrophone

/**
 * Full shared list detail screen: quick-add (typing + on-device dictation), "Often" chips,
 * open items with strike-hold ticking & edit/remove, collapsible ticked items with "Clear ticked",
 * and list editing / private toggle / deletion for grown-ups.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ListDetailScreen(
    model: HomeModel,
    listId: String,
    showBackButton: Boolean,
    onBack: () -> Unit,
    onListDeleted: () -> Unit = onBack,
) {
    val state by model.state.collectAsState()
    val kept = model.presentation.lists
    val context = LocalContext.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()

    val canChange = !state.cannotChange
    val grownUp = canChange && !state.isChild && !state.shared && !state.familyScreen
    val reduceMotion = rememberReduceMotion()

    // The list as last read, at once (atab-m03), while it's read afresh.
    var list by remember(listId) { mutableStateOf(kept.views[listId]) }
    var gone by remember(listId) { mutableStateOf(false) }
    var refreshing by remember(listId) { mutableStateOf(false) }
    val draft = model.drafts.list(listId)
    var typed by draft::text
    var showTicked by rememberSaveable(listId) { mutableStateOf(false) }
    var openActions by remember(listId) { mutableStateOf<AnchoredDraggableState<Boolean>?>(null) }
    fun reveal(actions: AnchoredDraggableState<Boolean>?) {
        val previous = openActions
        if (previous === actions) return
        openActions = actions
        if (previous != null) scope.launch { previous.animateTo(false) }
    }

    var strikingIds by remember(listId) { mutableStateOf(emptySet<String>()) }
    var busyItemIds by remember(listId) { mutableStateOf(emptySet<String>()) }
    var failure by remember(listId) { mutableStateOf<String?>(null) }

    // Menus & sheets
    var menuExpanded by remember(listId) { mutableStateOf(false) }
    var editingList by remember(listId) { mutableStateOf(false) }
    var confirmDeleteList by remember(listId) { mutableStateOf(false) }
    var editingItem by remember(listId) { mutableStateOf<ListItem?>(null) }

    // On-device dictation state
    val speechAvailable = remember(context) { Listening.available(context) }
    var listening by remember(listId) { mutableStateOf<Listening?>(null) }
    var listeningLine by remember(listId) { mutableStateOf(ListsWords.LISTENING) }
    var speechError by remember(listId) { mutableStateOf<String?>(null) }
    // Everyone at home, for the recognizer to listen out for ("Biscuit's food", "Ivy's floaties").
    var everyoneNames by remember { mutableStateOf(emptyList<String>()) }
    LaunchedEffect(state.coreRevision) { everyoneNames = ListsActions.loadEveryoneNames(model) }

    fun stopListening() {
        listening?.stop()
        listening = null
    }

    DisposableEffect(listId) {
        onDispose { stopListening() }
    }

    suspend fun load() {
        try {
            list = ListsActions.loadList(model, listId).also { kept.views[listId] = it }
            gone = false
        } catch (e: CoreRefusal) {
            if (ListsActions.isDeletedListRefusal(e)) {
                stopListening()
                if (list != null) {
                    onListDeleted()
                } else {
                    gone = true
                }
            }
            // Any other refusal to read keeps the list last shown and says nothing, as the iPhone.
        } catch (_: Exception) {
            // Keep last known view on transient read errors.
        }
    }

    LaunchedEffect(listId, state.coreRevision) {
        load()
    }

    suspend fun addItems(texts: List<String>) {
        if (!canChange || texts.isEmpty()) return
        try {
            val result = ListsActions.addItems(model, listId, texts)
            failure = null
            if (result.entry != null) haptics.performHapticFeedback(HapticFeedbackType.Confirm)
            load()
        } catch (e: CoreRefusal) {
            failure = e.friendlyMessage()
        } catch (_: Exception) {
            failure = "Couldn't add to this list."
        }
    }

    fun startListeningNow() {
        if (!canChange) return
        speechError = null
        // The recognizer takes a moment to get ready: say so until it is (the iPhone's preparing line).
        listeningLine = ListsWords.PREPARING
        var ready = false
        val session = Listening.start(
            context = context,
            vocabulary = everyoneNames,
            onHeard = { phrase ->
                ready = true
                listeningLine = ListsWords.heard(phrase)
                scope.launch { addItems(listOf(phrase)) }
            },
            onPartial = { partial ->
                if (partial.isNotBlank()) {
                    ready = true
                    listeningLine = "“$partial”"
                }
            },
            onActivity = {
                if (!ready) {
                    ready = true
                    listeningLine = ListsWords.LISTENING
                }
            },
            onProblem = { problem ->
                listening = null
                // After a quiet spell listening just ends, as the iPhone's; anything else says it couldn't listen.
                speechError = ListsWords.micProblem(problem)
            },
        )
        if (session == null) speechError = ListsWords.MIC_COULD_NOT_START
        listening = session
    }

    val requestMic = rememberMicrophone(
        owner = listId to state.accessRevision,
        stop = ::stopListening,
        denied = { speechError = ListsWords.MIC_FAILED },
        listen = ::startListeningNow,
    )

    fun toggleListening() {
        if (listening != null) {
            stopListening()
            return
        }
        if (!speechAvailable) {
            speechError = ListsWords.MIC_COULD_NOT_START
            return
        }
        requestMic()
    }

    fun submitTyped() {
        if (!canChange) return
        model.submitItem(listId)
    }

    fun tickItem(item: ListItem) {
        if (!canChange) return
        if (item.id in strikingIds || item.id in busyItemIds) return
        val ticking = !item.ticked
        scope.launch {
            busyItemIds = busyItemIds + item.id
            if (ticking) {
                strikingIds = strikingIds + item.id
            }
            try {
                ListsActions.tickItem(model, item.id, ticked = ticking)
                haptics.performHapticFeedback(if (ticking) HapticFeedbackType.Confirm else HapticFeedbackType.SegmentTick)
                failure = null
                load()
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            } catch (_: Exception) {
                failure = "Couldn't update that item."
            } finally {
                strikingIds = strikingIds - item.id
                busyItemIds = busyItemIds - item.id
            }
        }
    }

    fun removeItem(item: ListItem) {
        if (!grownUp || item.id in busyItemIds) return
        scope.launch {
            busyItemIds = busyItemIds + item.id
            try {
                val outcome = ListsActions.removeItem(model, item.id)
                failure = null
                load()
                ListsActions.showUndoOrToast(
                    model = model,
                    isChild = state.isChild,
                    message = ListsWords.note("Removed", item.text),
                    entry = outcome.entry,
                    onAfterUndo = { load() },
                )
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            } finally {
                busyItemIds = busyItemIds - item.id
            }
        }
    }

    fun clearTicked() {
        val current = list ?: return
        if (!grownUp || current.ticked.isEmpty()) return
        scope.launch {
            try {
                val outcome = ListsActions.clearTicked(model, current.id)
                failure = null
                load()
                ListsActions.showUndoOrToast(
                    model = model,
                    isChild = state.isChild,
                    message = "Cleared ticked items",
                    entry = outcome.entry,
                    onAfterUndo = { load() },
                )
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            }
        }
    }

    // Share sends the list's name and each thing to get (iOS `ListWide.shareText`); in the bar or in More.
    val shareContext = androidx.compose.ui.platform.LocalContext.current
    // Beside the expanded rail the list's pane has room and Share stands in the bar; upright, where the pane is half
    // the width, it goes in More so the list's name keeps its whole line. A phone's list has no Share.
    val shareRoomy = org.homefellow.app.app.LocalWindowTier.current.railExpanded
    val shareInMenu = !showBackButton && !shareRoomy
    fun shareList(current: FamilyListView) {
        val send = android.content.Intent(android.content.Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(android.content.Intent.EXTRA_TEXT, ListsWords.shareText(current))
        }
        runCatching { shareContext.startActivity(android.content.Intent.createChooser(send, null)) }
    }

    val rule = Palette.personColor("brown").copy(alpha = 0.22f)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Palette.White)
            .statusBarsPadding(),
    ) {
        // The list's actions (a grown-up's ••• menu), the same on a phone's page and a tablet's pane.
        val actionsMenu: @Composable () -> Unit = {
            if (grownUp && list?.made == true && !gone) {
                Box {
                    IconButton(onClick = { menuExpanded = true }) {
                        Icon(Icons.Filled.MoreVert, contentDescription = "List options", tint = Palette.Ink)
                    }
                    val current = list
                    DropdownMenu(
                        expanded = menuExpanded,
                        onDismissRequest = { menuExpanded = false },
                        containerColor = Palette.Sheet,
                        // A step in from the screen's edge (anc-n02).
                        offset = androidx.compose.ui.unit.DpOffset((-8).dp, 0.dp),
                    ) {
                        if (shareInMenu && current != null) {
                            DropdownMenuItem(
                                text = { Text("Share", style = Look.body) },
                                leadingIcon = { Icon(Icons.Outlined.Share, contentDescription = null, tint = Palette.Ink) },
                                onClick = {
                                    menuExpanded = false
                                    shareList(current)
                                },
                            )
                        }
                        DropdownMenuItem(
                            text = { Text("Clear ticked off", style = Look.body) },
                            leadingIcon = { Icon(Icons.Outlined.CheckCircle, contentDescription = null, tint = Palette.Ink) },
                            enabled = current?.ticked?.isNotEmpty() == true,
                            onClick = {
                                menuExpanded = false
                                clearTicked()
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Edit list", style = Look.body) },
                            leadingIcon = { Icon(Icons.Outlined.Edit, contentDescription = null, tint = Palette.Ink) },
                            onClick = {
                                menuExpanded = false
                                editingList = true
                            },
                        )
                        if (current != null && !current.groceries) {
                            val priv = current.isPrivate
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        if (priv) "Show on family screens" else "Keep off family screens",
                                        style = Look.body,
                                    )
                                },
                                leadingIcon = {
                                    Icon(
                                        if (priv) Icons.Outlined.LockOpen else Icons.Outlined.Lock,
                                        contentDescription = null,
                                        tint = Palette.Ink,
                                    )
                                },
                                onClick = {
                                    menuExpanded = false
                                    scope.launch {
                                        try {
                                            ListsActions.setPrivate(model, current.id, !priv)
                                            load()
                                        } catch (e: CoreRefusal) {
                                            failure = e.friendlyMessage()
                                        }
                                    }
                                },
                            )
                            DropdownMenuItem(
                                text = { Text("Delete list", style = Look.body.copy(color = Palette.Error)) },
                                leadingIcon = { Icon(Icons.Outlined.Delete, contentDescription = null, tint = Palette.Error) },
                                onClick = {
                                    menuExpanded = false
                                    confirmDeleteList = true
                                },
                            )
                        }
                    }
                }
            }
        }
        PageHeading(
            title = list?.name.orEmpty(),
            subtitle = list?.let { ListsWords.toGet(it.toGet.size) + if (it.isPrivate) " · Private" else "" },
            onBack = if (showBackButton) ({ stopListening(); onBack() }) else null,
        ) {
            if (!showBackButton) {
                if (shareRoomy || !(grownUp && list?.made == true && !gone)) {
                    list?.takeIf { !gone }?.let { current ->
                        IconButton(onClick = { shareList(current) }) {
                            Icon(Icons.Filled.Share, contentDescription = "Share", tint = Palette.Ink)
                        }
                    }
                }
            }
            actionsMenu()
        }
        Hairline()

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
                val footLimit = minOf(maxHeight * 0.36f, 220.dp)
                Column(Modifier.fillMaxSize()) {
                    // Only a newly opened list starts at the add field. Coming back from another tab
                    // restores the visible row and its offset, even if the items arrive after the field.
                    val rowsState = androidx.compose.runtime.key(listId) {
                        androidx.compose.foundation.lazy.rememberLazyListState()
                    }
                    var positioned by rememberSaveable(listId) { mutableStateOf(false) }
                    val loaded = list != null
                    LaunchedEffect(listId, loaded) {
                        if (loaded && !positioned) {
                            rowsState.scrollToItem(0)
                            positioned = true
                        }
                    }
                    LazyColumn(
                        state = rowsState,
                        modifier = Modifier.weight(1f).fillMaxWidth().drawBehind {
                            val end = rowsState.layoutInfo.visibleItemsInfo.lastOrNull { it.key == "lines" } ?: return@drawBehind
                            val pitch = 52.dp.toPx()
                            val inset = Space.margin.toPx() + ((size.width - 720.dp.toPx()) / 2f).coerceAtLeast(0f)
                            var y = end.offset + rowsState.layoutInfo.beforeContentPadding + pitch
                            while (y < size.height) {
                                drawLine(rule, androidx.compose.ui.geometry.Offset(inset, y),
                                    androidx.compose.ui.geometry.Offset(size.width - inset, y), 1.dp.toPx())
                                y += pitch
                            }
                        },
                        contentPadding = PaddingValues(top = 12.dp, bottom = org.homefellow.app.design.Space.xs),
                    ) {
                        if (gone) {
                            item(key = "gone") {
                                ReadableColumn {
                                    PlainLine(ListsWords.DELETED)
                                }
                            }
                        } else {
                            val current = list
                            if (current != null) {
                                // Quick-add input + dictation bar
                                if (canChange) {
                                    item(key = "add_bar") {
                                        ReadableColumn {
                                            QuickAddBar(
                                                listName = current.name,
                                                typed = typed,
                                                onTypedChange = { typed = it },
                                                onSubmit = ::submitTyped,
                                                showMic = speechAvailable,
                                                isListening = listening != null,
                                                onMicClick = ::toggleListening,
                                            )
                                            draft.unsent.forEach { pending ->
                                                Row {
                                                    androidx.compose.material3.TextButton(onClick = {
                                                        model.submitItem(listId, pending)
                                                    }) { Text("Retry “${pending.text}”") }
                                                    androidx.compose.material3.TextButton(onClick = {
                                                        draft.unsent.remove(pending)
                                                    }) { Text("Discard") }
                                                }
                                            }
                                            if (listening != null) {
                                                Spacer(Modifier.height(8.dp))
                                                Surface(
                                                    shape = RoundedCornerShape(14.dp),
                                                    color = Palette.Sheet,
                                                    border = BorderStroke(1.dp, Palette.Line),
                                                    modifier = Modifier.fillMaxWidth(),
                                                ) {
                                                    Row(
                                                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                                                        verticalAlignment = Alignment.CenterVertically,
                                                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                                                    ) {
                                                        Icon(
                                                            imageVector = Icons.Filled.Mic,
                                                            contentDescription = null,
                                                            tint = Palette.Accent,
                                                            modifier = Modifier.size(18.dp),
                                                        )
                                                        Text(
                                                            text = listeningLine,
                                                            style = Look.body.copy(color = Palette.Ink),
                                                            modifier = Modifier.weight(1f),
                                                        )
                                                    }
                                                }
                                            }
                                            speechError?.let { err ->
                                                Spacer(Modifier.height(6.dp))
                                                Text(err, style = Look.small.copy(color = Palette.Error))
                                            }
                                            Spacer(Modifier.height(12.dp))
                                        }
                                    }

                                    // "Often" quick-add chips
                                    val suggestions = current.suggestions
                                    if (suggestions.isNotEmpty()) {
                                        item(key = "often_chips") {
                                            ReadableColumn {
                                                // One sideways row of a fixed height: a chip coming or going never re-wraps
                                                // the row and moves the list under it (aphone-m06).
                                                OftenChips(suggestions) { chip -> scope.launch { addItems(listOf(chip)) } }
                                            }
                                        }
                                    }
                                }

                                failure?.let { msg ->
                                    item(key = "failure") {
                                        ReadableColumn {
                                            Text(
                                                text = msg,
                                                style = Look.body.copy(color = Palette.Error),
                                                modifier = Modifier.padding(bottom = 10.dp),
                                            )
                                        }
                                    }
                                }

                                item(key = "to_get") {
                                    ReadableColumn {
                                        Row(verticalAlignment = Alignment.CenterVertically) {
                                            CardHeading("To get", current.toGet.size, Modifier.weight(1f))
                                            if (grownUp && current.toGet.isNotEmpty() && LocalDensity.current.fontScale <= 1.15f) {
                                                Text("Swipe for options", style = Look.small, color = Palette.Ink2,
                                                    modifier = Modifier.padding(end = 10.dp))
                                            }
                                        }
                                        HorizontalDivider(color = rule)
                                    }
                                }
                                if (current.toGet.isEmpty()) {
                                    item(key = "empty_open") {
                                        ReadableColumn {
                                            PlainLine(ListsWords.NOTHING_TO_GET)
                                        }
                                    }
                                } else {
                                    itemsIndexed(current.toGet, key = { _, item -> "open-${item.id}" }) { _, item ->
                                        ReadableColumn(
                                            modifier = Modifier.animateItem(
                                                fadeInSpec = Motion.or(Motion.rowFades(), reduceMotion),
                                                placementSpec = if (reduceMotion) null else Motion.rowRoom(),
                                                fadeOutSpec = Motion.or(Motion.doneClose(), reduceMotion),
                                            ),
                                        ) {
                                            ListItemGroupedRow(
                                                item = item,
                                                state = state,
                                                striking = item.id in strikingIds,
                                                canChange = canChange,
                                                grownUp = grownUp,
                                                onReveal = ::reveal, onTick = { tickItem(item) },
                                                onEdit = { editingItem = item },
                                                onRemove = { removeItem(item) },
                                            )
                                            HorizontalDivider(color = rule)
                                        }
                                    }
                                }
                                // An end marker for the rules painted in the unused part of the viewport.
                                item(key = "lines") { Spacer(Modifier.height(1.dp)) }
                            }
                        }
                        scrollFoot()
                    }
                    val current = list
                    if (!gone && current != null && current.ticked.isNotEmpty()) {
                        // Let checked items scroll separately, leaving the entry field and open list usable.
                        Column(Modifier.fillMaxWidth().background(Palette.Cream)) {
                            Hairline()
                            ReadableColumn {
                                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                                    Row(
                                        modifier = Modifier.weight(1f).heightIn(min = 48.dp)
                                            .clickable { showTicked = !showTicked },
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(Space.xs),
                                    ) {
                                        Text("Ticked off", style = Look.heading, modifier = Modifier.weight(1f, false).semantics { heading() })
                                        CountChip(current.ticked.size)
                                        Icon(
                                            Icons.Filled.ExpandMore,
                                            if (showTicked) "Hide ticked" else "Show ticked",
                                            Modifier.rotate(if (showTicked) 0f else -90f), tint = Palette.Ink2,
                                        )
                                    }
                                    if (grownUp && current.made) {
                                        androidx.compose.material3.TextButton(onClick = { clearTicked() }) {
                                            Text("Clear", style = Look.heading)
                                        }
                                    }
                                }
                                if (showTicked) LazyColumn(Modifier.fillMaxWidth().heightIn(max = footLimit)) {
                                    items(current.ticked.size, key = { current.ticked[it].id }) { i ->
                                        val item = current.ticked[i]
                                        ListItemGroupedRow(
                                            item = item, state = state, striking = false,
                                            canChange = canChange, grownUp = grownUp,
                                            onReveal = ::reveal, onTick = { tickItem(item) }, onEdit = { editingItem = item },
                                            onRemove = { removeItem(item) },
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Edit list sheet (grown-ups)
    val currentList = list
    if (editingList && currentList != null && grownUp) {
        EditListSheet(
            model = model,
            list = currentList,
            onDismiss = { editingList = false },
            onSaved = {
                editingList = false
                scope.launch { load() }
            },
        )
    }

    // Delete list confirmation from overflow menu
    if (confirmDeleteList && currentList != null && grownUp) {
        ConfirmAlertDialog(
            title = "Delete ${currentList.name}?",
            message = "Everything on it goes too.",
            // The button names the list, as the iPhone's ("Delete Costco").
            confirmLabel = ListsWords.deleteButton(currentList.name),
            destructive = true,
            onDismiss = { confirmDeleteList = false },
            onConfirm = {
                confirmDeleteList = false
                scope.launch {
                    try {
                        val outcome = ListsActions.removeList(model, currentList.id)
                        stopListening()
                        onListDeleted()
                        ListsActions.showUndoOrToast(
                            model = model,
                            isChild = state.isChild,
                            message = "Deleted ${currentList.name}.",
                            entry = outcome.entry,
                        )
                    } catch (e: CoreRefusal) {
                        failure = e.friendlyMessage()
                    }
                }
            },
        )
    }

    // Edit individual list item dialog (grown-ups)
    editingItem?.let { item ->
        if (grownUp) {
            EditListItemDialog(
                item = item,
                onDismiss = { editingItem = null },
                onSave = { newText ->
                    editingItem = null
                    if (newText != item.text) {
                        scope.launch {
                            try {
                                ListsActions.editItem(model, item.id, newText)
                                failure = null
                                load()
                            } catch (e: CoreRefusal) {
                                failure = e.friendlyMessage()
                            }
                        }
                    }
                },
            )
        }
    }
}

@Composable
internal fun QuickAddBar(
    listName: String,
    typed: String,
    onTypedChange: (String) -> Unit,
    onSubmit: () -> Unit,
    showMic: Boolean,
    isListening: Boolean,
    onMicClick: () -> Unit,
) {
    Surface(
        shape = RoundedCornerShape(12.dp),
        color = Palette.Cream.copy(alpha = 0.55f),
        border = BorderStroke(1.dp, if (isListening) Palette.Accent else Palette.Line),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 54.dp)
                .padding(start = 14.dp, end = 8.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Icon(
                imageVector = Icons.Filled.Add,
                contentDescription = null,
                tint = Palette.Ink2,
                modifier = Modifier.size(20.dp),
            )
            BasicTextField(
                value = typed,
                onValueChange = onTypedChange,
                textStyle = Look.item,
                cursorBrush = SolidColor(Palette.Accent),
                singleLine = true,
                keyboardOptions = KeyboardOptions(
                    capitalization = KeyboardCapitalization.Sentences,
                    imeAction = ImeAction.Done,
                ),
                keyboardActions = KeyboardActions(onDone = { onSubmit() }),
                modifier = Modifier.weight(1f).semantics { contentDescription = "Add to $listName" },
                decorationBox = { field ->
                    Box(Modifier.fillMaxWidth().heightIn(min = 48.dp), contentAlignment = Alignment.CenterStart) {
                        if (typed.isEmpty()) {
                            Text("Add to $listName", style = Look.item.copy(color = Palette.Ink3),
                                maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        field()
                    }
                },
            )
            if (typed.trim().isNotEmpty()) {
                Surface(
                    onClick = onSubmit,
                    shape = RoundedCornerShape(50),
                    color = Palette.Accent,
                ) {
                    Text(
                        text = "Add",
                        style = Look.onest(13.sp, FontWeight.SemiBold, Palette.OnAccent),
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 7.dp),
                    )
                }
            }
            if (showMic) {
                IconButton(onClick = onMicClick) {
                    Icon(
                        imageVector = if (isListening) Icons.Filled.StopCircle else Icons.Filled.Mic,
                        contentDescription = if (isListening) "Stop listening" else "Say it",
                        tint = if (isListening) Palette.Error else Palette.Accent,
                    )
                }
            }
        }
    }
}

@Composable
private fun ListItemGroupedRow(
    item: ListItem,
    state: HomeState,
    striking: Boolean,
    canChange: Boolean,
    grownUp: Boolean,
    onReveal: (AnchoredDraggableState<Boolean>?) -> Unit,
    onTick: () -> Unit,
    onEdit: () -> Unit,
    onRemove: () -> Unit,
) {
    val distance = with(LocalDensity.current) { 128.dp.toPx() }
    val swipe = remember(item.id, grownUp, distance) {
        AnchoredDraggableState(initialValue = false, anchors = DraggableAnchors {
            false at 0f
            true at -distance
        })
    }
    fun closeActions() { onReveal(null) }
    val bg = if (item.ticked) Palette.Cream else Palette.White

    val rowContent: @Composable () -> Unit = {
        var menuOpen by remember(item.id) { mutableStateOf(false) }
        val adderPerson = item.added?.person?.let { state.person(it) }
        val addedWords = ListsWords.addedBy(
            adder = item.added,
            personName = adderPerson?.name,
            today = state.today(),
            zone = state.timeZone,
        )
        val visualTicked = item.ticked || striking
        // A ticked item: an ink check and its words struck in ink 2, never the whole row dimmed to slate (T30).
        val rowAlpha = if (striking && !item.ticked) 0.5f else 1f

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(bg)
                .semantics(mergeDescendants = true) {
                    if (canChange) toggleableState = ToggleableState(visualTicked)
                    if (grownUp) customActions = listOf(
                        CustomAccessibilityAction("Edit") { onEdit(); true },
                        CustomAccessibilityAction("Remove") { onRemove(); true },
                    )
                }
                .combinedClickable(
                    enabled = canChange || addedWords != null,
                    role = if (canChange) Role.Checkbox else Role.Button,
                    onClick = {
                        when {
                            swipe.requireOffset() != 0f -> closeActions()
                            canChange -> { closeActions(); onTick() }
                            else -> menuOpen = true
                        }
                    },
                    onLongClickLabel = "Item details",
                    onLongClick = if (grownUp || addedWords != null) ({
                        closeActions()
                        menuOpen = true
                    }) else null,
                )
                .alpha(rowAlpha)
                .heightIn(min = 52.dp)
                .padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (canChange) {
                Box(
                    modifier = Modifier.size(48.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Box(
                        modifier = Modifier
                            .size(24.dp)
                            .clip(CircleShape)
                            .background(if (visualTicked) Palette.Ink else Color.Transparent)
                            .border(1.5.dp, Palette.Ink, CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (visualTicked) {
                            Icon(
                                imageVector = Icons.Filled.Check,
                                contentDescription = null,
                                tint = Palette.OnAccent,
                                modifier = Modifier.size(15.dp),
                            )
                        }
                    }
                }
            } else {
                Spacer(Modifier.width(6.dp))
            }

            Box(
                modifier = Modifier
                    .weight(1f)
                    .padding(vertical = 8.dp, horizontal = 4.dp),
            ) {
                Text(
                    text = item.text,
                    style = Look.item.copy(
                        color = if (visualTicked) Palette.Ink2 else Palette.Ink,
                        textDecoration = if (visualTicked) TextDecoration.LineThrough else TextDecoration.None,
                    ),
                )
                DropdownMenu(
                    expanded = menuOpen,
                    onDismissRequest = { menuOpen = false },
                    containerColor = Palette.Sheet,
                ) {
                    if (addedWords != null) {
                        DropdownMenuItem(
                            text = { Text(addedWords, style = Look.small) },
                            onClick = { menuOpen = false },
                            enabled = false,
                        )
                    }
                    if (grownUp) {
                        DropdownMenuItem(
                            text = { Text("Edit", style = Look.body) },
                            leadingIcon = { Icon(Icons.Outlined.Edit, contentDescription = null, tint = Palette.Ink) },
                            onClick = {
                                menuOpen = false
                                onEdit()
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Remove", style = Look.body.copy(color = Palette.Error)) },
                            leadingIcon = { Icon(Icons.Outlined.Delete, contentDescription = null, tint = Palette.Error) },
                            onClick = {
                                menuOpen = false
                                onRemove()
                            },
                        )
                    }
                }
            }

            // Who added it badge
            item.added?.let { a ->
                if (a.screen != null) {
                    Box(
                        modifier = Modifier
                            .size(24.dp)
                            .clip(CircleShape)
                            .background(Palette.Cream),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Tablet,
                            contentDescription = "Added on ${a.screen}",
                            tint = Palette.Ink2,
                            modifier = Modifier.size(14.dp),
                        )
                    }
                } else if (adderPerson != null && adderPerson.id != state.thisPersonId) {
                    // Who added it, only when it wasn't you (T35): your own face on every row is noise.
                    PersonAvatar(person = adderPerson, size = 24.dp)
                }
            }
            Spacer(Modifier.width(4.dp))
        }
    }

    if (grownUp) {
        // Keep one action pane open across both sections. A full drag never deletes an item.
        val revealing by remember(swipe) { derivedStateOf { swipe.requireOffset() < 0f } }
        BackHandler(enabled = swipe.settledValue) { closeActions() }
        LaunchedEffect(swipe) {
            snapshotFlow { swipe.targetValue }.collect { if (it) onReveal(swipe) }
        }
        Box(
            Modifier.fillMaxWidth().clipToBounds().anchoredDraggable(swipe, Orientation.Horizontal),
            contentAlignment = Alignment.CenterEnd,
        ) {
            rowContent()
            if (revealing) {
                Row(
                    Modifier.matchParentSize().offset { IntOffset((distance + swipe.requireOffset()).roundToInt(), 0) },
                    horizontalArrangement = Arrangement.End,
                ) {
                    IconButton(
                        onClick = { closeActions(); onEdit() },
                        modifier = Modifier.width(64.dp).fillMaxHeight().background(Palette.FixedInk),
                    ) { Icon(Icons.Outlined.Edit, "Edit", tint = Color.White) }
                    IconButton(
                        onClick = { closeActions(); onRemove() },
                        modifier = Modifier.width(64.dp).fillMaxHeight().background(Color(0xFFAD3029)),
                    ) { Icon(Icons.Outlined.Delete, "Remove", tint = Color.White) }
                }
            }
        }
    } else {
        rowContent()
    }
}

/** The list's regulars as chips, with no heading over them; a tap adds one. */
@Composable
private fun OftenChips(chips: List<String>, onAdd: (String) -> Unit) {
    org.homefellow.app.design.SidewaysChips(modifier = Modifier.padding(bottom = 14.dp)) {
        chips.forEach { chip ->
            Surface(
                onClick = { onAdd(chip) },
                shape = RoundedCornerShape(50),
                color = Palette.White,
                border = BorderStroke(1.dp, Palette.Line),
            ) {
                Row(
                    modifier = Modifier
                        .heightIn(min = 48.dp)
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(
                        imageVector = Icons.Filled.Add,
                        contentDescription = null,
                        tint = Palette.Accent,
                        modifier = Modifier.size(16.dp),
                    )
                    Text(chip, style = Look.body)
                }
            }
        }
    }
}

/** Rounded icon tile shared between the Lists overview and List detail header. */
@Composable
fun ListIconTile(
    icon: String?,
    groceries: Boolean,
    warmAccent: Boolean = false,
    selected: Boolean = false,
    size: androidx.compose.ui.unit.Dp = 40.dp,
) {
    // A row's icon is the pale disc with an ink glyph, as Home's, the Add sheet's and Chores' (android-phone-r3n009);
    // solid ink only for a chosen one.
    val bg = when {
        selected -> Palette.Accent
        warmAccent -> Palette.Line
        else -> Palette.IconDisc
    }
    val tint = when {
        selected -> Palette.OnAccent
        else -> Palette.Ink
    }
    Box(
        modifier = Modifier
            .size(size)
            // One row-icon shape across the app (T15): a disc, as Home's and the Add sheet's.
            .clip(CircleShape)
            .background(bg),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = ListIcons.vector(icon, groceries),
            contentDescription = ListIcons.label(icon),
            tint = tint,
            modifier = Modifier.size(size * 0.54f),
        )
    }
}

/** One plain line in a white row, as the iPhone's empty line ("Nothing to get.", "This list was deleted."). */
@Composable
private fun PlainLine(text: String) {
    Surface(
        shape = RoundedCornerShape(24.dp),
        color = Palette.White,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(
            text = text,
            style = Look.body.copy(color = Palette.Ink2),
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 14.dp),
        )
    }
}
