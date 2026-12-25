package org.homefellow.app.design

import org.junit.Assert.assertEquals
import org.junit.Test

/** A sideways chip row fades only at an edge with more beyond it (docs/app.md, Address book). */
class OverflowFadeTest {
    @Test
    fun chipsThatAllFitShowWholeAtFullStrength() {
        assertEquals(listOf(0f to 1f, 1f to 1f), OverflowFadeRule.stops(before = false, after = false))
    }

    @Test
    fun aRowRunningPastItsEndFadesThereOnly() {
        val stops = OverflowFadeRule.stops(before = false, after = true)
        assertEquals(1f, stops.first().second)
        assertEquals(0f, stops.last().second)
    }

    @Test
    fun aRowScrolledToItsEndFadesOnlyAtItsStart() {
        val stops = OverflowFadeRule.stops(before = true, after = false)
        assertEquals(0f, stops.first().second)
        assertEquals(1f, stops.last().second)
    }
}
