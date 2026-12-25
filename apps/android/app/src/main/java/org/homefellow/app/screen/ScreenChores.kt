package org.homefellow.app.screen

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.CardGiftcard
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.foundation.horizontalScroll
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

// Chores: each child in their own column, eldest first, with their stars, their goal filling with stars, and today's
// chores as tiles. The family's goal, if there is one, runs across the top. No ranking and no streaks.

@Composable
fun ChoresView(model: ScreenModel) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = m.p(22f), end = m.p(22f), top = m.p(22f))) {
        s.family?.let { FamilyGoal(model, it) }
        if (s.children.isEmpty()) Text("No chores yet. A grown-up sets them on a phone.", style = onest(28f, FontWeight.Medium, Ink.ink2()))
        val fits = if (m.portrait) 2 else 3
        if (s.children.size > fits) {
            // More children than fit side by side: the columns run on sideways, each its own width (the iPad's).
            Row(
                Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(top = m.p(if (m.short) 18f else 30f)),
                horizontalArrangement = Arrangement.spacedBy(m.p(if (m.portrait) 26f else 36f)),
            ) {
                s.children.forEach { c -> Column(Modifier.width(m.p(if (m.portrait) 400f else 380f))) { ChildColumn(model, c) } }
            }
        } else if (s.children.isNotEmpty()) {
            Row(Modifier.fillMaxWidth().padding(top = m.p(if (m.short) 18f else 30f)), horizontalArrangement = Arrangement.spacedBy(m.p(if (m.short) 44f else 70f))) {
                s.children.forEach { c -> Column(Modifier.weight(1f)) { ChildColumn(model, c) } }
            }
        }
    }
}

/**
 * Crisp gold star icons when [of] <= 20; switches to a rounded capsule progress bar with a
 * `"$have of $of stars"` caption when [of] > 20 so large goals never wrap into multiple rows.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ProgressStars(
    have: Int,
    of: Int,
    side: Dp,
    modifier: Modifier = Modifier,
    captionAlign: TextAlign = TextAlign.Start,
) {
    val m = LocalMetrics.current
    val dark = LocalDark.current
    if (of <= 20) {
        FlowRow(
            modifier = modifier.clearAndSetSemantics { contentDescription = "${minOf(have, of)} of $of stars" },
            horizontalArrangement = Arrangement.spacedBy(side * 0.18f),
            verticalArrangement = Arrangement.spacedBy(side * 0.14f),
        ) {
            repeat(maxOf(0, of)) { StarIcon(side, it < have) }
        }
    } else {
        val clamped = have.coerceIn(0, of)
        val fraction by animateFloatAsState(
            targetValue = (clamped.toFloat() / maxOf(of, 1).toFloat()).coerceIn(0f, 1f),
            animationSpec = tween(durationMillis = 450, easing = FastOutSlowInEasing),
            label = "goalProgress",
        )
        val shape = RoundedCornerShape(50)
        val track = if (dark) Ink.hairline() else Ink.cream
        Column(modifier.fillMaxWidth().clearAndSetSemantics { contentDescription = "${minOf(have, of)} of $of stars" }) {
            Box(
                Modifier.fillMaxWidth()
                    .height(m.p(if (m.short) 16f else 18f))
                    .clip(shape)
                    .background(track)
                    .border(1.dp, Ink.hairline(), shape),
            ) {
                if (fraction > 0f) {
                    Box(
                        Modifier.fillMaxWidth(fraction)
                            .fillMaxHeight()
                            .clip(shape)
                            .background(Ink.sun)
                            .border(1.dp, Ink.gold().copy(alpha = 0.45f), shape),
                    )
                }
            }
            // No caption under the bar: the line beside it says the count (the iPad's ProgressStars).
        }
    }
}

@Composable
private fun FamilyGoal(model: ScreenModel, g: ScreenGoal) {
    val m = LocalMetrics.current
    Row(
        Modifier.fillMaxWidth()
            .background(Ink.paper(), RoundedCornerShape(m.p(if (m.short) 26f else 32f)))
            .padding(horizontal = m.p(28f), vertical = m.p(if (m.short) 14f else 20f)),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // The reward's own picture, as chosen for it.
        Box(Modifier.size(m.p(if (m.short) 60f else 72f)).background(Ink.sunPale(), CircleShape), contentAlignment = Alignment.Center) {
            Icon(org.homefellow.app.family.ChoreIcons.rewardVector(g.icon), null, Modifier.size(m.p(if (m.short) 32f else 38f)), tint = Ink.ink())
        }
        Spacer(Modifier.width(m.p(20f)))
        Column(Modifier.weight(1f)) {
            Text(g.title, style = onest(if (m.short) 28f else 32f, FontWeight.SemiBold))
            Text(
                "Everyone's stars: ${minOf(g.have, g.stars)} of ${g.stars}",
                style = onest(if (m.short) 20f else 22f, FontWeight.Medium, Ink.ink2()),
            )
        }
        Spacer(Modifier.width(m.p(16f)))
        if (g.reached) {
            // A plain button, as on the iPad: the sun is the screen's one main button elsewhere.
            ScreenButton("Mark given", { model.give(g) })
        } else {
            Box(Modifier.weight(1f)) {
                ProgressStars(g.have, g.stars, m.p(24f), captionAlign = TextAlign.End)
            }
        }
    }
}

@Composable
private fun ChildColumn(model: ScreenModel, c: ScreenChild) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    val dark = LocalDark.current
    val haptics = LocalHapticFeedback.current
    val person = s.person(c.id)
    val colour = person?.colour?.colour(dark) ?: Ink.ink()
    val shownStars = c.goal?.have ?: c.stars
    val reduceMotion = org.homefellow.app.design.rememberReduceMotion()
    var prevStars by remember(c.id) { mutableStateOf(shownStars) }
    val starPop = remember(c.id) { Animatable(1f) }
    LaunchedEffect(shownStars, reduceMotion) {
        if (shownStars > prevStars && !reduceMotion) {
            starPop.snapTo(1f)
            starPop.animateTo(1.28f, tween(150, easing = FastOutSlowInEasing))
            starPop.animateTo(1f, tween(240, easing = FastOutSlowInEasing))
        }
        prevStars = shownStars
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Face(person, m.p(if (m.short) 76f else 96f), ringed = true)
        Spacer(Modifier.width(m.p(18f)))
        OneLine(c.name, onest(if (m.short) 36f else 44f, FontWeight.SemiBold), Modifier.weight(1f))
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.scale(starPop.value).clearAndSetSemantics { contentDescription = ScreenWords.stars(shownStars) },
        ) {
            StarIcon(m.p(if (m.short) 44f else 54f))
            Spacer(Modifier.width(m.p(8f)))
            Text("$shownStars", style = onest(if (m.short) 40f else 48f, FontWeight.Bold))
        }
    }
    Box(Modifier.padding(vertical = m.p(if (m.short) 10f else 16f)).fillMaxWidth().height(2.dp).background(Ink.hairline()))
    c.goal?.let { g ->
        Column(
            Modifier.fillMaxWidth()
                .then(
                    if (g.reached) Modifier.background(Ink.sunPale(), RoundedCornerShape(m.p(20f))).padding(m.p(16f))
                    else Modifier,
                ),
        ) {
            Row(verticalAlignment = Alignment.Bottom) {
                Text(g.title, style = onest(if (m.short) 23f else 26f, FontWeight.SemiBold), modifier = Modifier.weight(1f))
                if (g.reached) Text("Reached", style = onest(if (m.short) 21f else 24f, FontWeight.Medium, Ink.ink2()))
                else Text("${maxOf(0, g.stars - g.have)} more", style = onest(if (m.short) 21f else 24f, FontWeight.Medium, Ink.ink2()))
            }
            Spacer(Modifier.height(m.p(if (m.short) 10f else 12f)))
            // Keep filled stars (or progress bar for large goals) visible even after the goal is reached.
            ProgressStars(g.have, g.stars, m.p(if (m.short) 24f else 28f))
            if (g.reached) {
                Spacer(Modifier.height(m.p(12f)))
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                    Text("A grown-up marks it given.", style = onest(20f, FontWeight.Medium, Ink.ink2()), modifier = Modifier.weight(1f))
                    Spacer(Modifier.width(m.p(12f)))
                    ScreenButton("Mark given", { model.give(g) })
                }
            }
        }
        Box(Modifier.padding(vertical = m.p(if (m.short) 10f else 16f)).fillMaxWidth().height(2.dp).background(Ink.hairline()))
    }
    val childChores = s.chores.filter { it.child == c.id }
    childChores.forEach { t ->
        val done = t.doneAt != null || t.key in model.tickingKeys
        Row(
            Modifier.fillMaxWidth().padding(vertical = m.p(if (m.short) 6f else 8f))
                .background(colour.copy(alpha = if (done) 0.16f else 0.07f), RoundedCornerShape(m.p(26f)))
                .then(if (!done) Modifier.border(2.dp, colour.copy(alpha = 0.22f), RoundedCornerShape(m.p(26f))) else Modifier)
                .tap { model.tapChore(t) }
                .clearAndSetSemantics {
                    contentDescription = "${t.title}, ${ScreenWords.stars(t.stars)}"
                    stateDescription = if (done) "Done" else "Not done"
                }
                .padding(horizontal = m.p(16f), vertical = m.p(if (m.short) 11f else 18f)),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(m.p(if (m.short) 60f else 74f)).background(if (done) colour else colour.copy(alpha = 0.14f), CircleShape), contentAlignment = Alignment.Center) {
                Icon(Symbols.chore(t.icon), null, Modifier.size(m.p(if (m.short) 34f else 42f)), tint = if (done) Ink.sheet() else colour)
            }
            Spacer(Modifier.width(m.p(16f)))
            Column(Modifier.weight(1f)) {
                Text(t.title, style = onest(if (m.short) 25f else 30f, FontWeight.SemiBold))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    repeat(t.stars) { StarIcon(m.p(if (m.short) 22f else 26f)) }
                    t.doneAt?.let { instant ->
                        val local = instant.atZone(s.zone)
                        Spacer(Modifier.width(m.p(10f)))
                        Text("Done at ${ScreenWords.clock(local.hour, local.minute)}", style = onest(19f, FontWeight.Medium, Ink.ink2()))
                    }
                }
            }
            Box(contentAlignment = Alignment.Center) {
                RoundCheck(done, m.p(if (m.short) 54f else 64f), colour)
                StarBurst(trigger = done)
            }
        }
    }
    if (childChores.isEmpty()) Text("No chores today.", style = onest(26f, FontWeight.Medium, Ink.ink2()))
}

/** A small burst of eight golden stars from a check as it's ticked, fading out in 0.8 s. */
@Composable
private fun StarBurst(trigger: Boolean) {
    val reduceMotion = org.homefellow.app.design.rememberReduceMotion()
    var previous by remember { mutableStateOf(trigger) }
    var bursting by remember { mutableStateOf(false) }
    val progress = remember { Animatable(0f) }

    LaunchedEffect(trigger, reduceMotion) {
        if (trigger && !previous && !reduceMotion) {
            bursting = true
            progress.snapTo(0f)
            progress.animateTo(1f, tween(durationMillis = 800, easing = FastOutSlowInEasing))
            bursting = false
        }
        previous = trigger
    }

    if (bursting) {
        val p = progress.value
        Box(contentAlignment = Alignment.Center) {
            for (i in 0 until 8) {
                val angle = (i.toDouble() / 8.0) * 2.0 * PI + 0.3
                val radius = if (i % 2 == 0) 52f else 74f
                val dx = (cos(angle) * radius * p).dp
                val dy = (sin(angle) * radius * p).dp
                Icon(
                    Icons.Filled.Star,
                    contentDescription = null,
                    tint = Ink.gold(),
                    modifier = Modifier
                        .offset(x = dx, y = dy)
                        .size(18.dp)
                        .scale(0.45f + 0.55f * p)
                        .alpha((1f - p).coerceIn(0f, 1f)),
                )
            }
        }
    }
}
