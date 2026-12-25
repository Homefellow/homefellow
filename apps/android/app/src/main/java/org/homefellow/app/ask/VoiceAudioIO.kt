package org.homefellow.app.ask

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.media.audiofx.AcousticEchoCanceler
import android.media.audiofx.NoiseSuppressor
import android.os.Process
import android.speech.tts.TextToSpeech
import androidx.core.content.ContextCompat
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.min
import kotlin.math.sqrt

/**
 * Platform-agnostic full-duplex audio interface for Ask Voice Mode:
 * - Captures 16 kHz mono Float32 PCM frames (512 samples = 32 ms, matching Silero VAD v5).
 * - Streams 24 kHz mono Float32 PCM TTS playback with atomic generation-based barge-in flush.
 */
interface VoiceAudioIO {
    fun startCapture(onFrame: (samples: FloatArray, rmsLevel: Float) -> Unit): Boolean
    fun stopCapture()
    fun enqueuePlayback(samples: FloatArray, sampleRateHz: Int, generation: Long)
    fun flushPlayback()
    fun currentGeneration(): Long
    fun advanceGeneration(): Long
    fun release()
}

/**
 * Fallback system speech synthesizer used only on constrained devices that intentionally omit
 * Pocket TTS locally (e.g. legacy 1 GB 32-bit `armeabi-v7a` Android picture frames).
 */
interface VoiceSystemTts {
    fun speak(text: String, speechRate: Float)
    fun stop()
    fun release()
}

/** Speech can arrive while the system engine starts. Only the current
 * engine can drain the queue. Closing it invalidates its startup callback. */
internal class SystemSpeechQueue {
    private val pending = ArrayDeque<Pair<String, Float>>()
    private var revision = 0L
    private var player: ((String, Float) -> Unit)? = null

    @Synchronized
    fun start(): Long = ++revision

    @Synchronized
    fun current(request: Long): Boolean = revision == request

    @Synchronized
    fun ready(request: Long, speak: (String, Float) -> Unit) {
        if (request != revision) return
        player = speak
        while (pending.isNotEmpty()) {
            val (text, rate) = pending.removeFirst()
            speak(text, rate)
        }
    }

    @Synchronized
    fun speak(text: String, rate: Float) {
        player?.invoke(text, rate) ?: pending.addLast(text to rate)
    }

    @Synchronized
    fun stop() {
        pending.clear()
    }

    @Synchronized
    fun close() {
        revision++
        player = null
        stop()
    }
}

/** Android fallback uses an installed English voice that can run offline. */
class AndroidSystemTts(context: Context) : VoiceSystemTts {
    private val appContext = context.applicationContext
    private val queue = SystemSpeechQueue()
    private var engine: TextToSpeech? = null

    @Synchronized
    private fun initialized(request: Long, status: Int) {
        if (!queue.current(request)) return
        val tts = engine ?: return
        val local = if (status != TextToSpeech.SUCCESS) null else runCatching {
            tts.voices.orEmpty().filter {
                it.locale.language == Locale.ENGLISH.language && !it.isNetworkConnectionRequired &&
                    TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED !in it.features.orEmpty()
            }.maxByOrNull { if (it.locale == Locale.US) 1 else 0 }
        }.getOrNull()
        if (local == null || runCatching { tts.setVoice(local) }.getOrNull() != TextToSpeech.SUCCESS) {
            release()
            return
        }
        queue.ready(request) { text, rate ->
            runCatching {
                tts.setSpeechRate(rate.coerceIn(0.6f, 1.8f))
                tts.speak(text, TextToSpeech.QUEUE_ADD, null, "hf-voice-${System.nanoTime()}")
            }
        }
    }

    @Synchronized
    override fun speak(text: String, speechRate: Float) {
        if (text.isBlank()) return
        if (engine == null) {
            val request = queue.start()
            engine = runCatching {
                TextToSpeech(appContext) { status ->
                    android.os.Handler(android.os.Looper.getMainLooper()).post { initialized(request, status) }
                }
            }.getOrNull() ?: return
        }
        queue.speak(text.trim(), speechRate)
    }

    @Synchronized
    override fun stop() {
        queue.stop()
        runCatching { engine?.stop() }
    }

    @Synchronized
    override fun release() {
        queue.close()
        runCatching {
            engine?.stop()
            engine?.shutdown()
        }
        engine = null
    }
}

/**
 * Native Android full-duplex audio driver using `AudioRecord` (`VOICE_COMMUNICATION` + hardware
 * `AcousticEchoCanceler` / `NoiseSuppressor`) and streaming `AudioTrack` (`USAGE_ASSISTANT`).
 */
class AndroidVoiceAudioIO(private val context: Context) : VoiceAudioIO {
    private val appContext = context.applicationContext
    private val capturing = AtomicBoolean(false)
    private val activeGeneration = AtomicLong(1L)

    @Volatile private var captureThread: Thread? = null
    @Volatile private var audioRecord: AudioRecord? = null
    @Volatile private var echoCanceler: AcousticEchoCanceler? = null
    @Volatile private var noiseSuppressor: NoiseSuppressor? = null

    private val playbackLock = Any()
    private var audioTrack: AudioTrack? = null
    private var audioTrackSampleRate: Int = 0

    override fun currentGeneration(): Long = activeGeneration.get()

    override fun advanceGeneration(): Long = activeGeneration.incrementAndGet()

    @SuppressLint("MissingPermission")
    override fun startCapture(onFrame: (samples: FloatArray, rmsLevel: Float) -> Unit): Boolean {
        val granted = ContextCompat.checkSelfPermission(
            appContext,
            Manifest.permission.RECORD_AUDIO,
        ) == PackageManager.PERMISSION_GRANTED
        if (!granted) {
            stopCapture()
            return false
        }
        if (capturing.get()) return true
        if (audioRecord != null) stopCapture()

        val useFloat = runCatching {
            AudioRecord.getMinBufferSize(
                CAPTURE_SAMPLE_RATE,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_FLOAT,
            )
        }.getOrDefault(AudioRecord.ERROR) > 0

        val encoding = if (useFloat) AudioFormat.ENCODING_PCM_FLOAT else AudioFormat.ENCODING_PCM_16BIT
        val minBuf = AudioRecord.getMinBufferSize(CAPTURE_SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, encoding)
            .coerceAtLeast(FRAME_SAMPLES * if (useFloat) 4 else 2)
        val bufferBytes = (minBuf * 2).coerceAtLeast(FRAME_SAMPLES * 8)

        val record = runCatching {
            AudioRecord(
                MediaRecorder.AudioSource.VOICE_COMMUNICATION,
                CAPTURE_SAMPLE_RATE,
                AudioFormat.CHANNEL_IN_MONO,
                encoding,
                bufferBytes,
            )
        }.getOrNull() ?: return false

        if (record.state != AudioRecord.STATE_INITIALIZED) {
            runCatching { record.release() }
            return false
        }

        // Attach hardware Acoustic Echo Cancellation and Noise Suppression when available.
        val sessionId = record.audioSessionId
        runCatching {
            if (AcousticEchoCanceler.isAvailable()) {
                echoCanceler = AcousticEchoCanceler.create(sessionId)?.apply { enabled = true }
            }
        }
        runCatching {
            if (NoiseSuppressor.isAvailable()) {
                noiseSuppressor = NoiseSuppressor.create(sessionId)?.apply { enabled = true }
            }
        }

        audioRecord = record
        capturing.set(true)

        val worker = Thread({
            Process.setThreadPriority(Process.THREAD_PRIORITY_AUDIO)
            try {
                record.startRecording()
                val floatBuf = FloatArray(FRAME_SAMPLES)
                val shortBuf = ShortArray(FRAME_SAMPLES)
                while (capturing.get() && audioRecord === record) {
                    val read = if (useFloat) {
                        record.read(floatBuf, 0, FRAME_SAMPLES, AudioRecord.READ_BLOCKING)
                    } else {
                        val n = record.read(shortBuf, 0, FRAME_SAMPLES)
                        if (n > 0) {
                            for (i in 0 until n) {
                                floatBuf[i] = shortBuf[i] / 32768f
                            }
                        }
                        n
                    }
                    if (!capturing.get() || audioRecord !== record || read < 0) break
                    if (read == 0) continue
                    val frame = if (read == FRAME_SAMPLES) floatBuf.copyOf() else floatBuf.copyOf(read)
                    onFrame(frame, computeNormalizedRms(frame))
                }
            } catch (_: Throwable) {
                // Capture stopped or audio device interrupted.
            } finally {
                runCatching { record.stop() }
                if (audioRecord === record) capturing.set(false)
            }
        }, "homefellow-voice-capture")
        captureThread = worker
        worker.start()
        return true
    }

    override fun stopCapture() {
        capturing.set(false)
        val thread = captureThread
        captureThread = null
        runCatching { audioRecord?.stop() }
        if (thread !== Thread.currentThread()) runCatching { thread?.join(300L) }
        runCatching { echoCanceler?.release() }
        echoCanceler = null
        runCatching { noiseSuppressor?.release() }
        noiseSuppressor = null
        runCatching { audioRecord?.release() }
        audioRecord = null
    }

    override fun enqueuePlayback(samples: FloatArray, sampleRateHz: Int, generation: Long) {
        if (samples.isEmpty() || generation != activeGeneration.get()) return
        synchronized(playbackLock) {
            if (generation != activeGeneration.get()) return
            val track = ensureAudioTrack(sampleRateHz) ?: return
            if (track.playState != AudioTrack.PLAYSTATE_PLAYING) {
                runCatching { track.play() }
            }
            var offset = 0
            while (offset < samples.size && generation == activeGeneration.get()) {
                val chunk = min(2048, samples.size - offset)
                val written = track.write(samples, offset, chunk, AudioTrack.WRITE_BLOCKING)
                if (written <= 0) break
                offset += written
            }
        }
    }

    override fun flushPlayback() {
        activeGeneration.incrementAndGet()
        synchronized(playbackLock) {
            val track = audioTrack ?: return
            runCatching {
                if (track.playState == AudioTrack.PLAYSTATE_PLAYING) {
                    track.pause()
                }
                track.flush()
            }
        }
    }

    override fun release() {
        stopCapture()
        activeGeneration.incrementAndGet()
        synchronized(playbackLock) {
            runCatching {
                audioTrack?.stop()
                audioTrack?.release()
            }
            audioTrack = null
            audioTrackSampleRate = 0
        }
    }

    private fun ensureAudioTrack(sampleRateHz: Int): AudioTrack? {
        val existing = audioTrack
        if (existing != null && audioTrackSampleRate == sampleRateHz && existing.state == AudioTrack.STATE_INITIALIZED) {
            return existing
        }
        runCatching {
            existing?.stop()
            existing?.release()
        }
        val minBuf = AudioTrack.getMinBufferSize(
            sampleRateHz,
            AudioFormat.CHANNEL_OUT_MONO,
            AudioFormat.ENCODING_PCM_FLOAT,
        ).coerceAtLeast(sampleRateHz / 5 * 4)
        val attrs = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_ASSISTANT)
            .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
            .build()
        val format = AudioFormat.Builder()
            .setSampleRate(sampleRateHz)
            .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
            .setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
            .build()
        val track = runCatching {
            AudioTrack.Builder()
                .setAudioAttributes(attrs)
                .setAudioFormat(format)
                .setBufferSizeInBytes(minBuf * 2)
                .setTransferMode(AudioTrack.MODE_STREAM)
                .build()
        }.getOrNull() ?: return null
        if (track.state != AudioTrack.STATE_INITIALIZED) {
            runCatching { track.release() }
            return null
        }
        audioTrack = track
        audioTrackSampleRate = sampleRateHz
        return track
    }

    companion object {
        const val CAPTURE_SAMPLE_RATE = 16_000
        const val FRAME_SAMPLES = 512

        fun computeNormalizedRms(samples: FloatArray): Float {
            if (samples.isEmpty()) return 0f
            var sumSq = 0.0
            for (s in samples) {
                sumSq += (s * s).toDouble()
            }
            val rms = sqrt(sumSq / samples.size.toDouble()).toFloat()
            return (rms * 5f).coerceIn(0f, 1f)
        }
    }
}
