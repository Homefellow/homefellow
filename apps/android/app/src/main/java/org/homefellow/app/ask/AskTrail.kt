package org.homefellow.app.ask

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CalendarToday
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.Restore
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import org.homefellow.app.PersonSummary
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar

/** One lookup chip in an Ask turn's trail (port of iOS `TrailChip`). */
data class TrailChip(
    val id: String,
    val words: String,
    val state: State,
    val glyph: Glyph,
    val lookup: AskLookedUp,
) {
    enum class State { Running, Found, Nothing }

    sealed interface Glyph {
        data class Face(val id: String, val name: String) : Glyph
        data object Days : Glyph
        data object Todos : Glyph
        data object LastDone : Glyph
        data object Search : Glyph
        data object History : Glyph
        data object Page : Glyph
    }

    /** True when tapping the chip opens a page, calendar day, or to-dos. */
    val opens: Boolean
        get() = state == State.Found &&
            (lookup.entity != null || lookup.from != null || lookup.lookup == "todos")
}

/** Pure Ask lookup trail formatting, deduplication, folding, and debug workings builder. */
object AskTrail {
    const val FOLD_AFTER = 5
    const val SHOWN_WHEN_FOLDED = 4

    fun label(working: Boolean): String = if (working) "Looking" else "Looked at"

    fun chips(
        done: List<AskLookedUp>,
        running: List<AskLookedUp> = emptyList(),
        showNothing: Boolean = true,
        today: LocalDate,
    ): List<TrailChip> {
        val out = mutableListOf<TrailChip>()
        val keys = mutableSetOf<String>()
        done.forEachIndexed { idx, l ->
            val state = if (l.found) TrailChip.State.Found else TrailChip.State.Nothing
            if (state == TrailChip.State.Nothing && !showNothing) return@forEachIndexed
            val words = if (state == TrailChip.State.Found) foundWords(l, today) else nothingWords(l, today)
            val key = if (state == TrailChip.State.Found) {
                when {
                    l.from != null -> "days:${l.from}-${l.to.orEmpty()}-${l.entity.orEmpty()}"
                    // When something was done is not its page: both chips stay for one record.
                    l.entity != null && l.lookup == "last_done" -> "last_done:${l.entity}:$words"
                    l.entity != null -> "entity:${l.entity}"
                    else -> "words:$words"
                }
            } else {
                "none:$words"
            }
            if (keys.add(key)) {
                out += TrailChip(
                    id = "done:$idx",
                    words = words,
                    state = state,
                    glyph = glyph(l),
                    lookup = l,
                )
            }
        }
        running.forEachIndexed { idx, l ->
            out += TrailChip(
                id = "running:$idx",
                words = runningWords(l, today),
                state = TrailChip.State.Running,
                glyph = glyph(l),
                lookup = l,
            )
        }
        return out
    }

    fun folded(chips: List<TrailChip>, unfolded: Boolean): Pair<List<TrailChip>, Int> {
        if (unfolded || chips.size <= FOLD_AFTER) return chips to 0
        return chips.take(SHOWN_WHEN_FOLDED) to (chips.size - SHOWN_WHEN_FOLDED)
    }

    fun glyph(l: AskLookedUp): TrailChip.Glyph = when (l.lookup) {
        "whats_on", "events_between" -> l.entity?.let { TrailChip.Glyph.Face(it, l.name.orEmpty()) } ?: TrailChip.Glyph.Days
        "todos" -> l.entity?.let { TrailChip.Glyph.Face(it, l.name.orEmpty()) } ?: TrailChip.Glyph.Todos
        "last_done" -> TrailChip.Glyph.LastDone
        "search" -> TrailChip.Glyph.Search
        "history" -> TrailChip.Glyph.History
        else -> l.entity?.let { TrailChip.Glyph.Face(it, l.name.orEmpty()) } ?: TrailChip.Glyph.Page
    }

    private fun days(l: AskLookedUp, today: LocalDate): String {
        val asked = l.asked?.trim()
        if (!asked.isNullOrEmpty() && asked.none { it.isDigit() }) {
            return AskWording.capitalizedFirst(asked)
        }
        return AskWording.span(l.from, l.to, today) ?: l.asked ?: "The calendar"
    }

    fun foundWords(l: AskLookedUp, today: LocalDate): String = when (l.lookup) {
        "entity_page", "find_entity" -> l.name ?: l.asked ?: "A page"
        "whats_on", "events_between" -> {
            val d = days(l, today)
            l.name?.let { "$it, ${AskWording.lowercasedFirstUnlessName(d)}" } ?: d
        }
        "search" -> l.asked?.let { "\u201C$it\u201D" } ?: "Search"
        else -> AskWording.chip(l, today)
    }

    fun nothingWords(l: AskLookedUp, today: LocalDate): String = when (l.lookup) {
        "whats_on", "events_between" -> {
            if (!l.name.isNullOrBlank()) {
                "Nothing for ${l.name}"
            } else {
                val d = days(l, today)
                val lower = AskWording.lowercasedFirstUnlessName(d)
                val plain = listOf("today", "tomorrow", "this", "next").any { lower.startsWith(it) }
                if (plain) "Nothing $lower" else "Nothing on $d"
            }
        }
        "search" -> l.asked?.let { "Nothing about \u201C$it\u201D" } ?: "Nothing found"
        "todos" -> l.name?.let { "No to-dos about $it" } ?: "No to-dos"
        "entity_page", "find_entity" -> l.asked?.let { "No page for \u201C$it\u201D" } ?: "No page"
        "last_done" -> l.asked?.let { "Nothing on \u201C$it\u201D" } ?: "Nothing on when it was done"
        "address_book" -> "Nothing in the address book"
        else -> "Nothing found"
    }

    fun runningWords(l: AskLookedUp, today: LocalDate): String = when (l.lookup) {
        "entity_page", "find_entity" -> l.name ?: l.asked ?: "A page"
        "whats_on", "events_between" -> {
            val d = days(l, today)
            l.name?.let { "$it, ${AskWording.lowercasedFirstUnlessName(d)}" } ?: d
        }
        "search" -> l.asked?.let { "\u201C$it\u201D" } ?: "Search"
        "todos" -> l.name?.let { "To-dos about $it" } ?: "To-dos"
        else -> l.asked ?: "Looking"
    }

    /** For "Show Ask's working": lookup name, args, elapsed ms, and row count. */
    fun debugLines(l: AskLookedUp): List<String> = buildList {
        add("${l.lookup} ${l.args.orEmpty()}".trim())
        if (l.ms != null) {
            val rowsPart = l.rows?.let { if (it == 1) "1 row" else "$it rows" }.orEmpty()
            add(listOf("${l.ms} ms", rowsPart).filter { it.isNotEmpty() }.joinToString(", "))
        }
    }

    /** "Copy the workings" plain-text dump for bug reports / diagnostics. */
    fun workings(question: String?, line: AskChatLine, modelName: String?): String = buildString {
        if (!question.isNullOrBlank()) appendLine("Question: $question")
        if (!modelName.isNullOrBlank()) appendLine("Model: $modelName")
        line.lookedUp.forEach { l ->
            val parts = buildList {
                add("${l.lookup} ${l.args.orEmpty()}".trim())
                add(if (l.found) "found" else "found nothing")
                l.matched?.let { add("matched: $it") }
                l.ms?.let { add("$it ms") }
                l.rows?.let { add("$it rows") }
            }
            appendLine("Lookup: ${parts.joinToString("; ")}")
        }
        appendLine("Answer: ${line.text}")
        line.ending?.let { appendLine("Ended: $it") }
        line.timings?.takeIf { it.isNotBlank() }?.let { appendLine("Timings: $it") }
    }.trimEnd()
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AskTrailView(
    chips: List<TrailChip>,
    working: Boolean,
    peopleById: Map<String, PersonSummary>,
    onOpenLookup: (AskLookedUp) -> Unit,
    debug: Boolean = false,
) {
    if (chips.isEmpty()) return
    var unfolded by remember(chips.size) { mutableStateOf(false) }
    val (shown, more) = remember(chips, unfolded) { AskTrail.folded(chips, unfolded) }

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(
            text = AskTrail.label(working),
            style = Look.small.copy(color = Palette.Ink2),
        )
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            shown.forEach { chip ->
                AskChipView(
                    chip = chip,
                    peopleById = peopleById,
                    onOpenLookup = onOpenLookup,
                    debug = debug,
                )
            }
            if (more > 0) {
                Surface(
                    onClick = { unfolded = true },
                    shape = RoundedCornerShape(50),
                    color = Palette.Cream,
                    border = BorderStroke(1.dp, Palette.Line),
                ) {
                    Text(
                        text = "+$more",
                        style = Look.onest(13.sp, FontWeight.SemiBold, Palette.Ink),
                        modifier = Modifier.padding(horizontal = 11.dp, vertical = 7.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun AskChipView(
    chip: TrailChip,
    peopleById: Map<String, PersonSummary>,
    onOpenLookup: (AskLookedUp) -> Unit,
    debug: Boolean,
) {
    val reduceMotion = org.homefellow.app.design.rememberReduceMotion()
    val breathingAlpha = if (chip.state == TrailChip.State.Running && !reduceMotion) {
        val transition = rememberInfiniteTransition(label = "ask-chip-breathe")
        val alpha by transition.animateFloat(
            initialValue = 0.16f,
            targetValue = 0.65f,
            animationSpec = infiniteRepeatable(
                animation = tween(durationMillis = 950),
                repeatMode = RepeatMode.Reverse,
            ),
            label = "ask-chip-alpha",
        )
        alpha
    } else {
        1f
    }

    val shape = RoundedCornerShape(if (debug) 16.dp else 18.dp)
    val lineColor = Palette.Line
    val inkColor = Palette.Ink
    val borderMod = when (chip.state) {
        TrailChip.State.Nothing -> Modifier.drawBehind {
            val stroke = Stroke(
                width = 1.dp.toPx(),
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f), 0f),
            )
            val radius = (if (debug) 16.dp else 18.dp).toPx()
            drawRoundRect(
                color = lineColor,
                cornerRadius = CornerRadius(radius, radius),
                style = stroke,
            )
        }
        TrailChip.State.Running -> Modifier.drawBehind {
            val stroke = Stroke(width = 1.dp.toPx())
            val radius = (if (debug) 16.dp else 18.dp).toPx()
            drawRoundRect(
                color = inkColor.copy(alpha = breathingAlpha),
                cornerRadius = CornerRadius(radius, radius),
                style = stroke,
            )
        }
        TrailChip.State.Found -> Modifier.drawBehind {
            val stroke = Stroke(width = 1.dp.toPx())
            val radius = (if (debug) 16.dp else 18.dp).toPx()
            drawRoundRect(
                color = lineColor,
                cornerRadius = CornerRadius(radius, radius),
                style = stroke,
            )
        }
    }

    val bgColor = when (chip.state) {
        TrailChip.State.Found -> Palette.Sheet
        TrailChip.State.Running -> Palette.Sheet
        TrailChip.State.Nothing -> Palette.Cream
    }

    Row(
        modifier = Modifier
            .clip(shape)
            .background(bgColor, shape)
            .then(borderMod)
            .then(
                if (chip.opens) Modifier.clickable { onOpenLookup(chip.lookup) } else Modifier,
            )
            .defaultMinSize(minHeight = 34.dp)
            .padding(start = 5.dp, end = 12.dp, top = if (debug) 6.dp else 5.dp, bottom = if (debug) 6.dp else 5.dp),
        verticalAlignment = if (debug) Alignment.Top else Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        ChipGlyph(glyph = chip.glyph, state = chip.state, peopleById = peopleById)
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                text = chip.words,
                style = Look.onest(
                    size = 13.sp,
                    weight = if (chip.state == TrailChip.State.Found) FontWeight.Medium else FontWeight.Normal,
                    color = when (chip.state) {
                        TrailChip.State.Found -> Palette.Ink
                        TrailChip.State.Running -> Palette.Ink2
                        TrailChip.State.Nothing -> Palette.Ink3
                    },
                ),
                maxLines = if (debug) 4 else 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (debug) {
                AskTrail.debugLines(chip.lookup).forEach { dbg ->
                    Text(
                        text = dbg,
                        style = Look.onest(11.sp, FontWeight.Normal, Palette.Ink3)
                            .copy(fontFamily = FontFamily.Monospace),
                    )
                }
            }
        }
    }
}

@Composable
private fun ChipGlyph(
    glyph: TrailChip.Glyph,
    state: TrailChip.State,
    peopleById: Map<String, PersonSummary>,
) {
    when (glyph) {
        is TrailChip.Glyph.Face -> {
            val person = peopleById[glyph.id]
            PersonAvatar(
                id = glyph.id,
                name = person?.name ?: glyph.name.ifBlank { "?" },
                picture = person?.picture,
                colour = person?.colour,
                size = 24.dp,
            )
        }
        else -> {
            val icon: ImageVector = when (glyph) {
                TrailChip.Glyph.Days -> Icons.Outlined.CalendarToday
                TrailChip.Glyph.Todos -> Icons.Outlined.Checklist
                TrailChip.Glyph.LastDone -> Icons.Outlined.Restore
                TrailChip.Glyph.Search -> Icons.Outlined.Search
                TrailChip.Glyph.History -> Icons.Outlined.History
                TrailChip.Glyph.Page, is TrailChip.Glyph.Face -> Icons.Outlined.Description
            }
            Box(
                modifier = Modifier
                    .size(24.dp)
                    .clip(CircleShape)
                    .background(if (state == TrailChip.State.Nothing) Palette.Cream else Palette.Ink.copy(alpha = 0.08f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = if (state == TrailChip.State.Nothing) Palette.Ink3 else Palette.Ink2,
                    modifier = Modifier.size(14.dp),
                )
            }
        }
    }
}
