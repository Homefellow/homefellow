package org.homefellow.app.screen

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.homefellow.app.ask.AndroidSystemTts
import org.homefellow.app.ask.AndroidVoiceAudioIO
import org.homefellow.app.ask.AskModelDownloader
import org.homefellow.app.ask.AskRequests
import org.homefellow.app.ask.AskStepProgress
import org.homefellow.app.ask.AskTurn
import org.homefellow.app.ask.RustVoiceAudioRuntime
import org.homefellow.app.ask.VoicePackDownloader
import org.homefellow.app.ask.VoiceRequests
import org.homefellow.app.ask.VoiceSessionController
import org.homefellow.app.ask.VoiceTurnPhase
import org.homefellow.app.ask.configureDevice
import org.homefellow.app.design.Palette

/**
 * Hands-free `"Hey Homefellow"` and tap-to-talk Voice Assistant overlay for the Family Screen
 * (kitchen tablets, wall displays, and digital picture frames).
 *
 * - Runs completely on-device via [VoiceSessionController] (Silero VAD + Zipformer KWS + Moonshine
 *   STT + Pocket TTS, with automatic [AndroidSystemTts] fallback on 1 GB 32-bit picture frames).
 * - Wakes the screen immediately when `"Hey Homefellow"` is heard, even while resting on family photos.
 * - Renders a large, kitchen-readable floating card with the spoken question and streaming Ask reply.
 */
@Composable
internal fun BoxScope.ScreenVoiceOverlay(model: ScreenModel) {
    if (!RustVoiceAudioRuntime.available) return
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val m = LocalMetrics.current
    val voiceInstalledIds by VoicePackDownloader.installedIds.collectAsState()

    val controller = remember(context, model) {
        VoiceSessionController(
            runtime = RustVoiceAudioRuntime(),
            audioIO = AndroidVoiceAudioIO(context),
            prepareSpoken = { text, finish, previous ->
                model.read(VoiceRequests.spoken(text, finish, previous)).chunks
            },
            systemTts = AndroidSystemTts(context),
        )
    }
    val voiceState by controller.state.collectAsState()

    var foreground by remember { mutableStateOf(true) }
    var currentQuestion by remember { mutableStateOf("") }
    var currentAnswer by remember { mutableStateOf("") }
    var answerError by remember { mutableStateOf<String?>(null) }
    var cardVisible by remember { mutableStateOf(false) }
    var activeTurn by remember { mutableStateOf<AskTurn?>(null) }
    var askJob by remember { mutableStateOf<Job?>(null) }
    var dismissJob by remember { mutableStateOf<Job?>(null) }

    fun dismissOverlay() {
        dismissJob?.cancel()
        askJob?.cancel()
        askJob = null
        val pending = activeTurn
        if (pending != null) {
            scope.launch { runCatching { model.perform(AskRequests.stop(pending)) } }
        }
        controller.cancelTurn()
        cardVisible = false
        currentQuestion = ""
        currentAnswer = ""
        answerError = null
    }

    fun submitSpokenQuestion(question: String) {
        if (!foreground || model.rest == Rest.Night) return
        model.touched()
        dismissJob?.cancel()
        askJob?.cancel()
        currentQuestion = question
        currentAnswer = ""
        answerError = null
        cardVisible = true

        askJob = scope.launch {
            val modelsFolder = AskModelDownloader.modelsFolder(context).absolutePath
            val today = model.now.toLocalDate().toString()
            val turn = runCatching { model.perform(AskRequests.ask(question, activeTurn?.chat)) }.getOrNull()
            if (!isActive) return@launch
            if (turn == null) {
                answerError = "Ask isn't set up on this screen yet."
                controller.cancelTurn()
                return@launch
            }
            activeTurn = turn

            while (isActive) {
                val step = runCatching { model.perform(AskRequests.step(turn, today, modelsFolder)) }.getOrElse {
                    if (!isActive) return@launch
                    answerError = "Ask couldn't answer right now."
                    controller.cancelTurn()
                    return@launch
                }
                if (!isActive) return@launch
                when (step) {
                    is AskStepProgress.Working -> {
                        if (step.partial.isNotEmpty() && step.partial != currentAnswer) {
                            currentAnswer = step.partial
                            controller.onAskPartial(step.partial)
                        }
                    }
                    is AskStepProgress.Done -> {
                        val finalText = step.line.text.trim()
                        if (finalText.isNotEmpty()) {
                            currentAnswer = finalText
                            controller.onAskDone(finalText)
                        } else {
                            controller.cancelTurn()
                        }
                        dismissJob = scope.launch {
                            delay(14_000L)
                            if (!controller.state.value.isTurnActive) {
                                cardVisible = false
                            }
                        }
                        return@launch
                    }
                }
                delay(180L)
            }
        }
    }

    fun closeVoice() {
        dismissOverlay()
        activeTurn = null
        controller.releaseAll()
    }

    LifecycleEventEffect(Lifecycle.Event.ON_START) { foreground = true }
    val requestMic = rememberMicrophone(
        owner = model,
        stop = { foreground = false; closeVoice() },
        denied = {
            cardVisible = true
            answerError = "Allow microphone access to talk to Ask."
        },
    ) {
        if (foreground && model.rest == Rest.Awake) {
            model.touched()
            cardVisible = true
            answerError = null
            controller.startTapToTalk(::submitSpokenQuestion)
        }
    }

    fun startTapToTalk() {
        model.touched()
        dismissJob?.cancel()
        if (voiceState.isTurnActive) dismissOverlay() else requestMic()
    }

    // Wake the screen the instant hands-free "Hey Homefellow" triggers.
    LaunchedEffect(voiceState.phase) {
        if (voiceState.phase == VoiceTurnPhase.Listening) {
            model.touched()
            cardVisible = true
        }
    }

    LaunchedEffect(Unit) {
        VoicePackDownloader.init(context)
    }

    LaunchedEffect(voiceInstalledIds, model.hub, model.rest, foreground) {
        if (!foreground) return@LaunchedEffect
        if (model.rest == Rest.Night) {
            closeVoice()
            return@LaunchedEffect
        }
        val settings = runCatching { model.read(VoiceRequests.settings) }.getOrElse {
            if (isActive) closeVoice()
            return@LaunchedEffect
        }
        controller.configureDevice(
            context, voiceInstalledIds, model.hub != null, settings, model::read, ::submitSpokenQuestion,
        )
    }

    DisposableEffect(Unit) {
        onDispose {
            askJob?.cancel()
            dismissJob?.cancel()
            controller.releaseAll()
        }
    }

    // Subtle tap-to-talk Ask pill in the bottom-right corner when the Family Screen is awake
    // and the voice pack is installed.
    if (model.rest == Rest.Awake && voiceInstalledIds.isNotEmpty() && !cardVisible) {
        Surface(
            onClick = ::startTapToTalk,
            shape = CircleShape,
            color = Palette.Ink,
            shadowElevation = 4.dp,
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .padding(end = m.margin, bottom = m.p(if (m.short) 18f else 26f))
                .size(m.p(58f))
                .semantics { contentDescription = "Talk to Ask" },
        ) {
            Box(contentAlignment = Alignment.Center) {
                Icon(
                    imageVector = Icons.Filled.GraphicEq,
                    contentDescription = null,
                    tint = Palette.Sheet,
                    modifier = Modifier.size(m.p(28f)),
                )
            }
        }
    }

    // Large kitchen-readable floating Voice Assistant card above the Family Screen.
    AnimatedVisibility(
        visible = cardVisible || voiceState.isTurnActive,
        enter = fadeIn(),
        exit = fadeOut(),
        modifier = Modifier
            .align(Alignment.BottomCenter)
            .padding(horizontal = m.margin, vertical = m.p(28f)),
    ) {
        Surface(
            shape = RoundedCornerShape(28.dp),
            color = Palette.Sheet,
            border = BorderStroke(1.5.dp, Palette.Line),
            shadowElevation = 12.dp,
            modifier = Modifier.widthIn(max = 760.dp).fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(horizontal = 24.dp, vertical = 20.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(40.dp)
                            .clip(CircleShape)
                            .background(Palette.Ink),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Filled.GraphicEq,
                            contentDescription = null,
                            tint = Palette.Sheet,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                    Text(
                        text = voiceState.statusText.ifBlank { "Ask" },
                        style = onest(20f, FontWeight.SemiBold, Palette.Ink),
                        modifier = Modifier.weight(1f),
                    )
                    if (voiceState.phase == VoiceTurnPhase.Listening) {
                        IconButton(onClick = { controller.stopListeningAndTranscribe() }) {
                            Icon(Icons.Filled.Check, contentDescription = "Send spoken question", tint = Palette.Ink)
                        }
                    }
                    if (voiceState.phase == VoiceTurnPhase.Speaking || voiceState.phase == VoiceTurnPhase.Thinking) {
                        IconButton(onClick = ::dismissOverlay) {
                            Icon(Icons.Filled.Stop, contentDescription = "Stop", tint = Palette.Ink)
                        }
                    } else {
                        IconButton(onClick = ::dismissOverlay) {
                            Icon(Icons.Filled.Close, contentDescription = "Close", tint = Palette.Ink2)
                        }
                    }
                }

                if (currentQuestion.isNotBlank()) {
                    Text(
                        text = "\"$currentQuestion\"",
                        style = onest(22f, FontWeight.Medium, Palette.Ink2),
                    )
                }

                if (answerError != null) {
                    Text(
                        text = answerError!!,
                        style = onest(20f, FontWeight.Normal, Palette.Error),
                    )
                } else if (currentAnswer.isNotBlank()) {
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = currentAnswer,
                        style = onest(24f, FontWeight.Normal, Palette.Ink),
                    )
                }
            }
        }
    }
}
