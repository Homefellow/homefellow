package org.homefellow.app.today

import org.homefellow.app.app.ShellScreen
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
    fun aPageIsPushedAndPoppedOnThePhone() {
        val shell = ShellScreen.of(settings = false, entityId = null, wide = false)
        val page = ShellScreen.of(settings = false, entityId = "biscuit", wide = false)
        assertTrue(ShellScreen.forward(shell, page))
        assertFalse(ShellScreen.forward(page, shell))
        // Beside a rail a page lives in the rail's own pane: the window doesn't change.
        assertEquals("shell", ShellScreen.of(settings = false, entityId = "biscuit", wide = true).key)
    }
}
