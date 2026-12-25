package org.homefellow.app.home

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.MoreHoriz
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Email
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.Map
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Chat
import androidx.compose.material.icons.automirrored.outlined.ListAlt
import androidx.compose.material.icons.automirrored.outlined.Message
import androidx.compose.material.icons.automirrored.outlined.NoteAdd
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Cake
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.LockOpen
import androidx.compose.material.icons.outlined.Call
import androidx.compose.material.icons.outlined.CameraAlt
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Directions
import androidx.compose.material.icons.outlined.DirectionsCar
import androidx.compose.material.icons.outlined.LocationOn
import androidx.compose.material.icons.outlined.People
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import org.homefellow.app.PersonSummary
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.ownEventGround
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.Space

/** The next thing, on a white card under the name: a to-do with its round check (and a repeating one's rhythm), an event with its leaf. */
@Composable
internal fun PageNextCard(
    item: HomeComingItem,
    today: LocalDate,
    canTick: Boolean,
    doneLine: String?,
    struck: Boolean,
    personName: (String) -> String?,
    onTick: (org.homefellow.app.today.DueTodo) -> Unit,
    onOpen: (HomeComingItem) -> Unit,
    subjectColour: Color? = null,
) {
    val todo = (item as? HomeComingItem.Todo)?.todo
    val done = todo != null && (doneLine != null || struck)
    val rhythm = todo?.let { PageRhythm.of(it, today) }?.let { if (doneLine != null) it.emptied() else it }
    AppCard(contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (todo != null) {
                PageTodoCheckCircle(done = done, enabled = canTick && !done, onClick = { onTick(todo) })
            } else {
                PageLeaf(date = item.day, today = today)
            }
            Row(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(8.dp))
                    .clickable { onOpen(item) },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (item is HomeComingItem.Event) PageRule(pageRuleColour(item, subjectColour))
                Column(Modifier.weight(1f).alpha(if (done && rhythm == null) 0.5f else 1f)) {
                    Text(
                        text = PageComing.title(item),
                        // The to-do row's title, as everywhere (atab-077): Onest Item, not a heavier weight.
                        style = Look.item.copy(
                            textDecoration = if (done && rhythm == null) TextDecoration.LineThrough else TextDecoration.None,
                        ),
                    )
                    (doneLine ?: PageComing.sub(item, today, personName))?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
                }
            }
        }
        if (rhythm != null) {
            Spacer(Modifier.height(14.dp))
            HorizontalDivider(color = Palette.Line)
            Spacer(Modifier.height(12.dp))
            PageRhythmBar(rhythm = rhythm)
        }
    }
}

/** Coming up (a person's What's on): the three after the next thing, soonest first; See all when more follow. */
@Composable
internal fun PageComingSection(
    heading: String,
    items: List<HomeComingItem>,
    today: LocalDate,
    canTick: Boolean,
    struck: Set<String>,
    personName: (String) -> String?,
    onTick: (org.homefellow.app.today.DueTodo) -> Unit,
    onOpen: (HomeComingItem) -> Unit,
    onSeeAll: () -> Unit,
    subjectColour: Color? = null,
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        // A page's headings start on its title's and its cards' edge, as every other screen's (android-phone-r3n003).
        PageHeading(heading)
        AppCard(contentPadding = PaddingValues(0.dp)) {
            Column {
                items.take(3).forEachIndexed { i, item ->
                    // From the rows' text column to the card's edge (aphone-012).
                    if (i > 0) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = PAGE_COMING_TEXT_INSET))
                    PageComingRow(
                        item = item,
                        today = today,
                        canTick = canTick,
                        done = (item as? HomeComingItem.Todo)?.todo?.id?.let { it in struck } == true,
                        personName = personName,
                        onTick = onTick,
                        onOpen = { onOpen(item) },
                        subjectColour = subjectColour,
                    )
                }
                if (items.size > 3) {
                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 52.dp)
                            .clickable(onClick = onSeeAll)
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("See all ${items.size}", style = Look.item, modifier = Modifier.weight(1f))
                        Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(18.dp))
                    }
                }
            }
        }
    }
}

/** One thing coming up: the leaf, the calendar's rule, the title and its line; a to-do's check at the end. */
@Composable
internal fun PageComingRow(
    item: HomeComingItem,
    today: LocalDate,
    canTick: Boolean,
    done: Boolean,
    personName: (String) -> String?,
    onTick: (org.homefellow.app.today.DueTodo) -> Unit,
    onOpen: () -> Unit,
    subjectColour: Color? = null,
) {
    val todo = (item as? HomeComingItem.Todo)?.todo
    val birthday = PageComing.isBirthday(item)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 60.dp)
            .clickable(onClick = onOpen)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        // Each with its leaf, so the dates lead every row on one edge; then one slot holding an event's rule or, for
        // a to-do, its check in the rule's place (the guide's 15, as iOS `PageComingRow`). The check's 44 dp target
        // spills over the slot's edges rather than pushing the words along.
        PageLeaf(date = item.day, today = today)
        Box(Modifier.width(PAGE_COMING_SLOT), contentAlignment = Alignment.Center) {
            if (todo != null && canTick) {
                Box(Modifier.requiredSize(44.dp), contentAlignment = Alignment.Center) {
                    PageTodoCheckCircle(done = done, enabled = !done, onClick = { onTick(todo) })
                }
            } else {
                PageRule(pageRuleColour(item, subjectColour))
            }
        }
        Column(Modifier.weight(1f).alpha(if (done) 0.5f else 1f)) {
            Text(
                text = PageComing.title(item),
                style = Look.item.copy(textDecoration = if (done) TextDecoration.LineThrough else TextDecoration.None),
                // A person's own birthday: the page's only yellow, sun pale behind the title.
                modifier = if (birthday) Modifier.ownEventGround() else Modifier,
            )
            PageComing.sub(item, today, personName)?.let {
                // Two lines break at a phrase's edge, never orphaning "of December 6" (aphone-063).
                org.homefellow.app.design.PhraseText(text = it, style = Look.body.copy(color = Palette.Ink2))
            }
        }
    }
}

/** The slot after a coming row's leaf: the rule, or a to-do's 26 dp check. */
private val PAGE_COMING_SLOT = 26.dp

/** Where a coming row's words start (padding, leaf, gap, slot, gap), and the hairline between rows with them. */
internal val PAGE_COMING_TEXT_INSET = 14.dp + 44.dp + 10.dp + PAGE_COMING_SLOT + 10.dp

@Composable
private fun PageRule(colour: Color) {
    Box(
        modifier = Modifier
            .width(3.dp)
            .height(34.dp)
            .clip(RoundedCornerShape(50))
            .background(colour),
    )
}

/**
 * The rule beside a thing coming up: a birthday's gold; an event the colour of whoever the page is about, as the
 * agenda colours it by who it's for (R2 n005), else its calendar's; nothing for a to-do.
 */
private fun pageRuleColour(item: HomeComingItem, subjectColour: Color? = null): Color = when (item) {
    is HomeComingItem.Birthday -> Palette.Gold
    is HomeComingItem.Event -> when {
        item.event.madeBy == PageComing.BIRTHDAY_RULE -> Palette.Gold
        subjectColour != null -> subjectColour
        !item.event.colour.isNullOrBlank() -> Palette.calendarColor(item.event.colour)
        else -> Palette.Ink3
    }
    is HomeComingItem.Todo -> Color.Transparent
}

/**
 * Who looks after it (or, on a helper's page, Looks after): one row per helper with what they do together ("Vet and
 * groomer"). Each role can be removed independently, with Undo.
 */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
internal fun PageLinksSection(
    page: HomeEntityPageData,
    allLists: HomeListsData,
    canEdit: Boolean,
    onOpenEntity: (String) -> Unit,
    onRemove: (String) -> Unit,
    onAdd: () -> Unit,
) {
    val isProvider = page.entityType == HomeEntityType.Provider
    val links = if (isProvider) page.looksAfter else page.providers
    val rows = HomeWords.jobRows(links)
    if (rows.isEmpty() && !canEdit) return
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PageHeading(PageLinks.heading(page))
        AppCard(contentPadding = PaddingValues(0.dp)) {
            Column {
                rows.forEachIndexed { idx, r ->
                    val other = r.id?.let { oid -> (allLists.allActive + allLists.gone).firstOrNull { it.id == oid } }
                    val jobs = links.filter { it.id in r.uses }
                    val sub = when {
                        isProvider && jobs.all { it.job == "insurer" } -> other?.let(HomeLines::rowLine).orEmpty()
                        isProvider && other != null && (other.entityType == HomeEntityType.Vehicle || other.entityType == HomeEntityType.Appliance) ->
                            listOfNotNull(r.line.takeIf { it.isNotBlank() }, HomeLines.rowLine(other)).joinToString(" · ")
                        isProvider -> r.line
                        else -> listOfNotNull(r.line.takeIf { it.isNotBlank() }, other?.providerFocus?.label).joinToString(" · ")
                    }
                    val label = if (r.id == null) "The whole household" else r.name
                    var menu by remember(r.uses) { mutableStateOf(false) }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 60.dp)
                                .combinedClickable(
                                    onClick = { r.id?.let(onOpenEntity) },
                                    onLongClick = if (canEdit) ({ menu = true }) else null,
                                    onLongClickLabel = if (canEdit) "More" else null,
                                )
                                .padding(horizontal = 14.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            // The adjacent name already identifies the provider to TalkBack.
                            Box(Modifier.clearAndSetSemantics { }) {
                                when {
                                    other != null -> HomeEntityAvatar(entity = other, size = 44.dp)
                                    r.id == null -> org.homefellow.app.design.HouseholdPicture(size = 44.dp)
                                    else -> PersonAvatar(id = r.id, name = r.name, picture = null, size = 44.dp)
                                }
                            }
                            Column(Modifier.weight(1f)) {
                                Text(label, style = Look.item)
                                if (sub.isNotEmpty()) Text(sub, style = Look.body.copy(color = Palette.Ink2))
                                jobs.firstNotNullOfOrNull { it.phone }?.let { Text(it, style = Look.body) }
                            }
                            if (r.id != null && !canEdit) {
                                Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(18.dp))
                            }
                        }
                        if (canEdit) Box {
                            IconButton(onClick = { menu = true }) {
                                Icon(Icons.Filled.MoreHoriz, contentDescription = "Manage links with $label", tint = Palette.Ink2)
                            }
                            DropdownMenu(expanded = menu, onDismissRequest = { menu = false }, containerColor = Palette.Sheet) {
                                jobs.forEach { job ->
                                    val role = HomeWords.jobLabel(job)?.lowercase()
                                    DropdownMenuItem(
                                        text = { Text(if (role == null) "Remove link" else "Remove $role link", style = Look.body.copy(color = Palette.Error)) },
                                        onClick = {
                                            menu = false
                                            onRemove(job.id)
                                        },
                                    )
                                }
                            }
                        }
                    }
                    if (idx < rows.lastIndex || canEdit) {
                        HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 72.dp))
                    }
                }
                if (canEdit) {
                    PageAddRow(PageLinks.addLabel(page), onAdd)
                }
            }
        }
    }
}

@Composable
private fun PageHeading(text: String) {
    Text(text, style = Look.heading.copy(color = Palette.Ink), modifier = Modifier.semantics { heading() })
}

/** Same heading and inset for service records and the parts used to maintain this item. */
@Composable
internal fun PageActionCard(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PageHeading(title)
        AppCard(contentPadding = PaddingValues(horizontal = 16.dp, vertical = 4.dp), content = content)
    }
}

@Composable
internal fun PageAddRow(text: String, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(Icons.Filled.Add, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(20.dp))
        Text(text, style = Look.item)
    }
}

/**
 * A helper's Contact: Phone, Email, Website, Address and Account, each a label over its value with what a tap does at
 * the right (call, write, open the browser, open the map, show the account after the screen lock). A long press
 * offers Change and Copy. Then Add a detail.
 */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
internal fun PageContactSection(
    page: HomeEntityPageData,
    canEdit: Boolean,
    only: HomeDetailRules.Group?,
    accountShown: Boolean,
    onShowAccount: () -> Unit,
    onOpen: (HomeDetail) -> Unit,
    onChange: (HomeDetail) -> Unit,
    onCopy: (HomeDetail) -> Unit,
    onAddDetail: () -> Unit,
) {
    if (canEdit && (only != HomeDetailRules.Group.Contact || !page.isInsurer)) {
        HomeDetailRules.providerPrompt(page)?.let { (label, detail) ->
            QuestionChoiceCapsule(label = label, onClick = { onChange(detail) })
        }
    }
    val sections = HomeDetailRules.providerSections(page)
    sections.forEachIndexed { section, (heading, known) ->
        if (only != null && heading != only) return@forEachIndexed
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            PageHeading(heading.label)
            AppCard(contentPadding = PaddingValues(0.dp)) {
                Column {
                    known.forEachIndexed { i, d ->
                        if (i > 0) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                        var menu by remember(d.id) { mutableStateOf(false) }
                        val shown = HomeFormatter.displayDetailValue(d, unlocked = accountShown).orEmpty()
                        val actionable = canEdit || d.id == "account" || HomeContact.uri(d.id, shown) != null
                        Box {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 60.dp)
                                    .combinedClickable(
                                        onClick = {
                                            if (!actionable) menu = true else if (d.id == "account") onShowAccount() else onOpen(d)
                                        },
                                        onLongClick = if (d.id != "account" || canEdit) ({ menu = true }) else null,
                                    )
                                    .padding(horizontal = 16.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Column(Modifier.weight(1f)) {
                                    Text(HomeFormatter.detailLabel(d, page), style = Look.small.copy(color = Palette.Ink2))
                                    Text(shown, style = Look.item)
                                }
                                if (actionable) Box(
                                    modifier = Modifier.size(34.dp).clip(CircleShape).background(Palette.Ink.copy(alpha = 0.07f)),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = when (d.id) {
                                            in HomeContact.phoneFields -> Icons.Outlined.Call
                                            "email" -> Icons.Outlined.Email
                                            "website" -> Icons.Outlined.Language
                                            "address" -> Icons.Outlined.Map
                                            "account" -> if (accountShown) Icons.Filled.LockOpen else Icons.Filled.Lock
                                            else -> Icons.Outlined.Edit
                                        },
                                        contentDescription = when (d.id) {
                                            in HomeContact.phoneFields -> "Call"
                                            "email" -> "Write"
                                            "website" -> "Open"
                                            "address" -> "Open the map"
                                            "account" -> if (accountShown) "Hide" else "Show after the screen lock"
                                            else -> "Change"
                                        },
                                        tint = Palette.Ink,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                                if (d.id == "account" && accountShown && canEdit) {
                                    IconButton(onClick = { onChange(d) }) {
                                        Icon(Icons.Outlined.Edit, contentDescription = "Change " + HomeFormatter.detailLabel(d, page).lowercase())
                                    }
                                }
                            }
                            DropdownMenu(expanded = menu, onDismissRequest = { menu = false }, containerColor = Palette.Sheet) {
                                if (canEdit) {
                                    DropdownMenuItem(text = { Text("Change", style = Look.body) }, onClick = {
                                        menu = false
                                        onChange(d)
                                    })
                                }
                                if (d.id != "account") {
                                    DropdownMenuItem(text = { Text("Copy", style = Look.body) }, onClick = {
                                        menu = false
                                        onCopy(d)
                                    })
                                }
                            }
                        }
                    }
                    if (canEdit && page.free.isEmpty() && section == sections.lastIndex) {
                        HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                        PageAddRow("Add a detail", onAddDetail)
                    }
                }
            }
        }
    }
}

/** Use the same groups as Edit. Add a detail follows the last group. */
@Composable
internal fun PageDetailsSection(
    page: HomeEntityPageData,
    featuring: List<HouseholdSupply>,
    interval: HomeDetail?,
    canEdit: Boolean,
    onTapFact: (HomeDetailRules.Fact) -> Unit,
    onAddEnergy: (HomeDetail) -> Unit,
    onAddDetail: () -> Unit,
    /** In a page's side pane: each fact a label and value row (the guide's "About as label and value rows"). */
    asRows: Boolean = false,
) {
    val groups = remember(page, featuring, interval) { HomeDetailRules.groups(page, featuring, interval) }
    val largeText = androidx.compose.ui.platform.LocalDensity.current.fontScale >= LARGE_TEXT_SCALE
    val next = if (canEdit && page.left == null) page.typedUnfilled.firstOrNull { EnergyField.fromId(it.id) != null } else null
    val emptyProvider = page.entityType == HomeEntityType.Provider && HomeDetailRules.known(page).isEmpty()
    if (groups.isEmpty() && next == null && featuring.isEmpty() && !(canEdit && (emptyProvider || page.entityType == HomeEntityType.Appliance))) return
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PageHeading(groups.firstOrNull()?.first ?: "Details")
        AppCard(contentPadding = PaddingValues(0.dp)) {
            Column {
                groups.forEachIndexed { gi, (heading, facts) ->
                    if (gi > 0) {
                        Text(heading, style = Look.heading.copy(color = Palette.Ink), modifier = Modifier.semantics { heading() }.padding(start = 16.dp, top = 16.dp, bottom = 6.dp))
                    }
                    if (asRows) {
                        facts.forEachIndexed { fi, f ->
                            if (fi > 0) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable(enabled = canEdit) { onTapFact(f) }
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Text(f.label, style = Look.body.copy(color = Palette.Ink2), modifier = Modifier.width(96.dp))
                                Text(f.value, style = Look.body, modifier = Modifier.weight(1f))
                            }
                        }
                        return@forEachIndexed
                    }
                    val rows = if (largeText) facts.map { listOf(it) } else HomeDetailRules.rows(facts)
                    rows.forEachIndexed { ri, row ->
                        if (ri > 0) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                        Row(Modifier.fillMaxWidth().height(androidx.compose.foundation.layout.IntrinsicSize.Min)) {
                            row.forEachIndexed { j, f ->
                                if (j > 0) {
                                    Box(Modifier.width(1.dp).fillMaxHeight().padding(vertical = 12.dp).background(Palette.Line))
                                }
                                Column(
                                    modifier = Modifier
                                        .weight(1f)
                                        .clickable(enabled = canEdit) { onTapFact(f) }
                                        .padding(horizontal = 16.dp, vertical = 12.dp),
                                ) {
                                    Text(f.label, style = Look.small.copy(color = Palette.Ink2))
                                    Spacer(Modifier.height(2.dp))
                                    Text(f.value, style = Look.item)
                                }
                            }
                            if (row.size == 1 && !row[0].wide && !largeText) Spacer(Modifier.weight(1f))
                        }
                    }
                }
                if (canEdit) {
                    if (next != null) {
                        if (groups.isNotEmpty()) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                        EnergyField.fromId(next.id)?.let { field -> PageAddRow(field.action) { onAddEnergy(next) } }
                    }
                    if (groups.isNotEmpty() || next != null) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                    PageAddRow("Add a detail", onAddDetail)
                }
            }
        }
    }
}

/** A gone page's picture, greyed (iOS: saturation 0.25). */
internal fun Modifier.greyed(gone: Boolean): Modifier = if (!gone) this else this.drawWithContent {
    val paint = androidx.compose.ui.graphics.Paint().apply {
        colorFilter = androidx.compose.ui.graphics.ColorFilter.colorMatrix(
            androidx.compose.ui.graphics.ColorMatrix().apply { setToSaturation(0.25f) },
        )
    }
    drawIntoCanvas { canvas ->
        canvas.saveLayer(androidx.compose.ui.geometry.Rect(androidx.compose.ui.geometry.Offset.Zero, size), paint)
        drawContent()
        canvas.restore()
    }
}

/** Notes, newest first: the writer's face, then "October 3, Jo"; a long press offers Keep off family screens and Remove. */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
internal fun EntityPageNotesSection(
    notes: List<HomeNote>,
    today: LocalDate,
    canEdit: Boolean,
    personFor: (String?) -> PersonSummary?,
    onEditNote: (HomeNote) -> Unit,
    onAddNote: () -> Unit,
    onTogglePrivate: (HomeNote) -> Unit = {},
    onRemove: (HomeNote) -> Unit = {},
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PageHeading("Notes")
        AppCard(contentPadding = PaddingValues(0.dp)) {
            Column {
                notes.forEachIndexed { idx, note ->
                    val author = personFor(note.by)
                    val head = listOfNotNull(HomeFormatter.formatNoteDate(note.on, today), author?.name).joinToString(", ")
                    var menu by remember(note.id) { mutableStateOf(false) }
                    Box {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .combinedClickable(
                                    enabled = canEdit,
                                    onClick = { onEditNote(note) },
                                    onLongClick = { menu = true },
                                )
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            if (head.isNotEmpty() || note.isPrivate) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    if (author != null) PersonAvatar(person = author, size = 20.dp, ringed = false)
                                    if (head.isNotEmpty()) Text(head, style = Look.small.copy(color = Palette.Ink2))
                                    if (note.isPrivate) {
                                        Icon(Icons.Filled.Lock, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(12.dp))
                                        Text("Private", style = Look.small.copy(color = Palette.Ink2))
                                    }
                                }
                            }
                            Text(note.text, style = Look.body)
                        }
                        DropdownMenu(expanded = menu, onDismissRequest = { menu = false }, containerColor = Palette.Sheet) {
                            DropdownMenuItem(
                                text = { Text(if (note.isPrivate) "Show on family screens" else "Keep off family screens", style = Look.body) },
                                leadingIcon = { Icon(if (note.isPrivate) Icons.Filled.LockOpen else Icons.Filled.Lock, contentDescription = null, tint = Palette.Ink) },
                                onClick = {
                                    menu = false
                                    onTogglePrivate(note)
                                },
                            )
                            DropdownMenuItem(
                                text = { Text("Remove", style = Look.body.copy(color = Palette.Error)) },
                                onClick = {
                                    menu = false
                                    onRemove(note)
                                },
                            )
                        }
                    }
                    if (idx < notes.lastIndex || canEdit) {
                        HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                    }
                }
                if (canEdit) {
                    PageAddRow("Add a note", onAddNote)
                }
            }
        }
    }
}

@Composable
internal fun ThinInviteCapsule(
    label: String,
    icon: ImageVector,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(50),
        color = Color.Transparent,
        border = BorderStroke(1.dp, Palette.Ink.copy(alpha = 0.25f)),
    ) {
        Row(
            modifier = Modifier
                .heightIn(min = 42.dp)
                .padding(horizontal = 14.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Icon(icon, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(16.dp))
            Text(label, style = Look.onest(15.sp, FontWeight.Medium, Palette.Ink))
        }
    }
}

internal fun inviteIcon(invite: PageThin.Invite): ImageVector = when (invite) {
    PageThin.Invite.Birthday, PageThin.Invite.Born -> Icons.Filled.Cake
    PageThin.Invite.Phone -> Icons.Outlined.Call
    PageThin.Invite.Picture -> Icons.Outlined.CameraAlt
    PageThin.Invite.Helper, PageThin.Invite.LooksAfter -> Icons.Outlined.People
    PageThin.Invite.Plate -> Icons.Outlined.DirectionsCar
    PageThin.Invite.Location, PageThin.Invite.Address -> Icons.Outlined.LocationOn
}

/** Month-over-day calendar leaf (`"Dec"` / `"5"`, `"Today"` for today), matching iOS `PageLeaf`. */
@Composable
internal fun PageLeaf(
    date: LocalDate?,
    today: LocalDate,
) {
    val isToday = date == today
    Column(
        modifier = Modifier.width(44.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = when {
                date == null -> ""
                isToday -> "Today"
                else -> HomeFormatter.shortMonth(date.monthValue)
            },
            style = Look.onest(12.sp, FontWeight.SemiBold, if (isToday) Palette.Ink else Palette.Ink2),
            maxLines = 1,
        )
        Text(
            text = date?.dayOfMonth?.toString() ?: "–",
            style = Look.onest(21.sp, FontWeight.SemiBold, Palette.Ink),
            maxLines = 1,
        )
    }
}

/** Round check button for inline to-do ticking (matching iOS `PageCheck`). */
@Composable
internal fun PageTodoCheckCircle(
    done: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val haptics = org.homefellow.app.design.rememberHaptics()
    Box(
        modifier = Modifier
            .size(44.dp)
            .clip(CircleShape)
            // The iPhone's check: a success buzz as it fills.
            .clickable(enabled = enabled) { if (!done) haptics.success(); onClick() },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .size(26.dp)
                .clip(CircleShape)
                .background(if (done) Palette.Ink else Color.Transparent)
                // An ink circle wherever a to-do can be ticked, as Today, To-dos and a list (android-phone-r2n006).
                .border(1.8.dp, if (done || enabled) Palette.Ink else Palette.Ink3, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            if (done) {
                Icon(
                    imageVector = Icons.Filled.Check,
                    contentDescription = "Done",
                    tint = Palette.White,
                    modifier = Modifier.size(15.dp),
                )
            }
        }
    }
}

/** Repeating to-do rhythm bar (`PageRhythm` segmented progress bar + Last done / Every labels). */
@Composable
internal fun PageRhythmBar(rhythm: PageRhythm) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            for (i in 0 until rhythm.segments) {
                val fill = rhythm.segmentFill(i)
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .height(6.dp)
                        .clip(RoundedCornerShape(50))
                        .background(Palette.Line),
                ) {
                    if (fill > 0f) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth(fill)
                                .fillMaxHeight()
                                .clip(RoundedCornerShape(50))
                                .background(Palette.Ink),
                        )
                    }
                }
            }
        }
        Row(modifier = Modifier.fillMaxWidth()) {
            Text(rhythm.fromLabel, style = Look.small)
            Spacer(Modifier.weight(1f))
            Text(rhythm.everyLabel, style = Look.small)
        }
    }
}

/**
 * Pinned bottom glass-style action bar matching iOS `PageActionBar`:
 * Call / Message / Directions capsule (when contact info exists) + `Ask about <name>` + `+` menu,
 * width capped at `720.dp` on tablets.
 */
@Composable
internal fun PageActionBar(
    page: HomeEntityPageData,
    canChange: Boolean,
    onCall: (String) -> Unit,
    onMessage: (String) -> Unit,
    onDirections: (String) -> Unit,
    onAsk: () -> Unit,
    onAddTodo: () -> Unit,
    onAddNote: () -> Unit,
    onAddDetail: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var addMenuExpanded by remember { mutableStateOf(false) }
    val phone = if (page.left == null && (page.entityType == HomeEntityType.Person || page.entityType == HomeEntityType.Provider)) {
        page.detailText("phone")
    } else null
    val address = if (page.left == null && page.entityType == HomeEntityType.Provider) {
        page.detailText("address")
    } else null
    val actionCount = (if (phone != null) 2 else 0) + (if (address != null) 1 else 0)
    // "Ask about Biscuit", or just "Ask" beside three buttons or when the whole words don't fit.
    var askFits by remember(page.id, page.name, actionCount) { mutableStateOf(true) }
    val askLabel = if (askFits) pageAskLabel(page, actionCount) else "Ask"

    val glassColor = Palette.Sheet.copy(alpha = 0.94f)
    val glassBorder = BorderStroke(1.dp, Palette.Line)

    Row(
        modifier = modifier
            // The page's reading column (720 less its margins), so the bar lines up with the cards above it.
            .widthIn(max = 720.dp - Space.margin * 2)
            .fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (phone != null || address != null) {
            Surface(
                shape = RoundedCornerShape(50),
                color = glassColor,
                border = glassBorder,
                shadowElevation = 6.dp,
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (phone != null) {
                        IconButton(onClick = { onCall(phone) }, modifier = Modifier.size(48.dp)) {
                            Icon(Icons.Outlined.Call, contentDescription = "Call", tint = Palette.Ink, modifier = Modifier.size(20.dp))
                        }
                        IconButton(onClick = { onMessage(phone) }, modifier = Modifier.size(48.dp)) {
                            Icon(Icons.AutoMirrored.Outlined.Message, contentDescription = "Message", tint = Palette.Ink, modifier = Modifier.size(20.dp))
                        }
                    }
                    if (address != null) {
                        IconButton(onClick = { onDirections(address) }, modifier = Modifier.size(48.dp)) {
                            Icon(Icons.Outlined.Directions, contentDescription = "Directions", tint = Palette.Ink, modifier = Modifier.size(20.dp))
                        }
                    }
                }
            }
        }

        Surface(
            onClick = onAsk,
            shape = RoundedCornerShape(50),
            color = glassColor,
            border = glassBorder,
            shadowElevation = 6.dp,
            modifier = Modifier
                .weight(1f)
                .height(50.dp),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = Icons.AutoMirrored.Outlined.Chat,
                    contentDescription = null,
                    tint = Palette.Ink,
                    modifier = Modifier.size(20.dp),
                )
                Text(
                    text = askLabel,
                    style = Look.onest(15.sp, FontWeight.Medium, Palette.Ink),
                    maxLines = 1,
                    softWrap = false,
                    onTextLayout = { if (askFits && it.hasVisualOverflow) askFits = false },
                )
            }
        }

        if (canChange && page.left == null) {
            Box {
                Surface(
                    onClick = { addMenuExpanded = true },
                    shape = CircleShape,
                    color = glassColor,
                    border = glassBorder,
                    shadowElevation = 6.dp,
                    modifier = Modifier.size(50.dp),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = Icons.Filled.Add,
                            contentDescription = "Add",
                            tint = Palette.Ink,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                }
                DropdownMenu(
                    expanded = addMenuExpanded,
                    onDismissRequest = { addMenuExpanded = false },
                    containerColor = Palette.Sheet,
                ) {
                    DropdownMenuItem(
                        text = { Text("To-do about ${HomeWords.inSentence(page)}", style = Look.body) },
                        leadingIcon = { Icon(Icons.Outlined.Checklist, contentDescription = null, tint = Palette.Ink) },
                        onClick = {
                            addMenuExpanded = false
                            onAddTodo()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Note", style = Look.body) },
                        leadingIcon = { Icon(Icons.AutoMirrored.Outlined.NoteAdd, contentDescription = null, tint = Palette.Ink) },
                        onClick = {
                            addMenuExpanded = false
                            onAddNote()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Detail", style = Look.body) },
                        leadingIcon = { Icon(Icons.AutoMirrored.Outlined.ListAlt, contentDescription = null, tint = Palette.Ink) },
                        onClick = {
                            addMenuExpanded = false
                            onAddDetail()
                        },
                    )
                }
            }
        }
    }
}

internal fun launchExternalIntent(context: Context, intent: Intent) {
    runCatching {
        context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}

/**
 * Authenticates via [SettingsBiometric] (API 23+ safe) before an account number shows. A phone with no screen lock
 * has nothing to ask with and shows it, as the iPhone does; a prompt that can't be asked never shows it.
 */
internal fun authenticateBiometric(
    context: Context,
    title: String,
    subtitle: String,
    onSuccess: () -> Unit,
    onError: (String) -> Unit,
) {
    org.homefellow.app.settings.SettingsBiometric.authenticate(
        context = context,
        title = title,
        subtitle = subtitle,
        onSuccess = onSuccess,
        onError = onError,
        openWithoutLock = true,
    )
}

/**
 * A page's actions as its toolbar's symbols beside the rail (the guide's page: Edit, Ask about Biscuit, `+` and More,
 * each a symbol), where a phone has the floating bar ([PageActionBar]): Call, Message and Directions where there are
 * a phone and an address, Ask, and `+` with the same menu.
 */
@Composable
internal fun PageToolbarActions(
    page: HomeEntityPageData,
    canChange: Boolean,
    onCall: (String) -> Unit,
    onMessage: (String) -> Unit,
    onDirections: (String) -> Unit,
    onAsk: () -> Unit,
    onAddTodo: () -> Unit,
    onAddNote: () -> Unit,
    onAddDetail: () -> Unit,
) {
    var addMenuExpanded by remember { mutableStateOf(false) }
    val phone = if (page.left == null && (page.entityType == HomeEntityType.Person || page.entityType == HomeEntityType.Provider)) {
        page.detailText("phone")
    } else null
    val address = if (page.left == null && page.entityType == HomeEntityType.Provider) page.detailText("address") else null
    if (phone != null) {
        IconButton(onClick = { onCall(phone) }) {
            Icon(Icons.Outlined.Call, contentDescription = "Call", tint = Palette.Ink)
        }
        IconButton(onClick = { onMessage(phone) }) {
            Icon(Icons.AutoMirrored.Outlined.Message, contentDescription = "Message", tint = Palette.Ink)
        }
    }
    if (address != null) {
        IconButton(onClick = { onDirections(address) }) {
            Icon(Icons.Outlined.Directions, contentDescription = "Directions", tint = Palette.Ink)
        }
    }
    IconButton(onClick = onAsk) {
        Icon(Icons.AutoMirrored.Outlined.Chat, contentDescription = pageAskLabel(page, 0), tint = Palette.Ink)
    }
    if (canChange && page.left == null) {
        Box {
            IconButton(onClick = { addMenuExpanded = true }) {
                Icon(Icons.Filled.Add, contentDescription = "Add", tint = Palette.Ink)
            }
            DropdownMenu(
                expanded = addMenuExpanded,
                onDismissRequest = { addMenuExpanded = false },
                containerColor = Palette.Sheet,
            ) {
                DropdownMenuItem(
                    text = { Text("To-do about ${HomeWords.inSentence(page)}", style = Look.body) },
                    leadingIcon = { Icon(Icons.Outlined.Checklist, contentDescription = null, tint = Palette.Ink) },
                    onClick = {
                        addMenuExpanded = false
                        onAddTodo()
                    },
                )
                DropdownMenuItem(
                    text = { Text("Note", style = Look.body) },
                    leadingIcon = { Icon(Icons.AutoMirrored.Outlined.NoteAdd, contentDescription = null, tint = Palette.Ink) },
                    onClick = {
                        addMenuExpanded = false
                        onAddNote()
                    },
                )
                DropdownMenuItem(
                    text = { Text("Detail", style = Look.body) },
                    leadingIcon = { Icon(Icons.AutoMirrored.Outlined.ListAlt, contentDescription = null, tint = Palette.Ink) },
                    onClick = {
                        addMenuExpanded = false
                        onAddDetail()
                    },
                )
            }
        }
    }
}
