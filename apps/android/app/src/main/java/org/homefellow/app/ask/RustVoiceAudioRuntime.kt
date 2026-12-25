package org.homefellow.app.ask

import uniffi.homefellow_ffi.VoiceEngine
import uniffi.homefellow_ffi.VoicePcmSink
import uniffi.homefellow_ffi.VoiceVadDecision

/**
 * Live on-device voice runtime backed by the UniFFI-generated Rust [VoiceEngine]
 * (`crates/ffi/src/voice_runtime.rs`, powered by `sherpa-onnx` when compiled with `voice-local`).
 */
class RustVoiceAudioRuntime(numThreads: UInt = 2u) : VoiceAudioRuntime, AutoCloseable {
    companion object {
        // Query the actual native library, including prebuilt and ABI-specific builds.
        val available: Boolean by lazy { VoiceEngine(1u).use { it.status().available } }
    }

    private val engine = VoiceEngine(numThreads)

    override fun status(): VoiceEngineState {
        val s = engine.status()
        return VoiceEngineState(
            available = s.available,
            vadLoaded = s.vadLoaded,
            kwsLoaded = s.kwsLoaded,
            sttLoaded = s.sttLoaded,
            ttsLoaded = s.ttsLoaded,
        )
    }

    override fun loadVad(modelPath: String) = engine.loadVad(modelPath)

    override fun loadKws(modelDir: String, phrase: String) = engine.loadKws(modelDir, phrase)

    override fun loadStt(modelDir: String) = engine.loadStt(modelDir)

    override fun loadTts(modelDir: String) = engine.loadTts(modelDir)

    override fun processVad(pcm16k: FloatArray): VoiceVadState =
        when (engine.processVad(pcm16k.toList())) {
            VoiceVadDecision.SILENCE -> VoiceVadState.Silence
            VoiceVadDecision.SPEECH -> VoiceVadState.Speech
            VoiceVadDecision.END_OF_SPEECH -> VoiceVadState.EndOfSpeech
        }

    override fun processWakeWord(pcm16k: FloatArray): String? =
        engine.processWakeWord(pcm16k.toList())

    override fun transcribe(pcm16k: FloatArray): String =
        engine.transcribePcm(pcm16k.toList())

    override fun synthesizeStream(
        text: String,
        voiceId: String,
        speed: Float,
        generation: Long,
        onChunk: (samples: FloatArray, sampleRateHz: Int, generation: Long) -> Boolean,
    ) {
        val sink = object : VoicePcmSink {
            override fun onChunk(
                samples: List<Float>,
                sampleRateHz: UInt,
                generation: ULong,
            ): Boolean = onChunk(samples.toFloatArray(), sampleRateHz.toInt(), generation.toLong())
        }
        engine.synthesizeStream(
            text = text,
            voiceId = voiceId,
            speed = speed,
            generation = generation.toULong(),
            sink = sink,
        )
    }

    override fun cancelTts() = engine.cancelTts()

    override fun unloadStt() = engine.unloadStt()

    override fun unloadTts() = engine.unloadTts()

    override fun releaseAll() = engine.releaseAll()

    override fun close() {
        engine.releaseAll()
        engine.close()
    }
}
