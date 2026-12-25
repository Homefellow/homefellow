package org.homefellow.app.core

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class SyncRoundsTest {
    @Test fun consumersWaitUntilTheRoundTheyRequestedHasDelivered() = runBlocking {
        val queue = SyncRounds()
        val release = CompletableDeferred<Unit>()
        var calls = 0
        suspend fun collect(): SyncSummary {
            val first = ++calls == 1
            if (first) release.await()
            return SyncSummary(0, if (first) 1 else 2, 0, first)
        }
        val change = async(start = CoroutineStart.UNDISPATCHED) { queue.run(::collect) }
        val background = async(start = CoroutineStart.UNDISPATCHED) { queue.run(::collect) }
        val reminder = async(start = CoroutineStart.UNDISPATCHED) { queue.run(::collect) }
        val early = background.isCompleted || reminder.isCompleted
        assertEquals(1, calls)
        release.complete(Unit)
        assertEquals(SyncSummary(0, 3, 0, true), change.await())
        assertNull(background.await())
        assertNull(reminder.await())
        assertEquals(2, calls)
        assertFalse("A consumer continued with the old membership", early)
    }

    @Test fun cancellingTheOwnerLeavesAWaitingRequestAbleToRun() = runBlocking {
        val queue = SyncRounds()
        val owner = launch(start = CoroutineStart.UNDISPATCHED) { queue.run { awaitCancellation() } }
        val after = SyncSummary(1, 0, 0, false)
        val waiting = async(start = CoroutineStart.UNDISPATCHED) { queue.run { after } }
        owner.cancelAndJoin()
        assertEquals(after, waiting.await())
    }

    @Test fun automaticContinuationIsBoundedAndDoesNotDropALaterRound() = runBlocking {
        val queue = SyncRounds()
        var calls = 0
        val batch = queue.run {
            calls++
            SyncSummary(1, 0, 1, false, stoppedReason = "more_to_do")
        }
        assertEquals(5, calls)
        assertEquals(SyncSummary(5, 0, 5, false, stoppedReason = "more_to_do"), batch)
        val final = SyncSummary(0, 0, 0, false)
        assertEquals(final, queue.run { final })
    }
}
