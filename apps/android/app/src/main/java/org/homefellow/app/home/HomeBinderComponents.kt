package org.homefellow.app.home

import org.homefellow.app.design.AppCard
import org.homefellow.app.design.CardHeading
import org.homefellow.app.design.PageHeading
import org.homefellow.app.design.PageAdd
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Phone
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.relocation.bringIntoViewRequester
import org.homefellow.app.design.addedFlash
import org.homefellow.app.design.EmptyState
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.Space

/** Household actions and the family portrait card, above the same panels at every width. */
@Composable
internal fun HomeFamilyHeader(
    householdTitle: String,
    residentFamily: List<HomeEntitySummary>,
    showingFamily: androidx.compose.runtime.MutableState<Boolean>,
    canEdit: Boolean,
    onOpenAdd: () -> Unit,
    onOpenAddPerson: () -> Unit,
    onOpenAddPet: () -> Unit,
    onOpenSearch: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenEntity: (String) -> Unit,
    wide: Boolean,
) {
    var addPortraitMenuOpen by remember { mutableStateOf(false) }
    val rail = org.homefellow.app.app.LocalIsTabletNavRail.current
    ReadableColumn(maxWidth = 1560.dp, horizontalPadding = 0.dp) {
        PageHeading(householdTitle, "Search by name, room or model") { roomy ->
            if (roomy) {
                androidx.compose.material3.TextButton(onClick = onOpenSearch) { Text("Search") }
            } else {
                androidx.compose.material3.IconButton(onClick = onOpenSearch) {
                    Icon(Icons.Filled.Search, "Search Household", tint = Palette.Ink)
                }
            }
            if (canEdit) PageAdd("Add to Household", onOpenAdd, roomy)
            if (!rail) {
                androidx.compose.material3.IconButton(onClick = onOpenSettings,
                    modifier = Modifier.semantics { contentDescription = "Settings" }) {
                    org.homefellow.app.design.HouseholdPicture(34.dp)
                }
            }
        }
        if (residentFamily.isEmpty() && !canEdit) return@ReadableColumn
        androidx.compose.foundation.layout.BoxWithConstraints(
            Modifier.fillMaxWidth().padding(horizontal = if (wide) Space.l else Space.margin),
        ) {
            val cardWidth = maxWidth
            AppCard(contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)) {
                val largeText = androidx.compose.ui.platform.LocalDensity.current.fontScale >= LARGE_TEXT_SCALE
                val across = PortraitRowLayout.across(cardWidth, wide, largeText)
                val overflow = residentFamily.size > across
                val expanded = overflow && showingFamily.value
                Row(Modifier.fillMaxWidth().padding(end = Space.s), verticalAlignment = Alignment.CenterVertically) {
                    CardHeading("Family", modifier = Modifier.weight(1f))
                    if (overflow) {
                        androidx.compose.material3.TextButton(onClick = { showingFamily.value = !expanded }) {
                            Text(if (expanded) "Show less" else "Show all (" + residentFamily.size + ")")
                        }
                    }
                }
                if (largeText || expanded) {
                    Column(
                        modifier = Modifier.fillMaxWidth().padding(start = Space.m, end = Space.m, bottom = Space.m),
                        verticalArrangement = Arrangement.spacedBy(Space.s),
                    ) {
                        val visible = if (expanded) residentFamily else residentFamily.take(across)
                        val cells = visible.map<HomeEntitySummary, HomeEntitySummary?> { it } +
                            if (canEdit && (expanded || !overflow)) listOf(null) else emptyList()
                        val columns = if (largeText) 2 else across.coerceAtMost(6)
                        cells.chunked(columns).forEach { pair ->
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                pair.forEach { e ->
                                    Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
                                        if (e != null) {
                                            HomePortrait(entity = e, width = 128.dp, showFullName = true, onClick = { onOpenEntity(e.id) })
                                        } else {
                                            HomeAddPortrait(
                                                width = 96.dp,
                                                menuOpen = addPortraitMenuOpen,
                                                onOpenMenu = { addPortraitMenuOpen = true },
                                                onDismissMenu = { addPortraitMenuOpen = false },
                                                onOpenAddPerson = onOpenAddPerson,
                                                onOpenAddPet = onOpenAddPet,
                                            )
                                        }
                                    }
                                }
                                repeat(columns - pair.size) { Spacer(Modifier.weight(1f)) }
                            }
                        }
                    }
                } else {
                    // Whole portraits only: each a share of the width, and the row snaps to them, so no portrait or
                    // name rests cut at the edge (iOS `PortraitRow`). On a board they stand larger (84 dp), spread
                    // across the sheet in equal shares while they fit, scrolling only once the family outgrows it.
                    val picture = if (wide) BOARD_PORTRAIT else PORTRAIT
                    val count = residentFamily.size + if (canEdit) 1 else 0
                    val addCell: @Composable (androidx.compose.ui.unit.Dp) -> Unit = { cell ->
                        HomeAddPortrait(
                            width = cell,
                            picture = picture,
                            menuOpen = addPortraitMenuOpen,
                            onOpenMenu = { addPortraitMenuOpen = true },
                            onDismissMenu = { addPortraitMenuOpen = false },
                            onOpenAddPerson = onOpenAddPerson,
                            onOpenAddPet = onOpenAddPet,
                        )
                    }
                    val spread = if (wide) PortraitRowLayout.spreadCell(cardWidth - (Space.margin - Space.xs) * 2, count) else null
                    if (spread != null) {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(start = Space.s, end = Space.s, bottom = Space.m),
                            verticalAlignment = Alignment.Top,
                        ) {
                            residentFamily.forEach { entity ->
                                HomePortrait(entity = entity, width = spread, picture = picture, onClick = { onOpenEntity(entity.id) })
                            }
                            if (canEdit) addCell(spread)
                        }
                    } else {
                        val spacing = 12.dp
                        val room = cardWidth - Space.margin * 2
                        val least = if (wide) BOARD_PORTRAIT + Space.m else PORTRAIT_WIDTH
                        val fits = across
                        val cell = if (count > fits) (room - spacing * (fits - 1)) / fits else least
                        val listState = androidx.compose.foundation.lazy.rememberLazyListState()
                        androidx.compose.foundation.lazy.LazyRow(
                            state = listState,
                            flingBehavior = androidx.compose.foundation.gestures.snapping.rememberSnapFlingBehavior(listState),
                            contentPadding = androidx.compose.foundation.layout.PaddingValues(bottom = Space.m),
                            horizontalArrangement = Arrangement.spacedBy(spacing),
                            verticalAlignment = Alignment.Top,
                            modifier = Modifier.fillMaxWidth().padding(horizontal = Space.margin),
                        ) {
                            // By position, not by id: the row starts at its first portrait however the lists arrive.
                            items(residentFamily.size) { i ->
                                val entity = residentFamily[i]
                                HomePortrait(entity = entity, width = cell, picture = picture, onClick = { onOpenEntity(entity.id) })
                            }
                            if (canEdit) {
                                item { addCell(cell) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** How a board's portraits share the sheet (iOS `PortraitRow` at the setup size). */
internal object PortraitRowLayout {
    fun across(width: androidx.compose.ui.unit.Dp, wide: Boolean, largeText: Boolean): Int {
        if (largeText) return 2
        val room = width - Space.margin * 2
        val least = if (wide) BOARD_PORTRAIT + Space.m else PORTRAIT_WIDTH
        return ((room + 12.dp) / (least + 12.dp)).toInt().coerceAtLeast(1)
    }

    /** A portrait's share at its widest. */
    val MOST = 132.dp

    /**
     * Each portrait's equal share of [room] on a board, up to [MOST], or null when the family doesn't fit at the
     * portrait's size plus its breathing room, so the row scrolls instead.
     */
    fun spreadCell(room: androidx.compose.ui.unit.Dp, count: Int): androidx.compose.ui.unit.Dp? {
        if (count <= 0) return null
        val share = room / count
        return if (share < BOARD_PORTRAIT + Space.m) null else minOf(share, MOST)
    }
}

/** Home's rows' leading slot: the 28 dp picture, and the add row's plus centred in the same width. */
private val HOME_ROW_SLOT = 28.dp

/** Where Home's rows' words start: 16 dp in, the slot, 12 dp after it. */
private val HOME_ROW_TEXT = 16.dp + HOME_ROW_SLOT + 12.dp

/** From this font scale up, the portraits wrap two across (the iPhone's accessibility sizes). */
internal const val LARGE_TEXT_SCALE = 1.6f
private val PORTRAIT_WIDTH = 72.dp

/** A portrait's picture: the phone's 64 dp, and a board's 84 (the guide's Home layout). */
internal val PORTRAIT = 64.dp
internal val BOARD_PORTRAIT = 84.dp

@Composable
private fun HomePortrait(
    entity: HomeEntitySummary,
    width: androidx.compose.ui.unit.Dp,
    picture: androidx.compose.ui.unit.Dp = PORTRAIT,
    showFullName: Boolean = false,
    onClick: () -> Unit,
) {
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(5.dp),
        modifier = Modifier
            .width(width)
            .clip(RoundedCornerShape(14.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 2.dp),
    ) {
        PersonAvatar(
            id = entity.id,
            name = entity.name,
            picture = entity.picture,
            colour = entity.colour,
            size = picture,
            ringed = true,
        )
        Text(
            text = entity.name,
            style = Look.onest(13.sp, FontWeight.Medium, Palette.Ink),
            maxLines = if (showFullName) Int.MAX_VALUE else 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center,
        )
    }
}

/** The dashed portrait only adds family members. The toolbar plus opens the full catalog. */
@Composable
private fun HomeAddPortrait(
    width: androidx.compose.ui.unit.Dp,
    picture: androidx.compose.ui.unit.Dp = PORTRAIT,
    menuOpen: Boolean,
    onOpenMenu: () -> Unit,
    onDismissMenu: () -> Unit,
    onOpenAddPerson: () -> Unit,
    onOpenAddPet: () -> Unit,
) {
    Box {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(5.dp),
            modifier = Modifier
                .width(width)
                .clip(RoundedCornerShape(14.dp))
                .clickable(onClick = onOpenMenu)
                .padding(vertical = 2.dp),
        ) {
            val ring = Palette.Ink.copy(alpha = 0.35f)
            Box(
                modifier = Modifier
                    .size(picture)
                    .drawBehind {
                        val stroke = 1.5.dp.toPx()
                        drawCircle(
                            color = ring,
                            radius = (size.minDimension - stroke) / 2,
                            style = androidx.compose.ui.graphics.drawscope.Stroke(
                                width = stroke,
                                pathEffect = androidx.compose.ui.graphics.PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx())),
                            ),
                        )
                    },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Filled.Add,
                    contentDescription = null,
                    tint = Palette.Ink,
                    modifier = Modifier.size(24.dp),
                )
            }
            Text(
                text = "Person or pet",
                style = Look.onest(13.sp, FontWeight.Medium, Palette.Ink2),
                textAlign = TextAlign.Center,
            )
        }
        DropdownMenu(
            expanded = menuOpen,
            onDismissRequest = onDismissMenu,
            containerColor = Palette.Sheet,
        ) {
            DropdownMenuItem(
                text = { Text("Someone", style = Look.body) },
                onClick = {
                    onDismissMenu()
                    onOpenAddPerson()
                },
            )
            DropdownMenuItem(
                text = { Text("A pet", style = Look.body) },
                onClick = {
                    onDismissMenu()
                    onOpenAddPet()
                },
            )
        }
    }
}

@Composable
internal fun HomeBinderSection(
    heading: String,
    items: List<HomeEntitySummary>,
    addRowLabel: String?,
    onOpenEntity: (HomeEntitySummary) -> Unit,
    onAdd: (() -> Unit)?,
    justAdded: JustAddedRow? = null,
    hint: String? = null,
) {
    AppCard(contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)) {
        CardHeading(heading)
        if (items.isEmpty() && hint != null) {
            Text(hint, style = Look.body, color = Palette.Ink2, modifier = Modifier.padding(horizontal = Space.m))
        }
        HomeBinderRows(items, addRowLabel, onOpenEntity, onAdd, justAdded)
    }
}

/** The row just added on this phone: Home scrolls to it and its ground flashes sun pale (iOS `HomeJustAddedGround`). */
internal data class JustAddedRow(val id: String, val token: Long = System.nanoTime())

@Composable
internal fun HomeBinderRows(
    items: List<HomeEntitySummary>,
    addRowLabel: String?,
    onOpenEntity: (HomeEntitySummary) -> Unit,
    onAdd: (() -> Unit)?,
    justAdded: JustAddedRow? = null,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        items.forEachIndexed { idx, entity ->
            val flashed = justAdded?.takeIf { it.id == entity.id }
            val bringIntoView = remember { androidx.compose.foundation.relocation.BringIntoViewRequester() }
            androidx.compose.runtime.LaunchedEffect(flashed?.token) {
                if (flashed != null) {
                    // Once the sheet has gone: the row comes into view, then flashes.
                    kotlinx.coroutines.delay(380)
                    bringIntoView.bringIntoView()
                }
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .bringIntoViewRequester(bringIntoView)
                    .addedFlash(flashed?.token, RoundedCornerShape(0.dp))
                    .heightIn(min = Space.tapTarget + 8.dp)
                    .clickable { onOpenEntity(entity) }
                    .padding(start = Space.m, end = 14.dp, top = 10.dp, bottom = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Space.s),
            ) {
                // Home's row pictures are 28 dp, as the iPhone's (`PictureSize.row`), in the rows' one leading
                // slot, which the add row's plus shares (T36).
                Box(Modifier.size(HOME_ROW_SLOT), contentAlignment = Alignment.Center) {
                    HomeEntityAvatar(entity = entity, size = 28.dp)
                }
                Column(Modifier.weight(1f)) {
                    Text(
                        text = entity.name,
                        style = Look.item,
                    )
                    HomeFormatter.cardSubtitle(entity)?.let { sub ->
                        Text(
                            text = sub,
                            style = Look.body.copy(color = Palette.Ink2),
                        )
                    }
                }
                Icon(
                    imageVector = Icons.Filled.ChevronRight,
                    contentDescription = null,
                    tint = Palette.Ink3,
                    modifier = Modifier.size(20.dp),
                )
            }
            if (idx < items.lastIndex || (addRowLabel != null && onAdd != null)) {
                org.homefellow.app.design.RowSeparator(start = HOME_ROW_TEXT)
            }
        }
        if (addRowLabel != null && onAdd != null) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 54.dp)
                    .clickable(onClick = onAdd)
                    .padding(start = Space.m, end = 14.dp, top = 12.dp, bottom = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Space.s),
            ) {
                Box(
                    modifier = Modifier.size(HOME_ROW_SLOT),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Filled.Add,
                        contentDescription = null,
                        tint = Palette.Ink2,
                        modifier = Modifier.size(22.dp),
                    )
                }
                Text(
                    text = addRowLabel,
                    style = Look.item,
                )
            }
        }
    }
}

/**
 * Search's results (iOS `HomeSearchResults`): anyone and anything by any of their names (the core's search, who helps
 * first), a found helper's number as its own row (a tap calls, or offers Copy where this device can't), then open
 * to-dos and events by title. A tap on a to-do or an event opens its sheet over Home.
 */
@Composable
internal fun SearchResultsSection(
    query: String,
    found: List<HomeSearchHit>,
    allLists: HomeListsData,
    phones: Map<String, String>,
    todos: List<org.homefellow.app.today.DueTodo>,
    events: List<org.homefellow.app.today.AgendaItem>,
    searched: Boolean,
    today: java.time.LocalDate,
    todoLine: (org.homefellow.app.today.DueTodo) -> String?,
    onCallPhone: (String) -> Unit,
    onOpenEntity: (String) -> Unit,
    onOpenEvent: (org.homefellow.app.today.AgendaItem) -> Unit,
    onOpenTodo: (String) -> Unit,
) {
    val allById = remember(allLists) { (allLists.allActive + allLists.gone).associateBy { it.id } }
    if (found.isEmpty() && todos.isEmpty() && events.isEmpty()) {
        if (searched) EmptyState(title = HomeSearchWords.nothing(query))
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (found.isNotEmpty()) {
            AppCard(contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)) {
                Column {
                    found.forEachIndexed { idx, hit ->
                        val summary = allById[hit.id]
                        val sub = HomeSearchWords.line(hit, summary?.let(HomeLines::line), summary?.location)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = Space.tapTarget + 8.dp)
                                .clickable { onOpenEntity(hit.id) }
                                .padding(horizontal = 14.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            // The row already speaks the name beside this decorative picture.
                            Box(Modifier.clearAndSetSemantics {}) {
                                if (summary != null) {
                                    HomeEntityAvatar(entity = summary, size = 28.dp)
                                } else {
                                    PersonAvatar(id = hit.id, name = hit.name, picture = null, size = 28.dp)
                                }
                            }
                            Column(Modifier.weight(1f)) {
                                Text(hit.name, style = Look.item)
                                if (!sub.isNullOrBlank()) {
                                    Text(sub, style = Look.body.copy(color = Palette.Ink2))
                                }
                            }
                            Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(18.dp))
                        }
                        val phone = phones[hit.id]
                        if (!phone.isNullOrBlank()) {
                            HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 54.dp, end = 14.dp))
                            // The number under its helper: a tap calls.
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = Space.tapTarget)
                                    .clickable(onClickLabel = "Call ${hit.name}, $phone") { onCallPhone(phone) }
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Icon(
                                    androidx.compose.material.icons.Icons.Filled.Phone,
                                    contentDescription = null,
                                    tint = Palette.Ink,
                                    modifier = Modifier.size(18.dp).padding(start = 4.dp),
                                )
                                Text(phone, style = Look.item)
                            }
                        }
                        if (idx < found.lastIndex) {
                            HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 54.dp, end = 14.dp))
                        }
                    }
                }
            }
        }

        if (todos.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("To-dos", style = Look.heading, modifier = Modifier.padding(horizontal = 4.dp))
                AppCard(contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)) {
                    Column {
                        todos.forEachIndexed { idx, td ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = Space.tapTarget)
                                    .clickable { onOpenTodo(td.id) }
                                    .padding(horizontal = 14.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(Modifier.weight(1f)) {
                                    Text(td.title, style = Look.item, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    todoLine(td)?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
                                }
                            }
                            if (idx < todos.lastIndex) {
                                HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 14.dp))
                            }
                        }
                    }
                }
            }
        }

        if (events.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Events", style = Look.heading, modifier = Modifier.padding(horizontal = 4.dp))
                AppCard(contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)) {
                    Column {
                        events.forEachIndexed { idx, ev ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = Space.tapTarget)
                                    .clickable { onOpenEvent(ev) }
                                    .padding(horizontal = 14.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(Modifier.weight(1f)) {
                                    Text(ev.title.orEmpty(), style = Look.item, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text(
                                        HomeSearchWords.eventWhen(ev.startTime, ev.allDay, today),
                                        style = Look.body.copy(color = Palette.Ink2),
                                    )
                                }
                            }
                            if (idx < events.lastIndex) {
                                HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 14.dp))
                            }
                        }
                    }
                }
            }
        }
    }
}

/** Keep each visible area in its column as nearby panels expand or collapse. */
internal object BoardMasonryPlan {
    /** [column] and [top] per panel (column -1 for one that takes no place), the [foot], and each column's last panel. */
    class Plan(val column: IntArray, val top: IntArray, val foot: Int, val lastIn: IntArray)

    /** The columns for [panels] shown where [fit] fit across: four sit two by two, never three and one alone. */
    fun columns(fit: Int, panels: Int): Int = if (fit >= 3 && panels == 4) 2 else fit

    fun of(heights: List<Int>, columns: Int, gap: Int): Plan {
        val n = columns.coerceAtLeast(1)
        val bottoms = IntArray(n)
        val used = BooleanArray(n)
        val column = IntArray(heights.size) { -1 }
        val top = IntArray(heights.size)
        val lastIn = IntArray(n) { -1 }
        var position = 0
        heights.forEachIndexed { i, h ->
            if (h <= 0) return@forEachIndexed
            val c = position++ % n
            val y = if (used[c]) bottoms[c] + gap else 0
            column[i] = c
            top[i] = y
            bottoms[c] = y + h
            used[c] = true
            lastIn[c] = i
        }
        val foot = (0 until n).filter { used[it] }.maxOfOrNull { bottoms[it] } ?: 0
        return Plan(column, top, foot, lastIn)
    }
}

/**
 * Home's board: its panels in [columns] masonry columns ([BoardMasonryPlan]), each panel as tall as what it holds
 * (android-tablet-r3n002, as the iPad's Home): a column ends where its last panel ends, never a one-row panel
 * stretched over empty paper to meet its neighbour's foot.
 */
@Composable
internal fun BoardMasonry(
    columns: Int,
    gutter: androidx.compose.ui.unit.Dp,
    panels: List<@Composable () -> Unit>,
    modifier: Modifier = Modifier,
) {
    androidx.compose.ui.layout.Layout(
        modifier = modifier,
        content = { panels.forEach { panel -> Box { panel() } } },
    ) { measurables, constraints ->
        val gap = gutter.roundToPx()
        val width = constraints.maxWidth
        val colWidth = ((width - gap * (columns - 1)) / columns).coerceAtLeast(0)
        val placeables = measurables.map { it.measure(androidx.compose.ui.unit.Constraints.fixedWidth(colWidth)) }
        val plan = BoardMasonryPlan.of(placeables.map { it.height }, columns, gap)
        layout(width, plan.foot) {
            placeables.forEachIndexed { i, p ->
                val c = plan.column[i]
                if (c >= 0) p.placeRelative(c * (colWidth + gap), plan.top[i])
            }
        }
    }
}
