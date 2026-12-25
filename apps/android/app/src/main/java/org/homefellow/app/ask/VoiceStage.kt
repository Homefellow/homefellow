package org.homefellow.app.ask

import androidx.activity.compose.BackHandler
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Keyboard
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.setup.SetupWords
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

internal fun askGreeting(household: String): String =
    if (household.isBlank()) "Ask about your home" else "Ask about " + SetupWords.midSentence(household.trim())

/** A short, readable window on the answer. The complete answer stays in the conversation. */
internal fun voiceCaption(answer: String, limit: Int = 260): String {
    val text = answer.lineSequence().map { row ->
        row.trim().removePrefix("### ").removePrefix("## ").removePrefix("# ")
            .removePrefix("* ").removePrefix("- ").removePrefix("• ")
            .replace("**", "").replace("__", "").replace("`", "")
    }.filter { it.isNotBlank() }.joinToString(" ") { if (it.last() in ".!?:;,…") it else "$it." }
    if (text.length <= limit) return text
    val tail = text.takeLast(limit)
    val sentence = tail.indexOf(". ")
    return if (sentence in 0..(limit / 2 - 2)) tail.substring(sentence + 2)
    else "… " + tail.substringAfter(' ').trimStart { it.isLowSurrogate() }
}

@Composable
internal fun VoiceStage(
    voice: VoiceSessionState, household: String, answer: String, chips: List<TrailChip>,
    reduceMotion: Boolean, onSend: () -> Unit, onStop: () -> Unit, onChat: () -> Unit,
) {
    BackHandler(onBack = onChat)
    val dark = Palette.isDark
    val paper = if (dark) listOf(Palette.Cream, Palette.Sheet, Palette.Night) else listOf(Palette.Sheet, Palette.Cream)
    Column(
        Modifier.fillMaxSize().background(Brush.verticalGradient(paper))
            // Give empty space a hit target too, so taps never activate the chat behind the stage.
            .pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } }
            .statusBarsPadding().navigationBarsPadding(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        TextButton(
            onClick = onChat,
            modifier = Modifier.align(Alignment.Start).padding(start = 16.dp, top = 8.dp)
                .background(Palette.White, CircleShape).heightIn(min = 48.dp),
        ) {
            Icon(Icons.Outlined.Keyboard, null, tint = Palette.Ink)
            Text("  Back to chat", style = Look.heading, color = Palette.Ink)
        }
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
            val side = minOf(maxWidth * .85f, maxHeight * .64f).coerceIn(150.dp, 460.dp)
            Column(
                Modifier.widthIn(max = 600.dp).fillMaxWidth().verticalScroll(rememberScrollState()),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                VoiceOrb(voice, reduceMotion, Modifier.size(side))
                Column(
                    Modifier.offset(y = -side * .085f).heightIn(min = 130.dp).padding(horizontal = 20.dp)
                        .semantics { liveRegion = LiveRegionMode.Polite },
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    val heard = voice.lastTranscript
                    when (voice.phase) {
                        VoiceTurnPhase.Listening -> {
                            Text(askGreeting(household), style = Look.title, color = Palette.Ink, textAlign = TextAlign.Center)
                            Text("Listening…", style = Look.body, color = Palette.Ink2)
                        }
                        VoiceTurnPhase.Transcribing -> Text("Understanding…", style = Look.title, color = Palette.Ink)
                        VoiceTurnPhase.Thinking -> {
                            if (heard.isNotBlank()) Text("“$heard”", style = Look.title, color = Palette.Ink, textAlign = TextAlign.Center)
                            Text(if (chips.isEmpty()) "Thinking…" else "Looking", style = Look.body, color = Palette.Ink2)
                            chips.takeLast(3).forEach {
                                Text(it.words, Modifier.background(Palette.White, CircleShape).padding(horizontal = 14.dp, vertical = 8.dp),
                                    style = Look.heading, color = Palette.Ink)
                            }
                        }
                        VoiceTurnPhase.Speaking -> {
                            if (heard.isNotBlank()) Text("“$heard”", style = Look.body, color = Palette.Ink2, textAlign = TextAlign.Center)
                            Text(remember(answer) { voiceCaption(answer) }, style = Look.item, color = Palette.Ink, textAlign = TextAlign.Center)
                            Text("Speak anytime to interrupt", style = Look.body, color = Palette.Ink2, textAlign = TextAlign.Center)
                        }
                        else -> Unit
                    }
                }
            }
        }
        Row(Modifier.padding(16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (voice.phase == VoiceTurnPhase.Listening) {
                VoiceButton("Cancel", Palette.White, Palette.Ink, onStop)
                VoiceButton("Send", Palette.Sun, Palette.Navy, onSend)
            } else VoiceButton("Stop", Palette.Ink, Palette.Sheet, onStop)
        }
    }
}

@Composable
private fun VoiceButton(word: String, fill: Color, ink: Color, action: () -> Unit) {
    TextButton(onClick = action, modifier = Modifier.heightIn(min = 52.dp).background(fill, CircleShape)) {
        Text(word, style = Look.heading, color = ink, modifier = Modifier.padding(horizontal = 16.dp))
    }
}

/** The Mac orb's four phases. Only the canvas reads the frame clock. */
@Composable
private fun VoiceOrb(voice: VoiceSessionState, reduced: Boolean, modifier: Modifier) {
    val time = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(reduced) {
        if (!reduced) {
            val start = withFrameNanos { it }
            while (true) withFrameNanos { time.floatValue = (it - start) / 1_000_000_000f }
        }
    }
    val envelope = animateFloatAsState(voice.audioLevel.coerceIn(0f, 1f), spring(.85f, 180f), label = "Microphone")
    val dark = Palette.isDark
    val sun = Palette.Sun
    val cream = Palette.SkyCream
    val amber = Color(0xFFF48A3E)
    val indigo = if (dark) Color(0xFF7783B4) else Palette.Night
    val accent = if (dark) sun else Palette.Gold
    Crossfade(voice.phase, modifier, animationSpec = tween(if (reduced) 0 else 480), label = "Voice phase") { phase ->
        Canvas(Modifier.fillMaxSize()) {
            val t = if (reduced) 0f else time.floatValue
            val voiceLevel = envelope.value
            val rhythm = (.5 + .27 * sin(2 * PI * 1.9 * t) + .17 * sin(2 * PI * 3.3 * t + 1.1) +
                .12 * sin(2 * PI * .7 * t + .4)).toFloat().coerceIn(0f, 1f)
            val strength = when (phase) {
                VoiceTurnPhase.Listening -> voiceLevel
                VoiceTurnPhase.Speaking -> rhythm
                VoiceTurnPhase.Thinking -> .5f + .45f * sin(t * 1.5f)
                else -> .15f
            }
            val scale = when (phase) {
                VoiceTurnPhase.Listening -> .96f + if (reduced) 0f else .13f * strength
                VoiceTurnPhase.Transcribing -> .80f + .012f * sin(t * 2.2f)
                VoiceTurnPhase.Thinking -> .87f + .028f * sin(t * 1.5f)
                else -> .93f + .10f * strength
            }
            val r = size.minDimension * .21f * scale
            val glow = size.minDimension * .50f
            drawCircle(Brush.radialGradient(listOf(sun.copy(alpha = .36f + .4f * strength), amber.copy(alpha = .12f),
                sun.copy(alpha = 0f)), center, glow), glow)
            when (phase) {
                VoiceTurnPhase.Thinking -> orbit(t, r, false, accent, sun)
                VoiceTurnPhase.Transcribing -> rotate(t * 68f) {
                    drawCircle(Brush.sweepGradient(listOf(amber, sun, amber.copy(alpha = .1f), indigo, amber)),
                        r * 1.28f, style = Stroke(r * .04f))
                }
                else -> repeat(3) { i ->
                    val fraction = (i / 3f + .24f * t) % 1f
                    val ring = r * (1.08f + .78f * fraction)
                    drawCircle(accent.copy(alpha = (.20f + strength * .42f) * (1 - fraction)), ring, style = Stroke(1.dp.toPx()))
                    if (phase == VoiceTurnPhase.Listening) {
                        drawArc(accent.copy(alpha = .65f), 120f * i + 22f * t, 15f + 77f * (if (reduced) .1f else strength),
                            false, topLeft = center - Offset(r * 1.21f, r * 1.21f),
                            size = androidx.compose.ui.geometry.Size(r * 2.42f, r * 2.42f), style = Stroke(1.5.dp.toPx()))
                    }
                }
            }
            val body = Path()
            val wobble = .012f + .035f * (if (reduced) 0f else strength)
            for (i in 0..100) {
                val a = (i * PI / 50).toFloat()
                val rad = r * (1 + wobble * (sin(3 * a + t * 1.7f) + .6f * cos(5 * a - t * 2.1f)))
                val pt = center + Offset(rad * cos(a), rad * sin(a))
                if (i == 0) body.moveTo(pt.x, pt.y) else body.lineTo(pt.x, pt.y)
            }
            body.close()
            drawPath(body, Brush.radialGradient(listOf(cream, lerp(sun, cream, .5f), sun, lerp(sun, amber, .62f)),
                center - Offset(.23f * r, .34f * r), 1.5f * r))
            drawPath(body, cream.copy(alpha = .45f), style = Stroke(1.dp.toPx()))
            if (phase == VoiceTurnPhase.Thinking) orbit(t, r, true, accent, cream)
        }
    }
}

private fun DrawScope.orbit(time: Float, r: Float, front: Boolean, ink: Color, light: Color) {
    repeat(3) { n ->
        rotate(n * 60f + 16f * sin(.42f * time)) {
            val half = r * 1.53f
            val rise = r * .57f
            drawArc(ink.copy(alpha = if (front) .54f else .24f), if (front) 0f else 180f, 180f, false,
                center - Offset(half, rise), androidx.compose.ui.geometry.Size(2 * half, 2 * rise), style = Stroke(1.dp.toPx()))
            val angle = time * (1f + n * .17f) + 2.1f * n
            if ((sin(angle) > 0f) == front) {
                val p = center + Offset(half * cos(angle), rise * sin(angle))
                drawCircle(Brush.radialGradient(listOf(light, ink.copy(alpha = 0f)), p, .20f * r), .20f * r, p)
                drawCircle(light, .042f * r, p)
            }
        }
    }
}
