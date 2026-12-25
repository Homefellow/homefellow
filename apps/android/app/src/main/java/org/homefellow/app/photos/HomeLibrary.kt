package org.homefellow.app.photos

import android.content.Context
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.Circle
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.PhotoLibrary
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.SheetScrim
import org.homefellow.app.family.ListsActions
import org.homefellow.app.hub.HomeHub
import org.homefellow.app.ThisDevice

/**
 * The home library: the household's always-on Homefellow's photo library, asked for over the home network (docs/app.md,
 * "26. Photos"). Shown only when the household has one and this phone has its address; every photo is fetched by
 * the core into this phone's cache, and a photo added to a collection goes as a small proof with its library
 * reference, so every phone sees it, at home or not.
 */

/** The home library's photos as files in this phone's cache (`cacheDir/hub-photos/<scoped-id>-thumb`), and drawn. */
object HubPhotoFiles {
    private val drawn = object : LruCache<String, ImageBitmap>(24 * 1024 * 1024) {
        override fun sizeOf(key: String, value: ImageBitmap): Int = value.width * value.height * 4
    }

    fun folder(context: Context): File = File(context.cacheDir, "hub-photos").apply { mkdirs() }

    /** An asset id as a file name's part. */
    fun safeName(id: String): String = id.filter { it.isLetterOrDigit() || it == '-' || it == '_' }.take(96).ifEmpty { "photo" }

    fun file(context: Context, calls: HubPhotosCalls, assetId: String, size: HubPhotoSize): File =
        File(folder(context), calls.cacheName(assetId, size))

    /** The most the home library's pictures take in this phone's caches, as on an iPhone: past it, the oldest used go first. */
    const val BYTE_CAP: Long = 128L * 1024 * 1024

    /**
     * The photo at [size], from the cache (marked used now) or fetched into it, the folder then kept within
     * [BYTE_CAP]; null when the hub can't give it now.
     */
    suspend fun fetch(context: Context, calls: HubPhotosCalls, assetId: String, size: HubPhotoSize): File? {
        val f = file(context, calls, assetId, size)
        if (f.isFile && f.length() > 0) {
            withContext(Dispatchers.IO) { f.setLastModified(System.currentTimeMillis()) }
            return f
        }
        return try {
            calls.asset(assetId, size, f.absolutePath)
            f.takeIf { it.isFile && it.length() > 0 }?.also { kept ->
                withContext(Dispatchers.IO) { capTo(folder(context), BYTE_CAP, keep = kept) }
            }
        } catch (_: CoreRefusal) {
            null
        }
    }

    /**
     * Keeps [folder] within [cap] bytes: the files used longest ago go first, never [keep] (the one just fetched).
     * Returns the files let go.
     */
    fun capTo(folder: File, cap: Long, keep: File? = null): List<File> {
        val files = folder.listFiles { f -> f.isFile }?.toList() ?: return emptyList()
        var total = files.sumOf { it.length() }
        if (total <= cap) return emptyList()
        val gone = mutableListOf<File>()
        for (f in files.sortedBy { it.lastModified() }) {
            if (total <= cap) break
            if (keep != null && f.absolutePath == keep.absolutePath) continue
            val size = f.length()
            if (f.delete()) {
                total -= size
                gone += f
            }
        }
        return gone
    }

    /** Keeps the newest [keep] photos at [size] in the cache and lets the rest go (the family screen's frame). */
    fun prune(context: Context, size: HubPhotoSize, keep: Int) {
        val suffix = "-${size.wire}"
        val files = folder(context).listFiles { f -> f.isFile && f.name.endsWith(suffix) } ?: return
        if (files.size <= keep) return
        files.sortedByDescending { it.lastModified() }.drop(keep).forEach { it.delete() }
    }

    /** [file] drawn with its long side near [maxSide] (WebP and JPEG alike); null when it can't be read. */
    suspend fun draw(file: File, maxSide: Int): ImageBitmap? {
        val key = "${file.absolutePath}:$maxSide"
        drawn.get(key)?.let { return it }
        return withContext(Dispatchers.IO) {
            runCatching {
                val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeFile(file.absolutePath, bounds)
                if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return@runCatching null
                val opts = BitmapFactory.Options().apply {
                    inSampleSize = PhotosProof.sampleSize(bounds.outWidth, bounds.outHeight, maxSide.coerceAtLeast(64))
                }
                BitmapFactory.decodeFile(file.absolutePath, opts)?.asImageBitmap()
            }.getOrNull()?.also { drawn.put(key, it) }
        }
    }
}

/** A home library photo drawn at [size], or a quiet house while it's on its way (or the hub isn't answering). */
@Composable
internal fun HubThumb(
    calls: HubPhotosCalls,
    assetId: String,
    side: Dp,
    modifier: Modifier = Modifier,
    size: HubPhotoSize = HubPhotoSize.Thumb,
    fit: Boolean = false,
) {
    val context = LocalContext.current
    val px = with(LocalDensity.current) { side.roundToPx() }
    var image by remember(calls, assetId, size, px) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(calls, assetId, size, px) {
        // A larger size shows the thumbnail while it comes.
        if (size != HubPhotoSize.Thumb) {
            HubPhotoFiles.file(context, calls, assetId, HubPhotoSize.Thumb).takeIf { it.isFile }?.let { image = HubPhotoFiles.draw(it, px) }
        }
        HubPhotoFiles.fetch(context, calls, assetId, size)?.let { f -> HubPhotoFiles.draw(f, px)?.let { image = it } }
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
            Icon(Icons.Outlined.Home, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(22.dp))
        }
    }
}

/** The home library's row on Photos' list, under the collections: "Home library", "Photos from the home hub". */
@Composable
internal fun LibraryRow(title: String, line: String?, selected: Boolean = false, showChevron: Boolean = true, onClick: () -> Unit) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(24.dp),
        color = if (selected) Palette.SunPale else Palette.White,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 56.dp)
                .padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(56.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(Palette.Cream),
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.Outlined.Home, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(22.dp))
            }
            Column(Modifier.weight(1f)) {
                Text(title, style = Look.item, maxLines = 2, overflow = TextOverflow.Ellipsis)
                line?.let { Text(it, style = Look.small, maxLines = 1) }
            }
            if (showChevron) {
                Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(20.dp))
            }
        }
    }
}

/**
 * The home library: **All photos** and each album ("Summer at the lake", "24 photos") as chips to switch between, the
 * photos newest first in a grid; a tap opens one larger with **Add to collection** (a menu of the collections that
 * aren't full). With a hub that knows its people, chips for each of them (the photos with everyone chosen in them), a
 * year, **Favorites** and, when the whole library can be searched, a search field ("snow", "beach"), a page at a time
 * with **Show more**. **Select** chooses several and adds them all at once ("Adding 3 of 8…"). Pull down to read it
 * again. The hub not answering is an ordinary wait, said plainly, never in red. Pushed on a phone; beside the
 * collections on a tablet ([embedded]).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun HomeLibraryScreen(
    model: HomeModel,
    state: HomeState,
    hub: HomeHub,
    embedded: Boolean = false,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val calls = remember(model, hub) { HubPhotosCalls(model.photosDoor(), hub) }
    val book = remember(calls) { HomeLibraryBook(calls, device = ThisDevice.word) }
    val ui by book.state.collectAsState()
    var showing by remember { mutableStateOf<HubPhoto?>(null) }
    var text by remember { mutableStateOf("") }
    var choosing by remember { mutableStateOf(false) }
    var refreshing by remember { mutableStateOf(false) }
    val years = remember(state) { HomeLibraryFilter.years(state.today().year) }
    // The collections these can go in: not full, on a phone that picks photos.
    var collections by remember { mutableStateOf<List<PhotoCollection>>(emptyList()) }
    val targets = if (PhotosAccess.canPick(state)) collections.filter { !it.isFull } else emptyList()

    LaunchedEffect(book) {
        book.loadAlbums()
        book.load()
    }
    LaunchedEffect(state.coreRevision) {
        collections = runCatching { PhotosCalls(model.photosDoor()).collections() }.getOrDefault(collections)
    }
    LaunchedEffect(book, text) {
        // Looked for once typing settles; Search on the keyboard looks at once.
        delay(450)
        book.search(text)
    }

    BackHandler(enabled = ui.selecting || !embedded, onBack = { if (ui.selecting) book.stopSelecting() else onBack() })

    fun addSelected(collection: PhotoCollection) {
        choosing = false
        scope.launch {
            val proofs = arrayOfNulls<String>(book.state.value.selected.size)
            val (r, words) = book.addSelected(
                collection,
                PhotosCalls(model.photosDoor()),
                release = { i -> proofs.getOrNull(i)?.let { path -> withContext(Dispatchers.IO) { File(path).delete() } } },
            ) { i, photo -> libraryPick(context, calls, photo)?.also { proofs[i] = it.path } }
            val entry = if (r.added == 1) r.entries.lastOrNull() else null
            entry?.let { ListsActions.showUndoOrToast(model, isChild = false, message = words, entry = it) }
                ?: model.showToast(words)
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
                .heightIn(min = 64.dp)
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            if (!embedded) {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = PhotosWords.BACK, tint = Palette.Ink)
                }
            }
            Text(
                text = PhotosWords.HOME_LIBRARY,
                style = if (embedded) Look.title else Look.heading,
                modifier = Modifier
                    .weight(1f)
                    .padding(start = if (embedded) 12.dp else 0.dp),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (ui.selecting || (targets.isNotEmpty() && ui.photos?.isNotEmpty() == true)) {
                TextButton(
                    onClick = { if (ui.selecting) book.stopSelecting() else book.startSelecting() },
                    enabled = ui.progress == null,
                ) {
                    Text(if (ui.selecting) PhotosWords.DONE else PhotosWords.SELECT, style = Look.heading.copy(color = Palette.Accent))
                }
            }
        }
        HorizontalDivider(color = Palette.Line)

        PullToRefreshBox(
            isRefreshing = refreshing,
            onRefresh = {
                scope.launch {
                    refreshing = true
                    book.loadAlbums()
                    book.load()
                    refreshing = false
                }
            },
            modifier = Modifier.weight(1f),
        ) {
            LazyVerticalGrid(
                columns = GridCells.Adaptive(minSize = 108.dp),
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 44.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                item(key = "albums", span = { GridItemSpan(maxLineSpan) }) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        AlbumChip(PhotosWords.ALL_PHOTOS, line = null, on = ui.album == null) {
                            scope.launch { book.chooseAlbum(null) }
                        }
                        ui.albums.forEach { a ->
                            AlbumChip(a.name, line = PhotosWords.albumLine(a.assetCount), on = ui.album == a.id) {
                                scope.launch { book.chooseAlbum(a.id) }
                            }
                        }
                    }
                }
                if (ui.canSearch) {
                    item(key = "filters", span = { GridItemSpan(maxLineSpan) }) {
                        LibraryFilters(
                            ui = ui,
                            text = text,
                            years = years,
                            onText = { text = it },
                            onSearch = { scope.launch { book.search(text) } },
                            onPerson = { id -> scope.launch { book.togglePerson(id) } },
                            onYear = { y -> scope.launch { book.chooseYear(y) } },
                            onFavorites = { on -> scope.launch { book.showFavorites(on) } },
                            onClear = {
                                text = ""
                                scope.launch { book.clearFilters() }
                            },
                        )
                    }
                }
                ui.line?.let { (words, red) ->
                    item(key = "line", span = { GridItemSpan(maxLineSpan) }) {
                        Text(words, style = Look.body.copy(color = if (red) Palette.Error else Palette.Ink2))
                    }
                }
                items(ui.photos.orEmpty(), key = { it.assetId }) { photo ->
                    val chosen = ui.isSelected(photo)
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .aspectRatio(1f)
                            .clip(RoundedCornerShape(12.dp))
                            .clickable {
                                if (ui.selecting) {
                                    book.toggleSelected(photo)
                                } else {
                                    showing = photo
                                }
                            }
                            .semantics {
                                contentDescription = PhotosWords.taken(photo.takenOn) ?: "Photo"
                                if (ui.selecting) selected = chosen
                            },
                    ) {
                        HubThumb(calls = calls, assetId = photo.assetId, side = 160.dp, modifier = Modifier.fillMaxSize())
                        if (chosen) {
                            Box(
                                Modifier
                                    .fillMaxSize()
                                    .border(BorderStroke(3.dp, Palette.Accent), RoundedCornerShape(12.dp)),
                            )
                        }
                        if (ui.selecting) {
                            Icon(
                                if (chosen) Icons.Filled.CheckCircle else Icons.Outlined.Circle,
                                contentDescription = null,
                                tint = if (chosen) Palette.Accent else Palette.White,
                                modifier = Modifier
                                    .align(Alignment.TopEnd)
                                    .padding(6.dp)
                                    .size(24.dp)
                                    .background(if (chosen) Palette.White else Palette.Ink.copy(alpha = 0.18f), CircleShape),
                            )
                        }
                        if (photo.isFavorite) {
                            Icon(
                                Icons.Filled.Star,
                                contentDescription = null,
                                tint = Palette.White,
                                modifier = Modifier
                                    .align(Alignment.BottomStart)
                                    .padding(6.dp)
                                    .size(16.dp),
                            )
                        }
                    }
                }
                if (ui.failure != null && !ui.photos.isNullOrEmpty()) {
                    item(key = "failure", span = { GridItemSpan(maxLineSpan) }) {
                        Text(ui.failure!!, style = Look.small.copy(color = Palette.Error))
                    }
                }
                if (ui.hasMore) {
                    item(key = "more", span = { GridItemSpan(maxLineSpan) }) {
                        QuietOutlineButton(
                            text = if (ui.readingMore) PhotosWords.CATCHING_UP_WAIT else PhotosWords.SHOW_MORE,
                            onClick = { if (!ui.readingMore) scope.launch { book.showMore() } },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }

        if (ui.selecting) {
            HorizontalDivider(color = Palette.Line)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Palette.Sheet)
                    .navigationBarsPadding()
                    .padding(horizontal = 20.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                (ui.addingLine ?: ui.selected.takeIf { it.isNotEmpty() }?.let { PhotosWords.chosen(it.size) })?.let {
                    Text(it, style = Look.small)
                }
                Box(Modifier.fillMaxWidth()) {
                    PrimarySunButton(
                        text = PhotosWords.addSelected(ui.selected.size),
                        enabled = ui.selected.isNotEmpty() && ui.progress == null && targets.isNotEmpty(),
                        onClick = { choosing = true },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    CollectionMenu(expanded = choosing, targets = targets, onDismiss = { choosing = false }, onChoose = ::addSelected)
                }
            }
        }
    }

    showing?.let { photo ->
        HubPhotoLightbox(
            model = model,
            calls = calls,
            photo = photo,
            targets = targets,
            onDismiss = { showing = null },
        )
    }
}

/** A menu of the collections photos can go in (those not full), as the iPhone's. */
@Composable
private fun CollectionMenu(expanded: Boolean, targets: List<PhotoCollection>, onDismiss: () -> Unit, onChoose: (PhotoCollection) -> Unit) {
    DropdownMenu(expanded = expanded, onDismissRequest = onDismiss, containerColor = Palette.Sheet) {
        targets.forEach { c ->
            DropdownMenuItem(text = { Text(c.title, style = Look.body) }, onClick = { onChoose(c) })
        }
    }
}

/** An album's chip: its name and how many photos it has ("24 photos"); All photos has no count. */
@Composable
private fun AlbumChip(title: String, line: String?, on: Boolean, onClick: () -> Unit) {
    val haptics = org.homefellow.app.design.rememberHaptics()
    Surface(
        onClick = { if (!on) haptics.selection(); onClick() },
        shape = RoundedCornerShape(50),
        color = if (on) Palette.Ink else Palette.Sheet,
        border = if (on) null else BorderStroke(1.dp, Palette.Line),
        modifier = Modifier
            .heightIn(min = 44.dp)
            .semantics { selected = on },
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
            verticalArrangement = Arrangement.Center,
        ) {
            Text(title, style = Look.onest(15.sp, FontWeight.SemiBold, if (on) Palette.Sheet else Palette.Ink), maxLines = 1)
            line?.let { Text(it, style = Look.onest(12.sp, FontWeight.Normal, (if (on) Palette.Sheet else Palette.Ink).copy(alpha = 0.75f))) }
        }
    }
}

/** The home library's filters: the search field (when the whole library can be searched), the people, a year, Favorites. */
@Composable
private fun LibraryFilters(
    ui: HomeLibraryUi,
    text: String,
    years: List<Int>,
    onText: (String) -> Unit,
    onSearch: () -> Unit,
    onPerson: (String) -> Unit,
    onYear: (Int?) -> Unit,
    onFavorites: (Boolean) -> Unit,
    onClear: () -> Unit,
) {
    var yearsOpen by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(bottom = 4.dp)) {
        if (ui.librarySearchEnabled) {
            OutlinedTextField(
                value = text,
                onValueChange = onText,
                placeholder = { Text(PhotosWords.SEARCH_PROMPT, style = Look.body.copy(color = Palette.Ink3)) },
                leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null, tint = Palette.Ink3) },
                singleLine = true,
                textStyle = Look.body,
                shape = RoundedCornerShape(50),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { onSearch() }),
                colors = OutlinedTextFieldDefaults.colors(
                    focusedContainerColor = Palette.Sheet,
                    unfocusedContainerColor = Palette.Sheet,
                    focusedBorderColor = Palette.Accent,
                    unfocusedBorderColor = Palette.Line,
                ),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (ui.people.isNotEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .semantics { contentDescription = PhotosWords.PEOPLE },
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                ui.people.forEach { person ->
                    LibraryChip(person.name, on = ui.filter.has(person.id)) { onPerson(person.id) }
                }
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box {
                LibraryChip(PhotosWords.year(ui.filter.year), on = ui.filter.year != null) { yearsOpen = true }
                DropdownMenu(expanded = yearsOpen, onDismissRequest = { yearsOpen = false }) {
                    DropdownMenuItem(text = { Text(PhotosWords.ANY_YEAR, style = Look.body) }, onClick = {
                        yearsOpen = false
                        onYear(null)
                    })
                    years.forEach { y ->
                        DropdownMenuItem(text = { Text(y.toString(), style = Look.body) }, onClick = {
                            yearsOpen = false
                            onYear(y)
                        })
                    }
                }
            }
            LibraryChip(PhotosWords.FAVORITES, on = ui.filter.favorites) { onFavorites(!ui.filter.favorites) }
            if (ui.filter.narrows(ui.librarySearchEnabled)) {
                TextButton(onClick = onClear) {
                    Text(PhotosWords.CLEAR_FILTERS, style = Look.heading.copy(color = Palette.Accent))
                }
            }
        }
    }
}

/** A chip that's on or off: a person, a year, Favorites. */
@Composable
private fun LibraryChip(label: String, on: Boolean, onClick: () -> Unit) {
    val haptics = org.homefellow.app.design.rememberHaptics()
    FilterChip(
        selected = on,
        onClick = { if (!on) haptics.selection(); onClick() },
        label = { Text(label, style = Look.onest(14.sp, FontWeight.Medium, if (on) Palette.OnAccent else Palette.Ink)) },
        colors = FilterChipDefaults.filterChipColors(
            selectedContainerColor = Palette.Accent,
            containerColor = Palette.Sheet,
        ),
        border = BorderStroke(1.dp, if (on) Palette.Accent else Palette.Line),
        modifier = Modifier.heightIn(min = 40.dp),
    )
}

/**
 * A home library photo larger, with when it was taken, "Photos from the home hub", and **Add to collection** (a menu
 * of the collections that aren't full; not offered when there are none).
 */
@Composable
private fun HubPhotoLightbox(
    model: HomeModel,
    calls: HubPhotosCalls,
    photo: HubPhoto,
    targets: List<PhotoCollection>,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var choosing by remember { mutableStateOf(false) }
    var adding by remember { mutableStateOf(false) }

    fun add(collection: PhotoCollection) {
        choosing = false
        adding = true
        scope.launch {
            try {
                val note = addHubPhoto(context, model, calls, photo, collection)
                note.entry?.let { entry ->
                    ListsActions.showUndoOrToast(model, isChild = false, message = note.words, entry = entry)
                } ?: model.showToast(note.words)
                if (note.done) onDismiss()
            } finally {
                adding = false
            }
        }
    }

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
                HubThumb(
                    calls = calls,
                    assetId = photo.assetId,
                    side = 720.dp,
                    size = HubPhotoSize.Display,
                    fit = true,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 240.dp, max = 520.dp)
                        .clip(RoundedCornerShape(14.dp)),
                )
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    PhotosWords.taken(photo.takenOn)?.let { Text(it, style = Look.body) }
                    Text(PhotosWords.LIBRARY_LINE, style = Look.small)
                }
                Spacer(Modifier.size(4.dp))
                if (targets.isNotEmpty()) {
                    Box(Modifier.fillMaxWidth()) {
                        PrimarySunButton(
                            text = if (adding) PhotosWords.ADDING else PhotosWords.ADD_TO_COLLECTION,
                            enabled = !adding,
                            onClick = { choosing = true },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        CollectionMenu(expanded = choosing, targets = targets, onDismiss = { choosing = false }, onChoose = ::add)
                    }
                }
            }
        }
    }
}

/** What adding a home library photo said: the words, the entry to undo, and whether it's done with. */
internal data class LibraryAddNote(val words: String, val entry: String? = null, val done: Boolean = true)

/**
 * [photo]'s pick: fetched at `display` size (else the thumbnail), made a small proof, with its library reference
 * (`immich:<id>`) so every phone sees it, at home or not. Null for a photo that couldn't be made a proof; throws when
 * the hub doesn't give it (away from home). The caller removes the proof once it's picked.
 */
internal suspend fun libraryPick(context: Context, calls: HubPhotosCalls, photo: HubPhoto): NewPhotoPick? {
    val fetched = HubPhotoFiles.fetch(context, calls, photo.assetId, HubPhotoSize.Display)
        ?: HubPhotoFiles.fetch(context, calls, photo.assetId, HubPhotoSize.Thumb)
        ?: throw CoreRefusal("no_answer", "the home hub didn't give the photo", null)
    val proof = withContext(Dispatchers.IO) {
        runCatching { PhotosProof.make(fetched, File(context.cacheDir, "photo-proofs")) }.getOrNull()
    } ?: return null
    return NewPhotoPick(path = proof.path, refKey = photo.sourceRef, takenOn = photo.takenOn ?: proof.takenOn)
}

/** Adds [photo] to [collection] ([libraryPick]), saying what happened. */
internal suspend fun addHubPhoto(
    context: Context,
    model: HomeModel,
    calls: HubPhotosCalls,
    photo: HubPhoto,
    collection: PhotoCollection,
): LibraryAddNote {
    val pick = try {
        libraryPick(context, calls, photo)
    } catch (_: CoreRefusal) {
        return LibraryAddNote(PhotosWords.HUB_UNREACHABLE, done = false)
    } ?: return LibraryAddNote(PhotosWords.pickFailed(CoreRefusal("unreadable", "", null)), done = false)
    return try {
        val saved = PhotosCalls(model.photosDoor()).addPick(collection, pick)
        if (saved.entry == null) LibraryAddNote(PhotosWords.ALREADY_HERE) else LibraryAddNote(PhotosWords.addedTo(collection.title), saved.entry)
    } catch (e: CoreRefusal) {
        LibraryAddNote(PhotosWords.pickFailed(e), done = false)
    } finally {
        pick.path?.let { path -> withContext(Dispatchers.IO) { File(path).delete() } }
    }
}

/**
 * Choosing a collection to save shared photos in (Save to Photos): the collections they can go in (not full), each
 * with its line. A grown-up can make one here with New collection ([offerNew]), and the photos go into it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun CollectionChooserSheet(
    model: HomeModel,
    state: HomeState,
    title: String,
    line: String?,
    busyLine: String? = null,
    offerNew: Boolean = true,
    onChoose: (PhotoCollection) -> Unit,
    onDismiss: () -> Unit,
) {
    val calls = remember(model) { PhotosCalls(model.photosDoor()) }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var collections by remember { mutableStateOf<List<PhotoCollection>?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }
    var making by remember { mutableStateOf(false) }
    // A collection just made here, by id: the photos go into it once it's read.
    var made by remember { mutableStateOf<String?>(null) }
    val canManage = PhotosAccess.canManage(state)

    LaunchedEffect(made) {
        try {
            val all = calls.collections()
            collections = all.filter { !it.isFull }
            failure = null
            made?.let { id -> all.firstOrNull { it.id == id }?.let(onChoose) }
        } catch (_: CoreRefusal) {
            failure = PhotosWords.COULDNT_LOAD
        }
    }

    ModalBottomSheet(
        onDismissRequest = { if (busyLine == null) onDismiss() },
        sheetState = sheetState,
        containerColor = Palette.Cream,
        scrimColor = SheetScrim.color(),
        dragHandle = null,
    ) {
        AppSheetContainer(
            title = title,
            onDismiss = { if (busyLine == null) onDismiss() },
            modifier = Modifier.navigationBarsPadding(),
        ) {
            line?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
            busyLine?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
            failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
            val list = collections
            if (list != null && list.isEmpty()) {
                Text(PhotosWords.NO_COLLECTIONS + ".", style = Look.lead)
            }
            LazyColumn(
                modifier = Modifier.heightIn(max = 460.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(list.orEmpty(), key = { it.id }) { c ->
                    Surface(
                        onClick = { onChoose(c) },
                        enabled = busyLine == null,
                        shape = RoundedCornerShape(24.dp),
                        color = Palette.White,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            modifier = Modifier.padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            PhotoThumb(
                                file = c.cover,
                                side = 48.dp,
                                modifier = Modifier
                                    .size(48.dp)
                                    .clip(RoundedCornerShape(10.dp)),
                            )
                            Column(Modifier.weight(1f)) {
                                Text(c.title, style = Look.item, maxLines = 2, overflow = TextOverflow.Ellipsis)
                                Text(
                                    PhotosWords.line(c),
                                    style = Look.small,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }
            if (offerNew && canManage) {
                QuietOutlineButton(
                    text = PhotosWords.NEW_COLLECTION,
                    onClick = { making = true },
                    enabled = busyLine == null,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            Spacer(Modifier.size(4.dp))
        }
    }

    if (making) {
        PhotoCollectionEditorDialog(
            calls = calls,
            target = CollectionEditorTarget.New(PhotoCollectionKind.Collection),
            thisYear = state.today().year,
            onDismiss = { making = false },
            onSaved = { saved, _ ->
                making = false
                made = saved.id
            },
        )
    }
}
