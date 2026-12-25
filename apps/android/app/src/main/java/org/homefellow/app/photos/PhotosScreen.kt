package org.homefellow.app.photos

import org.homefellow.app.design.AppCard
import org.homefellow.app.design.PageHeading
import org.homefellow.app.design.PageAdd
import org.homefellow.app.design.PageLayout
import org.homefellow.app.design.indexRow
import org.homefellow.app.design.scrollFoot
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.PhotoLibrary
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.VerticalDivider
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.contacts.ChoiceField
import org.homefellow.app.contacts.ContactsTextField
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.Household
import org.homefellow.app.design.EmptyLine
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.SectionHeading
import org.homefellow.app.family.ListsActions
import org.homefellow.app.screen.Pictures

/** The Home tab's way into Photos. */
@Composable
fun PhotosRow(onClick: () -> Unit) {
    AppCard(onClick = onClick, contentPadding = PaddingValues(0.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 54.dp)
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Icon(Icons.Outlined.PhotoLibrary, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(22.dp))
            Text(PhotosWords.TITLE, style = Look.item, modifier = Modifier.weight(1f))
            Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(20.dp))
        }
    }
}

/** What the collection editor is open for. */
internal sealed interface CollectionEditorTarget {
    data class New(val kind: PhotoCollectionKind) : CollectionEditorTarget
    data class Existing(val collection: PhotoCollection) : CollectionEditorTarget
}

/**
 * Photos, pushed inside the Home tab (its bar or rail still showing): the family's shared photo picks by kind (Holiday
 * cards, Collections, Frames), the home library's row under them when there's a home hub, and a collection's photos
 * (PhotoCollectionScreen.kt). On a tablet the collections and the open collection sit side by side, as on an iPad. A
 * grown-up makes, changes and removes collections (a long press on one offers Edit… and Remove…); a child's phone
 * picks photos and likes them; a family screen or a shared device shows only frames and changes nothing.
 */
@Composable
fun PhotosFullScreen(model: HomeModel, onBack: () -> Unit) {
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
        PhotosPanes(model, onBack, maxWidth)
    }
}

@Composable
private fun PhotosPanes(model: HomeModel, onBack: () -> Unit, contentWidth: Dp) {
    // On the paper: the phone's tab bar takes it too (anc-001).
    org.homefellow.app.design.BarGround.Say(org.homefellow.app.design.Ground.Paper)
    val state by model.state.collectAsState()
    val calls = remember(model) { PhotosCalls(model.photosDoor()) }
    val book = remember(calls) { PhotosBook(calls) }
    val ui by book.state.collectAsState()
    val photosVersion by Household.photosVersion.collectAsState()
    val canManage = PhotosAccess.canManage(state)
    var editor by remember { mutableStateOf<CollectionEditorTarget?>(null) }
    var removing by remember { mutableStateOf<PhotoCollection?>(null) }
    val scope = rememberCoroutineScope()
    val tier = org.homefellow.app.app.LocalWindowTier.current
    val twoPane = tier.showsListBesideDetail && PageLayout.split(
        contentWidth, androidx.compose.ui.platform.LocalDensity.current.fontScale, tier.listPaneWidth,
    )
    // The home library shows only when the household has an always-on Homefellow and this phone has its address.
    val hub = state.hub?.takeIf { it.ready && !PhotosAccess.onlyFrames(state) }
    var libraryOpen by remember { mutableStateOf(false) }

    LaunchedEffect(state.coreRevision, photosVersion, ui.openId) { book.load() }
    LaunchedEffect(hub) { if (hub == null) libraryOpen = false }
    // On a tablet the first collection shows beside the list to begin with, as on an iPad.
    LaunchedEffect(twoPane, ui.collections, libraryOpen) {
        if (twoPane && !libraryOpen && ui.openId == null) ui.collections.firstOrNull()?.let { book.open(it.id) }
    }

    BackHandler(enabled = !twoPane && (ui.openId != null || libraryOpen)) {
        if (libraryOpen) libraryOpen = false else book.open(null)
    }

    fun remove(c: PhotoCollection) {
        scope.launch {
            try {
                val saved = calls.remove(c)
                if (ui.openId == c.id) book.open(null)
                ListsActions.showUndoOrToast(model, isChild = false, message = PhotosWords.removed(c.title), entry = saved.entry)
            } catch (e: CoreRefusal) {
                model.showToast(PhotosWords.saveFailed(e))
            }
        }
    }

    val list: @Composable (Modifier) -> Unit = { modifier ->
        PhotosListPane(
            model = model,
            book = book,
            ui = ui,
            canManage = canManage,
            onlyFrames = PhotosAccess.onlyFrames(state),
            library = hub != null,
            twoPane = twoPane,
            selectedId = if (twoPane && !libraryOpen) ui.openId else null,
            librarySelected = twoPane && libraryOpen,
            onBack = onBack,
            onNew = { editor = CollectionEditorTarget.New(it) },
            onOpen = {
                libraryOpen = false
                book.open(it.id)
            },
            onOpenLibrary = {
                libraryOpen = true
                if (!twoPane) book.open(null)
            },
            onEdit = { editor = CollectionEditorTarget.Existing(it) },
            onRemove = { removing = it },
            modifier = modifier,
        )
    }
    val detail: @Composable (Boolean) -> Unit = { embedded ->
        if (hub != null && libraryOpen) {
            HomeLibraryScreen(
                model = model,
                state = state,
                hub = hub,
                embedded = embedded,
                onBack = { libraryOpen = false },
            )
        } else if (ui.openId != null) {
            PhotoCollectionScreen(
                model = model,
                state = state,
                book = book,
                ui = ui,
                onBack = { book.open(null) },
                onEdit = { editor = CollectionEditorTarget.Existing(it) },
                embedded = embedded,
            )
        } else {
            Box(Modifier.fillMaxSize().statusBarsPadding(), contentAlignment = Alignment.Center) {
                if (ui.loaded) {
                    Text(
                        if (PhotosAccess.onlyFrames(state)) PhotosWords.NO_FRAMES else PhotosWords.NO_COLLECTIONS,
                        style = Look.body.copy(color = Palette.Ink2),
                    )
                }
            }
        }
    }

    val panes = androidx.compose.runtime.saveable.rememberSaveableStateHolder()
    val detailKey = if (libraryOpen) "library" else "collection-${ui.openId}"
    if (twoPane) {
        Row(Modifier.fillMaxSize().background(Palette.Cream)) {
            panes.SaveableStateProvider("index") { list(Modifier.width(tier.listPaneWidth).fillMaxHeight()) }
            VerticalDivider(color = Palette.Line)
            Box(Modifier.weight(1f).fillMaxHeight().background(Palette.White)) {
                panes.SaveableStateProvider(detailKey) { detail(true) }
            }
        }
    } else if (ui.openId != null || (hub != null && libraryOpen)) {
        panes.SaveableStateProvider(detailKey) { detail(false) }
    } else {
        panes.SaveableStateProvider("index") { list(Modifier.fillMaxSize()) }
    }

    removing?.let { c ->
        AlertDialog(
            onDismissRequest = { removing = null },
            containerColor = Palette.Sheet,
            title = { Text(PhotosWords.removeQuestion(c.title), style = Look.lead) },
            confirmButton = {
                TextButton(onClick = {
                    removing = null
                    remove(c)
                }) { Text(PhotosWords.REMOVE, style = Look.heading.copy(color = Palette.Error)) }
            },
            dismissButton = {
                TextButton(onClick = { removing = null }) {
                    Text(PhotosWords.CANCEL, style = Look.heading.copy(color = Palette.Ink2))
                }
            },
        )
    }

    editor?.let { target ->
        PhotoCollectionEditorDialog(
            calls = calls,
            target = target,
            thisYear = state.today().year,
            onDismiss = { editor = null },
            onSaved = { saved, made ->
                editor = null
                if (made) {
                    // "Made", and the new collection opens (the iPhone's note).
                    model.showToast(PhotosWords.MADE)
                    libraryOpen = false
                    saved.id?.let { book.open(it) }
                } else {
                    model.showToast(PhotosWords.SAVED)
                }
            },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PhotosListPane(
    model: HomeModel,
    book: PhotosBook,
    ui: PhotosUiState,
    canManage: Boolean,
    onlyFrames: Boolean,
    library: Boolean,
    twoPane: Boolean,
    selectedId: String?,
    librarySelected: Boolean,
    onBack: () -> Unit,
    onNew: (PhotoCollectionKind) -> Unit,
    onOpen: (PhotoCollection) -> Unit,
    onOpenLibrary: () -> Unit,
    onEdit: (PhotoCollection) -> Unit,
    onRemove: (PhotoCollection) -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    val padding = if (twoPane) 16.dp else 20.dp
    Column(
        modifier = modifier
            .background(Palette.Cream)
            .statusBarsPadding(),
    ) {
        val count = ui.collections.size
        val collections = if (count == 1) "1 collection" else "$count collections"
        val photos = PhotosWords.albumLine(ui.collections.sumOf { it.pickCount.toLong() })
        PageHeading(
            title = PhotosWords.TITLE,
            subtitle = "$collections · $photos".takeIf { ui.loaded },
            onBack = onBack.takeUnless { org.homefellow.app.app.LocalWindowTier.current.railExpanded },
        ) { roomy ->
            if (canManage) PageAdd(PhotosWords.NEW_COLLECTION, { onNew(PhotoCollectionKind.Collection) }, roomy)
        }

        PullToRefreshBox(
            isRefreshing = refreshing,
            onRefresh = {
                scope.launch {
                    refreshing = true
                    model.sync()
                    book.load()
                    refreshing = false
                }
            },
            modifier = Modifier.weight(1f),
        ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 8.dp, bottom = org.homefellow.app.design.Space.xs),
        ) {
            if (ui.loaded && ui.collections.isEmpty()) {
                item(key = "empty") {
                    ReadableColumn(horizontalPadding = padding, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        EmptyLine(text = (if (onlyFrames) PhotosWords.NO_FRAMES else PhotosWords.NO_COLLECTIONS) + ".")
                        if (canManage) {
                            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                QuietOutlineButton(
                                    text = PhotosWords.kind(PhotoCollectionKind.HolidayCard),
                                    onClick = { onNew(PhotoCollectionKind.HolidayCard) },
                                )
                            }
                        }
                    }
                }
            }
            ui.groups.forEach { (kind, collections) ->
                item(key = "group-${kind.wire}") {
                    ReadableColumn(horizontalPadding = padding) { SectionHeading(title = PhotosWords.group(kind)) }
                }
                items(collections, key = { it.id }) { c ->
                    ReadableColumn(horizontalPadding = padding) {
                        CollectionRow(
                            c = c,
                            canManage = canManage,
                            selected = c.id == selectedId,
                            showChevron = !twoPane,
                            onClick = { onOpen(c) },
                            onEdit = { onEdit(c) },
                            onRemove = { onRemove(c) },
                        )
                        Spacer(Modifier.height(8.dp))
                    }
                }
            }
            // The home library: one row under the collections, "Photos from the home hub".
            if (library) {
                item(key = "library") {
                    ReadableColumn(horizontalPadding = padding, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        SectionHeading(title = PhotosWords.HOME_LIBRARY)
                        LibraryRow(
                            title = PhotosWords.HOME_LIBRARY,
                            line = PhotosWords.LIBRARY_LINE,
                            selected = librarySelected,
                            showChevron = !twoPane,
                            onClick = onOpenLibrary,
                        )
                    }
                }
            }
            ui.failure?.let { failure ->
                item(key = "failure") {
                    ReadableColumn(horizontalPadding = padding) { Text(failure, style = Look.body.copy(color = Palette.Error)) }
                }
            }
            scrollFoot()
        }
        }
    }
}

/** A collection on the list: its cover and line; a long press offers Edit… and Remove… to a grown-up. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun CollectionRow(
    c: PhotoCollection,
    canManage: Boolean,
    selected: Boolean,
    showChevron: Boolean,
    onClick: () -> Unit,
    onEdit: () -> Unit,
    onRemove: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }
    Box {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .indexRow(selected)
                .combinedClickable(onClick = onClick, onLongClick = if (canManage) ({ menuOpen = true }) else null)
                .padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            PhotoThumb(
                file = c.cover,
                side = 56.dp,
                modifier = Modifier
                    .size(56.dp)
                    .clip(RoundedCornerShape(12.dp)),
            )
            Column(Modifier.weight(1f)) {
                Text(c.title, style = Look.item, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(PhotosWords.line(c), style = Look.small, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            if (showChevron) {
                Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(20.dp))
            }
        }
        DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }, containerColor = Palette.Sheet) {
            DropdownMenuItem(
                text = { Text(PhotosWords.EDIT_MENU, style = Look.body) },
                onClick = {
                    menuOpen = false
                    onEdit()
                },
            )
            DropdownMenuItem(
                text = { Text(PhotosWords.REMOVE_MENU, style = Look.body.copy(color = Palette.Error)) },
                onClick = {
                    menuOpen = false
                    onRemove()
                },
            )
        }
    }
}

/** A household photo drawn at the size it's shown, from its proof, or a quiet stand-in while it isn't here. */
@Composable
internal fun PhotoThumb(
    file: String?,
    side: Dp,
    modifier: Modifier = Modifier,
    elsewhere: Boolean = false,
    fit: Boolean = false,
) {
    val context = LocalContext.current
    val px = with(LocalDensity.current) { side.roundToPx() }
    val photosVersion by Household.photosVersion.collectAsState()
    var image by remember(file, px) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(file, px, photosVersion) {
        image = if (file == null) null else Pictures.loadPhotoFile(context, file, px)
    }
    Box(modifier = modifier.background(Palette.Cream), contentAlignment = Alignment.Center) {
        val shown = image
        if (shown != null) {
            Image(
                bitmap = shown,
                contentDescription = null,
                contentScale = if (fit) ContentScale.Fit else ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Icon(
                if (elsewhere) Icons.Outlined.Home else Icons.Outlined.Image,
                contentDescription = null,
                tint = Palette.Ink3,
                modifier = Modifier.size(22.dp),
            )
        }
    }
}

/** Making or editing a collection: its title, what it's for, the year (picked) and a note. A grown-up's. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun PhotoCollectionEditorDialog(
    calls: PhotosCalls,
    target: CollectionEditorTarget,
    thisYear: Int,
    onDismiss: () -> Unit,
    onSaved: (PhotoSaved, Boolean) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val existing = (target as? CollectionEditorTarget.Existing)?.collection
    val delivery = remember(target) { PhotoDelivery(existing) }
    var draft by remember(target) {
        mutableStateOf(
            existing?.let { PhotoCollectionDraft.from(it) } ?: run {
                val kind = (target as CollectionEditorTarget.New).kind
                PhotoCollectionDraft(kind = kind, year = if (kind == PhotoCollectionKind.HolidayCard) thisYear.toString() else "")
            },
        )
    }
    var busy by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    val years = remember(existing) {
        val ys = PhotosWords.years(thisYear)
        val own = existing?.year
        if (own != null && own !in ys) listOf(own) + ys else ys
    }

    fun save() {
        if (busy) return
        val submitted = draft
        busy = true
        scope.launch {
            try {
                onSaved(calls.submit(delivery, submitted), existing == null)
            } catch (e: CoreRefusal) {
                failure = PhotosWords.saveFailed(e)
            } finally {
                busy = false
            }
        }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        title = { Text(PhotosWords.editorTitle(existing), style = Look.lead, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                ContactsTextField(
                    value = draft.title,
                    onValueChange = { draft = draft.copy(title = it) },
                    label = PhotosWords.TITLE_FIELD,
                    placeholder = "$thisYear holiday cards",
                    capitalization = KeyboardCapitalization.Sentences,
                )
                Text(PhotosWords.FOR, style = Look.small)
                // All three kinds shown, each with its line, the chosen one ticked (as the iPhone lists them).
                Column {
                    PhotoCollectionKind.entries.forEach { k ->
                        val on = draft.kind == k
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .clickable {
                                    draft = draft.copy(
                                        kind = k,
                                        year = if (k == PhotoCollectionKind.HolidayCard && draft.year.isEmpty()) thisYear.toString() else draft.year,
                                    )
                                }
                                .semantics { selected = on }
                                .padding(vertical = 6.dp, horizontal = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(Modifier.weight(1f)) {
                                Text(PhotosWords.kind(k), style = Look.item)
                                Text(PhotosWords.kindDetail(k), style = Look.small)
                            }
                            if (on) Icon(Icons.Filled.Check, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(20.dp))
                        }
                    }
                }
                ChoiceField(
                    label = PhotosWords.YEAR,
                    value = draft.year,
                    options = listOf("" to PhotosWords.NO_YEAR) + years.map { it to it },
                    onSelect = { draft = draft.copy(year = it) },
                )
                ContactsTextField(
                    value = draft.note,
                    onValueChange = { draft = draft.copy(note = it) },
                    label = PhotosWords.NOTE,
                    placeholder = PhotosWords.NOTE_EXAMPLE,
                    singleLine = false,
                    minLines = 2,
                    capitalization = KeyboardCapitalization.Sentences,
                )
                failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
            }
        },
        confirmButton = {
            TextButton(onClick = ::save, enabled = !busy && draft.hasTitle) {
                Text(if (existing == null) PhotosWords.MAKE else PhotosWords.SAVE, style = Look.heading.copy(color = Palette.Accent))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(PhotosWords.CANCEL, style = Look.heading.copy(color = Palette.Ink2))
            }
        },
    )
}

/** A chosen mark on a photo: a check in a circle. */
@Composable
internal fun ChosenMark(on: Boolean, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .size(24.dp)
            .clip(RoundedCornerShape(50))
            .background(if (on) Palette.Accent else Palette.Navy.copy(alpha = 0.25f)),
        contentAlignment = Alignment.Center,
    ) {
        if (on) Icon(Icons.Filled.Check, contentDescription = null, tint = Palette.OnAccent, modifier = Modifier.size(16.dp))
    }
}
