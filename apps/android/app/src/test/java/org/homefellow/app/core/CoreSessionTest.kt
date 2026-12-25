package org.homefellow.app.core

import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CoreSessionTest {
    @Test
    fun failedAllocationClosesTheHandleAndFirstQueue() {
        val first = Executors.newSingleThreadExecutor()
        var closed = 0
        val failure = runCatching {
            CoreSession.open(queue = {
                if (it.endsWith("-read")) error("no reader")
                first.asCoroutineDispatcher()
            }) { AutoCloseable { closed++ } }
        }.exceptionOrNull()
        assertEquals("no reader", failure?.message)
        assertEquals(1, closed)
        assertTrue(first.isShutdown)
    }

    @Test
    fun failedTransferAllocationClosesBothQueuesAndTheHandle() {
        val opened = mutableListOf<java.util.concurrent.ExecutorService>()
        var closed = 0
        val failure = runCatching {
            CoreSession.open(queue = { name ->
                if (name.endsWith("-transfer")) error("no transfer")
                Executors.newSingleThreadExecutor().also { opened.add(it) }.asCoroutineDispatcher()
            }) { AutoCloseable { closed++ } }
        }.exceptionOrNull()
        assertEquals("no transfer", failure?.message)
        assertEquals(1, closed)
        assertEquals(2, opened.size)
        assertTrue(opened.all { it.isShutdown })
    }

    @Test
    fun cancellationDoesNotReleaseTheHandleWhileNativeCodeIsRunning() = nativeWait(false)

    @Test
    fun editsCanReachRustWhileTransferringAndCloseWaitsForBoth() = nativeWait(true)

    private fun nativeWait(transfer: Boolean) = runBlocking {
        val started = CountDownLatch(1)
        val finish = CountDownLatch(1)
        val closed = AtomicInteger()
        val session = CoreSession.open { AutoCloseable { closed.incrementAndGet() } }
        val old = launch(Dispatchers.Default) {
            session.run(false, transfer) {
                started.countDown()
                check(finish.await(10, TimeUnit.SECONDS))
            }
        }
        try {
            assertTrue(started.await(5, TimeUnit.SECONDS))
            assertEquals("parallel", session.run(true) { "parallel" })
            if (transfer) assertEquals("saved", session.run(false) { "saved" })
            old.cancel()
            val close = async(Dispatchers.IO) { session.close() }
            withTimeout(5_000) {
                while (!session.retiring) yield()
                assertTrue(runCatching { session.run(true) {} }.exceptionOrNull() is CoreRefusal)
            }
            assertFalse(close.isCompleted)
            assertEquals(0, closed.get())
            finish.countDown()
            close.await()
            old.cancelAndJoin()
            session.close()
            assertEquals(1, closed.get())
            assertTrue(runCatching { session.run(false) { error("unexpected") } }.exceptionOrNull() is CoreRefusal)
        } finally {
            finish.countDown()
            session.close()
        }
    }
}
