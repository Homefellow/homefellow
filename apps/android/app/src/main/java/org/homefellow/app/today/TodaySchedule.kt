package org.homefellow.app.today

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.ZonedDateTime
import org.homefellow.app.screen.colour
import org.homefellow.app.core.WeatherForecast
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.screen.Face
import org.homefellow.app.screen.PersonKind
import org.homefellow.app.screen.ScreenEvent
import org.homefellow.app.screen.ScreenSnapshot
import org.homefellow.app.screen.ScreenWords

@Composable
internal fun Schedule(
    s: ScreenSnapshot, actions: BoardActions, filter: String?, now: ZonedDateTime,
    weather: WeatherForecast?, variant: String, fitted: Boolean,
) {
    fun events(index: Int): List<ScreenEvent> =
        s.days.getOrNull(index)?.second.orEmpty().filter { filter == null || it.involves(filter) }
    val items = events(0)
    val minute = now.hour * 60 + now.minute
    val wall = actions.wall
    val days = variant == "threeday"
    TodayTile(
        if (days) "Next 3 days" else "Today’s schedule", wall, fitted, if (days) null else items.size,
        if (wall) "Week" else "Calendar", actions.openCalendar, actions.addEvent,
    ) {
        when (variant) {
            "person" -> {
                val people = s.people.filter { p ->
                    (filter == null || filter == p.id) && (p.kind != PersonKind.Animal || items.any { it.involves(p.id) })
                }
                val other = items.filter { e -> people.none { e.involves(it.id) } }
                val groups = people.map { p -> p to items.filter { it.involves(p.id) } } +
                    if (other.isEmpty() && people.isNotEmpty()) emptyList() else listOf(null to other)
                ScheduleColumns(groups.size, wall) { i ->
                    val (person, rows) = groups[i]
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (person != null) Face(person, if (wall) 30.dp else 24.dp)
                        Text(person?.name ?: "Family", style = if (wall) Look.lead else Look.heading)
                    }
                    if (rows.isEmpty()) Quiet("Nothing scheduled", wall)
                    rows.forEach { ScheduleRow(it, s, actions, minute, byPerson = true) }
                }
            }
            "threeday" -> ScheduleColumns(3, wall) { i ->
                val day = s.today.plusDays(i.toLong())
                val rows = events(i)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(if (i == 0) "Today" else ScreenWords.weekday(day), style = if (wall) Look.lead else Look.heading)
                    weather?.forecast(day)?.let { f ->
                        WeatherIcon(f.code, true)
                        Text("${f.high}° / ${f.low}°", style = Look.small)
                    }
                }
                if (rows.isEmpty()) Quiet("Nothing scheduled", wall)
                rows.forEach { ScheduleRow(it, s, actions, minute) }
            }
            else -> {
                val next = items.firstOrNull { (it.start ?: -1) >= minute }
                if (items.isEmpty()) Quiet("Nothing scheduled today.", wall)
                items.forEach { e ->
                    if (e == next) NowLine(minute, wall)
                    ScheduleRow(e, s, actions, minute, next = e == next)
                }
                if (items.isNotEmpty() && next == null) NowLine(minute, wall)
                Row(Modifier.padding(top = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text("Tomorrow", style = if (wall) Look.heading else Look.small)
                    HorizontalDivider(Modifier.padding(start = 10.dp), color = Palette.Line)
                }
                val tomorrow = events(1)
                if (tomorrow.isEmpty()) Quiet("Nothing scheduled yet.", wall)
                tomorrow.forEach { ScheduleRow(it, s, actions, minute, tomorrow = true) }
            }
        }
    }
}

@Composable
private fun ScheduleColumns(count: Int, wall: Boolean, column: @Composable (Int) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val fit = (maxWidth.value / if (wall) 220 else 185).toInt().coerceIn(1, count)
        val across = if (count == 4 && fit == 3) 2 else fit
        Column(verticalArrangement = Arrangement.spacedBy(18.dp)) {
            (0 until count).chunked(across).forEach { band ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    band.forEach { i ->
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) { column(i) }
                    }
                    repeat(across - band.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun NowLine(minute: Int, wall: Boolean) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text("Now " + ScreenWords.time(minute), style = if (wall) Look.heading else Look.small, color = Color.White,
            fontWeight = FontWeight.SemiBold, modifier = Modifier.background(Color(0xFFCB4329), CircleShape)
                .padding(horizontal = 8.dp, vertical = 3.dp))
        HorizontalDivider(Modifier.padding(start = 6.dp), color = Color(0xFFE95B39))
    }
}

@Composable
private fun ScheduleRow(
    e: ScreenEvent, s: ScreenSnapshot, actions: BoardActions, minute: Int,
    byPerson: Boolean = false, next: Boolean = false, tomorrow: Boolean = false,
) {
    val wall = actions.wall
    val people = (e.busy?.let { listOf(it) } ?: e.whom).mapNotNull { s.person(it) }
    val colour = e.calendarColour?.let { Palette.calendarColor(it) }
        ?: people.firstOrNull()?.colour?.colour(Palette.isDark) ?: Palette.Gold
    val past = e.day == s.today && (e.end ?: e.start ?: 1440) <= minute
    val title = e.busy?.let { ScreenWords.busy(it, s) } ?: e.title ?: "Event"
    val who = if (byPerson || e.busy != null) "" else ScreenWords.who(e.whom, s)
    val detail = listOfNotNull(who, e.place).filter { it.isNotBlank() }.joinToString(" · ")
    val shape = RoundedCornerShape(13.dp)
    val tone = (if (Palette.isDark) 0.16f else 0.095f) * (if (past) 0.55f else 1f)
    val wash = if (tomorrow) Modifier else Modifier.background(colour.copy(alpha = tone)).border(1.dp, colour.copy(alpha = 0.18f), shape)
    val start = e.start
    val end = e.end
    val time = when {
        start == null -> "All day"
        end == null || end <= start -> ScreenWords.time(start)
        else -> ScreenWords.time(start, start / 720 != end / 720) + " to " + ScreenWords.time(end)
    }
    val delta = (start ?: 0) - minute
    val stamp = @Composable {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(time, style = if (wall) Look.heading else Look.small, color = Palette.Ink2)
            if (next && delta in 1..60) {
                Text("In $delta min", style = Look.small, color = Palette.Navy, fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.background(Palette.Sun, CircleShape).padding(horizontal = 7.dp, vertical = 2.dp))
            }
        }
    }
    BoxWithConstraints(
        Modifier.fillMaxWidth().heightIn(min = 48.dp)
            .clip(shape).then(wash).clickable { actions.openEvent(e) }.padding(if (tomorrow) 7.dp else 12.dp),
    ) {
        val sideTime = LocalDensity.current.fontScale <= 1f && maxWidth >= (if (wall) 415.dp else 325.dp)
        Row(
            Modifier.fillMaxWidth().height(IntrinsicSize.Min), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Spacer(Modifier.width(4.dp).fillMaxHeight().background(colour, CircleShape))
            if (sideTime) stamp()
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                if (!sideTime) stamp()
                Text(title, style = if (wall) Look.lead else Look.item, color = Palette.Ink,
                    fontWeight = if (past) FontWeight.Medium else FontWeight.SemiBold)
                if (detail.isNotEmpty() && !tomorrow) Text(detail, style = if (wall) Look.body else Look.small, color = Palette.Ink2)
            }
            if (!byPerson && people.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy((-5).dp)) {
                people.take(2).forEach { Face(it, if (wall) 34.dp else 26.dp) }
            }
        }
    }
}

@Composable
internal fun Quiet(message: String, wall: Boolean) {
    Text(message, style = if (wall) Look.item else Look.body, color = Palette.Ink2, modifier = Modifier.padding(vertical = 5.dp))
}
