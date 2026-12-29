package org.homefellow.app.screen

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Where a painting sits in its frame (iOS `PaintingView.placement`): the roof clear of the bars, the swing clear of the words. */
class PaintingPlacementTest {
    private val phoneW = 411f

    @Test
    fun underBarsTheRoofStartsBelowThem() {
        val clear = 116f
        val p = PaintingPlacement.place(phoneW, 260f, aspect = 2f, clearOfBars = clear, zoom = PaintingPlacement.CLEAR_OF_SWING)
        assertEquals(clear, p.y + PaintingPlacement.ROOF_IN_PAINTING * p.height, 0.01f)
        // The painting still covers both edges.
        assertTrue(p.x <= 0f && p.x + p.width >= phoneW)
    }

    @Test
    fun aTallFrameShowsTheHouseOverTheFoot() {
        val p = PaintingPlacement.place(411f, 914f, aspect = 2f)
        assertTrue(p.tall)
        assertEquals(914f * 0.55f, p.height, 0.01f)
        assertEquals(914f * 0.16f, 914f - p.bottom, 0.01f)
        // The house's middle about 62% across.
        assertEquals(411f * PaintingPlacement.HOUSE_ON_FRAME, p.x + p.width * PaintingPlacement.HOUSE_IN_PAINTING, 1f)
    }
}
