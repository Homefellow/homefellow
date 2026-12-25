package org.homefellow.app.contacts

import org.homefellow.app.design.PageHeading
import org.homefellow.app.design.PageAdd
import org.homefellow.app.design.PageLayout
import org.homefellow.app.design.indexRow
import org.homefellow.app.design.scrollFoot
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.ContactMail
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.VerticalDivider
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.adaptive.layout.AnimatedPane
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffoldRole
import androidx.compose.material3.adaptive.navigation.NavigableListDetailPaneScaffold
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.refusalCode
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.EmptyLine
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.SectionHeading
import org.homefellow.app.family.ListsActions
import org.homefellow.app.home.launchExternalIntent

/** The Home tab's way into the address book. */
@Composable
fun AddressBookRow(onClick: () -> Unit) {
    AppCard(onClick = onClick, contentPadding = PaddingValues(0.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 54.dp)
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Icon(Icons.Outlined.ContactMail, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(22.dp))
            Text(ContactsWords.TITLE, style = Look.item, modifier = Modifier.weight(1f))
            Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(20.dp))
        }
    }
}

/** What the editor is open for. */
private sealed interface EditorTarget {
    data object New : EditorTarget
    data class Existing(val contact: Contact) : EditorTarget
}

/**
 * The address book, pushed inside the Home tab (its bar or rail still showing): the households with a search, the
 * filter chips (Missing an address, On the list, every tag), the year's card list under "Holiday cards", and each
 * household's card toggles; a household's page; and adding, changing, removing (with Undo), importing and exporting.
 * On a tablet the list and the household sit side by side, as on an iPad. A child's phone reads and exports only.
 * Never on a family screen.
 */
@OptIn(androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)
@Composable
fun ContactsFullScreen(model: HomeModel, onBack: () -> Unit) {
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
        ContactsPanes(model, onBack, maxWidth)
    }
}

@OptIn(androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)
@Composable
private fun ContactsPanes(model: HomeModel, onBack: () -> Unit, contentWidth: androidx.compose.ui.unit.Dp) {
    // On the paper: the phone's tab bar takes it too (anc-001).
    org.homefellow.app.design.BarGround.Say(org.homefellow.app.design.Ground.Paper)
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()
    val canChange = ContactsAccess.canChange(state)
    val calls = remember(model) { ContactsCalls(model.contactsDoor()) }
    val book = remember(calls) { ContactsBook(calls, state.today()) }
    val ui by book.state.collectAsState()
    val window = org.homefellow.app.app.LocalWindowTier.current
    val tier = if (PageLayout.split(contentWidth, androidx.compose.ui.platform.LocalDensity.current.fontScale, window.listPaneWidth))
        window else org.homefellow.app.app.WindowTier.Compact
    // Material's list-detail scaffold and its navigator: on a phone the household pushed over the list, with
    // predictive back; from expanded the household beside it (the first to begin).
    val navigator = rememberListDetailPaneScaffoldNavigator<String>(
        scaffoldDirective = org.homefellow.app.app.paneDirective(tier, contentWidth),
    )
    val twoPane = navigator.scaffoldDirective.maxHorizontalPartitions > 1
    val openId = navigator.currentDestination?.takeIf { it.pane == ListDetailPaneScaffoldRole.Detail }?.contentKey
    fun open(id: String?) {
        scope.launch {
            if (id == null) navigator.navigateBack() else navigator.navigateTo(ListDetailPaneScaffoldRole.Detail, id)
        }
    }
    var editor by remember { mutableStateOf<EditorTarget?>(null) }
    var removing by remember { mutableStateOf<Contact?>(null) }
    var importing by remember { mutableStateOf<CsvFile?>(null) }
    var exporting by remember { mutableStateOf(false) }

    // Typing waits a moment before asking; everything else asks at once.
    var lastQuery by remember { mutableStateOf(ui.query) }
    LaunchedEffect(state.coreRevision, ui.year, ui.tag, ui.missingOnly, ui.onListOnly, ui.query) {
        if (ui.query != lastQuery) {
            delay(250L)
            lastQuery = ui.query
        }
        book.load()
    }
    // A chosen household the filters no longer keep lets go, as on the iPad.
    LaunchedEffect(ui.shown, twoPane) {
        val sel = openId
        if (twoPane && sel != null && ui.loaded && ui.shown.none { it.id == sel }) open(null)
    }

    val pickCsv = rememberCsvPicker { importing = it }

    fun toggle(contact: Contact, t: CardToggle, on: Boolean) {
        scope.launch {
            try {
                book.setCard(contact, t, on, state.today())
            } catch (e: CoreRefusal) {
                model.showToast(ContactsWords.saveRefusal(e))
            }
        }
    }

    fun remove(c: Contact) {
        scope.launch {
            try {
                val saved = calls.remove(c.id)
                if (openId == c.id) open(null)
                ListsActions.showUndoOrToast(model, isChild = false, message = ContactsWords.removedNote(c.label), entry = saved.entry)
            } catch (e: CoreRefusal) {
                model.showToast(ContactsWords.saveRefusal(e))
            }
        }
    }

    val list: @Composable (Modifier) -> Unit = { modifier ->
        ContactsListPane(
            model = model,
            ui = ui,
            book = book,
            canChange = canChange,
            twoPane = twoPane,
            selectedId = if (twoPane) openId ?: ui.shown.firstOrNull()?.id else null,
            onBack = onBack,
            onAdd = { editor = EditorTarget.New },
            onImport = pickCsv,
            onExport = { exporting = true },
            onOpen = { open(it.id) },
            onToggle = ::toggle,
            onEdit = { editor = EditorTarget.Existing(it) },
            onRemove = { removing = it },
            modifier = modifier,
        )
    }
    val page: @Composable (String, Boolean) -> Unit = { id, embedded ->
        ContactPage(
            model = model,
            state = state,
            calls = calls,
            contactId = id,
            initial = ui.all.firstOrNull { it.id == id },
            canChange = canChange,
            embedded = embedded,
            onBack = { open(null) },
            onEdit = { editor = EditorTarget.Existing(it) },
            onRemove = { removing = it },
        )
    }

    NavigableListDetailPaneScaffold(
        navigator = navigator,
        listPane = {
            AnimatedPane {
                Row(Modifier.fillMaxSize().background(Palette.Cream)) {
                    list(Modifier.weight(1f).fillMaxHeight())
                    if (twoPane) VerticalDivider(color = Palette.Line)
                }
            }
        },
        detailPane = {
            AnimatedPane {
                Box(Modifier.fillMaxSize().background(Palette.White)) {
                    val shownId = openId ?: ui.shown.firstOrNull()?.id?.takeIf { twoPane }
                    if (shownId != null) {
                        page(shownId, twoPane)
                    } else if (twoPane) {
                        Box(
                            Modifier.fillMaxSize().statusBarsPadding(),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (ui.loaded) Text(ContactsWords.EMPTY, style = Look.body.copy(color = Palette.Ink2))
                        }
                    }
                }
            }
        },
        modifier = Modifier.fillMaxSize().background(Palette.Cream),
    )

    when (val target = editor) {
        null -> Unit
        else -> ContactEditorDialog(
            calls = calls,
            existing = (target as? EditorTarget.Existing)?.contact,
            people = state.people,
            knownTags = ui.tags,
            onDismiss = { editor = null },
            onAdded = { saved ->
                editor = null
                if (twoPane) saved.id?.let { open(it) }
                model.showToast(ContactsWords.ADDED)
            },
            onSaved = {
                editor = null
                model.showToast(ContactsWords.SAVED)
            },
        )
    }

    removing?.let { c ->
        // "Remove The Miller Family?" with Remove and Cancel, and nothing more (the iPhone's question).
        AlertDialog(
            onDismissRequest = { removing = null },
            containerColor = Palette.Sheet,
            title = { Text(ContactsWords.removeTitle(c.label), style = Look.lead) },
            confirmButton = {
                TextButton(onClick = {
                    removing = null
                    remove(c)
                }) { Text(ContactsWords.REMOVE_SHORT, style = Look.heading.copy(color = Palette.Error)) }
            },
            dismissButton = {
                TextButton(onClick = { removing = null }) {
                    Text(ContactsWords.CANCEL, style = Look.heading.copy(color = Palette.Ink2))
                }
            },
        )
    }

    importing?.let { file ->
        ContactsImportSheet(
            calls = calls,
            file = file,
            year = ui.year,
            onDismiss = { importing = null },
            onImported = { result ->
                importing = null
                model.showToast(ContactsWords.importedNote(result))
            },
        )
    }

    if (exporting) {
        ContactsExportSheet(
            calls = calls,
            tags = ui.tags,
            years = ui.years,
            onDismiss = { exporting = false },
            onToast = { model.showToast(it) },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun ContactsListPane(
    model: HomeModel,
    ui: ContactsUiState,
    book: ContactsBook,
    canChange: Boolean,
    twoPane: Boolean,
    selectedId: String?,
    onBack: () -> Unit,
    onAdd: () -> Unit,
    onImport: () -> Unit,
    onExport: () -> Unit,
    onOpen: (Contact) -> Unit,
    onToggle: (Contact, CardToggle, Boolean) -> Unit,
    onEdit: (Contact) -> Unit,
    onRemove: (Contact) -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var menuOpen by remember { mutableStateOf(false) }
    var refreshing by remember { mutableStateOf(false) }
    val padding = if (twoPane) 16.dp else 20.dp
    Column(
        modifier = modifier
            .background(Palette.Cream)
            .statusBarsPadding(),
    ) {
        val shown = ui.shown.size
        val count = if (shown == 1) "1 household" else "$shown households"
        PageHeading(
            title = ContactsWords.TITLE,
            subtitle = count.takeIf { ui.loaded },
            onBack = onBack.takeUnless { org.homefellow.app.app.LocalWindowTier.current.railExpanded },
        ) { roomy ->
            if (canChange) PageAdd(ContactsWords.ADD_HOUSEHOLD, onAdd, roomy)
            Box {
                IconButton(onClick = { menuOpen = true }) {
                    // The iPhone's label for the address book's own menu.
                    Icon(Icons.Filled.MoreVert, contentDescription = "Import and export", tint = Palette.Ink)
                }
                DropdownMenu(
                    expanded = menuOpen,
                    onDismissRequest = { menuOpen = false },
                    containerColor = Palette.Sheet,
                ) {
                    if (canChange) {
                        DropdownMenuItem(
                            text = { Text(ContactsWords.IMPORT, style = Look.body) },
                            onClick = {
                                menuOpen = false
                                onImport()
                            },
                        )
                    }
                    DropdownMenuItem(
                        text = { Text(ContactsWords.EXPORT, style = Look.body) },
                        onClick = {
                            menuOpen = false
                            onExport()
                        },
                    )
                }
            }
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
                contentPadding = PaddingValues(top = 12.dp, bottom = org.homefellow.app.design.Space.xs),
            ) {
                item(key = "controls") {
                    ReadableColumn(horizontalPadding = padding, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        OutlinedTextField(
                            value = ui.query,
                            onValueChange = book::setQuery,
                            placeholder = { Text(ContactsWords.SEARCH, style = Look.body.copy(color = Palette.Ink3)) },
                            leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null, tint = Palette.Ink2) },
                            trailingIcon = {
                                if (ui.query.isNotEmpty()) {
                                    IconButton(onClick = { book.setQuery("") }) {
                                        Icon(Icons.Filled.Close, contentDescription = ContactsWords.CLEAR, tint = Palette.Ink2)
                                    }
                                }
                            },
                            singleLine = true,
                            textStyle = Look.body,
                            shape = RoundedCornerShape(16.dp),
                            colors = org.homefellow.app.design.fieldColors(),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        val filterChips: @Composable () -> Unit = {
                            ContactsChip(
                                text = ContactsWords.MISSING_FILTER,
                                selected = ui.missingOnly,
                                onClick = { book.setMissingOnly(!ui.missingOnly) },
                            )
                            ContactsChip(
                                text = ContactsWords.ON_LIST_FILTER,
                                selected = ui.onListOnly,
                                onClick = { book.setOnListOnly(!ui.onListOnly) },
                            )
                            ui.tags.forEach { t ->
                                ContactsChip(
                                    text = ContactsWords.tagName(t),
                                    selected = ui.tag == t,
                                    onClick = { book.setTag(if (ui.tag == t) null else t) },
                                )
                            }
                        }
                        // The filters are one sideways row in either layout, fading only at an edge with more
                        // beyond it: chips that all fit show whole at full strength (docs/app.md, Address book).
                        org.homefellow.app.design.SidewaysChips { filterChips() }
                        AppCard(contentPadding = PaddingValues(12.dp)) {
                            Text(ContactsWords.CARDS, style = Look.heading, modifier = Modifier.padding(bottom = 8.dp))
                            // One year of the cards at a time: a connected group, not three filter chips (T48).
                            org.homefellow.app.today.ConnectedChoices(
                                labels = ui.years,
                                chosen = ui.years.indexOf(ui.year).coerceAtLeast(0),
                                onChoose = { i -> book.setYear(ui.years[i]) },
                            )
                            // Two lines break between the year's counts, never inside one ("1 missing an / address").
                            org.homefellow.app.design.PhraseText(ui.summary, style = Look.body.copy(color = Palette.Ink2), modifier = Modifier.padding(top = 8.dp))
                        }
                        ui.failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
                        Spacer(Modifier.height(2.dp))
                    }
                }

                when {
                    !ui.loaded -> Unit
                    ui.shown.isEmpty() -> item(key = "empty") {
                        ReadableColumn(horizontalPadding = padding, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            EmptyLine(text = if (ui.all.isEmpty()) ContactsWords.EMPTY else ContactsWords.NO_MATCH)
                            if (ui.all.isEmpty() && canChange) {
                                QuietOutlineButton(text = ContactsWords.IMPORT, onClick = onImport)
                            }
                        }
                    }
                    else -> itemsIndexed(ui.shown, key = { _, c -> c.id }) { _, c ->
                        ReadableColumn(horizontalPadding = 12.dp) {
                            ContactRow(
                                contact = c,
                                canChange = canChange,
                                selected = c.id == selectedId,
                                showChevron = !twoPane,
                                onOpen = { onOpen(c) },
                                onToggle = { t, on -> onToggle(c, t, on) },
                                onCopyCheck = { context ->
                                    copyText(context, ContactsWords.addressCheck(c))
                                    model.showToast(ContactsWords.COPIED)
                                },
                                onEdit = { onEdit(c) },
                                onRemove = { onRemove(c) },
                            )
                        }
                    }
                }
                scrollFoot()
            }
        }
    }
}

/**
 * A household on the list: its name, what a card still needs or where they are, and the year's card. A grown-up's
 * phone ticks On the list, Sent and Received here; a child's reads the year's line instead. A long press offers Copy
 * address check, and for a grown-up Edit and Remove.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ContactRow(
    contact: Contact,
    canChange: Boolean,
    selected: Boolean,
    showChevron: Boolean,
    onOpen: () -> Unit,
    onToggle: (CardToggle, Boolean) -> Unit,
    onCopyCheck: (Context) -> Unit,
    onEdit: () -> Unit,
    onRemove: () -> Unit,
) {
    val context = LocalContext.current
    var menuOpen by remember { mutableStateOf(false) }
    Box {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 2.dp)
                .indexRow(selected)
                .combinedClickable(onClick = onOpen, onLongClick = { menuOpen = true })
                .padding(start = 16.dp, end = 12.dp, top = 12.dp, bottom = 8.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(contact.label, style = Look.item, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    ContactsWords.rowLine(contact)?.let {
                        Text(it, style = Look.body.copy(color = Palette.Ink2), maxLines = 2, overflow = TextOverflow.Ellipsis)
                    }
                }
                if (showChevron) {
                    Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(20.dp))
                }
            }
            if (canChange) {
                CardToggles(card = contact.cardYear, onToggle = onToggle, onWash = selected)
            } else {
                contact.cardYear?.let { Text(ContactsWords.cardLine(it), style = Look.small) }
            }
        }
        DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }, containerColor = Palette.Sheet) {
            DropdownMenuItem(
                text = { Text(ContactsWords.COPY_CHECK, style = Look.body) },
                onClick = {
                    menuOpen = false
                    onCopyCheck(context)
                },
            )
            if (canChange) {
                DropdownMenuItem(
                    text = { Text(ContactsWords.EDIT, style = Look.body) },
                    onClick = {
                        menuOpen = false
                        onEdit()
                    },
                )
                DropdownMenuItem(
                    text = { Text(ContactsWords.REMOVE_SHORT, style = Look.body.copy(color = Palette.Error)) },
                    onClick = {
                        menuOpen = false
                        onRemove()
                    },
                )
            }
        }
    }
}

/**
 * A household's page: its address as it goes on an envelope (or "No address yet", and what a card still needs), the
 * address check to copy or share, how to reach them and who in Home it's for, its tags and notes, this year's card
 * (a grown-up's toggles), and every year's card. The `…` menu copies the address check or the address, and for a
 * grown-up edits and removes; Remove is at the foot too. Pushed on a phone; beside the list on a tablet
 * ([embedded]), with its name above it.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun ContactPage(
    model: HomeModel,
    state: HomeState,
    calls: ContactsCalls,
    contactId: String,
    initial: Contact?,
    canChange: Boolean,
    embedded: Boolean,
    onBack: () -> Unit,
    onEdit: (Contact) -> Unit,
    onRemove: (Contact) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var contact by remember(contactId) { mutableStateOf(initial) }
    var gone by remember(contactId) { mutableStateOf(false) }
    var failure by remember(contactId) { mutableStateOf<String?>(null) }
    var menuOpen by remember { mutableStateOf(false) }
    var refreshing by remember { mutableStateOf(false) }

    suspend fun load() {
        try {
            contact = calls.get(contactId)
            gone = false
            failure = null
        } catch (e: CoreRefusal) {
            if (e.refusalCode == RefusalCode.NotThere) {
                contact = null
                gone = true
            } else {
                failure = ContactsWords.loadRefusal(e)
            }
        }
    }

    LaunchedEffect(contactId, state.coreRevision) { load() }

    fun toggle(year: String, t: CardToggle, on: Boolean) {
        val c = contact ?: return
        scope.launch {
            try {
                calls.setCardYear(c.id, year, t.change(on, c.cardFor(year), state.today()))
                load()
            } catch (e: CoreRefusal) {
                model.showToast(ContactsWords.saveRefusal(e))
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
            title = contact?.label.orEmpty(),
            onBack = if (embedded) null else onBack,
        ) {
            val c = contact
            if (c != null) {
                Box {
                    IconButton(onClick = { menuOpen = true }) {
                        Icon(Icons.Filled.MoreVert, contentDescription = ContactsWords.MORE, tint = Palette.Ink)
                    }
                    DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }, containerColor = Palette.Sheet) {
                        DropdownMenuItem(
                            text = { Text(ContactsWords.COPY_CHECK, style = Look.body) },
                            onClick = {
                                menuOpen = false
                                copyText(context, ContactsWords.addressCheck(c))
                                model.showToast(ContactsWords.COPIED)
                            },
                        )
                        ContactsWords.addressLine(c)?.let { line ->
                            DropdownMenuItem(
                                text = { Text(ContactsWords.COPY_ADDRESS, style = Look.body) },
                                onClick = {
                                    menuOpen = false
                                    copyText(context, line)
                                    model.showToast(ContactsWords.COPIED_ADDRESS)
                                },
                            )
                        }
                        if (canChange) {
                            DropdownMenuItem(
                                text = { Text(ContactsWords.EDIT, style = Look.body) },
                                onClick = {
                                    menuOpen = false
                                    onEdit(c)
                                },
                            )
                            DropdownMenuItem(
                                text = { Text(ContactsWords.REMOVE_SHORT, style = Look.body.copy(color = Palette.Error)) },
                                onClick = {
                                    menuOpen = false
                                    onRemove(c)
                                },
                            )
                        }
                    }
                }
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
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState()),
            ) {
                ReadableColumn(
                    modifier = Modifier.padding(top = 14.dp, bottom = 44.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    val c = contact
                    if (c == null) {
                        if (gone) EmptyLine(text = ContactsWords.REMOVED_HERE)
                        failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
                        return@ReadableColumn
                    }
                    failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }

                    AppCard(color = Palette.Cream) {
                        Text(ContactsWords.ADDRESS, style = Look.heading, modifier = Modifier.padding(bottom = 8.dp))
                        val lines = ContactsWords.addressLines(c)
                        if (lines.isEmpty()) {
                            Text(ContactsWords.NO_ADDRESS, style = Look.body.copy(color = Palette.Ink2))
                        } else {
                            SelectionContainer { Text(lines.joinToString("\n"), style = Look.item) }
                            ContactsWords.missing(c.missingAddress)?.let {
                                Text(it, style = Look.body.copy(color = Palette.Ink2))
                            }
                        }
                        c.verifiedOn?.let {
                            Spacer(Modifier.height(4.dp))
                            Text(ContactsWords.checked(it), style = Look.small)
                        }
                    }
                    // Send address check is the page's sun, the size of its words, under the address (atab-039, the
                    // guide's household page); Copy address check a plain ink button beside it.
                    androidx.compose.foundation.layout.FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        org.homefellow.app.design.PrimarySunButton(
                            text = ContactsWords.SEND_CHECK,
                            onClick = { shareText(context, ContactsWords.addressCheck(c)) },
                            compact = true,
                        )
                        androidx.compose.material3.TextButton(onClick = {
                            copyText(context, ContactsWords.addressCheck(c))
                            model.showToast(ContactsWords.COPIED)
                        }) {
                            Text(ContactsWords.COPY_CHECK, style = Look.item.copy(color = Palette.Ink))
                        }
                    }

                    val person = state.person(c.person)
                    val about = listOfNotNull(
                        c.greeting?.let { Triple(ContactsWords.GREETING, it, null) },
                        c.members?.let { Triple(ContactsWords.MEMBERS, it, null) },
                        c.phone?.let { phone ->
                            Triple<String, String, (() -> Unit)?>(ContactsWords.PHONE, phone) {
                                launchExternalIntent(context, Intent(Intent.ACTION_DIAL, "tel:${Uri.encode(phone)}".toUri()))
                            }
                        },
                        c.email?.let { email ->
                            Triple<String, String, (() -> Unit)?>(ContactsWords.EMAIL, email) {
                                launchExternalIntent(context, Intent(Intent.ACTION_SENDTO, "mailto:$email".toUri()))
                            }
                        },
                        person?.let { p ->
                            Triple<String, String, (() -> Unit)?>(ContactsWords.PERSON, p.name) { model.navigation.openEntityPage(p.id) }
                        },
                        c.tags.takeIf { it.isNotEmpty() }?.let { tags ->
                            Triple(ContactsWords.TAGS, tags.joinToString(", ", transform = ContactsWords::tagName), null)
                        },
                    )
                    if (about.isNotEmpty() || c.notes != null) {
                        SectionHeading(title = ContactsWords.ABOUT_THEM)
                        AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
                            about.forEachIndexed { i, (label, value, onClick) ->
                                PageLine(label = label, value = value, onClick = onClick)
                                if (i < about.lastIndex || c.notes != null) {
                                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
                                }
                            }
                            c.notes?.let { PageLine(label = ContactsWords.NOTES, value = it) }
                        }
                    }

                    if (canChange) {
                        val year = state.today().year.toString()
                        SectionHeading(title = ContactsWords.thisYearsCard(year))
                        // Three switch rows on the household's page (atab-041, the guide's "its three switches").
                        CardSwitches(card = c.cardFor(year), onToggle = { t, on -> toggle(year, t, on) })
                    }

                    if (c.cardYears.isNotEmpty()) {
                        SectionHeading(title = ContactsWords.CARDS)
                        AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
                            c.cardYears.forEachIndexed { i, card ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 10.dp),
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    Text(card.year, style = Look.body.copy(color = Palette.Ink2))
                                    Text(ContactsWords.cardLine(card), style = Look.body, modifier = Modifier.weight(1f))
                                }
                                if (i < c.cardYears.lastIndex) {
                                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
                                }
                            }
                        }
                    }

                    if (canChange) {
                        TextButton(onClick = { onRemove(c) }, modifier = Modifier.align(Alignment.CenterHorizontally)) {
                            Text(ContactsWords.removeButton(c.label), style = Look.heading.copy(color = Palette.Error))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PageLine(label: String, value: String, onClick: (() -> Unit)? = null) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 16.dp, vertical = 10.dp),
    ) {
        Text(label, style = Look.small)
        if (onClick != null) {
            Text(value, style = Look.body.copy(color = Palette.Accent))
        } else {
            SelectionContainer { Text(value, style = Look.body) }
        }
    }
}

private fun copyText(context: Context, text: String) {
    val clipboard = context.getSystemService(ClipboardManager::class.java) ?: return
    clipboard.setPrimaryClip(ClipData.newPlainText(ContactsWords.TITLE, text))
}

private fun shareText(context: Context, text: String) {
    val send = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_TEXT, text)
    }
    launchExternalIntent(context, Intent.createChooser(send, null))
}
