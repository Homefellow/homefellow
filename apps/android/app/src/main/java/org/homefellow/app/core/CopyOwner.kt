package org.homefellow.app.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.homefellow_ffi.OpenException

/** A confirmation belongs to exactly one unsuccessful open. */
class ResetPermit internal constructor(val interrupted: Boolean)

internal enum class OpenProblem { Update, Unavailable, Damaged, Interrupted }

internal class OpenFailure(
    val problem: OpenProblem,
    val permit: ResetPermit? = null,
) : Exception(problem.name)

internal fun classifyOpen(failure: Exception, lostKeys: Boolean = false): OpenProblem =
    when ((failure as? OpenException.Failed)?.code) {
        RefusalCode.SchemaTooNew.wire, RefusalCode.RulesVersionLower.wire -> OpenProblem.Update
        RefusalCode.DamagedKeys.wire, RefusalCode.DamagedStore.wire -> OpenProblem.Damaged
        RefusalCode.Keys.wire -> if (lostKeys) OpenProblem.Damaged else OpenProblem.Unavailable
        else -> OpenProblem.Unavailable
    }

internal interface CopyStorage<T : AutoCloseable> {
    fun open(): T
    fun interrupted(): Boolean
    fun markReset()
    fun pauseWork()
    fun clearLocalCopy()
    fun finishReset()
}

/** Every worker and screen opens here. Only a failed open can grant a reset. A successful
 * retry, including a worker finding the keys again, invalidates the confirmation. */
internal class CopyOwner<T : AutoCloseable>(private val storage: CopyStorage<T>) {
    private val gate = Mutex()
    @Volatile private var generation = 0L
    @Volatile private var resetting = false
    @Volatile private var opened: T? = null
    private var permit: ResetPermit? = null

    fun current(): T? = opened?.takeUnless { resetting }

    private fun unavailable(): Nothing = throw OpenFailure(OpenProblem.Unavailable)

    private fun refuse(problem: OpenProblem): Nothing {
        permit = when (problem) {
            OpenProblem.Damaged, OpenProblem.Interrupted -> ResetPermit(problem == OpenProblem.Interrupted)
            else -> null
        }
        throw OpenFailure(problem, permit)
    }

    private fun tryOpen(): T {
        permit = null
        return try {
            storage.open().also { opened = it }
        } catch (failure: OpenFailure) {
            refuse(failure.problem)
        } catch (failure: Exception) {
            refuse(classifyOpen(failure))
        }
    }

    suspend fun acquire(): T {
        val requested = generation
        if (resetting) unavailable()
        current()?.let { return it }
        return withContext(Dispatchers.IO) {
            gate.withLock {
                if (requested != generation || resetting) unavailable()
                current()?.let { return@withLock it }
                permit = null
                if (storage.interrupted()) refuse(OpenProblem.Interrupted)
                tryOpen()
            }
        }
    }

    /** Once the user-approved marker is durable we must either finish or leave it for
     * explicit recovery. An interrupted reset cannot open over remaining keys or files. */
    suspend fun reset(confirmation: ResetPermit) = withContext(Dispatchers.IO) {
        gate.withLock {
            if (confirmation !== permit || opened != null) unavailable()
            permit = null
            resetting = true
            generation++
            try {
                val interrupted = storage.interrupted()
                if (interrupted != confirmation.interrupted) unavailable()
                if (!interrupted) {
                    // An unlock or a transient Keystore problem may have fixed the copy
                    // while the question was on screen. Never erase a working copy.
                    try {
                        tryOpen()
                        unavailable()
                    } catch (failure: OpenFailure) {
                        if (failure.problem != OpenProblem.Damaged) throw failure
                        permit = null
                    }
                }
                currentCoroutineContext().ensureActive()
                withContext(NonCancellable) {
                    if (!interrupted) storage.markReset()
                    check(storage.interrupted())
                    storage.pauseWork()
                    storage.clearLocalCopy()
                    storage.finishReset()
                    check(!storage.interrupted())
                }
            } finally {
                generation++
                resetting = false
            }
        }
    }
}
