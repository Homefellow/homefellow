package org.homefellow.app.screen

import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Remove
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.LocalDate

// Month: full 7-column wall calendar respecting the household's week start, with colour-coded person pills,
// prev/next month navigation, and wall-sized sheets for adding or editing Homefellow-owned events.

@Composable
fun MonthView(model: ScreenModel) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    val ym = model.monthYear
    val headers = ScreenMonthGrid.headers(s.weekStartsMonday)
    val gridDays = model.monthDays.ifEmpty {
        ScreenMonthGrid.days(ym.year, ym.monthValue, s.weekStartsMonday).map { it to emptyList() }
    }
    val weeks = gridDays.chunked(7)
    val maxPills = if (weeks.size >= 6) 2 else 3
    val top = m.p(if (m.short) 18f else 28f)

    Column(
        Modifier.fillMaxSize().padding(start = m.p(22f), end = m.p(22f), top = top),
        verticalArrangement = Arrangement.spacedBy(m.p(12f)),
    ) {
        // Controls bar: prev / Today / next + compact face filters + Add event
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(m.p(12f)),
        ) {
            ScreenButton(null, { model.shiftMonth(-1) }, icon = Icons.AutoMirrored.Filled.KeyboardArrowLeft, label = "Previous month")
            ScreenButton("Today", { model.goTodayMonth() })
            ScreenButton(null, { model.shiftMonth(1) }, icon = Icons.AutoMirrored.Filled.KeyboardArrowRight, label = "Next month")

            Spacer(Modifier.weight(1f))

            Row(
                Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(m.p(10f)),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                s.people.filter { it.kind != PersonKind.Animal }.forEach { p ->
                    val dim = model.filter != null && model.filter != p.id
                    val chosen = model.filter == p.id
                    Box(
                        Modifier.alpha(if (dim) 0.35f else 1f)
                            .tap(label = if (chosen) "Show everyone again" else "Show just ${p.name}") { model.tapFace(p.id) }
                            .clearAndSetSemantics {
                                contentDescription = p.name
                                selected = chosen
                                role = Role.Button
                                onClick(label = if (chosen) "Show everyone again" else "Show just ${p.name}") { model.tapFace(p.id); true }
                            },
                    ) {
                        Face(p, m.p(50f), ringed = true)
                    }
                }
            }

            if (model.canAddEvents) {
                val defaultDay = if (ym.year == s.today.year && ym.monthValue == s.today.monthValue) {
                    s.today
                } else {
                    LocalDate.of(ym.year, ym.monthValue, 1)
                }
                ScreenButton("Add event", { model.touched(); model.sheet = Sheet.AddEvent(defaultDay) }, main = true, icon = Icons.Filled.Add)
            }
        }

        // Weekday headers
        Row(Modifier.fillMaxWidth()) {
            headers.forEach { label ->
                Text(
                    label,
                    style = onest(20f, FontWeight.SemiBold, Ink.ink2()),
                    modifier = Modifier.weight(1f).padding(horizontal = m.p(8f)),
                )
            }
        }
        Box(Modifier.fillMaxWidth().height(1.5.dp).background(Ink.hairline()))

        // Month grid
        BoxWithConstraints(Modifier.fillMaxWidth().weight(1f)) {
            val cellHeight = (maxHeight - (weeks.size - 1).dp) / weeks.size
            val textLine = with(LocalDensity.current) { m.f(16f * 1.18f).toDp() }
            val space = cellHeight - m.p(14f) - maxOf(m.p(38f), textLine * 1.4f + m.p(4f))
            Column(Modifier.fillMaxSize()) {
                weeks.forEachIndexed { wi, week ->
                    if (wi > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(Ink.hairline()))
                    Row(Modifier.fillMaxWidth().weight(1f)) {
                        week.forEachIndexed { di, (day, allEvents) ->
                            if (di > 0) Box(Modifier.width(1.dp).fillMaxHeight().background(Ink.hairline()))
                            val inMonth = day.monthValue == ym.monthValue && day.year == ym.year
                            val isToday = day == s.today
                            val filtered = allEvents.filter { e -> model.filter == null || e.involves(model.filter!!) }
                            MonthCell(
                                day = day,
                                inMonth = inMonth,
                                isToday = isToday,
                                events = filtered,
                                snapshot = s,
                                layout = monthLabels(filtered.size, maxPills, space.value, textLine.value, m.s),
                                modifier = Modifier.weight(1f).fillMaxHeight()
                                    .tap { model.touched(); model.sheet = Sheet.Day(day) }
                                    .clearAndSetSemantics {
                                        contentDescription = "${ScreenWords.longDay(day)}, ${filtered.size} ${if (filtered.size == 1) "event" else "events"}"
                                        role = Role.Button
                                        onClick { model.touched(); model.sheet = Sheet.Day(day); true }
                                    },
                            )
                        }
                    }
                }
            }
        }
    }
}

internal data class MonthLabels(val count: Int, val extraLines: Int)

/** Preserve the visible count first. Budget the overflow line before offering taller labels. */
internal fun monthLabels(events: Int, limit: Int, space: Float, line: Float, scale: Float): MonthLabels {
    for (count in minOf(events, limit) downTo 1) {
        val remaining = space - (if (events > count) line + 4 * scale else 0f)
        val spare = remaining - count * (line + 10 * scale)
        if (spare >= 0f) return MonthLabels(count, (spare / line).toInt().coerceAtMost(count))
    }
    return MonthLabels(0, 0)
}

@Composable
private fun MonthCell(
    day: LocalDate,
    inMonth: Boolean,
    isToday: Boolean,
    events: List<ScreenEvent>,
    snapshot: ScreenSnapshot,
    layout: MonthLabels,
    modifier: Modifier = Modifier,
) {
    val m = LocalMetrics.current
    Column(
        modifier.alpha(if (inMonth) 1f else 0.45f).padding(m.p(7f)),
        verticalArrangement = Arrangement.spacedBy(m.p(4f)),
    ) {
        if (isToday) {
            Box(Modifier.size(m.p(38f)).background(Ink.ink(), CircleShape), contentAlignment = Alignment.Center) {
                Text("${day.dayOfMonth}", style = onest(21f, FontWeight.Bold, Ink.sheet()))
            }
        } else {
            Text(
                "${day.dayOfMonth}",
                style = onest(21f, FontWeight.SemiBold, if (inMonth) Ink.ink() else Ink.ink3()),
                modifier = Modifier.padding(horizontal = m.p(4f), vertical = m.p(2f)),
            )
        }
        val maxPills = layout.count
        val visible = events.take(maxPills)
        val taller = visible.indices.sortedByDescending { monthLabel(visible[it], snapshot).length }.take(layout.extraLines)
        visible.forEachIndexed { index, e -> MonthEventPill(e, snapshot, if (index in taller) 2 else 1) }
        if (events.size > maxPills) {
            Text(
                when {
                    maxPills > 0 -> "+${events.size - maxPills} more"
                    events.size == 1 -> "1 event"
                    else -> "${events.size} events"
                },
                maxLines = 1,
                style = onest(15f, FontWeight.SemiBold, Ink.ink2()),
                modifier = Modifier.padding(start = m.p(4f)),
            )
        }
    }
}

private fun monthLabel(e: ScreenEvent, s: ScreenSnapshot): String {
    val name = when {
        e.busy != null -> if (e.busy.isEmpty()) "Busy" else ScreenWords.busy(e.busy, s)
        else -> e.title ?: "Event"
    }
    return if (e.start != null) "${ScreenWords.time(e.start, half = false)} $name" else name
}

@Composable
private fun MonthEventPill(e: ScreenEvent, s: ScreenSnapshot, lines: Int) {
    val m = LocalMetrics.current
    val dark = LocalDark.current
    val colour = when {
        e.busy != null -> s.person(e.busy)?.colour?.colour(dark) ?: Ink.ink3()
        e.whom.isNotEmpty() -> s.person(e.whom.first())?.colour?.colour(dark) ?: Ink.ink2()
        e.isHomefellows -> Ink.gold()
        else -> Ink.ink2()
    }
    val label = monthLabel(e, s)

    Row(
        Modifier.fillMaxWidth()
            .height(IntrinsicSize.Min)
            .clip(RoundedCornerShape(6.dp))
            .background(colour.copy(alpha = if (e.busy == null) 0.16f else 0.10f))
            .padding(horizontal = m.p(6f), vertical = m.p(3f)),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(m.p(4f)).fillMaxHeight().clip(RoundedCornerShape(2.dp)).background(colour))
        Spacer(Modifier.width(m.p(5f)))
        Text(
            label,
            style = onest(16f, if (e.busy == null) FontWeight.SemiBold else FontWeight.Medium, if (e.busy == null) Ink.ink() else Ink.ink2()),
            maxLines = lines,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Wall-sized sheet for adding or changing a Homefellow-owned event on the Family Screen. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun EventEditorSheet(model: ScreenModel, initialDay: LocalDate, editing: ScreenEventReview?) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    val initial = editing?.original
    var title by remember(editing) { mutableStateOf(initial?.title.orEmpty()) }
    var day by remember(editing, initialDay) { mutableStateOf(initial?.day ?: initialDay) }
    var allDay by remember(editing) { mutableStateOf(initial?.allDay == true) }
    var startMin by remember(editing) { mutableIntStateOf(initial?.start ?: 9 * 60) }
    var endMin by remember(editing) { mutableIntStateOf(initial?.end ?: 10 * 60) }
    var place by remember(editing) { mutableStateOf(initial?.place.orEmpty()) }
    var whom by remember(editing) { mutableStateOf(initial?.whom?.toSet() ?: emptySet()) }
    val draft = ScreenEventDraft(title, day, allDay, startMin, endMin, place, whom.sorted())
    val canSave = model.canAddEvents && title.isNotBlank()

    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(m.p(18f))) {
        Text(
            if (editing == null) "New event" else "Change event",
            style = gloock(48f, Ink.ink()),
        )

        // Title input
        Box(
            Modifier.fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(Ink.paper())
                .border(1.5.dp, Ink.hairline(), RoundedCornerShape(16.dp))
                .padding(horizontal = m.p(20f), vertical = m.p(16f)),
        ) {
            if (title.isEmpty()) Text("What's on?", style = onest(30f, FontWeight.SemiBold, Ink.ink3()))
            BasicTextField(
                value = title,
                onValueChange = { title = it },
                singleLine = true,
                textStyle = onest(30f, FontWeight.SemiBold, Ink.ink()),
                cursorBrush = SolidColor(Ink.ink()),
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                modifier = Modifier.fillMaxWidth(),
            )
        }

        // Day stepper + All day toggle
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(m.p(14f)),
        ) {
            ScreenButton(null, { day = day.minusDays(1) }, icon = Icons.AutoMirrored.Filled.KeyboardArrowLeft, label = "Previous day")
            Text(
                ScreenWords.longDay(day),
                style = onest(25f, FontWeight.SemiBold, Ink.ink()),
                textAlign = TextAlign.Center,
                modifier = Modifier.weight(1f),
            )
            ScreenButton(null, { day = day.plusDays(1) }, icon = Icons.AutoMirrored.Filled.KeyboardArrowRight, label = "Next day")
            Box(
                Modifier.clip(RoundedCornerShape(50))
                    .background(if (allDay) Ink.ink() else Ink.paper())
                    .border(1.5.dp, Ink.hairline(), RoundedCornerShape(50))
                    .tap { allDay = !allDay }
                    .semantics { stateDescription = if (allDay) "All day" else "Timed" }
                    .padding(horizontal = m.p(22f), vertical = m.p(16f)),
            ) {
                Text(
                    if (allDay) "All day" else "Timed",
                    style = onest(22f, FontWeight.SemiBold, if (allDay) Ink.sheet() else Ink.ink()),
                )
            }
        }

        // Start & End time steppers (15-min increments)
        if (!allDay) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(m.p(16f))) {
                TimeStepperRow("Starts", startMin, Modifier.weight(1f)) { delta ->
                    val next = (startMin + delta).coerceIn(0, 1439)
                    endMin = Math.floorMod(endMin + next - startMin, 1440)
                    startMin = next
                }
                TimeStepperRow("Ends", endMin, Modifier.weight(1f)) { delta ->
                    endMin = Math.floorMod(endMin + delta, 1440)
                }
            }
        }
        val last = draft.lastDay(editing)
        if (last > day) Text("Ends ${ScreenWords.longDay(last)}.", style = onest(20f, FontWeight.Medium, Ink.ink2()))
        if (editing?.view?.item?.repeats == true) {
            Text("Changes apply to the whole series.", style = onest(20f, FontWeight.Medium, Ink.ink2()))
        }

        // Place input
        Box(
            Modifier.fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(Ink.paper())
                .border(1.5.dp, Ink.hairline(), RoundedCornerShape(16.dp))
                .padding(horizontal = m.p(20f), vertical = m.p(14f)),
        ) {
            if (place.isEmpty()) Text("Where? (optional)", style = onest(24f, FontWeight.Medium, Ink.ink3()))
            BasicTextField(
                value = place,
                onValueChange = { place = it },
                singleLine = true,
                textStyle = onest(24f, FontWeight.Medium, Ink.ink()),
                cursorBrush = SolidColor(Ink.ink()),
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                modifier = Modifier.fillMaxWidth(),
            )
        }

        // Who's it for?
        Column(verticalArrangement = Arrangement.spacedBy(m.p(10f))) {
            Text("Who's it for?", style = onest(22f, FontWeight.SemiBold, Ink.ink2()))
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(m.p(14f)),
                verticalArrangement = Arrangement.spacedBy(m.p(12f)),
            ) {
                s.people.forEach { p ->
                    val picked = p.id in whom
                    Row(
                        Modifier.clip(RoundedCornerShape(50))
                            .background(if (picked) Ink.ink() else Ink.paper())
                            .border(1.5.dp, if (picked) Ink.ink() else Ink.hairline(), RoundedCornerShape(50))
                            .tap { whom = if (picked) whom - p.id else whom + p.id }
                            .semantics { selected = picked }
                            .padding(start = m.p(8f), end = m.p(18f), top = m.p(8f), bottom = m.p(8f)),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(m.p(10f)),
                    ) {
                        Face(p, m.p(44f), ringed = true)
                        Text(p.name, style = onest(22f, FontWeight.SemiBold, if (picked) Ink.sheet() else Ink.ink()))
                    }
                }
            }
        }

        // Bottom actions
        Row(
            Modifier.fillMaxWidth().padding(top = m.p(6f)),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(m.p(14f)),
        ) {
            if (editing != null) {
                Box(
                    Modifier.clip(RoundedCornerShape(50))
                        .border(2.dp, Ink.error().copy(alpha = 0.5f), RoundedCornerShape(50))
                        .tap { model.requestRemoveEvent(editing) }
                        .padding(horizontal = m.p(22f), vertical = m.p(16f)),
                ) {
                    Text("Remove event", style = onest(22f, FontWeight.SemiBold, Ink.error()))
                }
            }
            Spacer(Modifier.weight(1f))
            ScreenButton("Cancel", { model.sheet = null })
            ScreenButton(
                text = if (editing == null) "Add event" else "Save",
                onClick = {
                    if (editing != null) {
                        model.saveEditedEvent(editing, draft)
                    } else {
                        model.saveNewEvent(draft)
                    }
                },
                main = true,
                enabled = canSave,
                modifier = Modifier.alpha(if (canSave) 1f else 0.45f),
            )
        }
    }
}

@Composable
private fun TimeStepperRow(label: String, minutes: Int, modifier: Modifier = Modifier, onStep: (Int) -> Unit) {
    val m = LocalMetrics.current
    Row(
        modifier
            .clip(RoundedCornerShape(16.dp))
            .background(Ink.paper())
            .padding(horizontal = m.p(16f), vertical = m.p(10f)),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(m.p(10f)),
    ) {
        Text(label, style = onest(20f, FontWeight.SemiBold, Ink.ink2()))
        Spacer(Modifier.weight(1f))
        ScreenButton(null, { onStep(-15) }, icon = Icons.Filled.Remove, label = "Earlier ${label.lowercase()}")
        Text(
            ScreenWords.time(minutes),
            style = onest(23f, FontWeight.SemiBold, Ink.ink()).copy(fontFeatureSettings = "tnum"),
            textAlign = TextAlign.Center,
            modifier = Modifier.width(m.p(110f)),
        )
        ScreenButton(null, { onStep(15) }, icon = Icons.Filled.Add, label = "Later ${label.lowercase()}")
    }
}
