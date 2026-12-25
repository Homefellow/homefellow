package org.homefellow.app.ask

import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.homefellow.app.screen.MicrophoneRequest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceSessionControllerTest {

    private class FakeVoiceRuntime : VoiceAudioRuntime {
        var available = true
        var vadDecisions = ArrayDeque<VoiceVadState>()
        var wakeTriggerOnCall: Int = -1
        var wakeCalls = 0
        var transcriptToReturn = "When is Biscuit's next vet visit?"
        var unloadSttCalls = AtomicInteger(0)
        var cancelTtsCalls = AtomicInteger(0)
        var ttsSpokenChunks = CopyOnWriteArrayList<String>()
        var holdTtsInChunkLoop = false

        private var vadLoaded = false
        private var kwsLoaded = false
        private var sttLoaded = false
        private var ttsLoaded = false

        override fun status() = VoiceEngineState(
            available = available,
            vadLoaded = vadLoaded,
            kwsLoaded = kwsLoaded,
            sttLoaded = sttLoaded,
            ttsLoaded = ttsLoaded,
        )

        override fun loadVad(modelPath: String) { vadLoaded = true }
        override fun loadKws(modelDir: String, phrase: String) { kwsLoaded = true }
        override fun loadStt(modelDir: String) { sttLoaded = true }
        override fun loadTts(modelDir: String) { ttsLoaded = true }

        override fun processVad(pcm16k: FloatArray): VoiceVadState =
            if (vadDecisions.isNotEmpty()) vadDecisions.removeFirst() else VoiceVadState.Silence

        override fun processWakeWord(pcm16k: FloatArray): String? {
            wakeCalls += 1
            return if (wakeCalls == wakeTriggerOnCall) "HEY_HOMEFELLOW" else null
        }

        override fun transcribe(pcm16k: FloatArray): String = transcriptToReturn

        override fun synthesizeStream(
            text: String,
            voiceId: String,
            speed: Float,
            generation: Long,
            onChunk: (samples: FloatArray, sampleRateHz: Int, generation: Long) -> Boolean,
        ) {
            ttsSpokenChunks.add(text)
            val pcm = FloatArray(480) { 0.1f }
            if (!onChunk(pcm, 24_000, generation)) return
            if (holdTtsInChunkLoop) {
                // Keep emitting small chunks until barge-in returns false.
                var tries = 0
                while (tries < 200 && onChunk(pcm, 24_000, generation)) {
                    Thread.sleep(5)
                    tries += 1
                }
            }
        }

        override fun cancelTts() { cancelTtsCalls.incrementAndGet() }
        override fun unloadStt() {
            sttLoaded = false
            unloadSttCalls.incrementAndGet()
        }
        override fun unloadTts() { ttsLoaded = false }
        override fun releaseAll() {
            vadLoaded = false
            kwsLoaded = false
            sttLoaded = false
            ttsLoaded = false
        }
    }

    private class FakeVoiceAudioIO : VoiceAudioIO {
        private val gen = AtomicLong(1L)
        var capturing = false
        var flushCount = AtomicInteger(0)
        val playedSamples = AtomicInteger(0)

        override fun startCapture(onFrame: (samples: FloatArray, rmsLevel: Float) -> Unit): Boolean {
            capturing = true
            return true
        }

        override fun stopCapture() { capturing = false }

        override fun enqueuePlayback(samples: FloatArray, sampleRateHz: Int, generation: Long) {
            if (generation == gen.get()) {
                playedSamples.addAndGet(samples.size)
            }
        }

        override fun flushPlayback() {
            gen.incrementAndGet()
            flushCount.incrementAndGet()
        }

        override fun currentGeneration(): Long = gen.get()
        override fun advanceGeneration(): Long = gen.incrementAndGet()
        override fun release() { capturing = false }
    }

    private val fullAssets = VoiceAssetPaths(
        vadPath = "/tmp/silero_vad_v5.onnx",
        kwsDir = "/tmp/kws",
        sttDir = "/tmp/stt",
        ttsDir = "/tmp/tts",
        sequentialUnload = true,
    )

    private fun waitUntil(timeoutMs: Long = 1_500L, predicate: () -> Boolean) = runBlocking {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (!predicate() && System.currentTimeMillis() < deadline) {
            delay(10)
        }
    }

    @Test
    fun aColdSystemVoiceQueuesEveryChunkAndCannotSpeakCancelledWords() {
        val queue = SystemSpeechQueue()
        val spoken = mutableListOf<String>()
        val cancelled = queue.start()
        queue.speak("Stopped", 1f)
        queue.close()
        val current = queue.start()
        queue.speak("Discard this", 1f)
        queue.stop()
        queue.speak("Biscuit is home.", 1f)
        queue.speak("Next due May 7.", 1f)
        queue.ready(cancelled) { _, _ -> throw AssertionError("Released engine") }
        assertTrue(spoken.isEmpty())
        queue.ready(current) { text, _ -> spoken.add(text) }
        queue.speak("All done.", 1f)
        assertEquals(listOf("Biscuit is home.", "Next due May 7.", "All done."), spoken)
    }

    @Test
    fun aClosedOrAlreadyAnsweredMicrophoneRequestCannotStartAnotherTurn() {
        val request = MicrophoneRequest()
        assertFalse(request.take())
        assertTrue(request.begin())
        assertFalse(request.begin())
        assertTrue(request.take()) // leaving the screen consumes it
        assertFalse(request.take()) // permission arrived later
        assertTrue(request.begin())
        assertTrue(request.take())
        assertFalse(request.take())
    }

    @Test
    fun closingOrDisablingWakeWordStopsCaptureInsteadOfArmingAgain() {
        val rt = FakeVoiceRuntime()
        val io = FakeVoiceAudioIO()
        val controller = VoiceSessionController(rt, io, { _, _, _ -> emptyList() })
        val enabled = VoiceSettings.DEFAULT.copy(wakeWordEnabled = true)
        controller.configure(enabled, fullAssets)
        assertTrue(controller.startWakeWord {})
        assertTrue(io.capturing)
        controller.configure(VoiceSettings.DEFAULT, fullAssets)
        assertFalse(io.capturing)
        assertEquals(VoiceTurnPhase.Idle, controller.state.value.phase)
        controller.configure(enabled, fullAssets)
        assertTrue(controller.startTapToTalk {})
        controller.releaseAll()
        assertFalse(io.capturing)
        assertEquals(VoiceTurnPhase.Idle, controller.state.value.phase)
    }

    @Test
    fun overlappingUpdatesKeepTheUnspokenTailAndOnlyPlayCompletedSentencesOnce() = runBlocking {
        val rt = FakeVoiceRuntime()
        val io = FakeVoiceAudioIO()
        val first = "Biscuit is home. Next due"
        val final = "$first May 7."
        val started = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        val requests = CopyOnWriteArrayList<Pair<String, String?>>()
        val controller = VoiceSessionController(rt, io, { text, finish, previous ->
            requests.add(text to previous)
            if (finish) {
                listOf("Next due May 7.")
            } else {
                started.complete(Unit)
                release.await()
                listOf("Biscuit is home.")
            }
        })
        controller.configure(VoiceSettings.DEFAULT.copy(readAloud = VoiceReadAloud.Always), fullAssets)
        controller.onAskPartial(first)
        withTimeout(2_000) { started.await() }
        controller.onAskDone(final)
        release.complete(Unit)
        waitUntil { rt.ttsSpokenChunks.size == 2 }
        assertEquals(listOf(first to null, final to first), requests.toList())
        assertEquals(listOf("Biscuit is home.", "Next due May 7."), rt.ttsSpokenChunks.toList())
        controller.releaseAll()
    }

    @Test
    fun unavailableRuntimeDoesNotRecommendAnotherDownload() {
        val rt = FakeVoiceRuntime().apply { available = false }
        val io = FakeVoiceAudioIO()
        val controller = VoiceSessionController(
            runtime = rt,
            audioIO = io,
            prepareSpoken = { text, _, _ -> listOf(text) },
            ioDispatcher = Dispatchers.Default,
            callbackDispatcher = Dispatchers.Default,
        )
        controller.configure(VoiceSettings.DEFAULT, fullAssets)
        assertFalse(controller.startTapToTalk {})
        assertEquals("Voice conversations aren't available in this version of Homefellow.", controller.state.value.errorMessage)
        assertFalse(io.capturing)

        rt.available = true
        controller.configure(VoiceSettings.DEFAULT, VoiceAssetPaths())
        assertFalse(controller.startTapToTalk {})
        assertEquals("Download the voice pack in Settings first.", controller.state.value.errorMessage)
        controller.releaseAll()
    }

    @Test
    fun tapToTalkTranscribesUnloadsSttOnConstrainedTierAndStreamsTts() {
        val rt = FakeVoiceRuntime()
        val io = FakeVoiceAudioIO()
        val transcripts = CopyOnWriteArrayList<String>()

        val controller = VoiceSessionController(
            runtime = rt,
            audioIO = io,
            prepareSpoken = { text, _, _ ->
                text.split(".").map { it.trim() }.filter { it.isNotEmpty() }.map { "$it." }
            },
            ioDispatcher = Dispatchers.Default,
            callbackDispatcher = Dispatchers.Default,
        )
        controller.configure(
            settings = VoiceSettings.DEFAULT.copy(followUpWindowSecs = 0),
            assets = fullAssets,
        )

        assertTrue(controller.startTapToTalk { transcripts.add(it) })
        assertEquals(VoiceTurnPhase.Listening, controller.state.value.phase)

        rt.vadDecisions.addLast(VoiceVadState.Speech)
        rt.vadDecisions.addLast(VoiceVadState.Speech)
        rt.vadDecisions.addLast(VoiceVadState.EndOfSpeech)

        val frame = FloatArray(512) { 0.2f }
        controller.onAudioFrame(frame, 0.4f)
        controller.onAudioFrame(frame, 0.5f)
        controller.onAudioFrame(frame, 0.05f)

        waitUntil { transcripts.isNotEmpty() }
        assertEquals(listOf("When is Biscuit's next vet visit?"), transcripts.toList())
        assertEquals(1, rt.unloadSttCalls.get())
        assertEquals(VoiceTurnPhase.Thinking, controller.state.value.phase)

        controller.onAskPartial("Biscuit's next vet visit is May 7.")
        waitUntil { rt.ttsSpokenChunks.isNotEmpty() }
        controller.onAskDone("Biscuit's next vet visit is May 7. Bring her rabies tag.")

        waitUntil { controller.state.value.phase == VoiceTurnPhase.Idle }
        assertTrue(rt.ttsSpokenChunks.size >= 2)
        assertTrue(io.playedSamples.get() >= 960)
    }

    @Test
    fun wakeWordTransitionsToListeningAndSubmitsTranscript() {
        val rt = FakeVoiceRuntime().apply {
            wakeTriggerOnCall = 2
            transcriptToReturn = "What is on the calendar today?"
        }
        val io = FakeVoiceAudioIO()
        val transcripts = CopyOnWriteArrayList<String>()

        val controller = VoiceSessionController(
            runtime = rt,
            audioIO = io,
            prepareSpoken = { text, _, _ -> listOf(text) },
            ioDispatcher = Dispatchers.Default,
            callbackDispatcher = Dispatchers.Default,
        )
        controller.configure(
            settings = VoiceSettings.DEFAULT.copy(wakeWordEnabled = true, followUpWindowSecs = 0),
            assets = fullAssets.copy(sequentialUnload = false),
        )

        assertTrue(controller.startWakeWord { transcripts.add(it) })
        assertEquals(VoiceTurnPhase.ArmedWakeWord, controller.state.value.phase)

        val frame = FloatArray(512) { 0.1f }
        controller.onAudioFrame(frame, 0.1f)
        assertEquals(VoiceTurnPhase.ArmedWakeWord, controller.state.value.phase)

        // Second frame triggers "Hey Homefellow" -> Listening.
        controller.onAudioFrame(frame, 0.3f)
        assertEquals(VoiceTurnPhase.Listening, controller.state.value.phase)

        rt.vadDecisions.addLast(VoiceVadState.Speech)
        rt.vadDecisions.addLast(VoiceVadState.EndOfSpeech)
        controller.onAudioFrame(frame, 0.4f)
        controller.onAudioFrame(frame, 0.05f)

        waitUntil { transcripts.isNotEmpty() }
        assertEquals(listOf("What is on the calendar today?"), transcripts.toList())
    }

    @Test
    fun bargeInCancelsTtsFlushesPlaybackAndCapturesInterruption() {
        val rt = FakeVoiceRuntime().apply { holdTtsInChunkLoop = true }
        val io = FakeVoiceAudioIO()

        val controller = VoiceSessionController(
            runtime = rt,
            audioIO = io,
            prepareSpoken = { text, _, _ -> listOf(text) },
            ioDispatcher = Dispatchers.Default,
            callbackDispatcher = Dispatchers.Default,
        )
        controller.configure(
            settings = VoiceSettings.DEFAULT.copy(readAloud = VoiceReadAloud.Always, followUpWindowSecs = 0),
            assets = fullAssets.copy(sequentialUnload = false),
        )

        controller.onAskDone("Here is the whole weekly schedule for the Riveras family.")
        waitUntil { controller.state.value.phase == VoiceTurnPhase.Speaking }

        // Three consecutive speech frames during TTS trigger instant barge-in.
        rt.vadDecisions.addLast(VoiceVadState.Speech)
        rt.vadDecisions.addLast(VoiceVadState.Speech)
        rt.vadDecisions.addLast(VoiceVadState.Speech)

        val frame = FloatArray(512) { 0.3f }
        controller.onAudioFrame(frame, 0.5f)
        controller.onAudioFrame(frame, 0.5f)
        controller.onAudioFrame(frame, 0.5f)

        assertEquals(VoiceTurnPhase.Listening, controller.state.value.phase)
        assertTrue(rt.cancelTtsCalls.get() >= 1)
        assertTrue(io.flushCount.get() >= 1)
        controller.releaseAll()
    }

    @Test
    fun readAloudVoiceTurnsStaysSilentForTypedQuestions() {
        val rt = FakeVoiceRuntime()
        val io = FakeVoiceAudioIO()

        val controller = VoiceSessionController(
            runtime = rt,
            audioIO = io,
            prepareSpoken = { text, _, _ -> listOf(text) },
            ioDispatcher = Dispatchers.Default,
            callbackDispatcher = Dispatchers.Default,
        )
        controller.configure(
            settings = VoiceSettings.DEFAULT.copy(readAloud = VoiceReadAloud.VoiceTurns),
            assets = fullAssets,
        )

        controller.onTextTurnStarted()
        controller.onAskDone("Typed question reply.")
        runBlocking { delay(50) }
        assertTrue("Typed turns must stay silent under ReadAloud.VoiceTurns", rt.ttsSpokenChunks.isEmpty())
    }

    @Test
    fun constrainedFrameFallsBackToSystemTtsWhenPocketTtsOmitted() {
        val rt = FakeVoiceRuntime()
        val io = FakeVoiceAudioIO()
        val systemSpoken = CopyOnWriteArrayList<String>()
        val systemStops = AtomicInteger(0)
        val systemTts = object : VoiceSystemTts {
            override fun speak(text: String, speechRate: Float) { systemSpoken.add(text) }
            override fun stop() { systemStops.incrementAndGet() }
            override fun release() {}
        }

        val controller = VoiceSessionController(
            runtime = rt,
            audioIO = io,
            prepareSpoken = { text, _, _ -> listOf(text) },
            systemTts = systemTts,
            ioDispatcher = Dispatchers.Default,
            callbackDispatcher = Dispatchers.Default,
        )
        // Legacy 1 GB 32-bit picture frame: no local Pocket TTS directory.
        controller.configure(
            settings = VoiceSettings.DEFAULT.copy(readAloud = VoiceReadAloud.Always, followUpWindowSecs = 0),
            assets = fullAssets.copy(ttsDir = null),
        )

        controller.onAskDone("Soccer practice starts at 4:30.")
        waitUntil { systemSpoken.isNotEmpty() }
        assertEquals(listOf("Soccer practice starts at 4:30."), systemSpoken.toList())
        assertTrue("Pocket TTS should not be invoked when ttsDir is null", rt.ttsSpokenChunks.isEmpty())

        controller.cancelTurn()
        assertTrue(systemStops.get() >= 1)
    }
}
