package org.homefellow.app.notify

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test

class BackgroundStepTest {
    @Test fun stoppedWorkCannotStartTheNextOperation() = runBlocking {
        val calls = mutableListOf<String>()
        try {
            backgroundStep {
                calls += "sync"
                throw CancellationException("Stopped")
            }
            backgroundStep { calls += "calendar" }
            fail("Worker ran past cancellation")
        } catch (_: CancellationException) {}
        assertEquals(listOf("sync"), calls)
    }

    @Test fun cancellationDuringANonSuspendingCallIsObservedOnReturn() = runBlocking {
        var continued = false
        val worker = launch {
            backgroundStep {
                cancel()
                "result"
            }
            continued = true
        }
        worker.join()
        assertTrue(worker.isCancelled)
        assertFalse(continued)
    }

    @Test fun anUnavailableCalendarStillAllowsAPersonalReminderCheck() = runBlocking {
        val first = backgroundStep<String> { throw IllegalStateException("Calendar unavailable") }
        assertNull(first)
        assertEquals("reminders", backgroundStep { "reminders" })
    }
}
