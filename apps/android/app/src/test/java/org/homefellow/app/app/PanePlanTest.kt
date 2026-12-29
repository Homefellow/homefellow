package org.homefellow.app.app

import org.junit.Assert.assertEquals
import org.junit.Test

class PanePlanTest {
    @Test
    fun aListStandsBesideItsItemFromExpandedAndAtMediumWhereItSplits() {
        assertEquals(1, PanePlan.partitions(WindowTier.Compact))
        assertEquals(1, PanePlan.partitions(WindowTier.Compact, splitAtMedium = true))
        assertEquals(1, PanePlan.partitions(WindowTier.Medium))
        assertEquals(2, PanePlan.partitions(WindowTier.Medium, splitAtMedium = true))
        assertEquals(2, PanePlan.partitions(WindowTier.Expanded))
        assertEquals(2, PanePlan.partitions(WindowTier.Large))
        // Lists at large: the lists are the rail's, the page stands alone.
        assertEquals(1, PanePlan.partitions(WindowTier.Large, splitAtMedium = true, listShown = false))
    }
}
