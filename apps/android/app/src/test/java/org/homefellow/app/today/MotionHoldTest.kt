package org.homefellow.app.today

import org.homefellow.app.app.ShellScreen
import org.homefellow.app.design.Motion
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Round five's motion: nothing shows a wrong or empty state while it loads, and one change is one motion. */
class MotionHoldTest {
    @Test
    fun todayHoldsItsRowsUntilTheFirstReadLands() {
        // Before the read: no "Nothing needs you today." over a Monday week.
        assertFalse(TodayHold.shows(TodayUiState()))
        assertTrue(TodayHold.shows(TodayUiState(loaded = true, weekStarts = "sunday")))
    }

    @Test
    fun thePinnedControlsRoomGrowsWithTheScroll() {
        // Far below the top: no room; pinned: the status bar's height; between: as far as they've come.
        assertEquals(0, PinnedControls.topRoom(offset = 300, statusBar = 66))
        assertEquals(66, PinnedControls.topRoom(offset = 0, statusBar = 66))
        assertEquals(26, PinnedControls.topRoom(offset = 40, statusBar = 66))
        assertEquals(66, PinnedControls.topRoom(offset = null, statusBar = 66))
    }

    @Test
    fun undoComesInOnceTheFlashHasHadItsMoment() {
        assertTrue(AddedThenUndo.UNDO_AFTER > Motion.ADDED_FLASH / 4)
        assertTrue(AddedThenUndo.UNDO_AFTER < Motion.ADDED_FLASH)
    }

    @Test
    fun aPageIsPushedAndPoppedOnThePhone() {
        val shell = ShellScreen.of(settings = false, entityId = null, wide = false)
        val page = ShellScreen.of(settings = false, entityId = "biscuit", wide = false)
        assertTrue(ShellScreen.forward(shell, page))
        assertFalse(ShellScreen.forward(page, shell))
        // Beside a rail a page lives in the rail's own pane: the window doesn't change.
        assertEquals("shell", ShellScreen.of(settings = false, entityId = "biscuit", wide = true).key)
    }
}
