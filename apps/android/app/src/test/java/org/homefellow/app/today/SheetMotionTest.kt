package org.homefellow.app.today

import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SheetValue
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalMaterial3Api::class)
class SheetMotionTest {
    @Test
    fun aSheetMovesUntilItHasRisenAndFromWhenItLeaves() {
        // Not yet shown, rising, at rest, being dragged or closed, and closed by its own button.
        assertTrue(SheetMotion.moving(SheetValue.Hidden, SheetValue.Hidden, leaving = false))
        assertTrue(SheetMotion.moving(SheetValue.Hidden, SheetValue.Expanded, leaving = false))
        assertFalse(SheetMotion.moving(SheetValue.Expanded, SheetValue.Expanded, leaving = false))
        assertTrue(SheetMotion.moving(SheetValue.Expanded, SheetValue.Hidden, leaving = false))
        assertTrue(SheetMotion.moving(SheetValue.Expanded, SheetValue.Expanded, leaving = true))
    }

    @Test
    fun nothingWaitsWhenNoSheetMoves() = runBlocking {
        assertFalse(SheetMotion.isMoving)
        SheetMotion.awaitStill()
    }
}
