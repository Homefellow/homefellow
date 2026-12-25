package org.homefellow.app.photos

import org.homefellow.app.design.PageHeading
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AddPhotoAlternate
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.FilterAlt
import androidx.compose.material.icons.outlined.FilterList
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.MailOutline
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.contacts.Contact
import org.homefellow.app.contacts.ContactsCalls
import org.homefellow.app.contacts.ContactsFilter
import org.homefellow.app.contacts.contactsDoor
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.Household
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.SheetScrim
import org.homefellow.app.family.ListsActions

/**
 * A photo collection: its photos in a grid, each with a star to like it, Most liked, Newest or Best shots, and Show
 * (All photos, Group shots, With people, Scenery, and Hide similar shots), looked through on this phone alone
 * ([PhotoLooker]); "12 of 60". Add photos opens Android's photo picker (several at once, no more than there's room
 * for), and each photo is made a small proof before it's picked. A long press on a photo likes it or, for a grown-up,
 * takes it out; tapped, it opens large with who likes it, Like, and Take out for a grown-up. A holiday card collection
 * shows its card list from the address book and Export card kit. Pushed on a phone; beside the list on a tablet
 * ([embedded]), with its title above it.
 */
@OptIn(ExperimentalLayoutApi::class, ExperimentalMaterial3Api::class)
@Composable
internal fun PhotoCollectionScreen(
    model: HomeModel,
    state: HomeState,
    book: PhotosBook,
    ui: PhotosUiState,
    onBack: () -> Unit,
    onEdit: (PhotoCollection) -> Unit,
    embedded: Boolean = false,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val canPick = PhotosAccess.canPick(state)
    val canManage = PhotosAccess.canManage(state)
    val me = state.thisPersonId
    val page = ui.page
    val collection = page?.collection
    var menuOpen by remember { mutableStateOf(false) }
    var removing by remember(state.accessRevision) { mutableStateOf<PhotoCollection?>(null) }
    var picking by remember(state.accessRevision) { mutableStateOf<PhotoCollection?>(null) }
    var showing by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf<String?>(null) }
    var exportingKit by remember { mutableStateOf(false) }
    var cardList by remember(collection?.id) { mutableStateOf<List<Contact>?>(null) }
    var showMenuOpen by remember { mutableStateOf(false) }
    var refreshing by remember { mutableStateOf(false) }
    val photosVersion by Household.photosVersion.collectAsState()
    val contactsOn = state.contactsEnabled
    val calls = remember(model) { PhotosCalls(model.photosDoor()) }

    LaunchedEffect(collection?.id, collection?.year, state.coreRevision, contactsOn) {
        val c = collection
        cardList = if (c != null && c.isHolidayCard && contactsOn) {
            runCatching {
                ContactsCalls(model.contactsDoor()).list(ContactsFilter(year = PhotosWords.cardYear(c, state.today().year)))
            }.getOrNull()
        } else {
            null
        }
    }

    // Looks through the proofs on this phone once Show, Best shots or Hide similar shots asks for it, and again when
    // the photos or their proofs change.
    val lookKey = page?.picks?.joinToString(",") { "${it.id}:${it.file.orEmpty()}" }
    LaunchedEffect(ui.needsLooking, lookKey, photosVersion) {
        val picks = page?.picks ?: return@LaunchedEffect
        if (!ui.needsLooking) return@LaunchedEffect
        val proofs = picks.mapNotNull { pick ->
            val file = pick.file ?: return@mapNotNull null
            val path = runCatching { model.photoPath(file) }.getOrNull()
            path?.let { pick.id to it }
        }
        book.lookThrough(proofs)
    }

    // The picker offers no more than the collection has room for: one photo alone, or several up to the room.
    val room = collection?.room ?: 0
    fun addPicked(uris: List<android.net.Uri>) {
        val target = picking ?: return
        picking = null
        if (uris.isEmpty()) return
        if (!canPick || collection?.id != target.id || collection.destination != target.destination) {
            model.showToast(PhotosWords.pickFailed(photoChanged()))
            return
        }
        val chosen = uris.take(target.room)
        if (chosen.isEmpty()) return
        scope.launch {
            // One at a time, "Adding 3 of 8…": each made a proof, picked, and its proof removed; the household is
            // read afresh once at the end, never after every photo.
            val made = arrayOfNulls<PhotosProof.Proof>(chosen.size)
            val result = book.addEach(
                collection = target,
                count = chosen.size,
                release = { i -> made[i]?.let { p -> withContext(Dispatchers.IO) { File(p.path).delete() } } },
            ) { i ->
                PhotosProof.make(context, chosen[i])?.also { made[i] = it }?.let { NewPhotoPick(path = it.path, takenOn = it.takenOn) }
            }
            // Undo when exactly one photo went in, on anyone's phone (as the iPhone offers it).
            ListsActions.showUndoOrToast(
                model,
                isChild = false,
                message = PhotosWords.added(result),
                entry = result.undoEntry,
            )
        }
    }
    val pickMany = rememberLauncherForActivityResult(
        remember(room) { ActivityResultContracts.PickMultipleVisualMedia(room.coerceIn(2, PhotoLimits.MAX_PICKS)) },
    ) { uris -> addPicked(uris) }
    val pickOne = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        addPicked(listOfNotNull(uri))
    }

    fun pickPhotos() {
        picking = collection ?: return
        val request = PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)
        if (room <= 1) pickOne.launch(request) else pickMany.launch(request)
    }

    fun like(pick: PhotoPick) {
        val person = me ?: return
        scope.launch {
            try {
                book.toggleVote(pick, person)
            } catch (e: CoreRefusal) {
                model.showToast(PhotosWords.pickFailed(e))
            }
        }
    }

    fun takeOut(pick: PhotoPick) {
        scope.launch {
            try {
                val saved = calls.removePick(pick.id)
                showing = null
                ListsActions.showUndoOrToast(model, isChild = false, message = PhotosWords.TAKEN_OUT, entry = saved.entry)
                book.loadPage()
            } catch (e: CoreRefusal) {
                model.showToast(PhotosWords.pickFailed(e))
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Palette.White)
            .statusBarsPadding(),
    ) {
        PageHeading(
            title = collection?.title.orEmpty(),
            subtitle = collection?.let { PhotosWords.meta(it) },
            onBack = if (embedded) null else onBack,
        ) {
            if (canPick && collection != null && !collection.isFull && page?.picks?.isNotEmpty() == true) {
                IconButton(onClick = ::pickPhotos, enabled = !ui.adding) {
                    Icon(Icons.Filled.AddPhotoAlternate, contentDescription = PhotosWords.ADD_PHOTOS, tint = Palette.Ink)
                }
            }
            if (canManage && collection != null) {
                Box {
                    IconButton(onClick = { menuOpen = true }) {
                        Icon(Icons.Filled.MoreVert, contentDescription = PhotosWords.MORE, tint = Palette.Ink)
                    }
                    DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }, containerColor = Palette.Sheet) {
                        DropdownMenuItem(
                            text = { Text(PhotosWords.EDIT, style = Look.body) },
                            onClick = {
                                menuOpen = false
                                onEdit(collection)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text(PhotosWords.REMOVE, style = Look.body.copy(color = Palette.Error)) },
                            onClick = {
                                menuOpen = false
                                removing = collection
                            },
                        )
                    }
                }
            }
        }

        if (page == null || collection == null) return@Column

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
        LazyVerticalGrid(
            // Tiles at least 160 dp beside the rail (T54), so a few pictures fill the pane rather than a thin strip.
            columns = GridCells.Adaptive(
                minSize = if (embedded || androidx.compose.ui.platform.LocalDensity.current.fontScale > 1.25f) 160.dp else 108.dp,
            ),
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 44.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "heading", span = { GridItemSpan(maxLineSpan) }) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    collection.note?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
                    if (collection.isFull && canPick) Text(PhotosWords.FULL, style = Look.small)
                    ui.addingLine?.let { Text(it, style = Look.small) }
                }
            }
            if (collection.isHolidayCard) {
                item(key = "card", span = { GridItemSpan(maxLineSpan) }) {
                    CardStudio(
                        collection = collection,
                        cardList = cardList,
                        contactsOn = contactsOn,
                        thisYear = state.today().year,
                        canExport = page.picksWithProof.isNotEmpty(),
                        onExport = { exportingKit = true },
                        onOpenAddressBook = { model.navigation.openContactsScreen() },
                    )
                }
            }
            if (page.picks.isEmpty()) {
                item(key = "empty", span = { GridItemSpan(maxLineSpan) }) {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Text(PhotosWords.NO_PHOTOS, style = Look.lead)
                        if (canPick) {
                            PrimarySunButton(text = PhotosWords.ADD_PHOTOS, onClick = ::pickPhotos, modifier = Modifier.fillMaxWidth())
                        }
                    }
                }
            } else {
                item(key = "sort", span = { GridItemSpan(maxLineSpan) }) {
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            org.homefellow.app.today.ConnectedChoices(
                                labels = PhotoSort.entries.map(PhotosWords::sort),
                                chosen = ui.sort.ordinal,
                                onChoose = { book.setSort(PhotoSort.entries[it]) },
                                modifier = Modifier.weight(1f),
                            )
                            // Show: All photos, Group shots, With people or Scenery, and Hide similar shots.
                            Box {
                                IconButton(onClick = { showMenuOpen = true }) {
                                    Icon(
                                        if (ui.isPlain) Icons.Outlined.FilterList else Icons.Filled.FilterAlt,
                                        contentDescription = PhotosWords.SHOW,
                                        tint = Palette.Ink,
                                    )
                                }
                                DropdownMenu(expanded = showMenuOpen, onDismissRequest = { showMenuOpen = false }, containerColor = Palette.Sheet) {
                                    PhotoCurationFilter.entries.forEach { f ->
                                        DropdownMenuItem(
                                            text = { Text(PhotosWords.filter(f), style = Look.body) },
                                            trailingIcon = if (ui.filter == f) {
                                                { Icon(Icons.Filled.Check, contentDescription = null, tint = Palette.Ink) }
                                            } else {
                                                null
                                            },
                                            onClick = {
                                                showMenuOpen = false
                                                book.setFilter(f)
                                            },
                                        )
                                    }
                                    HorizontalDivider(color = Palette.Line)
                                    DropdownMenuItem(
                                        text = { Text(PhotosWords.HIDE_SIMILAR, style = Look.body) },
                                        trailingIcon = if (ui.hideSimilar) {
                                            { Icon(Icons.Filled.Check, contentDescription = null, tint = Palette.Ink) }
                                        } else {
                                            null
                                        },
                                        onClick = {
                                            showMenuOpen = false
                                            book.setHideSimilar(!ui.hideSimilar)
                                        },
                                    )
                                }
                            }
                        }
                        ui.narrowedLine?.let { Text(it, style = Look.small) }
                        ui.lookingLine?.let { Text(it, style = Look.small) }
                        if (ui.shownPicks.isEmpty()) Text(PhotosWords.noneShown(ui.filter), style = Look.lead)
                    }
                }
                items(ui.shownPicks, key = { it.id }) { pick ->
                    PhotoTile(
                        pick = pick,
                        liked = pick.likedBy(me),
                        canPick = canPick,
                        canManage = canManage,
                        onOpen = { showing = pick.id },
                        onLike = { like(pick) },
                        onTakeOut = { takeOut(pick) },
                    )
                }
            }
        }
        }
    }

    page?.picks?.firstOrNull { it.id == showing }?.let { pick ->
        PhotoLightbox(
            pick = pick,
            state = state,
            liked = pick.likedBy(me),
            canPick = canPick,
            canManage = canManage,
            onLike = { like(pick) },
            onTakeOut = { takeOut(pick) },
            onDismiss = { showing = null },
        )
    }

    removing?.let { reviewed ->
        AlertDialog(
            onDismissRequest = { removing = null },
            containerColor = Palette.Sheet,
            title = { Text(PhotosWords.removeQuestion(reviewed.title), style = Look.lead) },
            confirmButton = {
                TextButton(onClick = {
                    removing = null
                    scope.launch {
                        try {
                            val saved = calls.remove(reviewed)
                            onBack()
                            ListsActions.showUndoOrToast(model, isChild = false, message = PhotosWords.removed(reviewed.title), entry = saved.entry)
                        } catch (e: CoreRefusal) {
                            model.showToast(PhotosWords.saveFailed(e))
                        }
                    }
                }) {
                    Text(PhotosWords.REMOVE, style = Look.heading.copy(color = Palette.Error))
                }
            },
            dismissButton = {
                TextButton(onClick = { removing = null }) {
                    Text(PhotosWords.CANCEL, style = Look.heading.copy(color = Palette.Ink2))
                }
            },
        )
    }

    if (exportingKit && page != null) {
        HolidayCardKitDialog(
            model = model,
            state = state,
            page = page,
            contactsOn = contactsOn,
            onDismiss = { exportingKit = false },
        )
    }
}

/** A holiday card's banner: its card list from the address book, and Export card kit. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CardStudio(
    collection: PhotoCollection,
    cardList: List<Contact>?,
    contactsOn: Boolean,
    thisYear: Int,
    canExport: Boolean,
    onExport: () -> Unit,
    onOpenAddressBook: () -> Unit,
) {
    val year = PhotosWords.cardYear(collection, thisYear)
    Surface(
        shape = RoundedCornerShape(18.dp),
        color = androidx.compose.ui.graphics.lerp(Palette.White, Palette.SunPale, 0.65f),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Icon(Icons.Outlined.MailOutline, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(20.dp))
                Text(PhotosWords.HOLIDAY_CARD, style = Look.heading)
            }
            if (contactsOn && cardList != null) {
                Text(PhotosWords.cardList(cardList, year), style = Look.body.copy(color = Palette.Ink2))
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                // Tonal, the paper and ink (the guide's Android secondary): Outlined only ever beside a Filled (atab-085).
                androidx.compose.material3.FilledTonalButton(
                    onClick = onExport,
                    enabled = canExport,
                    colors = androidx.compose.material3.ButtonDefaults.filledTonalButtonColors(
                        containerColor = Palette.Selection,
                        contentColor = Palette.Ink,
                    ),
                    modifier = Modifier.heightIn(min = 48.dp),
                ) {
                    Text(PhotosWords.EXPORT_KIT, style = Look.heading.copy(color = Palette.Ink))
                }
                if (contactsOn) {
                    TextButton(onClick = onOpenAddressBook) {
                        Text(PhotosWords.OPEN_ADDRESS_BOOK, style = Look.body.copy(color = Palette.Accent))
                    }
                }
            }
        }
    }
}

/**
 * One photo in the grid: its picture (a tap opens it large; a long press likes it or, for a grown-up, takes it out),
 * its caption, and its star.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun PhotoTile(
    pick: PhotoPick,
    liked: Boolean,
    canPick: Boolean,
    canManage: Boolean,
    onOpen: () -> Unit,
    onLike: () -> Unit,
    onTakeOut: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Box {
            PhotoThumb(
                file = pick.file,
                side = 160.dp,
                elsewhere = pick.isElsewhere,
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(1f)
                    .clip(RoundedCornerShape(12.dp))
                    .combinedClickable(
                        onClick = onOpen,
                        onLongClick = if (canPick || canManage) ({ menuOpen = true }) else null,
                    )
                    .semantics { contentDescription = pick.caption ?: "Photo" },
            )
            DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }, containerColor = Palette.Sheet) {
                if (canPick) {
                    DropdownMenuItem(
                        text = { Text(if (liked) PhotosWords.UNLIKE else PhotosWords.LIKE, style = Look.body) },
                        onClick = {
                            menuOpen = false
                            onLike()
                        },
                    )
                }
                if (canManage) {
                    DropdownMenuItem(
                        text = { Text(PhotosWords.TAKE_OUT, style = Look.body.copy(color = Palette.Error)) },
                        onClick = {
                            menuOpen = false
                            onTakeOut()
                        },
                    )
                }
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            // Two balanced lines before it gives up (atab-083): "Biscuit in the / leaves", never "Biscuit in the…".
            Text(
                text = pick.caption ?: if (pick.isElsewhere) PhotosWords.AT_HOME else if (pick.file == null) PhotosWords.CATCHING_UP else "",
                style = Look.small.copy(lineBreak = org.homefellow.app.design.BalancedLines),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Row(
                modifier = Modifier
                    .heightIn(min = 40.dp)
                    .clickable(enabled = canPick, onClick = onLike)
                    .padding(horizontal = 4.dp)
                    .semantics { contentDescription = "${if (liked) PhotosWords.LIKED else PhotosWords.LIKE}, ${PhotosWords.likes(pick.votes)}" },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    if (liked) Icons.Filled.Star else Icons.Outlined.StarOutline,
                    contentDescription = null,
                    tint = if (liked) Palette.Gold else Palette.Ink2,
                    modifier = Modifier.size(20.dp),
                )
                if (pick.votes > 0) Text("${pick.votes}", style = Look.small)
            }
        }
    }
}

/** A photo large, with its caption, who likes it and who picked it; Like, and Take out for a grown-up. */
@Composable
private fun PhotoLightbox(
    pick: PhotoPick,
    state: HomeState,
    liked: Boolean,
    canPick: Boolean,
    canManage: Boolean,
    onLike: () -> Unit,
    onTakeOut: () -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(onDismissRequest = onDismiss, properties = SheetScrim.dialogProperties) {
        SheetScrim.PageWindow()
        Surface(color = Palette.Cream, modifier = Modifier.fillMaxSize()) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 20.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    TextButton(onClick = onDismiss) { Text(PhotosWords.DONE, style = Look.heading.copy(color = Palette.Accent)) }
                }
                PhotoThumb(
                    file = pick.file,
                    side = 720.dp,
                    elsewhere = pick.isElsewhere,
                    fit = true,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 240.dp, max = 520.dp)
                        .clip(RoundedCornerShape(14.dp)),
                )
                pick.caption?.let { Text(it, style = Look.title) }
                PhotosWords.taken(pick.takenOn)?.let { Text(it, style = Look.small) }
                Text(PhotosWords.likedBy(pick.voters.mapNotNull { state.person(it)?.name }), style = Look.body)
                pick.addedBy?.let { state.person(it)?.name }?.let { Text(PhotosWords.pickedBy(it), style = Look.small) }
                if (pick.isElsewhere) Text(PhotosWords.AT_HOME, style = Look.small)
                Spacer(Modifier.size(4.dp))
                if (canPick) {
                    PrimarySunButton(
                        text = if (liked) PhotosWords.LIKED else PhotosWords.LIKE,
                        onClick = onLike,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (canManage) {
                    TextButton(onClick = onTakeOut, modifier = Modifier.fillMaxWidth()) {
                        Text(PhotosWords.TAKE_OUT, style = Look.heading.copy(color = Palette.Error))
                    }
                }
            }
        }
    }
}
