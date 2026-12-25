package org.homefellow.app.today

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Icon
import androidx.compose.ui.semantics.heading
import org.homefellow.app.core.WeatherForecast
import org.homefellow.app.core.WeatherConfig
import org.homefellow.app.core.WeatherClient
import org.homefellow.app.design.WeatherCodes
import org.homefellow.app.core.DayForecast
import org.homefellow.app.design.Hairline
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.Space

/** Week asks the same town-only weather client as Today. No configured town means no request. */
@Composable
internal fun calendarForecast(state: org.homefellow.app.HomeState): WeatherForecast? {
    val config = WeatherConfig.from(state.weatherPlace, state.weatherLat, state.weatherLon, state.weatherUnit) ?: return null
    return androidx.compose.runtime.key(config) {
        androidx.compose.runtime.produceState<WeatherForecast?>(null, config) {
            while (true) {
                value = WeatherClient.forecast(config)
                kotlinx.coroutines.delay(1_800_000)
            }
        }.value
    }
}

@Composable
internal fun WeekWeather(day: DayForecast) {
    val conditions = WeatherCodes.describe(day.code)
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
        Icon(conditions.icon, conditions.label, Modifier.size(15.dp), tint = Palette.Ink2)
        Text("${day.high}°", style = Look.small)
    }
}

internal fun LocalDate.isWeekend() = dayOfWeek.value >= 6

internal fun calendarWash(day: LocalDate, chosen: Boolean): Color = when {
    chosen -> Palette.Selection.copy(alpha = 0.65f)
    day.isWeekend() -> Palette.Cream.copy(alpha = 0.52f)
    else -> Color.Transparent
}

@Composable
internal fun currentMinute(zone: java.time.ZoneId): Int {
    val now = java.time.LocalTime.now(zone)
    return androidx.compose.runtime.produceState(now.hour * 60 + now.minute, zone) {
        while (true) {
            val time = java.time.LocalTime.now(zone)
            value = time.hour * 60 + time.minute
            kotlinx.coroutines.delay((60L - time.second) * 1_000L)
        }
    }.value
}

object CalendarPlace {
    /** The hours a week's grid shows: from 7 am (or the day's first event) to 9 pm (or its last). */
    fun hours(spans: List<Pair<Int, Int>>): IntRange {
        val first = spans.minOfOrNull { it.first / 60 } ?: 7
        val last = spans.maxOfOrNull { (it.second + 59) / 60 } ?: 21
        return minOf(7, first).coerceAtLeast(0)..maxOf(21, last).coerceAtMost(24)
    }

    /** The colour of an event's block: its rule's first colour, or ink 3 (a busy time, a calendar without one). */
    /** A title as a month's cell sets it: a hyphenated word may break after its hyphen, never mid-word. */
    fun cellTitle(title: String): String = title.replace("-", "-\u200B")

    fun blockColour(item: AgendaItem, colourMap: Map<String, String>): Color =
        TodayColours.ruleColours(item, colourMap).firstOrNull() ?: Palette.Ink3
}

/**
 * Where a day's or a week's hours open (docs/app.md section 9, the Mac's `MacDayView.startHour`): at the first event;
 * on today at it too while it and now both fit in sight, so nothing earlier in the day is hidden above, else an hour
 * before now, moved up to take in whole an event still on then (never a block cut to a sliver at the top).
 */
object OpeningHour {
    /**
     * [spans] are (start, end) minutes from midnight; [nowMinutes] only when the day (or week) holds today. A grid that
     * ends at [gridEnd] (a week's, which stops after its last event) can't open later than [inSight] hours before its
     * end: an hour before now is taken no later than that, and a now past its end isn't on the grid at all, so it
     * opens at the first event as on another week (never scrolled to its foot with a block cut to a sliver at the top
     * and today's morning out of sight, android-tablet-r4n002).
     */
    fun startHour(spans: List<Pair<Int, Int>>, nowMinutes: Int?, inSight: Int, gridTop: Int, gridEnd: Int? = null): Int {
        val first = spans.minOfOrNull { maxOf(0, it.first / 60) }
        val now = nowMinutes?.takeIf { gridEnd == null || it < gridEnd * 60 }
        if (now == null) return maxOf(gridTop, first ?: gridTop)
        val nowHour = now / 60
        if (first != null && first < nowHour && nowHour + 1 - first <= inSight) return maxOf(gridTop, first)
        var hour = maxOf(0, nowHour - 1)
        if (gridEnd != null) hour = minOf(hour, maxOf(gridTop, gridEnd - inSight))
        while (true) {
            val earlier = spans.filter { it.second > hour * 60 - 20 && it.first < hour * 60 }.minOfOrNull { it.first / 60 }
            if (earlier == null || earlier >= hour) break
            hour = maxOf(0, earlier)
        }
        return maxOf(gridTop, hour)
    }

    /** The whole hours a grid [heightPx] tall shows at [hourPx] an hour (8 before it's measured). */
    fun inSight(heightPx: Int, hourPx: Float): Int = if (heightPx > 0 && hourPx > 0f) maxOf(1, (heightPx / hourPx).toInt()) else 8
}

/** The room above a week grid's first hour line, for that hour's label, which stands half above its line. */
internal object WeekGridRoom {
    val TOP = 12.dp
}

/** The hour's name on the grid's edge: "9 am", "Noon", "1 pm". */
internal fun hourLabel(h: Int): String = when {
    h == 0 || h == 24 -> "12 am"
    h == 12 -> "Noon"
    h < 12 -> "$h am"
    else -> "${h - 12} pm"
}

/**
 * A week as a grid (the approved mockup): the seven days across with their names and numbers (today in an ink circle),
 * all-day things in a row of their own, and each timed event as a block in its hours, coloured by who it's for.
 */
@Composable
fun CalendarWeekGrid(
    days: List<LocalDate>,
    today: LocalDate,
    chosen: LocalDate,
    uiState: TodayUiState,
    colourMap: Map<String, String>,
    onChooseDay: (LocalDate) -> Unit,
    onOpenEvent: (LocalDate, AgendaItem) -> Unit,
    modifier: Modifier = Modifier,
    zone: java.time.ZoneId = java.time.ZoneId.systemDefault(),
    weather: WeatherForecast? = null,
) {
    val hourHeight = 52.dp * androidx.compose.ui.platform.LocalDensity.current.fontScale.coerceAtLeast(1f)
    val gutter = 52.dp * androidx.compose.ui.platform.LocalDensity.current.fontScale.coerceAtLeast(1f)
    val timed = days.associateWith { d -> uiState.onDay(d).filter { !AgendaPlacing.isTopOfDay(it, d) } }
    val allDay = days.associateWith { d -> uiState.onDay(d).filter { AgendaPlacing.isTopOfDay(it, d) } }
    val hours = CalendarPlace.hours(
        timed.flatMap { (d, items) -> items.mapNotNull { AgendaPlacing.minutes(it, d) } },
    )
    Column(modifier) {
        // The days across: name over number, today in the ink circle, the chosen day on the wash.
        Row(Modifier.fillMaxWidth().padding(start = gutter)) {
            days.forEach { d ->
                val isChosen = d == chosen
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(12.dp))
                        .background(calendarWash(d, isChosen))
                        .clickable(onClickLabel = TodayWords.longDay(d)) { onChooseDay(d) }
                        .semantics { selected = isChosen }
                        .padding(vertical = Space.xxs),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(TodayWords.shortWeekday(d), style = Look.small.copy(color = Palette.Ink2))
                    DayNumber(d, today, isChosen)
                    weather?.forecast(d)?.let { WeekWeather(it) }
                }
            }
        }
        // All day: a band of its own, as tall as its busiest day.
        val most = allDay.values.maxOfOrNull { it.size } ?: 0
        if (most > 0) {
            Row(Modifier.fillMaxWidth().heightIn(max = 112.dp).verticalScroll(rememberScrollState()).padding(top = Space.xxs), verticalAlignment = Alignment.Top) {
                Text(
                    "all day",
                    style = Look.small.copy(color = Palette.Ink2),
                    modifier = Modifier.width(gutter).padding(top = 4.dp),
                )
                days.forEach { d ->
                    Column(
                        Modifier.weight(1f).padding(horizontal = 2.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        allDay[d].orEmpty().forEach { item ->
                            AllDayChip(item, colourMap, onClick = { onOpenEvent(d, item) })
                        }
                    }
                }
            }
        }
        Spacer(Modifier.height(Space.xs))
        Hairline()
        val scroll = rememberScrollState()
        val density = androidx.compose.ui.platform.LocalDensity.current
        var gridHeight by remember { mutableIntStateOf(0) }
        val weekSpans = remember(timed) { timed.flatMap { (d, items) -> items.mapNotNull { AgendaPlacing.minutes(it, d) } } }
        LaunchedEffect(days.first(), gridHeight > 0) {
            if (gridHeight == 0) return@LaunchedEffect
            // The week opens at its first event; holding today, at it while now stays in sight, else an hour before
            // now (docs/app.md section 9, the same for a week's hour grid).
            val now = if (today in days) java.time.LocalTime.now(zone).let { it.hour * 60 + it.minute } else null
            val hourPx = with(density) { hourHeight.toPx() }
            val start = OpeningHour.startHour(weekSpans, now, OpeningHour.inSight(gridHeight, hourPx), hours.first, gridEnd = hours.last)
            // 12 above the opening hour, so its label stands whole under the day header; the grid's first hour has
            // that room above it too (android-tablet-r6n001).
            val px = with(density) { (hourHeight * (start - hours.first) + WeekGridRoom.TOP - 12.dp).roundToPx().coerceAtLeast(0) }
            scroll.scrollTo(px.coerceAtMost(scroll.maxValue))
        }
        Box(Modifier.fillMaxWidth().weight(1f).onSizeChanged { gridHeight = it.height }.verticalScroll(scroll)) {
            val total = hourHeight * (hours.last - hours.first)
            Box(Modifier.fillMaxWidth().padding(top = WeekGridRoom.TOP).height(total + Space.l)) {
                // The hours: a label on the grid's edge, a hairline across.
                for (h in hours.first..hours.last) {
                    val y = hourHeight * (h - hours.first)
                    Row(Modifier.fillMaxWidth().offset(y = y), verticalAlignment = Alignment.Top) {
                        Text(
                            hourLabel(h),
                            style = Look.onest(11.sp, FontWeight.Medium, Palette.Ink2),
                            modifier = Modifier.width(gutter).offset(y = (-7).dp).padding(end = 8.dp),
                            maxLines = 1,
                            textAlign = androidx.compose.ui.text.style.TextAlign.End,
                        )
                        Hairline(Modifier.weight(1f))
                    }
                }
                Row(Modifier.fillMaxWidth().height(total).padding(start = gutter)) {
                    days.forEach { d ->
                        val dayItems = timed[d].orEmpty()
                        val spans = dayItems.mapNotNull { item ->
                            AgendaPlacing.minutes(item, d)?.let { (s, e) -> TimelineSpan(item.id, s, e) }
                        }
                        val placing = AgendaPlacing.columns(spans)
                        BoxWithConstraints(
                            Modifier
                                .weight(1f)
                                .fillMaxHeight()
                                .background(calendarWash(d, d == chosen)),
                        ) {
                            // The column's left rule.
                            Box(Modifier.width(1.dp).fillMaxHeight().background(Palette.Line))
                            dayItems.forEach { item ->
                                val span = spans.firstOrNull { it.id == item.id } ?: return@forEach
                                val place = placing[item.id] ?: ColumnPlacement(0, 1)
                                val top = hourHeight * ((span.startMinutes - hours.first * 60) / 60f)
                                val height = (hourHeight * ((span.endMinutes - span.startMinutes) / 60f)).coerceAtLeast(22.dp)
                                val w = maxWidth / place.totalColumns
                                EventBlock(
                                    item = item,
                                    colour = CalendarPlace.blockColour(item, colourMap),
                                    showTime = height >= 40.dp,
                                    onClick = { onOpenEvent(d, item) },
                                    modifier = Modifier
                                        .offset(x = w * place.column, y = top)
                                        .width(w)
                                        .height(height)
                                        .padding(horizontal = 3.dp, vertical = 1.dp),
                                )
                            }
                            if (d == today) {
                                val minute = currentMinute(zone)
                                if (minute >= hours.first * 60 && minute < hours.last * 60) {
                                    NowLine(Modifier.fillMaxWidth().offset(y = hourHeight * (minute / 60f - hours.first) - 4.dp))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun DayNumber(d: LocalDate, today: LocalDate, chosen: Boolean) {
    val isToday = d == today
    Box(
        Modifier
            .size(32.dp)
            .clip(CircleShape)
            .background(
                when {
                    isToday -> Palette.Accent
                    chosen -> Palette.Selection
                    else -> Color.Transparent
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            d.dayOfMonth.toString(),
            style = Look.onest(
                16.sp,
                FontWeight.SemiBold,
                if (isToday) (if (Palette.isDark) Palette.Night else Palette.SkyCream) else Palette.Ink,
            ),
        )
    }
}

/** An event's block in the week: a tint of its colour with the colour's rule at the leading edge, title and time. */
@Composable
private fun EventBlock(item: AgendaItem, colour: Color, showTime: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(8.dp)
    Box(modifier) {
        Row(
            Modifier
                .fillMaxSize()
                .clip(shape)
                .background(colour.copy(alpha = if (Palette.isDark) 0.24f else 0.14f))
                .clickable(onClickLabel = TodayWords.title(item), onClick = onClick),
        ) {
            Box(Modifier.width(3.dp).fillMaxHeight().background(colour))
            // The title whole, wrapping at its words ("Parent- / teacher / evening"), never a word cut in two; the time
            // under it only where the block has room for it, else it's left to the sheet (android-tablet-r4n001).
            androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize().padding(horizontal = 6.dp, vertical = 3.dp)) {
                val lineHeight = 14.sp
                val fit = with(androidx.compose.ui.platform.LocalDensity.current) { (constraints.maxHeight / lineHeight.toPx()).toInt() }
                val time = (item.startTime as? EventWallTime.Timed)?.takeIf { showTime }?.let { TodayWords.clock(it.hour, it.minute) }
                androidx.compose.ui.layout.Layout(
                    content = {
                        Text(
                            CalendarPlace.cellTitle(TodayWords.title(item)),
                            style = Look.onest(12.sp, FontWeight.SemiBold, if (item.isBusyOnly) Palette.Ink2 else Palette.Ink)
                                .copy(lineHeight = lineHeight),
                            maxLines = maxOf(1, fit),
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (time != null) {
                            Text(
                                time,
                                style = Look.onest(11.sp, FontWeight.Medium, Palette.Ink2).copy(lineHeight = lineHeight),
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    },
                ) { measurables, c ->
                    val loose = c.copy(minWidth = 0, minHeight = 0, maxHeight = androidx.compose.ui.unit.Constraints.Infinity)
                    val title = measurables[0].measure(loose)
                    val clock = measurables.getOrNull(1)?.measure(loose)
                    val clockFits = clock != null && title.height + clock.height <= c.maxHeight && clock.width <= c.maxWidth
                    layout(c.maxWidth, c.maxHeight) {
                        title.place(0, 0)
                        if (clockFits) clock!!.place(0, title.height)
                    }
                }
            }
        }
    }
}

/** An all-day thing as a tinted pill in its day (the week's band, a month's cell). */
@Composable
private fun AllDayChip(item: AgendaItem, colourMap: Map<String, String>, onClick: () -> Unit) {
    val colour = CalendarPlace.blockColour(item, colourMap)
    Text(
        CalendarPlace.cellTitle(TodayWords.title(item)),
        style = Look.onest(12.sp, FontWeight.Medium, Palette.Ink).copy(lineHeight = 15.sp),
        // Whole words on up to three lines before it gives up (android-tablet-r2n003): "School / holiday".
        maxLines = 3,
        overflow = TextOverflow.Ellipsis,
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(6.dp))
            // Homefellow's own on the sun pale, as in the day list beside it (android-tablet-r3n006).
            .background(if (item.isHomefellows && !item.isBusyOnly) Palette.SunPale else colour.copy(alpha = if (Palette.isDark) 0.28f else 0.18f))
            .clickable(onClickLabel = TodayWords.title(item), onClick = onClick)
            .padding(horizontal = 6.dp, vertical = 2.dp),
    )
}

/** A timed event in a month's cell: its colour's short rule, its title and its time. */
@Composable
private fun TimedLine(item: AgendaItem, colour: Color, onClick: () -> Unit) {
    val linesState = androidx.compose.runtime.remember { androidx.compose.runtime.mutableIntStateOf(1) }
    var lines by linesState
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(4.dp))
            .clickable(onClickLabel = TodayWords.title(item), onClick = onClick)
            .padding(vertical = 1.dp),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        // The rule runs beside however many lines the title takes.
        Box(Modifier.padding(top = 1.dp).width(3.dp).height((13 + 15 * (lines - 1)).dp).clip(RoundedCornerShape(50)).background(colour))
        Text(
            CalendarPlace.cellTitle(TodayWords.title(item)),
            style = Look.onest(12.sp, FontWeight.Medium, if (item.isBusyOnly) Palette.Ink2 else Palette.Ink).copy(lineHeight = 15.sp),
            // Whole words on up to three lines before it gives up (android-tablet-r2n003): "Biscuit's / grooming",
            // "Parent- / teacher / evening", never "Biscuit's g…" or a word cut in two.
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
            onTextLayout = { lines = it.lineCount },
            // Homefellow's own: the title on the sun-pale ground the day list and Today give it (android-tablet-r3n006).
            modifier = Modifier.weight(1f, fill = false).then(
                if (item.isHomefellows && !item.isBusyOnly) {
                    Modifier.clip(RoundedCornerShape(4.dp)).background(Palette.SunPale).padding(horizontal = 3.dp)
                } else {
                    Modifier
                },
            ),
        )
    }
}

/**
 * A month as a grid filling the pane (the approved mockup): the weekdays across, each day's number (today in the ink
 * circle, the chosen day on the wash, the other months' days in ink 3) and its events as coloured lines, all-day ones
 * as tinted pills; "+2 more" when a day holds more than fit.
 */
@Composable
fun CalendarMonthGrid(
    year: Int,
    month: Int,
    today: LocalDate,
    chosen: LocalDate,
    uiState: TodayUiState,
    colourMap: Map<String, String>,
    onChooseDay: (LocalDate) -> Unit,
    onOpenEvent: (LocalDate, AgendaItem) -> Unit,
    modifier: Modifier = Modifier,
) {
    val first = LocalDate.of(year, month, 1)
    val start = TodayDays.weekStart(first, uiState.weekStarts)
    val weeksShown = ((java.time.temporal.ChronoUnit.DAYS.between(start, first.plusMonths(1).minusDays(1)) / 7) + 1).toInt()
    val header = TodayDays.week(first, uiState.weekStarts)
    Column(modifier) {
        Row(Modifier.fillMaxWidth()) {
            header.forEach { d ->
                Text(
                    TodayWords.shortWeekday(d),
                    style = Look.small.copy(color = Palette.Ink2),
                    modifier = Modifier.weight(1f).padding(start = 8.dp, bottom = 6.dp),
                )
            }
        }
        Hairline()
        androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth().weight(1f)) {
        // Too narrow for a word to stay whole: a dot for each event in its people's colours and one in ink 2 for the
        // day's to-dos, at most four, never a title broken mid-word (docs/app.md, Calendar).
        val titled = MonthCell.showsTitles(maxWidth / androidx.compose.ui.platform.LocalDensity.current.fontScale.coerceAtLeast(1f))
        Column(Modifier.fillMaxSize()) {
            for (w in 0 until weeksShown) {
                Row(Modifier.fillMaxWidth().weight(1f)) {
                    for (i in 0 until 7) {
                        val d = start.plusDays((w * 7 + i).toLong())
                        val inMonth = d.monthValue == month
                        val isChosen = d == chosen
                        Box(
                            Modifier
                                .weight(1f)
                                .fillMaxHeight()
                                .background(calendarWash(d, isChosen))
                                .clickable(onClickLabel = TodayWords.longDay(d)) { onChooseDay(d) }
                                .semantics { selected = isChosen },
                        ) {
                            if (i > 0) Box(Modifier.width(1.dp).fillMaxHeight().background(Palette.Line))
                            Column(Modifier.fillMaxSize().padding(start = 6.dp, end = 4.dp, top = 6.dp)) {
                                val isToday = d == today
                                Box(
                                    Modifier
                                        .size(24.dp)
                                        .clip(CircleShape)
                                        .background(if (isToday) Palette.Accent else Color.Transparent),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        d.dayOfMonth.toString(),
                                        style = Look.onest(
                                            13.sp,
                                            FontWeight.SemiBold,
                                            when {
                                                isToday -> if (Palette.isDark) Palette.Night else Palette.SkyCream
                                                inMonth -> Palette.Ink
                                                else -> Palette.Ink3
                                            },
                                        ),
                                    )
                                }
                                Spacer(Modifier.height(2.dp))
                                val items = uiState.onDay(d)
                                if (!titled) {
                                    val tints = items.map { CalendarPlace.blockColour(it, colourMap) } +
                                        (if (uiState.todosOnDay[d].isNullOrEmpty()) emptyList() else listOf(Palette.Ink2))
                                    if (tints.isNotEmpty()) {
                                        Row(
                                            Modifier.padding(start = 4.dp, top = 2.dp),
                                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                                        ) {
                                            tints.take(MonthCell.DOTS_AT_MOST).forEach { c ->
                                                Box(Modifier.size(6.dp).clip(CircleShape).background(c))
                                            }
                                        }
                                    }
                                    return@Column
                                }
                                // As many as the cell holds, each on up to two lines, then "+2 more".
                                MonthCellItems(
                                    count = items.size,
                                    item = { k ->
                                        val item = items[k]
                                        if (AgendaPlacing.isTopOfDay(item, d)) {
                                            AllDayChip(item, colourMap, onClick = { onOpenEvent(d, item) })
                                        } else {
                                            TimedLine(item, CalendarPlace.blockColour(item, colourMap), onClick = { onOpenEvent(d, item) })
                                        }
                                    },
                                    more = { n ->
                                        Text("+$n more", style = Look.onest(11.sp, FontWeight.Medium, Palette.Ink2))
                                    },
                                )
                            }
                        }
                    }
                }
                Hairline()
            }
        }
        }
    }
}

/** A day in the month's grid: its events' titles while a cell is wide enough for a word to stay whole, else dots. */
internal object MonthCell {
    /** The narrowest cell that holds titles: below it a word like "Dentist" would break mid-letter. */
    val TITLES_FROM = 92.dp
    const val DOTS_AT_MOST = 4

    fun showsTitles(gridWidth: androidx.compose.ui.unit.Dp): Boolean = gridWidth / 7 >= TITLES_FROM
}

/**
 * A month cell's things, top down with 2 dp between them, as many as fit whole in the room left; when some don't,
 * the last that fits gives way to [more] with how many are left.
 */
@Composable
private fun MonthCellItems(count: Int, item: @Composable (Int) -> Unit, more: @Composable (Int) -> Unit) {
    androidx.compose.ui.layout.SubcomposeLayout(Modifier.fillMaxWidth()) { constraints ->
        val gap = 2.dp.roundToPx()
        val loose = constraints.copy(minHeight = 0, maxHeight = androidx.compose.ui.unit.Constraints.Infinity)
        val maxH = if (constraints.hasBoundedHeight) constraints.maxHeight else Int.MAX_VALUE
        val placed = (0 until count).map { k -> subcompose("i$k") { item(k) }.map { it.measure(loose) } }
        val heights = placed.map { ps -> ps.maxOfOrNull { it.height } ?: 0 }
        fun total(n: Int) = heights.take(n).sum() + gap * maxOf(0, n - 1)
        var n = count
        var moreP: List<androidx.compose.ui.layout.Placeable> = emptyList()
        if (total(count) > maxH) {
            n = count
            while (n > 0) {
                moreP = subcompose("more$n") { more(count - n) }.map { it.measure(loose) }
                val moreH = moreP.maxOfOrNull { it.height } ?: 0
                if (total(n) + (if (n > 0) gap else 0) + moreH <= maxH) break
                n--
            }
            if (n == 0) moreP = subcompose("more0") { more(count) }.map { it.measure(loose) }
        }
        val height = minOf(maxH, total(n) + if (moreP.isNotEmpty()) gap + (moreP.maxOfOrNull { it.height } ?: 0) else 0)
        layout(constraints.maxWidth, height.coerceAtLeast(0)) {
            var y = 0
            for (k in 0 until n) {
                placed[k].forEach { it.place(0, y) }
                y += heights[k] + gap
            }
            moreP.forEach { it.place(0, y) }
        }
    }
}

/** A border-less heading for the day in the supporting pane: "Friday" and, in ink 2, "December 4". */
@Composable
fun CalendarDayHeading(d: LocalDate, modifier: Modifier = Modifier) {
    Column(modifier.semantics(mergeDescendants = true) { heading() }) {
        Text(d.dayOfWeek.getDisplayName(java.time.format.TextStyle.FULL, java.util.Locale.US), style = Look.lead)
        Text(TodayWords.monthDay(d), style = Look.body.copy(color = Palette.Ink2))
    }
}

/**
 * The days after the chosen one that a month's day pane reads on through (the guide's Calendar layout; the Mac's
 * `MacMonthColumn.following`): the six that follow it, only those with something on.
 */
internal object CalendarMonthColumn {
    fun following(day: LocalDate, has: (LocalDate) -> Boolean): List<LocalDate> =
        (1L..6L).map { day.plusDays(it) }.filter(has)
}

/**
 * The chosen day in the Calendar's supporting pane: its name, the all-day things, the to-dos due, then the timed
 * events, each under a hairline, and "Add to Friday" at the foot (as Month's day on a phone). Beside the month
 * ([readsOn]) the column then goes on through the days after it that have something on, each under its own heading,
 * so it reads on to what's coming rather than ending in blank paper.
 */
@Composable
fun CalendarDayPane(
    day: LocalDate,
    today: LocalDate,
    uiState: TodayUiState,
    peopleById: Map<String, org.homefellow.app.PersonSummary>,
    colourMap: Map<String, String>,
    canChange: Boolean,
    onOpenEvent: (AgendaItem) -> Unit,
    onOpenTodo: (DueTodo) -> Unit,
    onTickTodo: (DueTodo) -> Unit,
    onAddEventForDay: (LocalDate) -> Unit,
    people: List<org.homefellow.app.PersonSummary>,
    currentPersonId: String?,
    modifier: Modifier = Modifier,
    readsOn: Boolean = false,
) {
    val events = uiState.onDay(day)
    val topEvents = events.filter { AgendaPlacing.isTopOfDay(it, day) }
    val timedEvents = events.filter { !AgendaPlacing.isTopOfDay(it, day) }
    val dayTodos = uiState.todosOnDay[day].orEmpty()
    // The pane's own sheet under every row: a to-do never sits on a band of its own (R2 n009).
    androidx.compose.runtime.CompositionLocalProvider(org.homefellow.app.design.LocalGround provides org.homefellow.app.design.Ground.Row) {
    Column(modifier.verticalScroll(androidx.compose.runtime.key(day) { rememberScrollState() })) {
        CalendarDayHeading(day, Modifier.padding(bottom = Space.s))
        Hairline()
        topEvents.forEach { ev ->
            AgendaEventRow(item = ev, day = day, peopleById = peopleById, colourMap = colourMap, onClick = { onOpenEvent(ev) })
            Hairline()
        }
        @Composable
        fun todoRows(todos: List<DueTodo>) = todos.forEach { t ->
            androidx.compose.runtime.key(t.id) {
                TodoItemRow(
                    todo = t,
                    inAgenda = false,
                    subtitle = uiState.todoLine(t, today),
                    assignee = t.who?.let { peopleById[it] },
                    struck = t.id in uiState.struckTodoIds,
                    canChange = canChange,
                    onCheck = { onTickTodo(t) },
                    onClick = { onOpenTodo(t) },
                    people = people,
                    currentPersonId = currentPersonId,
                )
            }
            Hairline()
        }
        todoRows(dayTodos)
        timedEvents.forEach { ev ->
            AgendaEventRow(item = ev, day = day, peopleById = peopleById, colourMap = colourMap, onClick = { onOpenEvent(ev) })
            Hairline()
        }
        if (events.isEmpty() && dayTodos.isEmpty()) {
            org.homefellow.app.design.EmptyLine(
                text = "Nothing on ${TodayWords.weekday(day)}.",
                modifier = Modifier.padding(vertical = Space.s),
            )
        }
        if (canChange) {
            org.homefellow.app.design.AddRow(
                text = "Add to ${TodayWords.ownDayName(day, today)}",
                onClick = { onAddEventForDay(day) },
            )
        }
        if (readsOn) {
            val following = CalendarMonthColumn.following(day) { uiState.onDay(it).isNotEmpty() || uiState.todosOnDay[it].orEmpty().isNotEmpty() }
            if (following.isNotEmpty()) {
                Text("Coming up", style = Look.heading, modifier = Modifier.padding(top = Space.l).semantics { heading() })
            }
            following.forEach { next ->
                val nextEvents = uiState.onDay(next)
                CalendarDayHeading(next, Modifier.padding(top = Space.l, bottom = Space.s))
                Hairline()
                nextEvents.filter { AgendaPlacing.isTopOfDay(it, next) }.forEach { ev ->
                    AgendaEventRow(item = ev, day = next, peopleById = peopleById, colourMap = colourMap, onClick = { onOpenEvent(ev) })
                    Hairline()
                }
                todoRows(uiState.todosOnDay[next].orEmpty())
                nextEvents.filter { !AgendaPlacing.isTopOfDay(it, next) }.forEach { ev ->
                    AgendaEventRow(item = ev, day = next, peopleById = peopleById, colourMap = colourMap, onClick = { onOpenEvent(ev) })
                    Hairline()
                }
            }
        }
        org.homefellow.app.design.ScrollFoot()
    }
    }
}
