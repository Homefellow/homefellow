package org.homefellow.app.home

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PhotoFrameTest {
    @Test
    fun panInEitherOrientationUsesTheWholeSource() {
        val frame = PhotoFrame()
        assertEquals(PhotoFrame.Square(0, 100, 200), frame.square(200, 400))
        assertEquals(PhotoFrame.Square(0, 0, 200), frame.adjust(400, 200, 4f, dx = 2f).square(400, 200))
        assertEquals(PhotoFrame.Square(0, 200, 200), frame.adjust(200, 400, 4f, dy = -2f).square(200, 400))
        assertEquals(frame, frame.adjust(500, 500, 4f, dx = 10f))
        val zoom = frame.adjust(400, 400, 5f, 10f, -9f, 9f)
        assertEquals(PhotoFrame.Square(320, 0, 80), zoom.square(400, 400))
        assertEquals(frame, zoom.adjust(400, 400, 5f, 0.5f))
    }

    @Test
    fun everyEdgeFitsIncludingOnePixelSources() {
        for (w in listOf(1, 3, 171, 257, 512)) for (h in listOf(1, 123, 512)) {
            for (z in listOf(0.5f, 1f, 1.25f, 4f, 5f, 6f)) for (d in listOf(-99f, 0f, 99f)) {
                val frame = PhotoFrame().adjust(w, h, 4f, z, d, -d)
                assertTrue(frame.zoom in 1f..4f)
                val rect = frame.square(w, h)
                assertTrue(rect.left >= 0 && rect.top >= 0 && rect.side >= 1)
                assertTrue(rect.left + rect.side <= w && rect.top + rect.side <= h)
            }
        }
    }
}
