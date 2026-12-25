package org.homefellow.app.screen

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import androidx.core.content.ContextCompat

/**
 * Say it, on the device itself: Android's on-device recognizer only (Android 12 and later, where the device has
 * one), so what's said goes nowhere else. Each result is one thing, kept as said; nothing reads it for meaning.
 * Where there's no on-device recognizer, Say it isn't offered and typing is.
 */
class Listening private constructor(
    private val recognizer: SpeechRecognizer,
    private val intent: Intent,
    private val handler: Handler,
) {
    @Volatile private var stopped = false
    private var consecutiveTimeouts = 0

    fun stop() {
        stopped = true
        handler.removeCallbacksAndMessages(null)
        runCatching { recognizer.cancel() }
        runCatching { recognizer.destroy() }
    }

    private fun scheduleRestart(delayMs: Long) {
        if (stopped) return
        handler.removeCallbacksAndMessages(null)
        handler.postDelayed({
            if (!stopped) {
                runCatching { recognizer.startListening(intent) }
            }
        }, delayMs)
    }

    companion object {
        private const val MAX_CONSECUTIVE_TIMEOUTS = 12

        fun available(context: Context): Boolean =
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && SpeechRecognizer.isOnDeviceRecognitionAvailable(context)

        fun hasPermission(context: Context): Boolean =
            ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

        /** The names to expect: each once, trimmed, as written. */
        fun biasingStrings(names: List<String>): ArrayList<String> =
            ArrayList(names.map { it.trim() }.filter { it.isNotEmpty() }.distinct())

        fun normalizeRmsDb(rmsdB: Float): Float =
            ((rmsdB + 2f) / 12f).coerceIn(0f, 1f)

        fun start(
            context: Context,
            onHeard: (String) -> Unit,
            onPartial: (String) -> Unit = {},
            onLevel: (Float) -> Unit = {},
            onActivity: () -> Unit = {},
            onProblem: (String) -> Unit,
            vocabulary: List<String> = emptyList(),
        ): Listening? {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || !available(context)) {
                onProblem("This device can't listen on its own. Type instead.")
                return null
            }
            if (!hasPermission(context)) {
                onProblem("Allow the microphone to say items, or type instead.")
                return null
            }
            val host = context.findActivity() ?: context.applicationContext
            val recognizer = runCatching { SpeechRecognizer.createOnDeviceSpeechRecognizer(host) }.getOrNull() ?: run {
                onProblem("Couldn't start listening. Type instead.")
                return null
            }
            val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
                .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
                .putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)
                .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            // The household's names as words to expect, so "Biscuit" and "Eli" come out right (Android 13 and later).
            val names = biasingStrings(vocabulary)
            if (names.isNotEmpty() && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                intent.putStringArrayListExtra(RecognizerIntent.EXTRA_BIASING_STRINGS, names)
            }
            val handler = Handler(Looper.getMainLooper())
            val l = Listening(recognizer, intent, handler)
            recognizer.setRecognitionListener(object : RecognitionListener {
                override fun onReadyForSpeech(params: Bundle?) {
                    if (l.stopped) return
                    onActivity()
                }

                override fun onBeginningOfSpeech() {
                    if (l.stopped) return
                    l.consecutiveTimeouts = 0
                    onActivity()
                }

                override fun onPartialResults(partialResults: Bundle?) {
                    if (l.stopped) return
                    val text = partialResults?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                        ?.firstOrNull()?.trim().orEmpty()
                    if (text.isNotEmpty()) {
                        l.consecutiveTimeouts = 0
                        onActivity()
                        onPartial(text)
                    }
                }

                override fun onResults(results: Bundle?) {
                    if (l.stopped) return
                    l.consecutiveTimeouts = 0
                    onActivity()
                    onPartial("")
                    val heard = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                        ?.firstOrNull()?.trim()?.trimEnd('.', ',', '!', '?', ';')?.trim()
                    if (!heard.isNullOrEmpty()) {
                        onHeard(heard.replaceFirstChar(Char::uppercaseChar))
                    }
                    l.scheduleRestart(delayMs = 200L)
                }

                override fun onError(error: Int) {
                    if (l.stopped) return
                    onPartial("")
                    when (error) {
                        SpeechRecognizer.ERROR_NO_MATCH,
                        SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> {
                            l.consecutiveTimeouts += 1
                            if (l.consecutiveTimeouts > MAX_CONSECUTIVE_TIMEOUTS) {
                                l.stop()
                                onProblem("Stopped listening after a quiet spell. Type instead or try again.")
                            } else {
                                // Back off progressively so we never spin in a tight restart loop.
                                val backoff = minOf(2_000L, 350L * l.consecutiveTimeouts)
                                l.scheduleRestart(delayMs = backoff)
                            }
                        }
                        SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> {
                            l.stop()
                            onProblem("Microphone permission is needed to listen. Type instead.")
                        }
                        SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED,
                        SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE -> {
                            l.stop()
                            onProblem("On-device speech isn't ready for this language. Type instead.")
                        }
                        else -> {
                            l.stop()
                            onProblem("Listening stopped. You can type items instead.")
                        }
                    }
                }

                override fun onRmsChanged(rmsdB: Float) {
                    if (!l.stopped) onLevel(normalizeRmsDb(rmsdB))
                }
                override fun onBufferReceived(buffer: ByteArray?) {}
                override fun onEndOfSpeech() {}
                override fun onEvent(eventType: Int, params: Bundle?) {}
            })
            runCatching { recognizer.startListening(intent) }.onFailure {
                l.stop()
                onProblem("Couldn't start listening. Type instead.")
                return null
            }
            return l
        }
    }
}
