package org.homefellow.app.app

import androidx.compose.ui.unit.dp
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

    @Test
    fun theListIsMaterialsFixedPaneOrHalfTheContent() {
        assertEquals(400.dp, PanePlan.listWidth(WindowTier.Medium, 800.dp))
        assertEquals(360.dp, PanePlan.listWidth(WindowTier.Expanded, 1000.dp))
        assertEquals(412.dp, PanePlan.listWidth(WindowTier.Large, 1400.dp))
    }

    @Test
    fun materialsDirectiveTakesThePlan() {
        val d = paneDirective(WindowTier.Large, 1400.dp)
        assertEquals(2, d.maxHorizontalPartitions)
        assertEquals(412.dp, d.defaultPanePreferredWidth)
        assertEquals(0.dp, d.horizontalPartitionSpacerSize)
        assertEquals(false, d.shouldAutoFocusCurrentDestination)
    }
}
