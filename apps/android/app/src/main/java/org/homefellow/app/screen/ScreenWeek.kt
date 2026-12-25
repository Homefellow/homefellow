package org.homefellow.app.screen

import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.material.icons.filled.Add
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Home
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.Hyphens
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.LocalDate

// Week: seven days from today side by side (upright, one under another). A tap on a day opens the day by person.

@Composable
fun WeekView(model: ScreenModel) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    val top = m.p(22f)
    if (m.portrait || m.width < 1100f) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = m.p(22f), end = m.p(22f), top = top)) {
            s.days.forEach { (d, events) ->
                Row(
                    Modifier.fillMaxWidth().tap(label = "Open ${ScreenWords.weekday(d)}") { model.touched(); model.sheet = Sheet.Day(d) }
                        .padding(vertical = m.p(16f)),
                ) {
                    DayHeading(d, s.today, model.weather?.forecast(d), Modifier.width(m.p(180f)))
                    Column(Modifier.weight(1f)) {
                        if (events.isEmpty()) Text("Nothing on", style = onest(22f, FontWeight.Medium, Ink.ink3()))
                        // Upright, two events across a day, as on the iPad.
                        events.chunked(2).forEach { pair ->
                            Row(horizontalArrangement = Arrangement.spacedBy(m.p(12f))) {
                                pair.forEach { Box(Modifier.weight(1f)) { WeekEvent(it, s) } }
                                if (pair.size == 1) Spacer(Modifier.weight(1f))
                            }
                        }
                    }
                }
                Box(Modifier.fillMaxWidth().height(1.5.dp).background(Ink.hairline()))
            }
        }
    } else {
        val colPad = m.p(if (m.short) 10f else 14f)
        Row(Modifier.fillMaxSize().padding(start = maxOf(0.dp, m.margin - colPad), end = maxOf(0.dp, m.margin - colPad), top = top)) {
            s.days.forEachIndexed { i, (d, events) ->
                if (i > 0) Box(Modifier.width(1.5.dp).fillMaxHeight().background(Ink.hairline()))
                Column(
                    Modifier.weight(1f).fillMaxHeight()
                        .tap(label = "Open ${ScreenWords.weekday(d)}") { model.touched(); model.sheet = Sheet.Day(d) }
                        .padding(horizontal = colPad),
                ) {
                    DayHeading(d, s.today, model.weather?.forecast(d))
                    Spacer(Modifier.height(m.p(14f)))
                    Column(Modifier.verticalScroll(rememberScrollState())) { events.forEach { WeekEvent(it, s) } }
                }
            }
        }
    }
}

@Composable
private fun DayHeading(
    d: LocalDate,
    today: LocalDate,
    forecast: org.homefellow.app.core.DayForecast? = null,
    modifier: Modifier = Modifier,
) {
    val m = LocalMetrics.current
    Column(modifier, verticalArrangement = Arrangement.spacedBy(m.p(4f))) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(ScreenWords.shortWeekday(d), style = onest(22f, FontWeight.SemiBold, if (d == today) Ink.ink() else Ink.ink2()))
            Spacer(Modifier.width(m.p(8f)))
            if (d == today) {
                Box(Modifier.size(m.p(50f)).background(Ink.ink(), CircleShape), contentAlignment = Alignment.Center) {
                    Text("${d.dayOfMonth}", style = onest(32f, FontWeight.Bold, Ink.sheet()))
                }
            } else {
                Text("${d.dayOfMonth}", style = onest(34f, FontWeight.Bold))
            }
        }
        forecast?.let { f ->
            val desc = org.homefellow.app.design.WeatherCodes.describe(f.code, isDay = true)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(m.p(5f))) {
                Icon(desc.icon, desc.label, Modifier.size(m.p(18f)), tint = Ink.ink2())
                Text(
                    "${f.high}° / ${f.low}°",
                    style = onest(17f, FontWeight.Medium, Ink.ink2()).copy(fontFeatureSettings = "tnum"),
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
private fun WeekEvent(e: ScreenEvent, s: ScreenSnapshot) {
    val m = LocalMetrics.current
    val dark = LocalDark.current
    val colours = when {
        e.busy != null -> listOfNotNull(s.person(e.busy)?.colour?.colour(dark))
        ScreenWords.isEveryone(e.whom, s) -> s.people.filter { it.kind != PersonKind.Animal }.map { it.colour.colour(dark) }
        else -> e.whom.mapNotNull { s.person(it)?.colour?.colour(dark) }
    }
    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min).padding(bottom = m.p(if (m.short) 18f else 22f))) {
        EventRule(colours, e.busy != null, m.p(6f))
        Spacer(Modifier.width(m.p(10f)))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                val time = when {
                    e.start == null -> "All day"
                    e.busy != null && e.end != null -> ScreenWords.time(e.start, false) + " to " + ScreenWords.time(e.end, false)
                    else -> ScreenWords.time(e.start)
                }
                Text(time, style = onest(18f, FontWeight.SemiBold, Ink.ink2()), maxLines = 1)
                Spacer(Modifier.width(m.p(6f)))
                if (e.busy == null && !ScreenWords.isEveryone(e.whom, s)) {
                    // Every face it's for, as on the iPad.
                    Row(Modifier.clearAndSetSemantics { }, horizontalArrangement = Arrangement.spacedBy(-m.p(7f))) {
                        e.whom.forEach { Face(s.person(it), m.p(22f)) }
                    }
                }
            }
            val titleStyle = onest(
                size = 21f,
                weight = if (e.busy == null) FontWeight.SemiBold else FontWeight.Medium,
                color = if (e.busy == null) Ink.ink() else Ink.ink2(),
            ).copy(
                lineHeight = m.f(25f),
                lineBreak = LineBreak.Heading,
                hyphens = Hyphens.None,
            )
            if (e.busy != null) {
                Text(if (e.busy.isEmpty()) "Busy" else ScreenWords.busy(e.busy, s), style = titleStyle)
            } else {
                Text(e.title ?: "An event", style = titleStyle)
            }
        }
    }
}

/** The day by person: a column for each grown-up and child (an animal's only when something's for it), plus Household for untagged events. */
@Composable
fun DayByPerson(model: ScreenModel, day: LocalDate) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    val dark = LocalDark.current
    val events = model.eventsOn(day)
    val layout = DayColumns.layout(events, s.people)
    val people = layout.people
    val hourRange = layout.hours
    val first = hourRange.first * 60
    val last = hourRange.last * 60
    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxWidth().padding(bottom = m.p(16f)),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(m.p(14f)),
        ) {
            Text(
                ScreenWords.longDay(day),
                style = gloock(52f, Ink.ink()),
                modifier = Modifier.weight(1f),
            )
            if (model.canAddEvents) {
                ScreenButton("Add event", { model.touched(); model.sheet = Sheet.AddEvent(day) }, main = true, icon = Icons.Filled.Add)
            }
            Box(
                Modifier.size(m.p(68f)).clip(CircleShape).background(Ink.hairline()).tap { model.sheet = null },
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.Filled.Close, "Close", Modifier.size(m.p(32f)), tint = Ink.ink())
            }
        }

        if (layout.columnCount == 0) {
            Text("Nothing on.", style = onest(26f, FontWeight.Medium, Ink.ink2()), modifier = Modifier.padding(top = m.p(20f)))
            return
        }

        val allDay = events.filter { it.start == null }
        if (allDay.isNotEmpty()) {
            // Each all-day event its own: Homefellow's own a gold chip that opens Change event (the iPad's).
            Row(
                Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(bottom = m.p(10f)),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(m.p(10f)),
            ) {
                Text("All day:", style = onest(22f, FontWeight.SemiBold, Ink.ink2()))
                allDay.forEach { e ->
                    val text = when {
                        e.busy != null -> if (e.busy.isEmpty()) "Busy" else ScreenWords.busy(e.busy, s)
                        else -> e.title ?: "An event"
                    }
                    if (model.canAddEvents && e.isHomefellows && e.busy == null) {
                        Text(
                            text,
                            style = onest(22f, FontWeight.SemiBold, Ink.ink()),
                            modifier = Modifier.clip(RoundedCornerShape(50)).background(Ink.gold().copy(alpha = 0.22f))
                                .tap(label = "Change event") { model.touched(); model.sheet = Sheet.EditEvent(e) }
                                .padding(horizontal = m.p(14f), vertical = m.p(6f)),
                        )
                    } else {
                        Text(text, style = onest(22f, FontWeight.Normal, Ink.ink2()))
                    }
                }
            }
        }

        Row(Modifier.fillMaxWidth().padding(start = m.p(90f), bottom = m.p(8f))) {
            people.forEach { p ->
                Column(Modifier.weight(1f).clearAndSetSemantics { contentDescription = p.name }, horizontalAlignment = Alignment.CenterHorizontally) {
                    Face(p, m.p(56f), ringed = true)
                    Spacer(Modifier.height(m.p(6f)))
                    OneLine(p.name, onest(20f, FontWeight.SemiBold))
                }
            }
            if (layout.hasUntagged) {
                Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(Modifier.size(m.p(56f)).background(Ink.paper(), CircleShape), contentAlignment = Alignment.Center) {
                        Icon(Icons.Filled.Home, "Household", Modifier.size(m.p(28f)), tint = Ink.ink())
                    }
                    Spacer(Modifier.height(m.p(6f)))
                    OneLine("Household", onest(20f, FontWeight.SemiBold))
                }
            }
        }
        Box(Modifier.fillMaxWidth().height(2.dp).background(Ink.hairline()))

        BoxWithConstraints(Modifier.fillMaxWidth().weight(1f).padding(top = m.p(10f))) {
            val h = maxHeight
            val gutter = m.p(90f)
            val w = maxOf(0.dp, maxWidth - gutter)
            val colW = w / layout.columnCount
            val totalMinutes = maxOf(60, last - first)
            fun y(min: Int) = h * ((min.coerceIn(first, last) - first).toFloat() / totalMinutes)

            for (hour in hourRange.first..hourRange.last step 2) {
                Box(Modifier.offset(y = y(hour * 60)).fillMaxWidth().height(1.dp).background(Ink.hairline()))
                Text(ScreenWords.time((hour % 24) * 60), style = onest(18f, FontWeight.Medium, Ink.ink3()), modifier = Modifier.offset(y = y(hour * 60) + 2.dp))
            }

            layout.blocks.forEach { block ->
                val e = block.event
                val start = e.start ?: return@forEach
                val end = maxOf(e.end ?: (start + 60), start + 30)
                val topY = y(start)
                val blockH = maxOf(y(end) - topY, m.p(44f))
                val brief = blockH < m.p(56f)
                val titleText = when {
                    e.busy != null -> if (e.busy.isEmpty()) "Busy" else ScreenWords.busy(e.busy, s)
                    else -> e.title ?: "An event"
                }
                val timePart = ScreenWords.time(start) + (e.end?.let { " to " + ScreenWords.time(it) } ?: "")
                val detailLine = listOfNotNull(timePart, e.place?.takeIf { it.isNotBlank() }).joinToString(". ")

                val span = block.run.last - block.run.first + 1
                val colour = when {
                    e.busy != null -> s.person(e.busy)?.colour?.colour(dark) ?: Ink.ink3()
                    block.run.first == block.run.last && block.run.first < people.size -> people[block.run.first].colour.colour(dark)
                    e.isHomefellows -> Ink.gold()
                    else -> Ink.ink()
                }
                val totalW = maxOf(0.dp, colW * span - 6.dp)
                val laneGap = if (block.laneCount > 1) 4.dp else 0.dp
                val laneW = maxOf(0.dp, (totalW - laneGap * (block.laneCount - 1)) / block.laneCount)
                val blockX = gutter + colW * block.run.first + 3.dp + (laneW + laneGap) * block.lane

                Box(
                    Modifier.offset(x = blockX, y = topY)
                        .width(laneW)
                        .height(blockH)
                        .clip(RoundedCornerShape(m.p(12f)))
                        .background(colour.copy(alpha = if (e.busy == null) 0.16f else 0.10f))
                        .then(
                            if (model.canAddEvents && e.isHomefellows && e.busy == null) {
                                Modifier.tap(label = "Change event") { model.touched(); model.sheet = Sheet.EditEvent(e) }
                            } else {
                                Modifier
                            },
                        ),
                ) {
                    Row(Modifier.fillMaxSize()) {
                        if (e.busy != null) {
                            EventRule(
                                colours = listOf(colour),
                                busy = true,
                                width = m.p(7f),
                                modifier = Modifier.padding(start = m.p(4f), top = m.p(4f), bottom = m.p(4f)),
                            )
                        } else {
                            Box(Modifier.width(m.p(6f)).fillMaxHeight().background(colour))
                        }
                        Column(
                            Modifier.weight(1f).padding(horizontal = m.p(9f), vertical = m.p(5f)),
                            verticalArrangement = Arrangement.Top,
                        ) {
                            Text(
                                titleText,
                                style = onest(19f, if (e.busy == null) FontWeight.SemiBold else FontWeight.Medium, if (e.busy == null) Ink.ink() else Ink.ink2()),
                                maxLines = if (brief) 1 else 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                            if (!brief) {
                                Text(
                                    detailLine,
                                    style = onest(16f, FontWeight.Medium, Ink.ink2()),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }

            if (day == s.today && !model.dimmed) {
                val now = model.now.hour * 60 + model.now.minute
                if (now in first..last) {
                    Row(
                        Modifier.offset(x = gutter - 6.dp, y = y(now) - 6.dp).width(w + 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(Modifier.size(12.dp).background(Ink.ink(), CircleShape))
                        Box(Modifier.weight(1f).height(2.5.dp).background(Ink.ink()))
                    }
                }
            }
        }
    }
}
