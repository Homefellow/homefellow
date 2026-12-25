package org.homefellow.app.home

import androidx.compose.ui.unit.dp
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Home's board: independent columns, and the portraits' shares. */
class HomeBoardLayoutTest {
    @Test
    fun expandingHomeSystemsDoesNotMoveInsuranceToADifferentColumn() {
        val closed = BoardMasonryPlan.of(listOf(100, 100, 100, 100, 100, 100), columns = 3, gap = 24)
        val open = BoardMasonryPlan.of(listOf(100, 600, 100, 100, 100, 100), columns = 3, gap = 24)
        assertArrayEquals(intArrayOf(0, 1, 2, 0, 1, 2), closed.column)
        assertArrayEquals(closed.column, open.column)
        assertArrayEquals(intArrayOf(0, 0, 0, 124, 624, 124), open.top)
        assertEquals(724, open.foot)
        assertArrayEquals(intArrayOf(3, 4, 5), open.lastIn)
    }

    @Test
    fun aPanelThatShowsNothingTakesNoPlace() {
        val plan = BoardMasonryPlan.of(listOf(0, 200, 100, 0, 50), columns = 2, gap = 20)
        assertArrayEquals(intArrayOf(-1, 0, 1, -1, 0), plan.column)
        assertEquals(270, plan.foot)
        assertArrayEquals(intArrayOf(4, 2), plan.lastIn)
        val empty = BoardMasonryPlan.of(emptyList(), columns = 3, gap = 24)
        assertEquals(0, empty.foot)
        assertArrayEquals(intArrayOf(-1, -1, -1), empty.lastIn)
    }

    @Test
    fun aBoardsPortraitsSpreadInEqualSharesUntilTheyNoLongerFit() {
        // Five across 800 dp: 160 each, held to 132.
        assertEquals(132.dp, PortraitRowLayout.spreadCell(800.dp, 5))
        // Six across 600 dp: 100 each, the 84 dp portrait and its room.
        assertEquals(100.dp, PortraitRowLayout.spreadCell(600.dp, 6))
        // Seven across 600 dp no longer fit: the row scrolls instead.
        assertNull(PortraitRowLayout.spreadCell(600.dp, 7))
        assertNull(PortraitRowLayout.spreadCell(600.dp, 0))
    }

    @Test
    fun compactHeaderLeavesRoomForAreasAtLargeText() {
        assertEquals(2, PortraitRowLayout.across(380.dp, wide = false, largeText = true))
        assertEquals(1, PortraitRowLayout.across(100.dp, wide = false, largeText = false))
        assertEquals(1, PortraitRowLayout.across(140.dp, wide = true, largeText = false))
    }

    @Test
    fun fourPanelsSitTwoByTwo() {
        assertEquals(2, BoardMasonryPlan.columns(fit = 3, panels = 4))
        assertEquals(3, BoardMasonryPlan.columns(fit = 3, panels = 5))
        assertEquals(3, BoardMasonryPlan.columns(fit = 3, panels = 3))
        assertEquals(2, BoardMasonryPlan.columns(fit = 2, panels = 4))
    }
}
