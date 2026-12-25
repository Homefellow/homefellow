package org.homefellow.app.ask

import android.content.Context
import java.io.File
import java.util.ArrayDeque
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.core.AssetLists
import org.homefellow.app.core.VoiceModelSpec

/** Current phase of an Ask Voice Mode turn. */
enum class VoiceTurnPhase {
    Idle,
    ArmedWakeWord,
    Listening,
    Transcribing,
    Thinking,
    Speaking,
    Error,
}

/** Observable state of the bidirectional local voice session. */
data class VoiceSessionState(
    val phase: VoiceTurnPhase = VoiceTurnPhase.Idle,
    val audioLevel: Float = 0f,
    val wakePhrase: String = "Hey Homefellow",
    val lastTranscript: String = "",
    val errorMessage: String? = null,
    val voiceTurnActive: Boolean = false,
) {
    val isTurnActive: Boolean
        get() = phase == VoiceTurnPhase.Listening ||
            phase == VoiceTurnPhase.Transcribing ||
            phase == VoiceTurnPhase.Thinking ||
            phase == VoiceTurnPhase.Speaking

    val statusText: String
        get() = when (phase) {
            VoiceTurnPhase.Idle -> ""
            VoiceTurnPhase.ArmedWakeWord -> "Listening for \"$wakePhrase\""
            VoiceTurnPhase.Listening -> "Listening…"
            VoiceTurnPhase.Transcribing -> "Understanding…"
            VoiceTurnPhase.Thinking -> "Thinking…"
            VoiceTurnPhase.Speaking -> "Speaking — talk anytime to interrupt"
            VoiceTurnPhase.Error -> errorMessage ?: "Voice couldn't start"
        }
}

/** Resolved filesystem paths for installed on-device voice models. */
data class VoiceAssetPaths(
    val vadPath: String? = null,
    val kwsDir: String? = null,
    val sttDir: String? = null,
    val ttsDir: String? = null,
    val sequentialUnload: Boolean = false,
) {
    val hasStt: Boolean get() = !sttDir.isNullOrBlank()
    val hasTts: Boolean get() = !ttsDir.isNullOrBlank()
    val hasWakeWord: Boolean get() = !vadPath.isNullOrBlank() && !kwsDir.isNullOrBlank()

    companion object {
        fun resolve(
            context: Context,
            plan: VoicePlan?,
            catalog: List<VoiceModelSpec> = AssetLists.voiceModels(context).models,
            installedIds: Set<String> = VoicePackDownloader.installedIds.value,
        ): VoiceAssetPaths {
            val entries = if (plan != null) {
                VoicePackPlanner.entries(plan, catalog)
            } else {
                VoicePackPlanner.defaultEntries(
                    catalog = catalog,
                    memoryBytes = SmallModel.totalRamBytes(context),
                    is64Bit = SmallModel.is64BitDevice(),
                )
            }
            fun pathFor(role: VoiceRole): String? {
                val spec = entries.firstOrNull { VoiceRole.fromWire(it.role) == role } ?: return null
                if (!installedIds.contains(spec.id)) return null
                val f = VoicePackDownloader.installedPath(context, spec)
                return if (f.exists()) f.absolutePath else null
            }
            return VoiceAssetPaths(
                vadPath = pathFor(VoiceRole.Vad),
                kwsDir = pathFor(VoiceRole.Kws),
                sttDir = pathFor(VoiceRole.Stt),
                ttsDir = pathFor(VoiceRole.Tts),
                sequentialUnload = plan?.sequentialUnload ?: !SmallModel.is64BitDevice(),
            )
        }
    }
}

/**
 * Bidirectional local Voice Mode controller coordinating:
 * - Full-duplex audio capture & playback ([VoiceAudioIO]) with hardware AEC
 * - Silero VAD v5 + `"Hey Homefellow"` KWS + Moonshine STT + Pocket TTS ([VoiceAudioRuntime])
 * - Streaming sentence-by-sentence read-aloud during Ask replies
 * - Instant barge-in cancellation when the user starts speaking over TTS
 * - Optional short follow-up listening window after Ask finishes speaking
 */
class VoiceSessionController(
    private val runtime: VoiceAudioRuntime,
    private val audioIO: VoiceAudioIO,
    private val prepareSpoken: suspend (text: String, finish: Boolean, previous: String?) -> List<String>,
    private val systemTts: VoiceSystemTts? = null,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
    private val callbackDispatcher: CoroutineDispatcher = Dispatchers.Main.immediate,
) {
    private val scope = CoroutineScope(SupervisorJob() + ioDispatcher)

    private val _state = MutableStateFlow(VoiceSessionState())
    val state: StateFlow<VoiceSessionState> = _state

    @Volatile private var settings: VoiceSettings = VoiceSettings.DEFAULT
    @Volatile private var assets: VoiceAssetPaths = VoiceAssetPaths()
    @Volatile private var transcriptCallback: ((String) -> Unit)? = null

    private val frameLock = Any()
    private val preRoll = ArrayDeque<FloatArray>(PRE_ROLL_FRAMES)
    private val utterance = ArrayList<FloatArray>()
    private var utteranceSamples = 0
    private var speechDetected = false
    private var silenceFramesSinceListen = 0
    private var bargeInSpeechFrames = 0

    private data class Update(val text: String, val finish: Boolean)
    private var updates: Channel<Update>? = null
    private var preparationJob: Job? = null
    private var spokenQueue = Channel<Pair<String, Long>>(Channel.UNLIMITED)
    private var ttsConsumerJob: Job? = null
    private var followUpJob: Job? = null
    private var transcribeJob: Job? = null

    fun configure(settings: VoiceSettings, assets: VoiceAssetPaths) {
        val changed = this.assets != assets || this.settings.wakeWordEnabled != settings.wakeWordEnabled ||
            this.settings.wakePhrase != settings.wakePhrase
        if (changed && (transcriptCallback != null || state.value.isTurnActive || preparationJob != null)) {
            releaseAll()
        }
        this.settings = settings
        this.assets = assets
        _state.update { it.copy(wakePhrase = settings.wakePhrase) }
    }

    /** Arms always-local foreground `"Hey Homefellow"` wake-word detection (~20 MB RAM). */
    fun startWakeWord(onTranscript: (String) -> Unit): Boolean {
        transcriptCallback = onTranscript
        if (!assets.hasWakeWord || !assets.hasStt) {
            return false
        }
        val st = runtime.status()
        if (!st.available) return false

        val ok = runCatching {
            if (!st.vadLoaded) assets.vadPath?.let { runtime.loadVad(it) }
            if (!st.kwsLoaded) assets.kwsDir?.let { runtime.loadKws(it, settings.wakePhrase) }
        }.isSuccess
        if (!ok) {
            _state.update {
                it.copy(
                    phase = VoiceTurnPhase.Error,
                    errorMessage = "Couldn't load the local wake word.",
                )
            }
            return false
        }

        resetBuffers()
        if (!audioIO.startCapture { frame, rms -> onAudioFrame(frame, rms) }) {
            _state.update {
                it.copy(
                    phase = VoiceTurnPhase.Error,
                    errorMessage = "Allow microphone access to listen.",
                )
            }
            return false
        }

        _state.update {
            it.copy(
                phase = VoiceTurnPhase.ArmedWakeWord,
                errorMessage = null,
                voiceTurnActive = false,
            )
        }
        return true
    }

    /** Starts an immediate tap-to-talk voice turn (interrupting any active TTS playback). */
    fun startTapToTalk(onTranscript: (String) -> Unit): Boolean {
        transcriptCallback = onTranscript
        followUpJob?.cancel()
        stopTtsInternal()

        val st = runtime.status()
        if (!st.available || !assets.hasStt) {
            _state.update {
                it.copy(
                    phase = VoiceTurnPhase.Error,
                    errorMessage = if (st.available) {
                        "Download the voice pack in Settings first."
                    } else {
                        "Voice conversations aren't available in this version of Homefellow."
                    },
                )
            }
            return false
        }

        val loaded = runCatching {
            if (!st.vadLoaded) assets.vadPath?.let { runtime.loadVad(it) }
            if (!st.sttLoaded) assets.sttDir?.let { runtime.loadStt(it) }
        }.isSuccess
        if (!loaded) {
            _state.update {
                it.copy(
                    phase = VoiceTurnPhase.Error,
                    errorMessage = "Couldn't load the local voice models.",
                )
            }
            return false
        }

        resetBuffers()
        if (!audioIO.startCapture { frame, rms -> onAudioFrame(frame, rms) }) {
            _state.update {
                it.copy(
                    phase = VoiceTurnPhase.Error,
                    errorMessage = "Allow microphone access to talk to Ask.",
                )
            }
            return false
        }

        _state.update {
            it.copy(
                phase = VoiceTurnPhase.Listening,
                errorMessage = null,
                voiceTurnActive = true,
            )
        }
        return true
    }

    /** Manually finishes listening now and transcribes whatever was spoken. */
    fun stopListeningAndTranscribe() {
        if (_state.value.phase != VoiceTurnPhase.Listening) return
        val pcm = drainUtterance()
        if (pcm.isEmpty()) {
            finishToRestingPhase()
            return
        }
        transcribeUtterance(pcm)
    }

    /** Cancels listening, transcription, or spoken playback immediately. */
    fun cancelTurn() {
        followUpJob?.cancel()
        transcribeJob?.cancel()
        stopTtsInternal()
        resetBuffers()
        finishToRestingPhase()
    }

    /** Marks a turn as started via text input (so `ReadAloud.VoiceTurns` stays silent). */
    fun onTextTurnStarted() {
        stopTtsInternal()
        _state.update { it.copy(voiceTurnActive = false) }
    }

    private fun canSpeakLocally(): Boolean =
        (assets.hasTts && runtime.status().available) || systemTts != null

    fun onAskPartial(text: String) {
        if (text.isNotEmpty() && shouldSpeakThisTurn() && canSpeakLocally()) prepare(text, finish = false)
    }

    fun onAskDone(text: String) {
        if (!shouldSpeakThisTurn() || !canSpeakLocally()) {
            if (_state.value.phase == VoiceTurnPhase.Thinking) finishToRestingPhase()
            return
        }
        prepare(text, finish = true)
    }

    /** Each update contains the whole answer so far. Only the core can
     * say which sentences were complete at the end of the last update. */
    private fun prepare(text: String, finish: Boolean) {
        val inbox = updates ?: Channel<Update>(Channel.CONFLATED).also { pending ->
            updates = pending
            ensureTtsConsumerRunning()
            val generation = audioIO.currentGeneration()
            val queue = spokenQueue
            preparationJob = scope.launch {
                var previous: String? = null
                for (update in pending) {
                    val chunks = runCatching { prepareSpoken(update.text, update.finish, previous) }.getOrNull()
                    if (!isActive || generation != audioIO.currentGeneration()) return@launch
                    if (chunks != null) {
                        previous = update.text
                        for (chunk in chunks) if (chunk.isNotBlank()) queue.trySend(chunk to generation)
                    }
                    if (update.finish) {
                        previous = null
                        queue.trySend("" to generation)
                    }
                }
            }
        }
        inbox.trySend(Update(text, finish))
    }

    /** Releases microphone, speaker, and all resident voice models (e.g. app backgrounded). */
    fun releaseAll() {
        transcriptCallback = null
        followUpJob?.cancel()
        transcribeJob?.cancel()
        stopTtsInternal()
        systemTts?.release()
        audioIO.release()
        runtime.releaseAll()
        resetBuffers()
        _state.update {
            VoiceSessionState(
                phase = VoiceTurnPhase.Idle,
                wakePhrase = settings.wakePhrase,
            )
        }
    }

    /**
     * Processes one 16 kHz mono PCM frame (512 samples = 32 ms) from the microphone.
     * Kept `internal` so unit tests can drive the full state machine deterministically.
     */
    internal fun onAudioFrame(samples: FloatArray, rmsLevel: Float) {
        val currentPhase = _state.value.phase
        _state.update { it.copy(audioLevel = rmsLevel) }

        when (currentPhase) {
            VoiceTurnPhase.ArmedWakeWord -> {
                synchronized(frameLock) { pushPreRoll(samples) }
                val heardWake = runCatching { runtime.processWakeWord(samples) }.getOrNull()
                if (!heardWake.isNullOrBlank()) {
                    onWakeWordTriggered()
                }
            }
            VoiceTurnPhase.Listening -> {
                var shouldTranscribe = false
                var timedOutQuiet = false
                val vad = if (assets.vadPath != null) {
                    runCatching { runtime.processVad(samples) }.getOrDefault(VoiceVadState.Speech)
                } else {
                    if (rmsLevel > 0.08f) VoiceVadState.Speech else VoiceVadState.Silence
                }

                synchronized(frameLock) {
                    utterance.add(samples)
                    utteranceSamples += samples.size
                    when (vad) {
                        VoiceVadState.Speech -> {
                            speechDetected = true
                            silenceFramesSinceListen = 0
                        }
                        VoiceVadState.EndOfSpeech -> {
                            if (speechDetected) shouldTranscribe = true
                        }
                        VoiceVadState.Silence -> {
                            silenceFramesSinceListen += 1
                            if (!speechDetected && silenceFramesSinceListen >= INITIAL_SILENCE_TIMEOUT_FRAMES) {
                                timedOutQuiet = true
                            }
                        }
                    }
                    if (utteranceSamples >= MAX_UTTERANCE_SAMPLES) {
                        shouldTranscribe = true
                    }
                }

                if (shouldTranscribe) {
                    val pcm = drainUtterance()
                    transcribeUtterance(pcm)
                } else if (timedOutQuiet) {
                    resetBuffers()
                    finishToRestingPhase()
                }
            }
            VoiceTurnPhase.Speaking -> {
                // Full-duplex hardware AEC lets us detect user speech during TTS playback for instant barge-in.
                synchronized(frameLock) { pushPreRoll(samples) }
                val vad = if (assets.vadPath != null) {
                    runCatching { runtime.processVad(samples) }.getOrDefault(VoiceVadState.Silence)
                } else {
                    VoiceVadState.Silence
                }
                if (vad == VoiceVadState.Speech) {
                    bargeInSpeechFrames += 1
                    if (bargeInSpeechFrames >= BARGE_IN_SPEECH_FRAMES) {
                        interruptForBargeIn()
                    }
                } else {
                    bargeInSpeechFrames = 0
                }
            }
            else -> Unit
        }
    }

    private fun onWakeWordTriggered() {
        followUpJob?.cancel()
        val st = runtime.status()
        if (!st.sttLoaded) {
            val loaded = runCatching { assets.sttDir?.let { runtime.loadStt(it) } }.isSuccess
            if (!loaded) {
                _state.update {
                    it.copy(phase = VoiceTurnPhase.Error, errorMessage = "Couldn't load speech recognition.")
                }
                return
            }
        }
        synchronized(frameLock) {
            utterance.clear()
            utteranceSamples = 0
            for (frame in preRoll) {
                utterance.add(frame)
                utteranceSamples += frame.size
            }
            speechDetected = false
            silenceFramesSinceListen = 0
        }
        _state.update {
            it.copy(
                phase = VoiceTurnPhase.Listening,
                errorMessage = null,
                voiceTurnActive = true,
            )
        }
    }

    private fun interruptForBargeIn() {
        stopTtsInternal()
        bargeInSpeechFrames = 0
        val st = runtime.status()
        if (!st.sttLoaded) {
            runCatching { assets.sttDir?.let { runtime.loadStt(it) } }
        }
        synchronized(frameLock) {
            utterance.clear()
            utteranceSamples = 0
            for (frame in preRoll) {
                utterance.add(frame)
                utteranceSamples += frame.size
            }
            speechDetected = true
            silenceFramesSinceListen = 0
        }
        _state.update {
            it.copy(
                phase = VoiceTurnPhase.Listening,
                voiceTurnActive = true,
            )
        }
    }

    private fun transcribeUtterance(pcm: FloatArray) {
        if (pcm.isEmpty()) {
            finishToRestingPhase()
            return
        }
        _state.update { it.copy(phase = VoiceTurnPhase.Transcribing) }
        transcribeJob?.cancel()
        transcribeJob = scope.launch {
            val text = runCatching { runtime.transcribe(pcm) }.getOrDefault("").trim()
            if (!isActive) return@launch
            if (assets.sequentialUnload) {
                runCatching { runtime.unloadStt() }
            }
            withContext(callbackDispatcher) {
                if (!isActive || _state.value.phase != VoiceTurnPhase.Transcribing) return@withContext
                if (text.isEmpty()) {
                    finishToRestingPhase()
                    return@withContext
                }
                _state.update {
                    it.copy(
                        phase = VoiceTurnPhase.Thinking,
                        lastTranscript = text,
                        voiceTurnActive = true,
                    )
                }
                transcriptCallback?.invoke(text)
            }
        }
    }

    private fun ensureTtsConsumerRunning() {
        if (ttsConsumerJob?.isActive == true) return
        val queue = Channel<Pair<String, Long>>(Channel.UNLIMITED)
        spokenQueue = queue
        ttsConsumerJob = scope.launch {
            for ((chunk, generation) in queue) {
                if (generation != audioIO.currentGeneration()) continue
                if (chunk.isEmpty()) {
                    // End-of-answer sentinel.
                    if (generation == audioIO.currentGeneration()) {
                        scheduleFollowUpOrRest()
                    }
                    continue
                }
                if (assets.hasTts && runtime.status().available) {
                    val st = runtime.status()
                    if (!st.ttsLoaded) {
                        val loaded = runCatching { assets.ttsDir?.let { runtime.loadTts(it) } }.isSuccess
                        if (!loaded) continue
                    }
                    if (generation != audioIO.currentGeneration()) continue
                    bargeInSpeechFrames = 0
                    _state.update { it.copy(phase = VoiceTurnPhase.Speaking) }
                    runCatching {
                        runtime.synthesizeStream(
                            text = chunk,
                            voiceId = settings.voiceId,
                            speed = settings.speechRate.toFloat(),
                            generation = generation,
                        ) { samples, sampleRateHz, chunkGen ->
                            if (chunkGen != audioIO.currentGeneration()) {
                                false
                            } else {
                                audioIO.enqueuePlayback(samples, sampleRateHz, chunkGen)
                                chunkGen == audioIO.currentGeneration()
                            }
                        }
                    }
                } else if (systemTts != null) {
                    bargeInSpeechFrames = 0
                    _state.update { it.copy(phase = VoiceTurnPhase.Speaking) }
                    systemTts.speak(chunk, settings.speechRate.toFloat())
                }
            }
        }
    }

    private fun stopTtsInternal() {
        preparationJob?.cancel()
        preparationJob = null
        updates?.close()
        updates = null
        runtime.cancelTts()
        systemTts?.stop()
        audioIO.flushPlayback()
        spokenQueue.close()
        ttsConsumerJob?.cancel()
        ttsConsumerJob = null
    }

    private fun scheduleFollowUpOrRest() {
        val windowSecs = settings.followUpWindowSecs
        if (_state.value.voiceTurnActive && windowSecs > 0 && assets.hasStt) {
            val st = runtime.status()
            if (!st.sttLoaded) {
                runCatching { assets.sttDir?.let { runtime.loadStt(it) } }
            }
            resetBuffers()
            _state.update { it.copy(phase = VoiceTurnPhase.Listening) }
            followUpJob?.cancel()
            followUpJob = scope.launch {
                delay(windowSecs * 1_000L)
                val stillWaitingQuietly = synchronized(frameLock) { !speechDetected }
                if (_state.value.phase == VoiceTurnPhase.Listening && stillWaitingQuietly) {
                    finishToRestingPhase()
                }
            }
        } else {
            finishToRestingPhase()
        }
    }

    private fun finishToRestingPhase() {
        if (settings.wakeWordEnabled && assets.hasWakeWord && assets.hasStt) {
            _state.update {
                it.copy(
                    phase = VoiceTurnPhase.ArmedWakeWord,
                    audioLevel = 0f,
                    voiceTurnActive = false,
                )
            }
        } else {
            audioIO.stopCapture()
            _state.update {
                it.copy(
                    phase = VoiceTurnPhase.Idle,
                    audioLevel = 0f,
                    voiceTurnActive = false,
                )
            }
        }
    }

    private fun shouldSpeakThisTurn(): Boolean = when (settings.readAloud) {
        VoiceReadAloud.Off -> false
        VoiceReadAloud.VoiceTurns -> _state.value.voiceTurnActive
        VoiceReadAloud.Always -> true
    }

    private fun pushPreRoll(samples: FloatArray) {
        if (preRoll.size >= PRE_ROLL_FRAMES) preRoll.removeFirst()
        preRoll.addLast(samples)
    }

    private fun resetBuffers() {
        synchronized(frameLock) {
            utterance.clear()
            utteranceSamples = 0
            speechDetected = false
            silenceFramesSinceListen = 0
            bargeInSpeechFrames = 0
        }
    }

    private fun drainUtterance(): FloatArray = synchronized(frameLock) {
        val total = utteranceSamples
        if (total == 0) return FloatArray(0)
        val out = FloatArray(total)
        var pos = 0
        for (chunk in utterance) {
            System.arraycopy(chunk, 0, out, pos, chunk.size)
            pos += chunk.size
        }
        utterance.clear()
        utteranceSamples = 0
        speechDetected = false
        silenceFramesSinceListen = 0
        out
    }

    companion object {
        private const val PRE_ROLL_FRAMES = 16 // ~512 ms at 32 ms/frame
        private const val BARGE_IN_SPEECH_FRAMES = 3 // ~96 ms of speech while TTS plays
        private const val INITIAL_SILENCE_TIMEOUT_FRAMES = 188 // ~6 s quiet wait before resting
        private const val MAX_UTTERANCE_SAMPLES = 16_000 * 30 // 30 s cap per turn
    }
}
