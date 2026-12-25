package org.homefellow.app.app

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.filled.Add
import androidx.compose.ui.semantics.heading
import kotlinx.coroutines.launch
import org.homefellow.app.family.ListsWords
import org.homefellow.app.settings.HouseholdAppsPage
import android.content.SharedPreferences
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Search
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.edit
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.design.PageHeading
import org.homefellow.app.family.ListSummary
import org.homefellow.app.family.ListsActions
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.outlined.SwapHoriz
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.SheetScrim
import org.homefellow.app.screen.Ink

/** Only permitted destinations enter the layout. Preference keys can reorder them, never add one. */
internal class AppLayout<T>(
    items: List<ShellItem<T>>,
    favorites: String,
    capacity: Int,
    expanded: Boolean = false,
) {
    private val core = items.filter { it.appKey == null }
    private val apps = items.filter { it.appKey != null }
    private val ordered = (favorites.split(',').mapNotNull { key -> apps.find { it.appKey == key } } + apps)
        .distinctBy { it.id }
    private val slots = (capacity - if (apps.isEmpty() && core.size <= capacity) 0 else 1).coerceAtLeast(0)
    val primary = if (expanded) core else core.take(slots)
    val shortcuts = if (expanded) ordered else ordered.take((slots - core.size).coerceIn(0, 2))
    val picker = core.drop(primary.size) + apps

    fun inPicker(id: T) = picker.any { it.id == id } && shortcuts.none { it.id == id }
}

/** Anchor to the actual button. A short menu needs no second layout of the page or full-screen scrim. */
@Composable
internal fun <T> AppMenu(
    expanded: Boolean,
    items: List<ShellItem<T>>,
    selection: T?,
    choose: (T) -> Unit,
    close: () -> Unit,
    phone: Boolean = false,
    wall: Boolean = false,
    favorites: String = "",
    save: ((String) -> Unit)? = null,
) {
    var editing by remember { mutableStateOf(false) }
    val searchable = items.size >= 7
    if (editing || (expanded && searchable)) {
        AppPicker(items, selection, choose, close = { editing = false; close() }, phone, wall, favorites, save,
            editOnly = editing)
        return
    }

    val ink = if (wall) Ink.ink() else Palette.Ink
    val sheet = if (wall) Ink.sheet() else Palette.White
    DropdownMenu(
        expanded = expanded, onDismissRequest = close, containerColor = sheet,
        shape = RoundedCornerShape(18.dp),
    ) {
        items.forEach { app ->
            val current = app.id == selection
            DropdownMenuItem(
                text = { Text(app.label, style = if (wall) Look.heading else Look.item, color = ink) },
                leadingIcon = { Icon(app.icon, null, tint = ink) },
                trailingIcon = if (current) ({ Icon(Icons.Filled.Check, null, tint = ink) }) else null,
                modifier = Modifier.widthIn(min = if (wall) 224.dp else 200.dp)
                    .heightIn(min = if (wall) 60.dp else 52.dp).semantics { selected = current },
                onClick = {
                    close()
                    if (!current) choose(app.id)
                },
            )
        }
        if (!wall && save != null && items.count { it.appKey != null } >= 2) {
            HorizontalDivider(color = Palette.Line)
            DropdownMenuItem(
                text = { Text("Edit shortcuts", style = Look.item, color = ink) },
                leadingIcon = { Icon(Icons.Outlined.SwapHoriz, null, tint = ink) },
                onClick = { close(); editing = true },
            )
        }
    }
}

/** Only a long list with search or a personal shortcut editor needs the larger picker. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun <T> AppPicker(
    items: List<ShellItem<T>>,
    selection: T?,
    choose: (T) -> Unit,
    close: () -> Unit,
    phone: Boolean = false,
    wall: Boolean = false,
    favorites: String = "",
    save: ((String) -> Unit)? = null,
    editOnly: Boolean,
) {
    if (items.isEmpty() || (editOnly && (wall || save == null || items.count { it.appKey != null } < 2))) {
        LaunchedEffect(Unit) { close() }
        return
    }
    val ink = if (wall) Ink.ink() else Palette.Ink
    val paper = if (wall) Ink.paper() else Palette.Cream
    val sheet = if (wall) Ink.sheet() else Palette.Sheet
    val apps = items.filter { it.appKey != null }
    val pins = AppLayout(apps, favorites, 3).shortcuts
    val keys = items.map { it.id }
    var editing by remember(keys) { mutableStateOf(editOnly) }
    var pending by remember(keys) { mutableStateOf<ShellItem<T>?>(null) }
    var query by remember(keys) { mutableStateOf("") }
    val shape = RoundedCornerShape(16.dp)
    fun finish() {
        if (editOnly) { close(); return }
        pending = null
        editing = false
        query = ""
    }
    fun update(shortcuts: List<ShellItem<T>>) {
        save?.invoke(shortcuts.mapNotNull { it.appKey }.joinToString(","))
        finish()
    }
    val content: @Composable () -> Unit = {
        // Keep the title and Back button still as the shortcut grid gives way to the two choices.
        val density = LocalDensity.current
        var gridHeight by remember(keys, density) { mutableIntStateOf(0) }
        val size = when {
            !editing -> Modifier
            pending == null -> Modifier.onSizeChanged { gridHeight = it.height }
            else -> Modifier.heightIn(min = with(density) { gridHeight.toDp() })
        }
        Column(
            Modifier.fillMaxWidth().then(size).padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    if (editing) "Edit shortcuts" else "Apps",
                    style = Look.gloock(if (wall) 32.sp else 26.sp, ink),
                    modifier = Modifier.weight(1f),
                )
                IconButton(
                    onClick = { if (pending != null) pending = null else if (editing) finish() else close() },
                    modifier = Modifier.background(paper, CircleShape),
                ) {
                    if (pending != null) Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back", tint = ink)
                    else Icon(Icons.Filled.Close, if (editing) "Cancel" else "Close", tint = ink)
                }
            }
            val replacement = pending
            if (replacement != null) {
                Column(
                    Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text("Which shortcut should " + replacement.label + " replace?", color = ink, style = Look.body)
                    pins.forEach { pin ->
                        TextButton(
                            onClick = { update(pins.map { if (it.id == pin.id) replacement else it }) },
                            modifier = Modifier.fillMaxWidth().background(paper, shape),
                        ) {
                            Icon(pin.icon, null, tint = ink)
                            Spacer(Modifier.width(8.dp))
                            Text(pin.label, color = ink, style = Look.heading)
                        }
                    }
                }
            } else {
                if (editing) {
                    Text("Choose an app to pin on this device. Tap a numbered app to swap the order.", color = ink, style = Look.body)
                } else if (items.size >= 7) {
                    OutlinedTextField(
                        value = query, onValueChange = { query = it }, singleLine = true, shape = shape,
                        placeholder = { Text("Find an app") }, modifier = Modifier.fillMaxWidth(),
                    )
                }
                val visible = (if (editing) apps else items).filter {
                    it.label.contains(query, ignoreCase = true) || it.appKey?.contains(query, ignoreCase = true) == true
                }
                if (visible.isEmpty()) Text("No matching apps", color = ink, style = Look.body)
                val columns = when {
                    LocalDensity.current.fontScale > 1.4f -> 1
                    wall || items.size <= 4 -> 2
                    else -> 3
                }
                LazyVerticalGrid(
                    columns = GridCells.Fixed(columns),
                    modifier = Modifier.fillMaxWidth().weight(1f, fill = false),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(visible) { item ->
                        val rank = if (editing) pins.indexOfFirst { it.id == item.id } else -1
                        val current = !editing && item.id == selection
                        val color = item.tileColor()
                        Column(
                            Modifier.clip(shape)
                                .background(if (rank >= 0) Palette.SunPale else if (current) paper else Color.Transparent)
                                .then(if (current) Modifier.border(1.5.dp, ink, shape) else Modifier)
                                .clickable(role = Role.Button) {
                                    when {
                                        !editing -> {
                                            close()
                                            choose(item.id)
                                        }
                                        rank >= 0 -> update(pins.reversed())
                                        else -> pending = item
                                    }
                                }
                                .semantics {
                                    selected = current
                                    if (rank >= 0) stateDescription = "Shortcut " + (rank + 1)
                                }
                                .padding(vertical = 10.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Box(Modifier.size(if (wall) 60.dp else 50.dp).background(color, shape), contentAlignment = Alignment.Center) {
                                Icon(item.icon, null, Modifier.size(if (wall) 30.dp else 25.dp), tint = Palette.FixedInk)
                                if (rank >= 0) Box(
                                    Modifier.align(Alignment.TopEnd).offset(7.dp, (-5).dp).size(21.dp).background(ink, CircleShape),
                                    contentAlignment = Alignment.Center,
                                ) { Text((rank + 1).toString(), color = sheet, fontSize = 12.sp) }
                            }
                            Text(item.label, textAlign = TextAlign.Center, style = Look.onest(if (wall) 19.sp else 15.sp, FontWeight.SemiBold, ink))
                        }
                    }
                }
                if (!wall && save != null && apps.size >= 2 && !editing) {
                    TextButton(
                        onClick = {
                            query = ""
                            editing = true
                        },
                        modifier = Modifier.fillMaxWidth().background(paper, shape),
                    ) { Text("Edit shortcuts", color = ink, style = Look.heading) }
                }
            }
        }
    }
    if (phone) {
        ModalBottomSheet(onDismissRequest = close, containerColor = sheet, scrimColor = SheetScrim.color()) { content() }
    } else {
        Dialog(onDismissRequest = { if (pending != null) pending = null else if (editing) finish() else close() }) {
            Surface(shape = RoundedCornerShape(24.dp), color = sheet, contentColor = ink) { content() }
        }
    }
}

private fun ShellItem<*>.tileColor() = when (appKey) {
    "lists" -> Palette.Fills[1]
    "chores" -> Palette.Fills[2]
    "contacts" -> Palette.Fills[3]
    "photos" -> Palette.Fills[4]
    else -> Palette.fillFor(appKey ?: label)
}

@Composable
internal fun rememberAppFavorites(): String {
    val prefs = LocalContext.current.getSharedPreferences("navigation", Context.MODE_PRIVATE)
    var keys by remember(prefs) { mutableStateOf(prefs.getString("favoriteApps", "").orEmpty()) }
    DisposableEffect(prefs) {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { p, key ->
            if (key == "favoriteApps") keys = p.getString(key, "").orEmpty()
        }
        prefs.registerOnSharedPreferenceChangeListener(listener)
        onDispose { prefs.unregisterOnSharedPreferenceChangeListener(listener) }
    }
    return keys
}

internal val RailPlace.libraryDetail: String get() = app?.detail.orEmpty()

internal fun ShellItem<RailPlace>.matches(search: String) =
    label.contains(search, ignoreCase = true) || id.libraryDetail.contains(search, ignoreCase = true)

internal fun HomeState.discoverApps(): List<RailPlace> =
    RailPlace.entries.filter { it.app in deviceApps.discoverable }

internal fun listLinks(lists: List<ListSummary>, search: String) =
    if (search.isEmpty()) lists.filter { it.toGet > 0 }.take(3)
    else lists.filter { it.name.contains(search, ignoreCase = true) }

@Composable
internal fun AppLibrary(state: HomeState, model: HomeModel) {
    val favorites = rememberAppFavorites()
    val apps = state.availablePlaces().filter { it.appKey != null }.map { it.item(false) }
    val ordered = AppLayout(apps, favorites, apps.size, expanded = true).shortcuts
    var editing by remember { mutableStateOf(false) }
    var query by remember(state.tabRetapNonce) { mutableStateOf("") }
    val search = query.trim()
    val visible = ordered.filter { it.matches(search) }
    val discover = state.discoverApps().map { it.item(false) }
    val more = discover.filter { it.matches(search) }
    val scope = rememberCoroutineScope()
    var proposed by remember(state.householdId, state.canManageHouseholdApps) { mutableStateOf<RailPlace?>(null) }
    var enabling by remember { mutableStateOf(false) }
    var managing by remember(state.tabRetapNonce, state.canManageHouseholdApps) { mutableStateOf(false) }
    var lists by remember(state.householdId, state.thisPersonId, state.listsEnabled) {
        mutableStateOf(emptyList<ListSummary>())
    }
    LaunchedEffect(state.householdId, state.thisPersonId, state.listsEnabled, state.coreRevision) {
        if (state.listsEnabled) {
            lists = try {
                ListsActions.loadLists(model)
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Exception) {
                emptyList()
            }
        }
    }
    val matches = listLinks(lists, search)
    val tablet = LocalWindowTier.current.hasRail
    if (managing && state.canManageHouseholdApps) {
        BackHandler { managing = false }
        Box(Modifier.fillMaxSize().statusBarsPadding()) { HouseholdAppsPage(model) { managing = false } }
        return
    }
    Column(Modifier.fillMaxSize().statusBarsPadding(), horizontalAlignment = Alignment.CenterHorizontally) {
        PageHeading("Apps") {
            if (tablet && apps.size > 1) {
                TextButton(onClick = { editing = true }) { Text("Shortcuts", color = Palette.Ink) }
            }
            if (state.canManageHouseholdApps) {
                IconButton(onClick = { managing = true }) { Icon(Icons.Outlined.Settings, "Manage apps", tint = Palette.Ink) }
            }
        }
        OutlinedTextField(
            value = query, onValueChange = { query = it },
            modifier = Modifier.widthIn(max = 760.dp).fillMaxWidth().padding(horizontal = 16.dp), singleLine = true,
            placeholder = { Text(if (state.listsEnabled) "Search apps and lists" else "Search apps") },
            leadingIcon = { Icon(Icons.Outlined.Search, null) },
            trailingIcon = if (query.isEmpty()) null else {
                { IconButton(onClick = { query = "" }) { Icon(Icons.Filled.Close, "Clear search") } }
            },
            shape = RoundedCornerShape(20.dp),
        )
        LazyVerticalGrid(
            columns = GridCells.Adaptive((150 * LocalDensity.current.fontScale.coerceAtLeast(1f)).dp),
            modifier = Modifier.widthIn(max = 760.dp).fillMaxWidth().weight(1f).imePadding(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (visible.isEmpty() && matches.isEmpty() && more.isEmpty()) {
                item(span = { GridItemSpan(maxLineSpan) }) {
                    Text(
                        if (search.isEmpty()) "No apps enabled" else "No matches",
                        style = Look.heading, color = Palette.Ink2, modifier = Modifier.padding(vertical = 28.dp),
                        textAlign = TextAlign.Center,
                    )
                }
            }
            items(visible, key = { it.id }) { app ->
                Column(
                    Modifier.clip(RoundedCornerShape(18.dp)).background(Palette.White).clickable(role = Role.Button) {
                        if (app.id == RailPlace.Lists) model.presentation.lists.openList.value = null
                        model.navigation.navigateToPlace(app.id)
                    }.padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    AppTileIcon(app)
                    Text(app.label, style = Look.item, color = Palette.Ink)
                    Text(app.id.libraryDetail, style = Look.small, color = Palette.Ink2, minLines = 2)
                }
            }
            if (matches.isNotEmpty()) {
                item(span = { GridItemSpan(maxLineSpan) }) { LibraryHeading(if (search.isEmpty()) "Active lists" else "Lists") }
            }
            items(matches, key = { it.id }, span = { GridItemSpan(maxLineSpan) }) { list ->
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(Palette.White)
                        .clickable(role = Role.Button) {
                            model.presentation.lists.openList.value = list.id
                            model.navigation.navigateToPlace(RailPlace.Lists)
                        }.padding(16.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.Outlined.Checklist, null, tint = Palette.Ink2)
                    Text(list.name, Modifier.weight(1f), style = Look.item, color = Palette.Ink)
                    if (list.isPrivate) Icon(Icons.Outlined.Lock, "Private", Modifier.size(18.dp), tint = Palette.Ink2)
                    Text(ListsWords.toGet(list.toGet), style = Look.small, color = Palette.Ink2)
                }
            }
            if (more.isNotEmpty()) {
                item(span = { GridItemSpan(maxLineSpan) }) { LibraryHeading("Add to your household") }
            }
            items(more, key = { it.id }, span = { GridItemSpan(maxLineSpan) }) { app ->
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(Palette.White)
                        .clickable(enabled = !enabling, role = Role.Button) { proposed = app.id }.padding(14.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    AppTileIcon(app)
                    Column(Modifier.weight(1f)) {
                        Text(app.label, style = Look.item, color = Palette.Ink)
                        Text(app.id.libraryDetail, style = Look.small, color = Palette.Ink2)
                    }
                    Icon(Icons.Filled.Add, "Turn on", tint = Palette.Ink)
                }
            }
        }
    }
    discover.find { it.id == proposed }?.let { app ->
        AlertDialog(
            onDismissRequest = { proposed = null },
            title = { Text("Turn on ${app.label}?") },
            text = {
                Text(if (app.id == RailPlace.AddressBook)
                    "Everyone in your household can use the address book on personal devices. Contacts stay off shared devices and Family Screens."
                else "This turns on ${app.label} for your household. You can turn it off again in household settings.")
            },
            confirmButton = {
                TextButton(onClick = {
                    proposed = null
                    enabling = true
                    scope.launch {
                        try {
                            if (model.turnOnHouseholdApp(requireNotNull(app.id.app))) {
                                if (app.id == RailPlace.Lists) model.presentation.lists.openList.value = null
                                model.navigation.navigateToPlace(app.id)
                            }
                        } catch (e: kotlinx.coroutines.CancellationException) {
                            throw e
                        } catch (_: Exception) {
                            model.showToast("Couldn't turn on ${app.label}. Try again.")
                        } finally {
                            enabling = false
                        }
                    }
                }) { Text("Turn on") }
            },
            dismissButton = { TextButton(onClick = { proposed = null }) { Text("Cancel") } },
        )
    }
    if (editing) {
        val prefs = LocalContext.current.getSharedPreferences("navigation", Context.MODE_PRIVATE)
        AppPicker(apps, null, model.navigation::navigateToPlace, close = { editing = false }, favorites = favorites,
            save = { prefs.edit { putString("favoriteApps", it) } }, editOnly = true)
    }
}

@Composable
private fun AppTileIcon(app: ShellItem<RailPlace>) {
    Box(Modifier.size(46.dp).background(app.tileColor(), RoundedCornerShape(14.dp)), contentAlignment = Alignment.Center) {
        Icon(app.icon, null, Modifier.size(24.dp), tint = Palette.FixedInk)
    }
}

@Composable
private fun LibraryHeading(text: String) {
    Text(text, Modifier.padding(top = 8.dp).semantics { heading() }, style = Look.heading, color = Palette.Ink)
}
