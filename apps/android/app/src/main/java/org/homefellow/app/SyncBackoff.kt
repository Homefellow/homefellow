package org.homefellow.app

/** Pure exponential-backoff and adaptive poll calculator for the foreground sync loop. */
object SyncBackoff {
    const val BASE_DELAY_MS: Long = 20_000L
    const val MAX_DELAY_MS: Long = 300_000L
    const val WATCH_SAFETY_MS: Long = 600_000L
    const val FALLBACK_AWAKE_MS: Long = 60_000L
    const val FALLBACK_RESTING_MS: Long = 300_000L

    fun delayMs(consecutiveFailures: Int): Long {
        if (consecutiveFailures <= 0) return BASE_DELAY_MS
        val shift = minOf(consecutiveFailures, 6)
        return minOf(MAX_DELAY_MS, BASE_DELAY_MS shl shift)
    }

    /**
     * Adaptive foreground polling interval given live WebSocket watch connectivity and Family Screen activity.
     * Returns `null` during Family Screen night mode (zero polling; live WS still wakes immediately on poke).
     */
    fun pollDelayMs(
        consecutiveFailures: Int,
        watchConnected: Boolean,
        activity: org.homefellow.app.core.ScreenActivity,
    ): Long? {
        if (activity == org.homefellow.app.core.ScreenActivity.Night) return null
        val base = when {
            watchConnected -> WATCH_SAFETY_MS
            activity == org.homefellow.app.core.ScreenActivity.Resting -> FALLBACK_RESTING_MS
            else -> FALLBACK_AWAKE_MS
        }
        if (consecutiveFailures <= 0) return base
        val shift = minOf(consecutiveFailures, 6)
        return minOf(maxOf(MAX_DELAY_MS, base), base shl shift)
    }
}
