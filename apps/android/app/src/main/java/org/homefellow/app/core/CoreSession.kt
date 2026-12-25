package org.homefellow.app.core

import java.util.concurrent.Executors
import java.util.concurrent.locks.ReentrantReadWriteLock
import kotlin.concurrent.read
import kotlin.concurrent.write
import kotlinx.coroutines.ExecutorCoroutineDispatcher
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.withContext

/** Covers the synchronous JNI call itself, even if its waiting coroutine has been cancelled.
 * Read, edit and transfer queues run independently. A close invalidates every outstanding view
 * before waiting for callers already inside the handle, including a blocked transport. */
internal class CoreSession<T : AutoCloseable> private constructor(
    private val handle: T,
    private val changes: ExecutorCoroutineDispatcher,
    private val reads: ExecutorCoroutineDispatcher,
    private val transfers: ExecutorCoroutineDispatcher,
) : AutoCloseable {
    private val gate = ReentrantReadWriteLock(true)
    @Volatile var retiring = false
        private set
    private var released = false

    private fun checkOpen() {
        if (retiring) throw CoreRefusal(RefusalCode.RecordChanged.wire, "This copy has been closed.", null)
    }

    suspend fun <R> run(read: Boolean, transfer: Boolean = false, command: (T) -> R): R {
        checkOpen()
        val queue = when {
            read -> reads
            transfer -> transfers
            else -> changes
        }
        return withContext(queue) {
            gate.read {
                checkOpen()
                command(handle)
            }
        }
    }

    override fun close() {
        retiring = true
        gate.write {
            if (released) return
            try {
                handle.close()
                released = true
            } finally {
                transfers.close()
                reads.close()
                changes.close()
            }
        }
    }

    companion object {
        fun <T : AutoCloseable> open(
            queue: (String) -> ExecutorCoroutineDispatcher = { name ->
                Executors.newSingleThreadExecutor { Thread(it, name) }.asCoroutineDispatcher()
            },
            allocate: () -> T,
        ): CoreSession<T> {
            val handle = allocate()
            val opened = ArrayList<ExecutorCoroutineDispatcher>(3)
            fun start(name: String) = queue(name).also { opened.add(it) }
            try {
                return CoreSession(
                    handle, start("homefellow-core"), start("homefellow-core-read"), start("homefellow-core-transfer"),
                )
            } catch (failure: Throwable) {
                opened.forEach { it.close() }
                handle.close()
                throw failure
            }
        }
    }
}
