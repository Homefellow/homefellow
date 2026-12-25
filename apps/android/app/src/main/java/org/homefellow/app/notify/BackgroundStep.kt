package org.homefellow.app.notify

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

/** Independent work can continue after a temporary failure, never after
 * WorkManager stopped the owning job. Recheck after native calls too. */
internal suspend fun <T> backgroundStep(operation: suspend () -> T): T? {
    currentCoroutineContext().ensureActive()
    val result = try {
        operation()
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (_: Exception) {
        null
    }
    currentCoroutineContext().ensureActive()
    return result
}
