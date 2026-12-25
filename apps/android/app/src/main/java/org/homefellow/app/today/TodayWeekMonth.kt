package org.homefellow.app.today

import org.homefellow.app.design.AppCard
import org.homefellow.app.design.raisedCard
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.runtime.key
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.FastForward
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.FastForward
import androidx.compose.material.icons.outlined.People
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import org.homefellow.app.PersonSummary
import org.homefellow.app.design.Hairline
import org.homefellow.app.design.LocalGround
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.Space
import org.homefellow.app.design.addedFlash
import org.homefellow.app.design.doneAlpha
import org.homefellow.app.design.rememberDoneStrike
import org.homefellow.app.design.rememberReduceMotion
import org.homefellow.app.design.strikeThrough
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.ownEventGround
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.PersonRule

/** Top-level view mode on the Today tab. */
enum class TodayViewMode(val label: String) {
    Agenda("Agenda"),
    Week("Week"),
    Month("Month"),
}

/** Day opens the existing swipeable day page. Back returns to the same view and date. */
@Composable
fun TodayModeBar(
    mode: TodayViewMode,
    onModeChange: (TodayViewMode) -> Unit,
    onOpenDay: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val views = listOf(null, TodayViewMode.Week, TodayViewMode.Month, TodayViewMode.Agenda)
    ConnectedChoices(
        labels = views.map { it?.label ?: "Day" },
        chosen = views.indexOf(mode),
        onChoose = { index -> views[index]?.let(onModeChange) ?: onOpenDay() },
        modifier = modifier,
    )
}

@Composable
internal fun PeriodHeading(
    title: String,
    period: String,
    move: (Int) -> Unit,
    canGoBack: Boolean = true,
    canGoForward: Boolean = true,
) {
    Row(Modifier.fillMaxWidth().padding(start = Space.s), verticalAlignment = Alignment.CenterVertically) {
        Text(title, style = Look.lead, modifier = Modifier.weight(1f).semantics { heading() })
        IconButton(onClick = { move(-1) }, enabled = canGoBack) {
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, "Previous $period", tint = Palette.Ink.copy(alpha = if (canGoBack) 1f else 0.38f))
        }
        IconButton(onClick = { move(1) }, enabled = canGoForward) {
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, "Next $period", tint = Palette.Ink.copy(alpha = if (canGoForward) 1f else 0.38f))
        }
    }
}

/**
 * Interactive 7-day strip under the Today Agenda segmented control (matching iOS `WeekStrip`).
 * Shows weekday letters, dates, today circle, active-day outline, and up to 3 person-colour dots.
 * Swiping horizontally moves weeks; tapping jumps to a day; long-pressing opens that day's timeline.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun WeekStrip(
    anchorDay: LocalDate,
    today: LocalDate,
    activeDay: LocalDate?,
    weekStarts: String,
    uiState: TodayUiState,
    colourMap: Map<String, String>,
    onSelectDay: (LocalDate) -> Unit,
    onOpenDay: (LocalDate) -> Unit,
    onMoveWeek: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val days = remember(anchorDay, weekStarts) { TodayDays.week(anchorDay, weekStarts) }
    val todayCircleBg = Palette.Accent
    val todayCircleText = if (Palette.isDark) Palette.Night else Palette.SkyCream
    var dragAccum by remember { mutableFloatStateOf(0f) }

    // Straight on the sheet, as the iPhone's strip is: no box round it.
    Box(
        modifier = modifier
            .fillMaxWidth()
            .pointerInput(anchorDay) {
                detectHorizontalDragGestures(
                    onDragStart = { dragAccum = 0f },
                    onHorizontalDrag = { _, delta -> dragAccum += delta },
                    onDragEnd = {
                        if (dragAccum < -60f) onMoveWeek(1)
                        else if (dragAccum > 60f) onMoveWeek(-1)
                        dragAccum = 0f
                    },
                    onDragCancel = { dragAccum = 0f },
                )
            },
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // No arrows: a swipe moves the week.
            Row(
                modifier = Modifier.weight(1f),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                days.forEach { d ->
                    val isToday = d == today
                    val isActive = d == activeDay && !isToday
                    val dots = TodayColours.dayDots(uiState.onDay(d), colourMap)
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(12.dp))
                            .combinedClickable(
                                onClick = { onSelectDay(d) },
                                onLongClick = { onOpenDay(d) },
                            )
                            .padding(vertical = 4.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        Text(
                            text = TodayWords.stripLetter(d),
                            style = Look.onest(12.sp, FontWeight.Medium, Palette.Ink2),
                        )
                        Box(
                            modifier = Modifier
                                .defaultMinSize(minWidth = 32.dp, minHeight = 32.dp)
                                .clip(CircleShape)
                                .background(if (isToday) todayCircleBg else Color.Transparent)
                                .then(
                                    if (isActive) {
                                        Modifier.border(1.2.dp, Palette.Ink.copy(alpha = 0.45f), CircleShape)
                                    } else {
                                        Modifier
                                    },
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = d.dayOfMonth.toString(),
                                style = Look.onest(
                                    size = 14.sp,
                                    weight = if (isToday || isActive) FontWeight.SemiBold else FontWeight.Medium,
                                    color = if (isToday) todayCircleText else Palette.Ink,
                                ),
                            )
                        }
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(3.dp),
                            modifier = Modifier.height(6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            dots.forEach { c ->
                                Box(
                                    modifier = Modifier
                                        .size(5.dp)
                                        .clip(CircleShape)
                                        .background(c),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/** Shared event row used in Agenda, Month's selected day, and DayScreen's top banner. */
/** An event's time in its column (pure, for tests). */
internal object TimeColumn {
    /** [label] with its only break after " to ": "4:30 to 5:15 pm" may break "4:30 to" / "5:15 pm", nowhere else. */
    fun breakable(label: String): String = label.replace(' ', '\u00A0').replace("\u00A0to\u00A0", "\u00A0to ")
}

@Composable
fun AgendaEventRow(
    item: AgendaItem,
    day: LocalDate,
    peopleById: Map<String, PersonSummary>,
    colourMap: Map<String, String>,
    onClick: () -> Unit,
    showNotes: Boolean = false,
    modifier: Modifier = Modifier,
    flashTrigger: Any? = null,
) {
    val colours = TodayColours.ruleColours(item, colourMap)
    val timeLabel = TodayWords.time(item)
    val titleText = TodayWords.title(item)
    val untilText = TodayWords.until(item, day)
    val faces = if (item.isBusyOnly) emptyList() else item.forWhom.mapNotNull { peopleById[it.entity] }
    val secondLine = if (item.isBusyOnly) {
        null
    } else {
        TodayWords.secondLine(faces.map { it.name }, item.place)
    }

    // As the iPhone's `EventRow`: a 3 dp rule in the colour of whoever it's for, the time in its own column, the
    // title, then who and where. Homefellow's own events have a pale ground behind the title (the sun's fourth use).
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = Space.tapTarget)
            // Just added here: the row's ground flashes sun pale once, round the pale ground of one kept in Homefellow.
            .addedFlash(flashTrigger)
            .clickable(onClick = onClick)
            .padding(vertical = Space.xs)
            .height(IntrinsicSize.Min),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        PersonRule(
            colours = colours,
            height = Dp.Unspecified,
            width = 3.dp,
        )
        // Every time at one size (android-tablet-r3n004): one too long for its column breaks after its "to"
        // ("4:30 to / 5:15 pm"), never inside a time and never shrunk.
        Column(modifier = Modifier.width(AgendaGrid.TIME)) {
            Text(
                text = TimeColumn.breakable(timeLabel),
                style = Look.body.copy(color = Palette.Ink2),
                maxLines = 2,
            )
        }
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                text = titleText,
                style = Look.item.copy(
                    color = if (item.isBusyOnly) Palette.Ink2 else Palette.Ink,
                ),
                modifier = if (item.isHomefellows && !item.isBusyOnly) Modifier.ownEventGround() else Modifier,
            )
            if (showNotes && !item.calendarNotes.isNullOrBlank()) {
                val firstLine = item.calendarNotes.lineSequence().firstOrNull().orEmpty()
                if (firstLine.isNotBlank()) {
                    Text(
                        text = firstLine,
                        style = Look.body.copy(color = Palette.Ink2),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (untilText != null) {
                Text(text = untilText, style = Look.body.copy(color = Palette.Ink2))
            }
            if (secondLine != null) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Space.xxs),
                ) {
                    faces.forEach { p ->
                        PersonAvatar(person = p, size = 20.dp)
                    }
                    Text(
                        text = secondLine,
                        style = Look.body.copy(color = Palette.Ink2),
                    )
                }
            }
        }
    }
}

/**
 * Shared to-do row with circle check button, swipe-to-Done / swipe-to-Skip-or-Not-needed,
 * long-press context menu ("Done by someone else", "Skip this time", "Not needed"),
 * overdue badge, repeat/private indicators, and assignee avatar.
 */
@OptIn(ExperimentalFoundationApi::class, ExperimentalMaterial3Api::class)
@Composable
fun TodoItemRow(
    todo: DueTodo,
    subtitle: String?,
    assignee: PersonSummary?,
    struck: Boolean,
    canChange: Boolean,
    onCheck: (() -> Unit)?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    onSkip: (() -> Unit)? = null,
    onNotNeeded: (() -> Unit)? = null,
    onDoneBy: ((String) -> Unit)? = null,
    people: List<PersonSummary> = emptyList(),
    currentPersonId: String? = null,
    flashTrigger: Any? = null,
    /** A done row's long press: "Not done after all" (or "Not skipped after all") and Open (iOS Done lately). */
    onUntick: (() -> Unit)? = null,
    untickLabel: String = "Not done after all",
    /** In an agenda: the check sits in the time column and the title on the events' title edge (T29). */
    inAgenda: Boolean = false,
    /** The row whose to-do shows beside the list (a tablet): ink on the selection's wash. */
    selected: Boolean = false,
) {
    val isDone = struck || (todo.done && !todo.repeats)
    // The controller confirms once the local write succeeds.
    val check = onCheck
    var swipeChoices by remember(todo.id) { mutableStateOf(false) }
    // Done: the check fills, a line strikes through the title and the row dims to half (0.45 s).
    val reduceMotion = rememberReduceMotion()
    val strike by rememberDoneStrike(isDone)
    var titleLayout by remember(todo.id) { mutableStateOf<TextLayoutResult?>(null) }
    val ground = if (selected) Palette.Selection else LocalGround.current.color
    var menuOpen by remember(todo.id) { mutableStateOf(false) }
    var showDoneByDialog by remember(todo.id) { mutableStateOf(false) }
    var confirmStopRepeating by remember(todo.id) { mutableStateOf(false) }

    val activePeople = remember(people) { people.filter { !it.gone && it.kind != "animal" } }

    val canSwipeRight = canChange && !isDone && onCheck != null
    val canSwipeLeft = canChange && !isDone && ((todo.repeats && onSkip != null) || onNotNeeded != null)

    val rowContent: @Composable () -> Unit = {
        Box(modifier = Modifier.fillMaxWidth()) {
            // As the iPhone's `TodoRow`: an ink circle that fills in ink, the title, one line in ink 2 saying when,
            // and the face of whoever's doing it. Error red is never for an ordinary wait, so not for a late to-do.
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(ground)
                    .combinedClickable(
                        onClick = onClick,
                        onLongClick = if (canChange) {
                            { menuOpen = true }
                        } else {
                            null
                        },
                        onLongClickLabel = "More",
                    )
                    .alpha(doneAlpha(strike))
                    .heightIn(min = Space.tapTarget)
                    .padding(vertical = Space.xs),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(if (inAgenda) Space.s else Space.xs),
            ) {
                if (canChange && onCheck != null) {
                    // The circle is 24 dp; the tap is 44. In an agenda it stands in the events' rule-and-time column,
                    // its ring on the times' left edge.
                    Box(
                        modifier = Modifier
                            .then(if (inAgenda) Modifier.padding(start = AgendaGrid.CHECK_START, end = AgendaGrid.CHECK_END) else Modifier)
                            .size(Space.tapTarget)
                            .clip(CircleShape)
                            .clickable(onClickLabel = if (isDone) "Not done after all" else "Mark done", onClick = check ?: {}),
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(24.dp)
                                .clip(CircleShape)
                                .background(Palette.Ink.copy(alpha = strike))
                                .border(width = 1.5.dp, color = Palette.Ink, shape = CircleShape),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (isDone) {
                                Icon(
                                    imageVector = Icons.Filled.Check,
                                    contentDescription = "Done",
                                    tint = ground.copy(alpha = strike),
                                    modifier = Modifier.size(14.dp),
                                )
                            }
                        }
                    }
                }
                Column(
                    // Room at the trailing end when no face stands there, so a long second line never runs to the
                    // margin (T15).
                    modifier = Modifier
                        .weight(1f)
                        .padding(end = if (assignee == null) Space.m else 0.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text(
                        text = todo.title,
                        style = Look.item,
                        onTextLayout = { titleLayout = it },
                        modifier = Modifier
                            .addedFlash(flashTrigger)
                            .strikeThrough(strike, titleLayout, Palette.Ink, reduceMotion),
                    )
                    if (!subtitle.isNullOrBlank()) {
                        // Two lines break at a phrase's edge, never mid-phrase (aphone-026).
                        org.homefellow.app.design.PhraseText(text = subtitle, style = Look.body.copy(color = Palette.Ink2))
                    }
                }
                if (assignee != null) {
                    // Inset as the check is inside its tap target, so the row's two ends sit evenly (T27).
                    PersonAvatar(person = assignee, size = 28.dp, modifier = Modifier.padding(end = 10.dp))
                }
            }

            DropdownMenu(
                expanded = menuOpen,
                onDismissRequest = { menuOpen = false },
            ) {
                if (isDone) {
                    // A done row: take the tick back, or open it.
                    val untick = onUntick ?: check
                    if (untick != null) {
                        DropdownMenuItem(
                            text = { Text(untickLabel, style = Look.body) },
                            onClick = {
                                menuOpen = false
                                untick()
                            },
                        )
                    }
                    DropdownMenuItem(
                        text = { Text("Open", style = Look.body) },
                        onClick = {
                            menuOpen = false
                            onClick()
                        },
                    )
                }
                if (!isDone && check != null) {
                    DropdownMenuItem(
                        leadingIcon = { Icon(Icons.Outlined.Check, contentDescription = null, tint = Palette.Ink) },
                        text = { Text("Done", style = Look.body) },
                        onClick = {
                            menuOpen = false
                            check()
                        },
                    )
                }
                if (!isDone && onDoneBy != null && activePeople.isNotEmpty()) {
                    DropdownMenuItem(
                        leadingIcon = { Icon(Icons.Outlined.People, contentDescription = null, tint = Palette.Ink) },
                        text = { Text("Done by", style = Look.body) },
                        onClick = {
                            menuOpen = false
                            showDoneByDialog = true
                        },
                    )
                }
                if (!isDone && todo.repeats && onSkip != null) {
                    DropdownMenuItem(
                        leadingIcon = { Icon(Icons.Outlined.FastForward, contentDescription = null, tint = Palette.Ink) },
                        text = { Text("Skip this time", style = Look.body) },
                        onClick = {
                            menuOpen = false
                            onSkip()
                        },
                    )
                }
                if (!isDone && onNotNeeded != null) {
                    DropdownMenuItem(
                        leadingIcon = { Icon(Icons.Outlined.Close, contentDescription = null, tint = Palette.Ink) },
                        text = { Text("Not needed", style = Look.body) },
                        onClick = {
                            menuOpen = false
                            if (todo.repeats) confirmStopRepeating = true else onNotNeeded()
                        },
                    )
                }
                if (!isDone) {
                    DropdownMenuItem(
                        leadingIcon = { Icon(Icons.Outlined.Edit, contentDescription = null, tint = Palette.Ink) },
                        text = { Text("Edit", style = Look.body) },
                        onClick = {
                            menuOpen = false
                            onClick()
                        },
                    )
                }
            }
            // A left swipe on a repeating one offers both, as the iPhone's swipe does: Skip this time and Not needed.
            DropdownMenu(expanded = swipeChoices, onDismissRequest = { swipeChoices = false }) {
                DropdownMenuItem(
                    leadingIcon = { Icon(Icons.Outlined.FastForward, contentDescription = null, tint = Palette.Ink) },
                    text = { Text("Skip this time", style = Look.body) },
                    onClick = {
                        swipeChoices = false
                        onSkip?.invoke()
                    },
                )
                if (onNotNeeded != null) {
                    DropdownMenuItem(
                        leadingIcon = { Icon(Icons.Outlined.Close, contentDescription = null, tint = Palette.Ink) },
                        text = { Text("Not needed", style = Look.body) },
                        onClick = {
                            swipeChoices = false
                            confirmStopRepeating = true
                        },
                    )
                }
            }
        }
    }

    if (canSwipeRight || canSwipeLeft) {
        val dismissState = rememberSwipeToDismissBoxState(
            confirmValueChange = { value ->
                when (value) {
                    SwipeToDismissBoxValue.StartToEnd -> {
                        if (canSwipeRight) check?.invoke()
                        false
                    }
                    SwipeToDismissBoxValue.EndToStart -> {
                        if (canSwipeLeft) {
                            if (todo.repeats && onSkip != null) {
                                swipeChoices = true
                            } else if (onNotNeeded != null) {
                                if (todo.repeats) confirmStopRepeating = true else onNotNeeded()
                            }
                        }
                        false
                    }
                    SwipeToDismissBoxValue.Settled -> false
                }
            },
        )
        SwipeToDismissBox(
            state = dismissState,
            modifier = modifier.fillMaxWidth(),
            enableDismissFromStartToEnd = canSwipeRight,
            enableDismissFromEndToStart = canSwipeLeft,
            backgroundContent = {
                val dir = dismissState.dismissDirection
                val bg = when (dir) {
                    SwipeToDismissBoxValue.StartToEnd -> Palette.Accent
                    SwipeToDismissBoxValue.EndToStart -> if (todo.repeats && onSkip != null) Palette.Accent else Palette.Ink2
                    else -> Color.Transparent
                }
                val fg = Palette.OnAccent
                val align = if (dir == SwipeToDismissBoxValue.StartToEnd) Alignment.CenterStart else Alignment.CenterEnd
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(bg)
                        .padding(horizontal = Space.m),
                    contentAlignment = align,
                ) {
                    if (dir == SwipeToDismissBoxValue.StartToEnd) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Icon(Icons.Filled.Check, contentDescription = "Done", tint = fg, modifier = Modifier.size(18.dp))
                            Text("Done", style = Look.onest(14.sp, FontWeight.SemiBold, fg))
                        }
                    } else if (dir == SwipeToDismissBoxValue.EndToStart) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            val label = if (todo.repeats && onSkip != null) "Skip this time · Not needed" else "Not needed"
                            val icon = if (todo.repeats && onSkip != null) Icons.Filled.FastForward else Icons.Filled.Close
                            Text(label, style = Look.onest(14.sp, FontWeight.SemiBold, fg))
                            Icon(icon, contentDescription = label, tint = fg, modifier = Modifier.size(18.dp))
                        }
                    }
                }
            },
            content = { rowContent() },
        )
    } else {
        Box(modifier = modifier.fillMaxWidth()) {
            rowContent()
        }
    }

    if (showDoneByDialog && onDoneBy != null) {
        DoneBySheet(
            people = activePeople,
            me = currentPersonId,
            onPick = { id -> onDoneBy(id) },
            onDismiss = { showDoneByDialog = false },
        )
    }

    if (confirmStopRepeating && onNotNeeded != null) {
        QuestionDialog(
            title = "Stop \u2018${todo.title}\u2019? It won't come back.",
            buttons = listOf("Stop it" to {
                confirmStopRepeating = false
                onNotNeeded()
            }),
            destructive = "Stop it",
            onDismiss = { confirmStopRepeating = false },
        )
    }
}

/**
 * Week (iOS `TodayScreen.week`): the month's name, "This week" at its right once moved, then the seven days as rows.
 * A swipe moves a week; tapping a day opens it.
 */
@Composable
fun TodayWeekView(
    anchorDay: LocalDate,
    today: LocalDate,
    uiState: TodayUiState,
    colourMap: Map<String, String>,
    onChangeWeek: (Int) -> Unit,
    onThisWeek: () -> Unit,
    onOpenDay: (LocalDate) -> Unit,
    onEnsureRange: suspend (LocalDate, LocalDate) -> Unit,
    /** Each day row's least height: taller when the week has the screen to itself (aphone-049). */
    rowMin: androidx.compose.ui.unit.Dp = 52.dp,
    weather: org.homefellow.app.core.WeatherForecast? = null,
) {
    val weekDays = TodayDays.week(anchorDay, uiState.weekStarts)
    val first = weekDays.first()
    val last = weekDays.last()
    val moved = first != TodayDays.weekStart(today, uiState.weekStarts)

    LaunchedEffect(first, last) {
        onEnsureRange(first, last)
    }

    var weekDragAccum by remember { mutableFloatStateOf(0f) }

    Column(
        modifier = Modifier.fillMaxWidth().raisedCard().pointerInput(anchorDay) {
            detectHorizontalDragGestures(
                onDragStart = { weekDragAccum = 0f },
                onHorizontalDrag = { _, delta -> weekDragAccum += delta },
                onDragEnd = {
                    if (weekDragAccum < -60f) onChangeWeek(1)
                    else if (weekDragAccum > 60f) onChangeWeek(-1)
                    weekDragAccum = 0f
                },
                onDragCancel = { weekDragAccum = 0f },
            )
        },
    ) {
        PeriodHeading(WeekHeading.title(weekDays), "week", onChangeWeek)
        if (moved) QuietOutlineButton(text = "This week", onClick = onThisWeek, modifier = Modifier.padding(horizontal = Space.s))
        Hairline()
        weekDays.forEachIndexed { idx, d ->
            WeekDayRow(
                day = d,
                today = today,
                items = uiState.onDay(d),
                todos = uiState.todosOnDay[d].orEmpty(),
                colourMap = colourMap,
                onOpenDay = { onOpenDay(d) },
                rowMin = rowMin,
                forecast = weather?.forecast(d),
            )
            if (idx < weekDays.lastIndex) Hairline()
        }
    }
}

/** The leading slot a week line's rule or dot stands in. */
private val WEEK_MARK_SLOT = 6.dp

@Composable
private fun WeekDayRow(
    day: LocalDate,
    today: LocalDate,
    items: List<AgendaItem>,
    todos: List<DueTodo>,
    colourMap: Map<String, String>,
    onOpenDay: () -> Unit,
    rowMin: androidx.compose.ui.unit.Dp = 52.dp,
    forecast: org.homefellow.app.core.DayForecast? = null,
) {
    val isToday = day == today
    val maxLines = 4
    val todayPillBg = Palette.Accent
    val todayPillText = if (Palette.isDark) Palette.Night else Palette.SkyCream
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = rowMin)
            .background(calendarWash(day, false))
            .clickable(onClickLabel = TodayWords.longDay(day), onClick = onOpenDay)
            .padding(horizontal = Space.s, vertical = 10.dp),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(
            Modifier.width(74.dp * androidx.compose.ui.platform.LocalDensity.current.fontScale.coerceIn(1f, 1.45f)),
            verticalArrangement = Arrangement.spacedBy(Space.xxs),
        ) {
            Text(
                text = "${TodayWords.shortWeekday(day)} ${day.dayOfMonth}",
                style = Look.heading, color = if (isToday) todayPillText else Palette.Ink,
                modifier = Modifier.background(if (isToday) todayPillBg else Color.Transparent, CircleShape)
                    .padding(horizontal = 5.dp, vertical = 2.dp),
            )
            forecast?.let { WeekWeather(it) }
        }

        // Right column: up to 4 events + to-dos with PersonRule person colours
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            // A day with nothing is simply empty.
            if (items.isNotEmpty() || todos.isNotEmpty()) {
                var shownCount = 0
                items.forEach { item ->
                    if (shownCount < maxLines) {
                        val colours = TodayColours.ruleColours(item, colourMap)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 1.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            // The rule and a to-do's dot share one leading slot, so every title in the day starts
                            // on one column (android-phone-r3n007).
                            Box(Modifier.width(WEEK_MARK_SLOT), contentAlignment = Alignment.Center) {
                                PersonRule(colours = colours, height = 16.dp, width = 3.dp)
                            }
                            Text(
                                text = "${TodayWords.weekLine(item, day)} ${TodayWords.title(item)}",
                                style = Look.body.copy(
                                    color = if (item.isBusyOnly) Palette.Ink2 else Palette.Ink,
                                ),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        shownCount++
                    }
                }
                todos.forEach { t ->
                    if (shownCount < maxLines) {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 1.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Box(Modifier.width(WEEK_MARK_SLOT), contentAlignment = Alignment.Center) {
                                Box(
                                    modifier = Modifier
                                        .size(6.dp)
                                        .clip(CircleShape)
                                        .background(Palette.Ink2),
                                )
                            }
                            Text(
                                text = t.title,
                                style = Look.body,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        shownCount++
                    }
                }
                val total = items.size + todos.size
                if (total > maxLines) {
                    Text("${total - maxLines} more", style = Look.small)
                }
            }
        }

        // The day opens on a tap, as the iPad's row says with its chevron.
        Icon(
            imageVector = Icons.Filled.ChevronRight,
            contentDescription = null,
            tint = Palette.Ink3,
            modifier = Modifier.size(20.dp).align(Alignment.CenterVertically),
        )
    }
}

/**
 * Month (iOS `TodayScreen.month`): the month's name in Lead, then the grid (today in an ink circle, the chosen day on
 * a wash, dots for what's on, a to-do-only day in ink 2); a swipe moves a month. A tap puts that day's events and
 * to-dos under the grid, with Add to Thursday at the end; a second tap opens the day.
 */
@Composable
fun TodayMonthView(
    year: Int,
    month: Int,
    selectedDay: LocalDate,
    today: LocalDate,
    uiState: TodayUiState,
    peopleById: Map<String, PersonSummary>,
    colourMap: Map<String, String>,
    canChange: Boolean,
    onChangeMonth: (Int) -> Unit,
    onSelectDay: (LocalDate) -> Unit,
    onOpenDay: (LocalDate) -> Unit,
    onOpenEvent: (AgendaItem) -> Unit,
    onOpenTodo: (DueTodo) -> Unit,
    onTickTodo: (DueTodo) -> Unit,
    onAddEventForDay: (LocalDate) -> Unit,
    onEnsureRange: suspend (LocalDate, LocalDate) -> Unit,
    onSkipTodo: ((DueTodo) -> Unit)? = null,
    onNotNeededTodo: ((DueTodo) -> Unit)? = null,
    onDoneByTodo: ((DueTodo, String) -> Unit)? = null,
    people: List<PersonSummary> = emptyList(),
    currentPersonId: String? = null,
) {
    val weeks = TodayDays.monthGrid(year, month, uiState.weekStarts)
    val firstOfMonth = LocalDate.of(year, month, 1)
    val lastOfMonth = firstOfMonth.withDayOfMonth(firstOfMonth.lengthOfMonth())
    val headerDays = TodayDays.week(firstOfMonth, uiState.weekStarts)
    val todayCircleBg = Palette.Accent
    val todayCircleText = if (Palette.isDark) Palette.Night else Palette.SkyCream

    LaunchedEffect(year, month) {
        onEnsureRange(firstOfMonth, lastOfMonth)
    }

    var monthDragAccum by remember { mutableFloatStateOf(0f) }

    Column {
        Column(
            modifier = Modifier.fillMaxWidth().raisedCard().padding(horizontal = Space.xxs, vertical = Space.xs).pointerInput(year, month) {
                detectHorizontalDragGestures(
                    onDragStart = { monthDragAccum = 0f },
                    onHorizontalDrag = { _, delta -> monthDragAccum += delta },
                    onDragEnd = {
                        if (monthDragAccum < -60f) onChangeMonth(1)
                        else if (monthDragAccum > 60f) onChangeMonth(-1)
                        monthDragAccum = 0f
                    },
                    onDragCancel = { monthDragAccum = 0f },
                )
            },
        ) {
            PeriodHeading(TodayWords.monthTitle(year, month), "month", onChangeMonth)
            // Weekday letter header row
            Row(modifier = Modifier.fillMaxWidth()) {
                headerDays.forEach { d ->
                    Text(
                        text = TodayWords.stripLetter(d),
                        style = Look.small,
                        modifier = Modifier.weight(1f),
                        textAlign = TextAlign.Center,
                    )
                }
            }
            Spacer(Modifier.height(6.dp))
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                weeks.forEach { week ->
                    Row(modifier = Modifier.fillMaxWidth()) {
                        week.forEach { d ->
                            if (d == null) {
                                Spacer(Modifier.weight(1f).height(46.dp))
                            } else {
                                val isToday = d == today
                                val isChosen = d == selectedDay
                                val dots = TodayColours.monthDots(uiState.onDay(d), uiState.todosOnDay[d].orEmpty().isNotEmpty(), colourMap)
                                Column(
                                    modifier = Modifier
                                        .weight(1f)
                                        .heightIn(min = 48.dp)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(calendarWash(d, isChosen))
                                        .semantics {
                                            selected = isChosen
                                            contentDescription = TodayWords.longDay(d)
                                        }
                                        .clickable {
                                            if (isChosen) onOpenDay(d) else onSelectDay(d)
                                        }
                                        .padding(vertical = 3.dp),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    verticalArrangement = Arrangement.spacedBy(3.dp),
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .defaultMinSize(minWidth = 30.dp, minHeight = 30.dp)
                                            .clip(CircleShape)
                                            .background(if (isToday) todayCircleBg else Color.Transparent),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Text(
                                            text = d.dayOfMonth.toString(),
                                            style = Look.onest(
                                                size = 15.sp,
                                                weight = if (isToday || isChosen) FontWeight.SemiBold else FontWeight.Normal,
                                                color = if (isToday) todayCircleText else Palette.Ink,
                                            ),
                                        )
                                    }
                                    Row(
                                        horizontalArrangement = Arrangement.spacedBy(3.dp),
                                        modifier = Modifier.height(6.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        dots.forEach { c ->
                                            Box(
                                                modifier = Modifier
                                                    .size(5.dp)
                                                    .clip(CircleShape)
                                                    .background(c),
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

        // The chosen day's events and to-dos under the grid: all-day ones, the to-dos, then the timed ones.
        val dayEvents = uiState.onDay(selectedDay)
        val topEvents = dayEvents.filter { AgendaPlacing.isTopOfDay(it, selectedDay) }
        val timedEvents = dayEvents.filter { !AgendaPlacing.isTopOfDay(it, selectedDay) }
        val dayTodos = uiState.todosOnDay[selectedDay].orEmpty()
        AppCard(modifier = Modifier.padding(top = Space.m)) {
            Text(
                text = TodayWords.dayHeading(selectedDay, today),
                style = Look.heading,
                modifier = Modifier.padding(bottom = Space.xs).semantics { heading() },
            )
            Hairline()
            topEvents.forEach { ev ->
                AgendaEventRow(item = ev, day = selectedDay, peopleById = peopleById, colourMap = colourMap, onClick = { onOpenEvent(ev) })
                Hairline()
            }
            dayTodos.forEach { t ->
                key(t.id) {
                    TodoItemRow(
                        todo = t,
                        inAgenda = true,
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
                    )
                }
                Hairline()
            }
            timedEvents.forEach { ev ->
                AgendaEventRow(item = ev, day = selectedDay, peopleById = peopleById, colourMap = colourMap, onClick = { onOpenEvent(ev) })
                Hairline()
            }
            if (canChange) {
                org.homefellow.app.design.AddRow(
                    text = "Add to ${TodayWords.ownDayName(selectedDay, today)}",
                    onClick = { onAddEventForDay(selectedDay) },
                )
            }
        }
    }
}

/**
 * One grid for an agenda's rows (T29): an event's 3 dp rule and 84 dp time column, then its title; a to-do's check
 * sits in that time column (its ring on the times' left edge) with its title on the same edge as the events'.
 */
internal object AgendaGrid {
    val TIME = 84.dp

    /** The rule, its gap and the time column: where an event's title starts, less the gap before it. */
    val LEAD = 3.dp + 12.dp + TIME

    /** Before a to-do's 44 dp check, so its ring (10 dp inside) starts where the times do (15 dp in). */
    val CHECK_START = 3.dp + 12.dp - 10.dp

    /** After the check, so the to-do's title lands on the events' title edge. */
    val CHECK_END = LEAD - CHECK_START - 44.dp
}
