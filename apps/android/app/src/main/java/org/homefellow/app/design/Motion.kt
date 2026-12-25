package org.homefellow.app.design

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.EaseInOut
import androidx.compose.animation.core.EaseOut
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.TweenSpec
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

// docs/app.md, "Motion": the words never move; pictures and the things Homefellow does move, each because of
// something the person did. Android also scales Compose animations, including fades, to zero when Remove
// animations is active. Explicit holds for reading a completed row are independent of animation duration.

/** The design's moments, with their timings (milliseconds) and curves. */
object Motion {
    /** The curve most moments use: `(.3,.7,.2,1)`. */
    val settleEasing: Easing = CubicBezierEasing(0.3f, 0.7f, 0.2f, 1f)

    /** A moment on the settle curve. */
    fun <T> settle(millis: Int, delayMillis: Int = 0): TweenSpec<T> = tween(millis, delayMillis, settleEasing)

    /** The hour turns while the app is open: the new painting dissolves over the old (1.2 s). */
    const val HOUR_TURNS = 1_200
    fun <T> hourTurns(): TweenSpec<T> = tween(HOUR_TURNS, easing = EaseInOut)
    /** The day's words swapped as the hour turns: out 0.25 s, then in 0.4 s after 0.55 s. */
    fun <T> hourWordsOut(): TweenSpec<T> = tween(250, easing = EaseInOut)
    fun <T> hourWordsIn(): TweenSpec<T> = tween(400, delayMillis = 550, easing = EaseInOut)

    /** A name is typed in setup: its letter fills its circle. */
    fun <T> letterFills(): TweenSpec<T> = settle(250)
    /** Someone joins setup's page: the row makes room and their circle slides in, then their line fades in. */
    fun <T> joinsRoom(): TweenSpec<T> = settle(480)
    fun <T> joinsLine(): TweenSpec<T> = settle(350, delayMillis = 480)

    /** A face is chosen: it paints into the circle. */
    val faceEasing: Easing = CubicBezierEasing(0.2f, 0.7f, 0.3f, 1f)
    fun <T> facePaints(): TweenSpec<T> = tween(520, easing = faceEasing)
    /** Then a ring of light grows from it and fades: 1.25 s, peak at 18%, scale 0.12 to 1.3. */
    const val RING = 1_250

    /** Setup begins, turns to the week and ends: the page moves on `(.42,0,.6,1)` over 0.82 s. */
    val pageEasing: Easing = CubicBezierEasing(0.42f, 0f, 0.6f, 1f)
    fun <T> pageTurns(): TweenSpec<T> = tween(820, easing = pageEasing)
    /** The week fills in: each day's events appear, 0.5 s a day, 0.18 s apart. */
    fun <T> weekFills(day: Int): TweenSpec<T> = settle(500, delayMillis = day * 180)

    /** Done: the line strikes through (0.45 s), the row holds (0.9 s), then the list closes over it (0.55 s). */
    const val DONE_STRIKE = 450
    const val DONE_HOLD = 900
    const val DONE_CLOSE = 550
    fun <T> doneStrike(): TweenSpec<T> = settle(DONE_STRIKE)
    fun <T> doneClose(): TweenSpec<T> = settle(DONE_CLOSE)

    /** Something is added: its title's ground flashes sun pale and fades, 1.7 s, held for the first quarter. */
    const val ADDED_FLASH = 1_700

    /** A row arrives or leaves: the list makes room (0.5 s), then the row fades in after 0.1 s. */
    const val ROW = 500
    fun <T> rowRoom(): TweenSpec<T> = settle(ROW)
    fun <T> rowFades(): TweenSpec<T> = settle(ROW, delayMillis = 100)

    /** Home's question is answered: the answer fills with sun (0.2 s), then the card lifts up and away (0.6 s). */
    val answerEasing: Easing = CubicBezierEasing(0.45f, 0f, 0.7f, 0.6f)
    const val ANSWER_FILLS = 200
    /** A typed or chosen provider instead shows what was filed, held for 0.6 s. */
    const val FILED_HOLD = 600
    fun <T> answerFills(): TweenSpec<T> = tween(ANSWER_FILLS, easing = answerEasing)
    fun <T> questionLifts(): TweenSpec<T> = tween(600, easing = answerEasing)

    /** Nothing needs you: one window breathes once, its glow from 0.18 to 0.40, resting at 0.30, over 2.8 s. */
    fun <T> windowBreathes(): TweenSpec<T> = tween(1_400, easing = EaseInOut)

    /** What every moment becomes with Reduce Motion: a 0.2 s fade to its end state. */
    const val REDUCED = 200
    fun <T> reduced(): TweenSpec<T> = tween(REDUCED, easing = EaseInOut)

    /** [spec], or the reduced fade when Reduce Motion is on. */
    fun <T> or(spec: FiniteAnimationSpec<T>, reduce: Boolean): FiniteAnimationSpec<T> = if (reduce) reduced() else spec
}

/**
 * Something just added: this flashes sun pale behind it and fades (1.7 s, held for the first quarter, ease out).
 * Plays each time [trigger] changes to something that isn't null; never on first showing with a null trigger.
 * Android's Remove animations skips the highlight, including its hold.
 */
fun Modifier.addedFlash(trigger: Any?, shape: Shape = RoundedCornerShape(4.dp)): Modifier = composed {
    val reduce = rememberReduceMotion()
    val lit = remember { Animatable(0f) }
    LaunchedEffect(trigger) {
        if (reduce || trigger == null || trigger == false) {
            lit.snapTo(0f)
            return@LaunchedEffect
        }
        lit.snapTo(1f)
        delay(Motion.ADDED_FLASH / 4L)
        lit.animateTo(0f, tween(Motion.ADDED_FLASH * 3 / 4, easing = EaseOut))
    }
    if (!reduce && lit.value > 0f) background(Palette.SunPale.copy(alpha = lit.value), shape) else this
}

/** A done row's strike reaches 1 in 0.45 s, or immediately with Remove animations. */
@Composable
fun rememberDoneStrike(done: Boolean): State<Float> {
    val reduce = rememberReduceMotion()
    val strike = remember { Animatable(if (done) 1f else 0f) }
    LaunchedEffect(done, reduce) {
        val target = if (done) 1f else 0f
        if (reduce) strike.snapTo(target)
        else if (strike.value != target) strike.animateTo(target, Motion.doneStrike())
    }
    return strike.asState()
}

/** A done row dims to half as its strike goes. */
fun doneAlpha(strike: Float): Float = 1f - 0.5f * strike

/**
 * Draws the strike through a title, line by line, as far as [progress] (0 to 1) has gone. With Reduce Motion the
 * whole line fades in instead of drawing across. Pass the title's own layout from `onTextLayout`.
 */
fun Modifier.strikeThrough(progress: Float, layout: TextLayoutResult?, color: Color, reduce: Boolean = false): Modifier =
    if (progress <= 0f || layout == null) {
        this
    } else {
        drawWithContent {
            drawContent()
            val lines = layout.lineCount
            val widths = (0 until lines).map { layout.getLineRight(it) - layout.getLineLeft(it) }
            val total = widths.sum().takeIf { it > 0f } ?: return@drawWithContent
            var left = if (reduce) total else total * progress
            val stroke = 1.5.dp.toPx()
            for (i in 0 until lines) {
                if (left <= 0f) break
                val w = minOf(widths[i], left)
                val y = (layout.getLineTop(i) + layout.getLineBottom(i)) / 2f + stroke
                val x = layout.getLineLeft(i)
                drawLine(color.copy(alpha = if (reduce) progress else 1f), Offset(x, y), Offset(x + w, y), strokeWidth = stroke)
                left -= w
            }
        }
    }

/**
 * A done row's place in a list that closes over it: true while it is struck and held (0.45 s + 0.9 s), then false,
 * so the list can close (0.55 s) with [Motion.doneClose]. Lists that keep a done row struck (Today) don't use it.
 */
@Composable
fun rememberDoneHeld(done: Boolean): Boolean {
    var held by remember { mutableStateOf(true) }
    LaunchedEffect(done) {
        if (done) {
            delay((Motion.DONE_STRIKE + Motion.DONE_HOLD).toLong())
            held = false
        } else {
            held = true
        }
    }
    return held
}

/**
 * The iPhone's two haptics (`Haptics.success`, `Haptics.selection`): a light success buzz when something is done or
 * added, a selection tick when a tap chooses.
 */
class Haptics(private val feedback: androidx.compose.ui.hapticfeedback.HapticFeedback) {
    fun success() = feedback.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.Confirm)
    fun selection() = feedback.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.SegmentTick)
}

/** This screen's [Haptics]. */
@androidx.compose.runtime.Composable
fun rememberHaptics(): Haptics {
    val feedback = androidx.compose.ui.platform.LocalHapticFeedback.current
    return androidx.compose.runtime.remember(feedback) { Haptics(feedback) }
}

/**
 * The system's own ways from one place to another (docs/app.md, Motion: pushes are the system's own), as Material
 * draws them: a push is the shared X axis (the new page slides 30 dp in from the side it comes from as it fades in,
 * the old one slides the other way as it fades out), a change of place on a large screen is a fade-through. With
 * Reduce Motion each is a cross-fade at the reduced timing, never movement.
 */
object Transitions {
    private const val SHIFT_DP = 30
    private const val DURATION = 300
    private const val OUT = 90
    private const val IN = 220

    /** A push ([forward]) or its pop: Material's shared X axis. */
    fun sharedAxisX(forward: Boolean, reduce: Boolean, density: androidx.compose.ui.unit.Density): androidx.compose.animation.ContentTransform {
        if (reduce) return crossFade()
        val shift = with(density) { SHIFT_DP.dp.roundToPx() }
        val dir = if (forward) 1 else -1
        // The two overlap (the new one fades in over the old as it goes), so no frame between them is bare paper.
        return androidx.compose.animation.ContentTransform(
            targetContentEnter = androidx.compose.animation.fadeIn(tween(IN, easing = Motion.settleEasing)) +
                androidx.compose.animation.slideInHorizontally(tween(DURATION, easing = Motion.settleEasing)) { shift * dir },
            initialContentExit = androidx.compose.animation.fadeOut(tween(DURATION, easing = Motion.settleEasing)) +
                androidx.compose.animation.slideOutHorizontally(tween(DURATION, easing = Motion.settleEasing)) { -shift * dir },
            sizeTransform = null,
        )
    }

    /** One place changing to another in a pane: Material's fade-through (out 90 ms, then in with a slight grow). */
    fun fadeThrough(reduce: Boolean): androidx.compose.animation.ContentTransform {
        if (reduce) return crossFade()
        return androidx.compose.animation.ContentTransform(
            targetContentEnter = androidx.compose.animation.fadeIn(tween(IN, OUT / 2, Motion.settleEasing)) +
                androidx.compose.animation.scaleIn(tween(DURATION - OUT, OUT, Motion.settleEasing), initialScale = 0.96f),
            initialContentExit = androidx.compose.animation.fadeOut(tween(DURATION - OUT, easing = Motion.settleEasing)),
            sizeTransform = null,
        )
    }

    /** Reduce Motion's designed still: the new state fades in over the old at the reduced timing. */
    fun crossFade(): androidx.compose.animation.ContentTransform = androidx.compose.animation.ContentTransform(
        targetContentEnter = androidx.compose.animation.fadeIn(Motion.reduced()),
        initialContentExit = androidx.compose.animation.fadeOut(Motion.reduced()),
        sizeTransform = null,
    )
}

/**
 * True inside a screen that is leaving (the old side of a push or a pane's change): it gives up the status bar's
 * look at once, so the icons are the incoming screen's from the start, never cream over a light page for a beat.
 */
val LocalLeavingScreen = androidx.compose.runtime.compositionLocalOf { false }

/** Provides [LocalLeavingScreen] for an AnimatedContent's content, from its own enter/exit transition. */
@Composable
fun androidx.compose.animation.AnimatedVisibilityScope.LeavingAware(content: @Composable () -> Unit) {
    val leaving = transition.targetState == androidx.compose.animation.EnterExitState.PostExit
    androidx.compose.runtime.CompositionLocalProvider(LocalLeavingScreen provides leaving) { content() }
}

/** A restored screen already has the current counter. Only subsequent local saves should buzz. */
@Composable
internal fun ConfirmSaved(counter: Int, haptics: Haptics = rememberHaptics()) {
    var last by remember { androidx.compose.runtime.mutableIntStateOf(counter) }
    LaunchedEffect(counter) {
        if (counter > last) haptics.success()
        last = counter
    }
}

/** Give the star a small lift when this child earns one. A filter change never looks like an award. */
fun Modifier.earnedStar(child: String, stars: Int): Modifier = composed {
    val reduce = rememberReduceMotion()
    var previous by remember(child) { androidx.compose.runtime.mutableIntStateOf(stars) }
    val lift = remember(child) { Animatable(0f) }
    LaunchedEffect(child, stars, reduce) {
        val earned = stars > previous
        previous = stars
        lift.snapTo(0f)
        if (earned && !reduce) {
            lift.animateTo(1f, tween(130, easing = EaseOut))
            lift.animateTo(0f, tween(220, easing = EaseInOut))
        }
    }
    graphicsLayer {
        scaleX = 1f + lift.value * 0.18f
        scaleY = scaleX
        rotationZ = -9f * lift.value
    }
}
