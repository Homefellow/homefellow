package org.homefellow.app.ask

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.Space

/**
 * Calm paper-and-ink voice status bar shown above Ask's question box while Voice Mode is active,
 * hands-free `"Hey Homefellow"` listening is armed, or a voice setup message needs attention.
 */
@Composable
internal fun AskVoiceBar(
    voiceState: VoiceSessionState,
    reduceMotion: Boolean,
    onStopListening: () -> Unit,
    onCancelTurn: () -> Unit,
    onOpenVoiceSettings: () -> Unit,
) {
    if (voiceState.phase == VoiceTurnPhase.Idle) return

    ReadableColumn(
        modifier = Modifier.padding(top = Space.xxs, bottom = Space.xxs),
        horizontalPadding = Space.margin,
    ) {
        Surface(
            shape = RoundedCornerShape(18.dp),
            color = if (voiceState.phase == VoiceTurnPhase.ArmedWakeWord) Palette.Cream else Palette.Sheet,
            border = BorderStroke(1.dp, Palette.Line),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                when (voiceState.phase) {
                    VoiceTurnPhase.Listening, VoiceTurnPhase.Speaking -> {
                        VoiceLevelBars(level = voiceState.audioLevel, reduceMotion = reduceMotion)
                    }
                    else -> {
                        Icon(
                            imageVector = Icons.Filled.GraphicEq,
                            contentDescription = null,
                            tint = if (voiceState.phase == VoiceTurnPhase.Error) Palette.Error else Palette.Ink2,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }

                Text(
                    text = voiceState.statusText,
                    style = Look.small.copy(
                        color = if (voiceState.phase == VoiceTurnPhase.Error) Palette.Error else Palette.Ink,
                    ),
                    modifier = Modifier.weight(1f),
                )

                when (voiceState.phase) {
                    VoiceTurnPhase.Listening -> {
                        IconButton(onClick = onStopListening, modifier = Modifier.size(36.dp)) {
                            Icon(Icons.Filled.Check, contentDescription = "Send spoken question", tint = Palette.Ink)
                        }
                        IconButton(onClick = onCancelTurn, modifier = Modifier.size(36.dp)) {
                            Icon(Icons.Filled.Close, contentDescription = "Cancel", tint = Palette.Ink2)
                        }
                    }
                    VoiceTurnPhase.Transcribing, VoiceTurnPhase.Thinking, VoiceTurnPhase.Speaking -> {
                        IconButton(onClick = onCancelTurn, modifier = Modifier.size(36.dp)) {
                            Icon(Icons.Filled.Stop, contentDescription = "Stop voice", tint = Palette.Ink)
                        }
                    }
                    VoiceTurnPhase.ArmedWakeWord -> {
                        IconButton(onClick = onCancelTurn, modifier = Modifier.size(32.dp)) {
                            Icon(Icons.Filled.Close, contentDescription = "Pause hands-free listening", tint = Palette.Ink3)
                        }
                    }
                    VoiceTurnPhase.Error -> {
                        TextButton(onClick = onOpenVoiceSettings) {
                            Text("Voice settings", style = Look.small.copy(color = Palette.Ink))
                        }
                        IconButton(onClick = onCancelTurn, modifier = Modifier.size(32.dp)) {
                            Icon(Icons.Filled.Close, contentDescription = "Dismiss", tint = Palette.Ink3)
                        }
                    }
                    VoiceTurnPhase.Idle -> Unit
                }
            }
        }
    }
}

@Composable
private fun VoiceLevelBars(level: Float, reduceMotion: Boolean) {
    val weights = listOf(0.55f, 1.0f, 0.78f, 0.48f)
    Row(
        horizontalArrangement = Arrangement.spacedBy(3.dp),
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.height(22.dp),
    ) {
        weights.forEach { w ->
            val target = if (reduceMotion) 8.dp else (4f + 16f * level.coerceIn(0f, 1f) * w).dp
            val h by animateDpAsState(targetValue = target, animationSpec = tween(100), label = "voiceBar")
            Box(
                modifier = Modifier
                    .width(3.dp)
                    .height(h)
                    .clip(RoundedCornerShape(2.dp))
                    .background(Palette.Ink),
            )
        }
    }
}
