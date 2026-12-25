package org.homefellow.app.setup

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Setup's first screen on a wide window: the painting fills it, the column over its sky clear of the house. */
class SetupStartLayoutTest {
    @Test
    fun aLandscapeTabletHoldsTheColumnClearOfThePorch() {
        // 1280 by 800: the painting 1600 by 800, as far to the leading side as covering allows (-320).
        val porch = SetupStartLayout.porchX(1280f, 800f)
        assertEquals(544f, porch, 0.5f)
        // Past the tree's crown (-320 + 0.27 × 1600 = 112, and 16 clear).
        val leading = SetupStartLayout.leading(1280f, 800f)
        assertEquals(128f, leading, 0.5f)
        val width = SetupStartLayout.columnWidth(porch, leading)!!
        assertTrue(width >= 360f)
        assertTrue(leading + width + SetupStartLayout.CLEAR <= porch + 0.5f)
    }

    @Test
    fun theColumnNeverRunsPastTheGuidesWidth() {
        assertEquals(SetupStartLayout.WIDEST, SetupStartLayout.columnWidth(2000f)!!, 0f)
    }

    @Test
    fun aWindowTooNarrowForTheWordsBesideTheHouseGetsTheSplit() {
        // 900 by 600: the porch stands 348 across, too near the leading edge for the words.
        assertNull(SetupStartLayout.columnWidth(SetupStartLayout.porchX(900f, 600f)))
    }
}
