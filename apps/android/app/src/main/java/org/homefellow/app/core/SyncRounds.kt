package org.homefellow.app.core

import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * Foreground changes and background work share the same rounds. Every caller waits for a round
 * that began after its request. Only its owner publishes the summary. If the owner is cancelled,
 * pending callers can still take the lock and deliver their work.
 */
internal class SyncRounds {
    private val mutex = Mutex()
    private val requested = AtomicLong()
    private var delivered = 0L // only while holding the mutex

    suspend fun run(collect: suspend () -> SyncSummary): SyncSummary? {
        val request = requested.incrementAndGet()
        return mutex.withLock {
            if (request <= delivered) return@withLock null
            var total: SyncSummary? = null
            var rounds = 0
            do {
                val through = requested.get()
                val report = collect()
                total = report.after(total)
                delivered = through
                rounds++
                val more = report.stoppedReason == "more_to_do" && rounds < MAX_CONTINUATION_ROUNDS
            } while (more || requested.get() > delivered)
            total
        }
    }

    private companion object {
        const val MAX_CONTINUATION_ROUNDS = 5
    }
}
