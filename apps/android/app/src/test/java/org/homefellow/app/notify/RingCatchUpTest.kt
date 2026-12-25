package org.homefellow.app.notify

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RingCatchUpTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    @Test
    fun aQuickRoundIsWaitedFor() = runBlocking {
        var ran = false
        val inTime = RingCatchUp.waitAtMost(2_000L, scope) { ran = true }
        assertTrue(inTime)
        assertTrue(ran)
    }

    @Test
    fun aRoundWithNoAnswerIsNoLongerWaitedForButStillFinishes() = runBlocking {
        // A blocking call into the core, as a round with no answer from the mailbox is: it can't be cut short.
        val release = CountDownLatch(1)
        val finished = CountDownLatch(1)
        val started = System.nanoTime()
        val inTime = RingCatchUp.waitAtMost(100L, scope) {
            release.await(5, TimeUnit.SECONDS)
            finished.countDown()
        }
        val waitedMs = (System.nanoTime() - started) / 1_000_000
        assertFalse(inTime)
        assertTrue("waited $waitedMs ms", waitedMs < 2_000L)
        // The round carries on after the reminder stops waiting, and completes.
        release.countDown()
        assertTrue(finished.await(5, TimeUnit.SECONDS))
    }

    @Test
    fun aRoundThatFailsStillLetsTheReminderRing() = runBlocking {
        val inTime = RingCatchUp.waitAtMost(2_000L, scope) { error("no signal") }
        assertTrue(inTime)
    }

    @Test
    fun theBudgetStaysWellInsideAReceiversTime() {
        assertTrue(RingCatchUp.BUDGET_MS <= 5_000L)
    }
}
