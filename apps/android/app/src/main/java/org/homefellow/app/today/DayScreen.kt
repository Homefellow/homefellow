package org.homefellow.app.today

import org.homefellow.app.design.PageHeading
import org.homefellow.app.design.PageAdd
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.raisedCard
import androidx.compose.runtime.key
import org.homefellow.app.design.Space
import org.homefellow.app.design.Hairline
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import org.homefellow.app.design.EmptyLine
import org.homefellow.app.design.PrimarySunButton
import java.time.LocalTime
import java.time.ZoneId
import org.homefellow.app.PersonSummary
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonRule
import org.homefellow.app.design.ReadableColumn

/**
 * Full-day schedule screen with all-day banner, day to-dos, and hourly vertical timeline
 * featuring `NowLine` on today, side-by-side overlap layout, and `PersonRule` person colours.
 */
@Composable
fun DayScreen(
    day: LocalDate,
    today: LocalDate,
    timeZone: ZoneId,
    uiState: TodayUiState,
    peopleById: Map<String, PersonSummary>,
    colourMap: Map<String, String>,
    canChange: Boolean,
    onChangeDay: (LocalDate) -> Unit,
    onBack: () -> Unit,
    onOpenEvent: (AgendaItem) -> Unit,
    onOpenTodo: (DueTodo) -> Unit,
    onTickTodo: (DueTodo) -> Unit,
    onAddEvent: (LocalDate) -> Unit,
    onAddTodo: (LocalDate) -> Unit,
    onEnsureRange: suspend (LocalDate, LocalDate) -> Unit,
    onSkipTodo: ((DueTodo) -> Unit)? = null,
    onNotNeededTodo: ((DueTodo) -> Unit)? = null,
    onDoneByTodo: ((DueTodo, String) -> Unit)? = null,
    people: List<PersonSummary> = emptyList(),
    currentPersonId: String? = null,
) {
    var addMenuOpen by remember { mutableStateOf(false) }

    LaunchedEffect(day) {
        onEnsureRange(day, day)
    }

    val all = uiState.onDay(day)
    val topEvents = all.filter { AgendaPlacing.isTopOfDay(it, day) }
    val timedEvents = all.filter { !AgendaPlacing.isTopOfDay(it, day) }
    val dayTodos = uiState.todosOnDay[day].orEmpty()

    var dayDragAccum by remember { mutableFloatStateOf(0f) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Palette.Cream)
            .pointerInput(day) {
                detectHorizontalDragGestures(
                    onDragStart = { dayDragAccum = 0f },
                    onHorizontalDrag = { _, delta -> dayDragAccum += delta },
                    onDragEnd = {
                        if (dayDragAccum < -70f) onChangeDay(day.plusDays(1))
                        else if (dayDragAccum > 70f) onChangeDay(day.minusDays(1))
                        dayDragAccum = 0f
                    },
                    onDragCancel = { dayDragAccum = 0f },
                )
            },
    ) {
        PageHeading(
            title = TodayWords.weekday(day), subtitle = TodayWords.monthDay(day), onBack = onBack,
            modifier = Modifier.statusBarsPadding(),
        ) {
            IconButton(onClick = { onChangeDay(day.minusDays(1)) }) {
                Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, "Previous day", tint = Palette.Ink)
            }
            IconButton(onClick = { onChangeDay(day.plusDays(1)) }) {
                Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, "Next day", tint = Palette.Ink)
            }
            if (canChange) {
                Box {
                    PageAdd("Add to ${TodayWords.weekday(day)}", { addMenuOpen = true })
                    DropdownMenu(expanded = addMenuOpen, onDismissRequest = { addMenuOpen = false }) {
                        DropdownMenuItem(
                            leadingIcon = { Icon(Icons.Outlined.CalendarMonth, contentDescription = null, tint = Palette.Accent) },
                            text = { Text("New event", style = Look.body) },
                            onClick = {
                                addMenuOpen = false
                                onAddEvent(day)
                            },
                        )
                        DropdownMenuItem(
                            leadingIcon = { Icon(Icons.Outlined.Checklist, contentDescription = null, tint = Palette.Accent) },
                            text = { Text("New to-do", style = Look.body) },
                            onClick = {
                                addMenuOpen = false
                                onAddTodo(day)
                            },
                        )
                    }
                }
            }
        }

        if (all.isEmpty() && dayTodos.isEmpty() && uiState.loaded) {
            ReadableColumn(modifier = Modifier.verticalScroll(rememberScrollState()).padding(top = Space.s)) {
                AppCard {
                    EmptyLine(text = "Nothing on ${TodayWords.weekday(day)}.")
                    if (canChange) {
                        PrimarySunButton(
                            text = "Add to ${TodayWords.ownDayName(day, today)}",
                            onClick = { onAddEvent(day) },
                            modifier = Modifier.fillMaxWidth().padding(top = Space.m),
                        )
                    }
                }
            }
            return
        }

        androidx.compose.foundation.layout.BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val available = maxHeight
            Column(Modifier.fillMaxSize()) {
                if (topEvents.isNotEmpty() || dayTodos.isNotEmpty()) {
                    ReadableColumn(modifier = Modifier.padding(top = Space.xs)) {
                        AppCard(contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = Space.s)) {
                            Column(
                                modifier = Modifier
                                    .heightIn(max = if (timedEvents.isEmpty()) (available - Space.m).coerceAtLeast(0.dp) else minOf(220.dp, available * 0.38f))
                                    .verticalScroll(rememberScrollState()),
                            ) {
                                topEvents.forEachIndexed { idx, ev ->
                                    AgendaEventRow(
                                        item = ev,
                                        day = day,
                                        peopleById = peopleById,
                                        colourMap = colourMap,
                                        showNotes = true,
                                        onClick = { onOpenEvent(ev) },
                                    )
                                    if (idx < topEvents.lastIndex || dayTodos.isNotEmpty()) {
                                        Hairline()
                                    }
                                }
                                dayTodos.forEachIndexed { idx, t ->
                                    key(t.id) { TodoItemRow(
                                        todo = t,
                                        subtitle = uiState.todoLine(t, today),
                                        assignee = t.who?.let { peopleById[it] },
                                        struck = t.id in uiState.struckTodoIds,
                                        canChange = canChange,
                                        onCheck = { onTickTodo(t) },
                                        onClick = { onOpenTodo(t) },
                                        onSkip = onSkipTodo?.let { fn -> { fn(t) } },
                                        onNotNeeded = onNotNeededTodo?.let { fn -> { fn(t) } },
                                        onDoneBy = onDoneByTodo?.let { fn -> { by -> fn(t, by) } },
                                        people = people,
                                        currentPersonId = currentPersonId,
                                    ) }
                                    if (idx < dayTodos.lastIndex) {
                                        Hairline()
                                    }
                                }
                            }
                        }
                    }
                }

                // Scrollable hourly vertical timeline
                DayTimeline(
                    day = day,
                    today = today,
                    timeZone = timeZone,
                    timedEvents = timedEvents,
                    colourMap = colourMap,
                    onOpenEvent = onOpenEvent,
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f)
                        .padding(horizontal = Space.m, vertical = Space.s)
                        .raisedCard(),
                )
            }
        }
    }
}

@Composable
private fun DayTimeline(
    day: LocalDate,
    today: LocalDate,
    timeZone: ZoneId,
    timedEvents: List<AgendaItem>,
    colourMap: Map<String, String>,
    onOpenEvent: (AgendaItem) -> Unit,
    modifier: Modifier = Modifier,
) {
    val hourHeight: Dp = 64.dp * LocalDensity.current.fontScale.coerceAtLeast(1f)
    val labelWidth: Dp = 56.dp * LocalDensity.current.fontScale.coerceAtLeast(1f)
    val scrollState = rememberScrollState()
    val density = LocalDensity.current

    val spans = remember(timedEvents, day) {
        timedEvents.mapNotNull { item ->
            val (s, e) = AgendaPlacing.minutes(item, day) ?: return@mapNotNull null
            Triple(item, s, e)
        }
    }
    val firstHour = remember(spans) {
        minOf(6, spans.minOfOrNull { it.second / 60 } ?: 6)
    }
    val columns = remember(spans) {
        AgendaPlacing.columns(spans.map { TimelineSpan(it.first.id, it.second, it.third) })
    }

    // At the first event; on today at it while it and now both fit in sight, else an hour before now (section 9).
    var viewport by remember { mutableIntStateOf(0) }
    LaunchedEffect(day, firstHour, spans.size, viewport > 0) {
        if (viewport == 0) return@LaunchedEffect
        val now = if (day == today) LocalTime.now(timeZone).let { it.hour * 60 + it.minute } else null
        val hourPx = with(density) { hourHeight.toPx() }
        val targetHour = OpeningHour.startHour(
            spans.map { it.second to it.third },
            now,
            OpeningHour.inSight(viewport, hourPx),
            firstHour,
        )
        val offsetPx = with(density) { (hourHeight * (targetHour - firstHour)).toPx().toInt() }
        scrollState.scrollTo(offsetPx.coerceIn(0, scrollState.maxValue))
    }

    val totalHours = 24 - firstHour
    val totalHeight = hourHeight * totalHours

    Column(
        modifier = modifier.onSizeChanged { viewport = it.height }.verticalScroll(scrollState),
    ) {
        // The hours sit straight on the sheet, as the iPhone's rows do.
        ReadableColumn(modifier = Modifier.padding(top = 10.dp, bottom = 48.dp)) {
            run {
                BoxWithConstraints(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(totalHeight),
                ) {
                    val contentWidth = (maxWidth - labelWidth - 8.dp).coerceAtLeast(120.dp)

                    // Hour grid lines & labels
                    Column(modifier = Modifier.fillMaxSize()) {
                        for (h in firstHour until 24) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(hourHeight),
                                verticalAlignment = Alignment.Top,
                            ) {
                                Text(
                                    text = TodayWords.clock(h, 0, inRange = true),
                                    style = Look.onest(12.sp, FontWeight.Medium, Palette.Ink2)
                                        ,
                                    modifier = Modifier
                                        .width(labelWidth)
                                        .padding(end = 8.dp),
                                    maxLines = 1,
                                )
                                HorizontalDivider(
                                    color = Palette.Line,
                                    modifier = Modifier
                                        .weight(1f)
                                        .padding(top = 7.dp),
                                )
                            }
                        }
                    }

                    // Timed event blocks placed side by side on overlap
                    spans.forEach { (item, startMin, endMin) ->
                        val placement = columns[item.id] ?: ColumnPlacement(0, 1)
                        val colWidth = contentWidth / placement.totalColumns
                        val topDp = hourHeight * ((startMin - firstHour * 60) / 60f)
                        val heightDp = (hourHeight * ((endMin - startMin) / 60f) - 2.dp).coerceAtLeast(24.dp)
                        val leftDp = labelWidth + 8.dp + colWidth * placement.column

                        TimelineEventBlock(
                            item = item,
                            colourMap = colourMap,
                            onClick = { onOpenEvent(item) },
                            modifier = Modifier
                                .offset(x = leftDp, y = topDp)
                                .width((colWidth - 3.dp).coerceAtLeast(48.dp))
                                .height(heightDp),
                        )
                    }

                    // NowLine on today
                    if (day == today) {
                        val nowMin = currentMinute(timeZone)
                        if (nowMin >= firstHour * 60) {
                            val nowTop = hourHeight * ((nowMin - firstHour * 60) / 60f)
                            NowLine(
                                modifier = Modifier
                                    .offset(x = labelWidth + 4.dp, y = nowTop)
                                    .width(contentWidth + 4.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun NowLine(modifier: Modifier = Modifier) {
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(8.dp)
                .clip(CircleShape)
                .background(androidx.compose.ui.graphics.Color(0xFFE95B39)),
        )
        Box(
            modifier = Modifier
                .weight(1f)
                .height(1.8.dp)
                .background(androidx.compose.ui.graphics.Color(0xFFE95B39)),
        )
    }
}

@Composable
private fun TimelineEventBlock(
    item: AgendaItem,
    colourMap: Map<String, String>,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colours = TodayColours.ruleColours(item, colourMap)
    val tint = colours.firstOrNull() ?: Palette.Ink3
    val bg = if (item.isHomefellows) Palette.SunPale else tint.copy(alpha = 0.14f)

    Row(
        modifier = modifier
            .clip(RoundedCornerShape(8.dp))
            .background(bg)
            .clickable(onClick = onClick)
            .padding(horizontal = 5.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.Top,
    ) {
        PersonRule(
            colours = colours,
            height = 24.dp,
            width = 3.dp,
            modifier = Modifier.fillMaxHeight(),
        )
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(1.dp),
        ) {
            Text(
                text = TodayWords.title(item),
                style = Look.onest(13.sp, FontWeight.SemiBold, if (item.isBusyOnly) Palette.Ink2 else Palette.Ink),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = TodayWords.time(item),
                style = Look.onest(11.sp, FontWeight.Medium, Palette.Ink2)
                    ,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            // The first line of the calendar's own notes (iOS `Timeline` block).
            val notesFirst = item.calendarNotes?.lineSequence()?.firstOrNull { it.isNotBlank() }
            if (!item.isBusyOnly && notesFirst != null) {
                Text(
                    text = notesFirst,
                    style = Look.onest(11.sp, FontWeight.Normal, Palette.Ink2),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
