package org.homefellow.app.today

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ExitToApp
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material.icons.outlined.PersonAdd
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.time.ZonedDateTime
import org.homefellow.app.core.WeatherForecast
import org.homefellow.app.design.HouseholdPicture
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.photos.PhotoPick
import org.homefellow.app.screen.Face
import org.homefellow.app.screen.ScreenModel
import org.homefellow.app.screen.ScreenSnapshot
import org.homefellow.app.screen.ScreenWords

@Composable
internal fun BentoPage(
    board: TodayBoard, s: ScreenSnapshot, actions: BoardActions, now: ZonedDateTime,
    weather: WeatherForecast?, selected: String?, photo: PhotoPick?, retap: Int,
    model: ScreenModel? = null, offer: @Composable () -> Unit = {}, childChores: (@Composable () -> Unit)? = null,
) {
    val wall = actions.wall
    val filter = s.person(selected)?.id
    val cards = board.active.filter {
        when (it.id) {
            "todos" -> s.showsTodos
            "chores" -> s.showsChores
            "groceries" -> s.showsLists
            "photo" -> s.photos
            else -> true
        }
    }
    var customize by remember { mutableStateOf(false) }
    var forecast by remember { mutableStateOf(false) }
    val editable = actions.canChange && (!s.shared || s.codeSet)
    val status = if (wall) Modifier else Modifier.statusBarsPadding().navigationBarsPadding()
    BoxWithConstraints(Modifier.fillMaxSize().background(Palette.Cream).then(status)) {
        val wide = maxWidth >= 620.dp
        val inset = when { maxWidth >= 1000.dp -> 24.dp; wide -> 18.dp; else -> 14.dp }
        Column(
            Modifier.fillMaxSize().padding(horizontal = inset).padding(top = if (wide) 16.dp else 8.dp, bottom = 12.dp),
            verticalArrangement = Arrangement.spacedBy(if (wide) 12.dp else 9.dp),
        ) {
            TodayTop(
                s, now, weather, actions, filter, wide, cards,
                customize = if (editable) ({ customize = true }) else null,
                forecast = { forecast = true },
            )
            if (wide) offer()
            if (cards.isEmpty()) {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    if (editable) TextButton(onClick = { customize = true }) { Text("Choose cards for Today") }
                    else Text("No cards selected", style = Look.item)
                }
            } else {
                TodayGrid(cards, wall, retap, banner = { if (!wide) offer() }) { item, fitted ->
                    when (item.id) {
                        "schedule" -> Schedule(s, actions, filter, now, weather, item.variant, fitted)
                        "todos" -> TodosCard(s, actions, filter, fitted, item.variant == "compact")
                        "chores" -> ChoresCard(s, actions, filter, fitted, item.variant == "dots", childChores)
                        "groceries" -> GroceriesCard(s, actions, fitted, item.variant == "twocol")
                        "photo" -> PhotoCard(actions, fitted, photo, now.hour, model)
                        "note" -> NoteCard(actions, fitted, board.device, editable, s.shared)
                    }
                }
            }
        }
    }
    if (customize) CustomizeToday(board, s.shared, actions) { customize = false }
    if (forecast && weather != null) Forecast(weather, now) { forecast = false }
}

/** Creation belongs to the current page on both sides of the tablet breakpoint. */
@Composable
internal fun TodayAddMenu(addEvent: () -> Unit, addTodo: () -> Unit, addHome: (() -> Unit)? = null) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }) {
            Icon(Icons.Outlined.Add, "Add", tint = Palette.Ink)
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }, containerColor = Palette.White) {
            DropdownMenuItem(text = { Text("New event") }, onClick = { open = false; addEvent() })
            DropdownMenuItem(text = { Text("New to-do") }, onClick = { open = false; addTodo() })
            if (addHome != null) {
                DropdownMenuItem(text = { Text("Add to Home") }, onClick = { open = false; addHome() })
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun TodayTop(
    s: ScreenSnapshot, now: ZonedDateTime, weather: WeatherForecast?, actions: BoardActions,
    filter: String?, wide: Boolean, cards: List<TodayPlacement>, customize: (() -> Unit)?, forecast: () -> Unit,
) {
    val wall = actions.wall
    val large = LocalDensity.current.fontScale > 1.25f
    val rail = org.homefellow.app.app.LocalIsTabletNavRail.current
    val buttons = @Composable {
        if (wall) {
            if (!s.shared) {
                TextButton(onClick = actions.leave) {
                    Icon(Icons.AutoMirrored.Outlined.ExitToApp, "Back to the app", tint = Palette.Ink)
                    if (wide) Text(" Back to the app", style = Look.heading)
                }
            }
            if (wide && weather != null) Conditions(weather, s.today, true, forecast)
        } else {
            IconButton(onClick = actions.search) { Icon(Icons.Outlined.Search, "Search", tint = Palette.Ink) }
        }
        if (customize != null) {
            if (wide && !wall) {
                Row(Modifier.clip(CircleShape).background(Palette.White).clickable(onClick = customize)
                    .padding(horizontal = 14.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Outlined.Tune, null, Modifier.size(18.dp), tint = Palette.Ink)
                    Text("  Customize", style = Look.heading)
                }
            } else IconButton(onClick = customize) { Icon(Icons.Outlined.Tune, "Customize Today", tint = Palette.Ink) }
        }
        if (wall) {
            Text(
                ScreenWords.clock(now.hour, now.minute), style = if (wide) Look.display.copy(fontFamily = Look.item.fontFamily) else Look.lead,
                modifier = Modifier.combinedClickable(onClick = actions.touched, onLongClick = actions.settings,
                    onLongClickLabel = "Keep it on this screen").padding(horizontal = 8.dp),
            )
        } else {
            if (actions.canChange && actions.addEvent != null) {
                TodayAddMenu(actions.addEvent, actions.addTodo, actions.addHome)
            }
            if (!rail) {
                IconButton(onClick = actions.settings, modifier = Modifier.semantics { contentDescription = "Settings" }) {
                    HouseholdPicture(34.dp)
                }
            }
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val wrap = large || maxWidth < 375.dp || (wall && maxWidth < 720.dp)
        val heading = @Composable {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(ScreenWords.weekday(s.today), style = if (wide || wrap) Look.display else Look.title,
                    modifier = Modifier.semantics { heading() })
                if (wide || wrap) Text(ScreenWords.monthDay(s.today), style = Look.heading.copy(color = Palette.Ink2))
            }
        }
        if (wrap) {
            Column {
                heading()
                Row(Modifier.horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) { buttons() }
            }
        } else Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                heading()
                if (!wide) Text(ScreenWords.monthDay(s.today), style = Look.small)
            }
            buttons()
        }
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            Modifier.weight(1f).horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(7.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            val haptics = org.homefellow.app.design.rememberHaptics()
            (listOf(null) + s.people).forEach { person ->
                val active = filter == person?.id
                Box(
                    Modifier.heightIn(min = 44.dp).clip(CircleShape).semantics { selected = active }
                        .clickable {
                            val next = if (active) null else person?.id
                            if (next != filter) {
                                haptics.selection()
                                actions.choose(next)
                            }
                        }, contentAlignment = Alignment.Center,
                ) {
                    Row(
                        Modifier.background(if (active) Palette.Ink else Palette.White, CircleShape)
                            .border(1.dp, Palette.Line, CircleShape)
                            .padding(start = if (person == null) 15.dp else 6.dp, end = 13.dp)
                            .heightIn(min = if (wall) 46.dp else 36.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        if (person != null) Face(person, if (wall) 32.dp else 24.dp)
                        Text(person?.name ?: "All", style = if (wall) Look.item else Look.heading,
                            color = if (active) Palette.White else Palette.Ink)
                    }
                }
            }
        }
        if (!wall && !rail && cards.none { it.id == "schedule" }) {
            IconButton(onClick = actions.openCalendar) {
                Icon(Icons.Outlined.CalendarMonth, "Calendar", tint = Palette.Ink)
            }
        }
        if (!wall && s.showsTodos && actions.allTodos != null && cards.none { it.id == "todos" }) {
            IconButton(onClick = actions.allTodos) {
                Icon(Icons.Outlined.Checklist, "All to-dos", tint = Palette.Ink)
            }
        }
        if (weather != null && (!wall || !wide)) Conditions(weather, s.today, wide, forecast)
    }
}

@Composable
private fun TodayGrid(
    cards: List<TodayPlacement>, wall: Boolean, retap: Int, banner: @Composable () -> Unit, card: @Composable (TodayPlacement, Boolean) -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // Decide the card layout before the IME shrinks its viewport. Switching to a stack
        // while typing would dispose the focused field and immediately dismiss the keyboard.
        val scale = LocalDensity.current.fontScale.coerceAtLeast(1f)
        val plan = BentoPlan.arrange(cards, maxWidth.value.toInt(), maxHeight.value.toInt(), scale > 1.35f)
        val gap = if (maxWidth >= 1020.dp) 16.dp else 12.dp
        val scroll = rememberScrollState()
        LaunchedEffect(retap) { if (retap > 0) scroll.animateScrollTo(0) }
        val viewport = if (wall) Modifier else Modifier.imePadding()
        if (plan.stack) {
            Column(Modifier.fillMaxWidth().then(viewport).verticalScroll(scroll), verticalArrangement = Arrangement.spacedBy(gap)) {
                banner()
                cards.forEach { key(it.id) { card(it, false) } }
            }
        } else {
            val h = maxHeight
            val width = maxWidth
            val size = if (wall) Modifier.fillMaxSize()
                else Modifier.fillMaxSize().then(viewport).verticalScroll(scroll).height(h)
            Row(size, horizontalArrangement = Arrangement.spacedBy(gap)) {
                plan.leading?.let {
                    Box(Modifier.width(if (plan.rows.isEmpty()) width else (width - gap) * 0.44f).fillMaxHeight()) { card(it, true) }
                }
                if (plan.rows.isNotEmpty()) {
                    val short = h < (if (wall) 224.dp else 190.dp) * scale * plan.rows.size + gap * (plan.rows.size - 1)
                    val vertical = if (short) Modifier.verticalScroll(rememberScrollState()) else Modifier.fillMaxHeight()
                    Column(Modifier.weight(1f).then(vertical), verticalArrangement = Arrangement.spacedBy(gap)) {
                        plan.rows.forEach { row ->
                            Row(
                                if (short) Modifier.height(260.dp * scale) else Modifier.weight(1f),
                                horizontalArrangement = Arrangement.spacedBy(gap),
                            ) {
                                row.forEach { item ->
                                    key(item.id) { Box(Modifier.weight(item.columns.toFloat()).fillMaxHeight()) { card(item, true) } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

internal fun Modifier.cardSurface(color: Color = Palette.White): Modifier {
    val shape = RoundedCornerShape(18.dp)
    return fillMaxWidth().clip(shape).background(color).border(1.dp, Palette.Line, shape)
}

@Composable
internal fun TodayTile(
    title: String, wall: Boolean, fitted: Boolean, count: Int? = null, link: String? = null,
    open: (() -> Unit)? = null, add: (() -> Unit)? = null,
    foot: @Composable () -> Unit = {}, body: @Composable ColumnScope.() -> Unit,
) {
    val size = if (fitted) Modifier.fillMaxSize() else Modifier
    Column(size.cardSurface().padding(horizontal = if (wall) 16.dp else 14.dp).padding(top = 4.dp, bottom = 14.dp)) {
        Row(Modifier.fillMaxWidth().heightIn(min = 46.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                Text(title, style = if (wall) Look.lead else Look.heading, modifier = Modifier.weight(1f, false).semantics { heading() })
                if (count != null && count > 0) {
                    Text(count.toString(), style = if (wall) Look.heading else Look.small,
                        modifier = Modifier.background(Palette.Line.copy(alpha = 0.08f), CircleShape).padding(horizontal = 7.dp, vertical = 2.dp))
                }
            }
            if (add != null) IconButton(onClick = add, modifier = Modifier.size(42.dp)) {
                Icon(Icons.Outlined.Add, if (title == "To-dos") "Add to-do" else "Add event", Modifier.size(19.dp), tint = Palette.Ink2)
            }
            if (link != null && open != null) {
                Row(Modifier.heightIn(min = 44.dp).clickable(onClick = open), verticalAlignment = Alignment.CenterVertically) {
                    Text(link, style = if (wall) Look.heading else Look.small, color = Palette.Ink2)
                    Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, null, Modifier.size(17.dp), tint = Palette.Ink2)
                }
            }
        }
        val rows = if (fitted) Modifier.weight(1f).verticalScroll(rememberScrollState()) else Modifier
        Column(rows.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(7.dp), content = body)
        foot()
    }
}

@Composable
internal fun BentoOffer(text: String, button: String, onClick: () -> Unit, secondary: String, onSecondary: () -> Unit) {
    BoxWithConstraints(Modifier.cardSurface()) {
        val full = maxWidth >= 490.dp
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp).heightIn(min = 52.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (full) {
                Box(Modifier.size(32.dp).background(Palette.SunPale, CircleShape), contentAlignment = Alignment.Center) {
                    Icon(if (button == "Invite") Icons.Outlined.PersonAdd else Icons.Outlined.CalendarMonth,
                        null, Modifier.size(18.dp), tint = Palette.Ink)
                }
            }
            Text(text, style = Look.heading, modifier = Modifier.weight(1f))
            if (full) TextButton(onClick = onSecondary) { Text(secondary, style = Look.body, color = Palette.Ink2) }
            else IconButton(onClick = onSecondary) { Icon(Icons.Outlined.Close, secondary, Modifier.size(18.dp), tint = Palette.Ink2) }
            org.homefellow.app.design.QuietOutlineButton(text = button, onClick = onClick)
        }
    }
}
