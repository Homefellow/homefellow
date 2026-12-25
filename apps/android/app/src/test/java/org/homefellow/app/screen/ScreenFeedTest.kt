package org.homefellow.app.screen

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.today.TodayBoard
import org.junit.Assert.*
import org.junit.Test

class ScreenFeedTest {
    private val board = TodayBoard("kitchen", false, null, emptyList(), emptyList(), emptyList())

    @Test fun aRefusedBoardCannotBePairedWithTheLastVisibleHousehold() = runBlocking {
        var valid = true
        val screen = ScreenFeed({ ScreenSnapshot(household = "The Riveras") }, {
            if (!valid) throw CoreRefusal("record_changed", "Refresh", null)
            board
        })
        screen.refresh()
        assertEquals(board, screen.state.value.board)
        valid = false
        screen.refresh()
        val stopped = screen.state.value
        assertTrue(stopped.loaded)
        assertNull(stopped.board)
        assertTrue(stopped.snapshot.household.isEmpty())
        valid = true
        assertEquals(board, screen.refresh()?.board)
    }

    @Test fun supersededAndDetachedReadsNeverRestoreAnOldBoard() = runBlocking {
        for (detached in listOf(false, true)) {
            val entered = CompletableDeferred<Unit>()
            val release = CompletableDeferred<Unit>()
            var call = 0
            val screen = ScreenFeed({
                val name = if (call++ == 0) "First" else "Second"
                ScreenSnapshot(household = name)
            }, {
                if (entered.complete(Unit)) release.await()
                board
            })
            val pending = async { screen.refresh() }
            entered.await()
            assertFalse(screen.state.value.loaded)
            if (detached) screen.clear() else screen.refresh()
            release.complete(Unit)
            assertNull(pending.await())
            assertEquals(if (detached) "" else "Second", screen.state.value.snapshot.household)
            assertEquals(!detached, screen.state.value.loaded)
        }
    }
}
