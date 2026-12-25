package org.homefellow.app.ask

import org.homefellow.app.core.AssetLists
import org.homefellow.app.core.VoiceModelSpec
import org.homefellow.app.core.VoicePresetSpec
import org.homefellow.app.core.countField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

/** Role an on-device voice model plays in the local Ask cascade (`VoiceRole` in `crates/voice`). */
enum class VoiceRole(val wire: String) {
    Vad("vad"),
    Kws("kws"),
    Stt("stt"),
    Tts("tts");

    companion object {
        fun fromWire(raw: String?): VoiceRole? =
            entries.firstOrNull { it.wire.equals(raw?.trim(), ignoreCase = true) }
    }
}

/** Where TTS runs for a device's hardware tier (`TtsStrategy` in `crates/voice`). */
enum class VoiceTtsStrategy(val wire: String) {
    OnDevice("on_device"),
    HomeNode("home_node"),
    SystemTts("system_tts");

    companion object {
        fun fromWire(raw: String?): VoiceTtsStrategy =
            entries.firstOrNull { it.wire.equals(raw?.trim(), ignoreCase = true) } ?: SystemTts
    }
}

/** Recommended local voice pack computed by Rust for this device's platform, RAM, and ABI. */
data class VoicePlan(
    val vadId: String?,
    val kwsId: String?,
    val sttId: String?,
    val ttsId: String?,
    val ttsStrategy: VoiceTtsStrategy,
    val sequentialUnload: Boolean,
    val totalDownloadBytes: Long,
) {
    companion object {
        fun fromJson(obj: JSONObject): VoicePlan = VoicePlan(
            vadId = obj.optionalText("vad_id"),
            kwsId = obj.optionalText("kws_id"),
            sttId = obj.optionalText("stt_id"),
            ttsId = obj.optionalText("tts_id"),
            ttsStrategy = obj.textField("tts_strategy").let { strategy ->
                VoiceTtsStrategy.fromWire(strategy).takeIf { it.wire == strategy } ?: unreadable("tts_strategy")
            },
            sequentialUnload = obj.flagField("sequential_unload"),
            totalDownloadBytes = obj.countField("total_download_bytes"),
        )
    }
}

/** Reply of `voice_catalog`. */
data class VoiceCatalogReply(
    val models: List<VoiceModelSpec>,
    val voices: List<VoicePresetSpec>,
    val plan: VoicePlan?,
) {
    companion object {
        fun fromJson(obj: JSONObject): VoiceCatalogReply {
            val models = obj.rows("models").map { AssetLists.parseVoiceModelSpec(it) ?: unreadable("models") }
            val voices = obj.rows("voices").map { v ->
                VoicePresetSpec(v.textField("id"), v.textField("name"), v.optionalText("line").orEmpty())
            }
            val plan = if (obj.isNull("plan")) null else VoicePlan.fromJson(obj.optJSONObject("plan") ?: unreadable("plan"))
            return VoiceCatalogReply(models = models, voices = voices, plan = plan)
        }
    }
}

/** When Ask reads answers aloud on this device (`ReadAloud` in `crates/voice`). */
enum class VoiceReadAloud(val wire: String) {
    Off("off"),
    VoiceTurns("voice_turns"),
    Always("always");

    companion object {
        fun fromWire(raw: String?): VoiceReadAloud =
            entries.firstOrNull { it.wire.equals(raw?.trim(), ignoreCase = true) } ?: VoiceTurns
    }
}

/** Device-local voice settings for Ask (`ask.voice`, never synced across devices). */
data class VoiceSettings(
    val readAloud: VoiceReadAloud = VoiceReadAloud.VoiceTurns,
    val voiceId: String = "alba",
    val speechRate: Double = 1.0,
    val wakeWordEnabled: Boolean = false,
    val wakePhrase: String = "Hey Homefellow",
    val autoSendOnPause: Boolean = true,
    val followUpWindowSecs: Int = 5,
    val sttModelId: String? = null,
    val ttsModelId: String? = null,
) {
    fun toWire(): Map<String, Any?> = buildMap {
        put("read_aloud", readAloud.wire)
        put("voice_id", voiceId)
        put("speech_rate", speechRate)
        put("wake_word_enabled", wakeWordEnabled)
        put("wake_phrase", wakePhrase)
        put("auto_send_on_pause", autoSendOnPause)
        put("follow_up_window_secs", followUpWindowSecs)
        if (sttModelId != null) put("stt_model_id", sttModelId)
        if (ttsModelId != null) put("tts_model_id", ttsModelId)
    }

    companion object {
        val DEFAULT = VoiceSettings()

        fun fromJson(obj: JSONObject?): VoiceSettings {
            if (obj == null) return DEFAULT
            val mode = obj.textField("read_aloud")
            val rate = (obj.opt("speech_rate") as? Number)?.toDouble() ?: unreadable("speech_rate")
            val window = obj.countField("follow_up_window_secs")
            return VoiceSettings(
                readAloud = VoiceReadAloud.fromWire(mode).takeIf { it.wire == mode } ?: unreadable("read_aloud"),
                voiceId = obj.textField("voice_id"),
                speechRate = rate.takeIf { it.isFinite() && it > 0.0 } ?: unreadable("speech_rate"),
                wakeWordEnabled = obj.flagField("wake_word_enabled"),
                wakePhrase = obj.textField("wake_phrase"),
                autoSendOnPause = obj.flagField("auto_send_on_pause"),
                followUpWindowSecs = window.takeIf { it <= UByte.MAX_VALUE.toLong() }?.toInt() ?: unreadable("follow_up_window_secs"),
                sttModelId = obj.optionalText("stt_model_id"),
                ttsModelId = obj.optionalText("tts_model_id"),
            )
        }
    }
}

/** Reply of `voice_prepare_spoken`. */
data class VoiceSpokenReply(
    val cleaned: String,
    val chunks: List<String>,
) {
    companion object {
        fun fromJson(obj: JSONObject): VoiceSpokenReply = VoiceSpokenReply(
            cleaned = obj.opt("cleaned") as? String ?: unreadable("cleaned"),
            chunks = obj.voiceStrings("chunks"),
        )
    }
}

/** Speech-activity decision emitted for a 16 kHz mono PCM frame (mirrors UniFFI `VoiceVadDecision`). */
enum class VoiceVadState {
    Silence,
    Speech,
    EndOfSpeech,
}

/** Snapshot of resident on-device voice models (mirrors UniFFI `VoiceRuntimeStatus`). */
data class VoiceEngineState(
    val available: Boolean,
    val vadLoaded: Boolean,
    val kwsLoaded: Boolean,
    val sttLoaded: Boolean,
    val ttsLoaded: Boolean,
)

/**
 * Platform-agnostic interface matching the UniFFI `VoiceEngine` object (`crates/ffi/src/voice_runtime.rs`),
 * allowing Ask's voice coordinator and JVM unit tests to run against either the local `sherpa-onnx`
 * engine or a scripted fake.
 */
interface VoiceAudioRuntime {
    fun status(): VoiceEngineState
    fun loadVad(modelPath: String)
    fun loadKws(modelDir: String, phrase: String)
    fun loadStt(modelDir: String)
    fun loadTts(modelDir: String)
    fun processVad(pcm16k: FloatArray): VoiceVadState
    fun processWakeWord(pcm16k: FloatArray): String?
    fun transcribe(pcm16k: FloatArray): String
    fun synthesizeStream(
        text: String,
        voiceId: String,
        speed: Float,
        generation: Long,
        onChunk: (samples: FloatArray, sampleRateHz: Int, generation: Long) -> Boolean,
    )
    fun cancelTts()
    fun unloadStt()
    fun unloadTts()
    fun releaseAll()
}
