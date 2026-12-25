package org.homefellow.app.core

import java.util.concurrent.TimeUnit
import kotlin.random.Random
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONObject

/** Connection state for live mailbox watch (`GET /v1/watch`). */
enum class WatchState {
    Disconnected,
    Connected,
    Unsupported,
}

/** Pure, JVM-testable policy helpers for [MailboxWatch]. */
object WatchPolicy {
    const val PING_INTERVAL_MS: Long = 50_000L
    const val INITIAL_JITTER_MAX_MS: Long = 30_000L
    const val MAX_BACKOFF_MS: Long = 60_000L
    const val CLOSE_REMOVED: Int = 4003
    const val CLOSE_REPLACED: Int = 4004

    data class WatchAuth(val url: String, val headers: Map<String, String>)

    enum class HandshakeAction {
        /** Auth or clock error (`401`/`403`/`409`): run one HTTP sync to learn clock offset / confirm removal, then retry. */
        RetryAfterSync,
        /** Transient server/maintenance error (`429`, `500..599` including `503`): back off and reconnect. */
        ReconnectWithBackoff,
        /** Non-retryable 4xx (including `400`/`404` from old/self-hosted servers or `426` upgrade required): disable WS for this session. */
        DisableForSession,
    }

    enum class CloseAction {
        Reconnect,
        SyncAndStop,
        Stop,
    }

    /** Parses the FFI `watch_auth` reply and enforces `wss://` when [httpsOnly] is true. */
    fun parseWatchAuth(reply: JSONObject, httpsOnly: Boolean): WatchAuth? {
        val url = reply.optString("url").trim()
        if (url.isEmpty()) return null
        val allowed = if (httpsOnly) {
            url.startsWith("wss://")
        } else {
            url.startsWith("wss://") || url.startsWith("ws://")
        }
        if (!allowed) return null
        val hdrObj = reply.optJSONObject("headers") ?: return null
        val headers = LinkedHashMap<String, String>()
        val keys = hdrObj.keys()
        while (keys.hasNext()) {
            val k = keys.next()
            val v = hdrObj.optString(k)
            if (k.isNotBlank() && v.isNotBlank()) {
                headers[k] = v
            }
        }
        return WatchAuth(url = url, headers = headers)
    }

    fun classifyHttpStatus(statusCode: Int): HandshakeAction = when {
        statusCode == 401 || statusCode == 403 || statusCode == 409 -> HandshakeAction.RetryAfterSync
        statusCode == 429 || statusCode in 500..599 -> HandshakeAction.ReconnectWithBackoff
        else -> HandshakeAction.DisableForSession
    }

    fun classifyCloseCode(closeCode: Int?): CloseAction = when (closeCode) {
        CLOSE_REMOVED -> CloseAction.SyncAndStop
        CLOSE_REPLACED -> CloseAction.Stop
        else -> CloseAction.Reconnect
    }

    /**
     * Jittered reconnect backoff: first drop waits a random 0..30s to prevent deploy thundering herds;
     * subsequent attempts back off exponentially (4s, 8s, 16s, 32s, capped at 60s).
     */
    fun nextBackoffMs(attempt: Int, random0to30sMs: Long): Long {
        if (attempt <= 0) return random0to30sMs.coerceIn(0L, INITIAL_JITTER_MAX_MS)
        val shift = minOf(attempt - 1, 5)
        return minOf(MAX_BACKOFF_MS, 4_000L shl shift)
    }
}

/**
 * Play-Services-free live WebSocket watcher for `GET /v1/watch` using OkHttp (API 23+ & Fire OS safe).
 *
 * Security invariants:
 * - Never follows HTTP redirects (`followRedirects(false)`, `followSslRedirects(false)`).
 * - Enforces `wss://` in release builds (`httpsOnly = BuildConfig.HTTPS_ONLY`).
 * - Mints fresh `watch_auth` headers (single-use nonce + current `ClockOffset`) before every connect attempt.
 */
class MailboxWatch(
    httpsOnly: Boolean,
    private val session: () -> Core?,
    private val onPoke: () -> Unit,
    private val onAuthFailure: suspend () -> Unit,
) {
    private val watch = CoreRead(CoreOperation.WatchAuth, emptyMap()) {
        WatchPolicy.parseWatchAuth(it, httpsOnly)?.takeIf { auth -> Enrollment.current.allowsWatch(auth.url) }
    }
    private val _state = MutableStateFlow(WatchState.Disconnected)
    val state: StateFlow<WatchState> = _state

    private val reconnectSignal = Channel<Unit>(Channel.CONFLATED)

    @Volatile
    private var unsupportedForSession = false

    private val client: OkHttpClient = OkHttpClient.Builder()
        .followRedirects(false)
        .followSslRedirects(false)
        .connectTimeout(20, TimeUnit.SECONDS)
        .writeTimeout(20, TimeUnit.SECONDS)
        .readTimeout(0, TimeUnit.MILLISECONDS)
        .build()

    /** Called when connectivity returns to break out of reconnect backoff immediately. */
    fun reconnectNow() {
        reconnectSignal.trySend(Unit)
    }

    /**
     * Runs the watch loop until cancelled (typically scoped to `repeatOnLifecycle(Lifecycle.State.RESUMED)`).
     * Stays alive 24/7 on foreground Family Screens and disconnects cleanly when backgrounded.
     */
    suspend fun run() {
        if (unsupportedForSession) {
            _state.value = WatchState.Unsupported
            return
        }
        var attempt = 0
        var authRetries = 0
        try {
            while (true) {
                val auth = runCatching { session()?.read(watch) }.getOrNull()
                if (auth == null) {
                    waitOrReconnect(15_000L)
                    continue
                }

                when (val outcome = connectOnce(auth)) {
                    is SessionOutcome.HttpFailure -> {
                        _state.value = WatchState.Disconnected
                        when (WatchPolicy.classifyHttpStatus(outcome.code)) {
                            WatchPolicy.HandshakeAction.DisableForSession -> {
                                unsupportedForSession = true
                                _state.value = WatchState.Unsupported
                                return
                            }
                            WatchPolicy.HandshakeAction.RetryAfterSync -> {
                                runCatching { onAuthFailure() }
                                authRetries += 1
                                val pause = if (authRetries <= 2) 3_000L else 60_000L
                                waitOrReconnect(pause)
                            }
                            WatchPolicy.HandshakeAction.ReconnectWithBackoff -> {
                                val delayMs = WatchPolicy.nextBackoffMs(
                                    attempt = attempt,
                                    random0to30sMs = Random.nextLong(0L, WatchPolicy.INITIAL_JITTER_MAX_MS + 1L),
                                )
                                attempt += 1
                                waitOrReconnect(delayMs)
                            }
                        }
                    }
                    is SessionOutcome.Closed -> {
                        _state.value = WatchState.Disconnected
                        if (outcome.wasOpen) {
                            attempt = 0
                            authRetries = 0
                        }
                        when (WatchPolicy.classifyCloseCode(outcome.code)) {
                            WatchPolicy.CloseAction.SyncAndStop -> {
                                onPoke()
                                return
                            }
                            WatchPolicy.CloseAction.Stop -> return
                            WatchPolicy.CloseAction.Reconnect -> {
                                val waitMs = WatchPolicy.nextBackoffMs(
                                    attempt = attempt,
                                    random0to30sMs = Random.nextLong(0L, WatchPolicy.INITIAL_JITTER_MAX_MS + 1),
                                )
                                attempt += 1
                                waitOrReconnect(waitMs)
                            }
                        }
                    }
                }
            }
        } finally {
            if (!unsupportedForSession) {
                _state.value = WatchState.Disconnected
            }
        }
    }

    private sealed class SessionOutcome {
        data class HttpFailure(val code: Int) : SessionOutcome()
        data class Closed(val code: Int?, val wasOpen: Boolean) : SessionOutcome()
    }

    private suspend fun connectOnce(auth: WatchPolicy.WatchAuth): SessionOutcome = coroutineScope {
        val reqBuilder = Request.Builder().url(auth.url)
        for ((k, v) in auth.headers) {
            reqBuilder.header(k, v)
        }
        val done = CompletableDeferred<SessionOutcome>()
        var wasOpen = false
        var pingJob: Job? = null

        val listener = object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                wasOpen = true
                _state.value = WatchState.Connected
                // Close any connect-time race cleanly.
                onPoke()
                pingJob = launch {
                    while (isActive) {
                        delay(WatchPolicy.PING_INTERVAL_MS)
                        if (!webSocket.send("ping")) {
                            webSocket.cancel()
                            break
                        }
                    }
                }
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                if (text == "poke") {
                    onPoke()
                }
            }

            override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                webSocket.close(1000, null)
                done.complete(SessionOutcome.Closed(code = code, wasOpen = wasOpen))
            }

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                done.complete(SessionOutcome.Closed(code = code, wasOpen = wasOpen))
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                val httpCode = response?.code
                if (!wasOpen && httpCode != null && httpCode != 101) {
                    done.complete(SessionOutcome.HttpFailure(httpCode))
                } else {
                    done.complete(SessionOutcome.Closed(code = null, wasOpen = wasOpen))
                }
            }
        }

        val ws = client.newWebSocket(reqBuilder.build(), listener)
        try {
            done.await()
        } finally {
            pingJob?.cancel()
            ws.close(1000, null)
            ws.cancel()
        }
    }

    private suspend fun waitOrReconnect(delayMs: Long) = coroutineScope {
        val timer = launch { delay(delayMs) }
        val wake = launch { reconnectSignal.receive() }
        kotlinx.coroutines.selects.select<Unit> {
            timer.onJoin {}
            wake.onJoin {}
        }
        timer.cancel()
        wake.cancel()
    }
}
