package org.homefellow.app.today

import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SheetValue
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalMaterial3Api::class)
class SheetGuardTest {
    @Test
    fun aSheetMovesAsItsGuardSaysUntilItsHostClosesIt() {
        assertTrue(SheetGuard.allows(toHidden = false, leaving = false) { true })
        assertFalse(SheetGuard.allows(toHidden = false, leaving = false) { false })
        // "Discard?": a drag down waits on the guard.
        assertFalse(SheetGuard.allows(toHidden = true, leaving = false) { false })
        // Closed by its own Cancel or Save: it goes whatever the guard says.
        assertTrue(SheetGuard.allows(toHidden = true, leaving = true) { false })
    }

    @Test
    fun theKeyboardWaitsForTheSheetToComeToRestOpen() {
        assertFalse(SheetMotion.risen(SheetValue.Hidden, SheetValue.Expanded))
        assertFalse(SheetMotion.risen(SheetValue.Hidden, SheetValue.Hidden))
        assertFalse(SheetMotion.risen(SheetValue.PartiallyExpanded, SheetValue.Expanded))
        assertTrue(SheetMotion.risen(SheetValue.Expanded, SheetValue.Expanded))
        assertTrue(SheetMotion.risen(SheetValue.PartiallyExpanded, SheetValue.PartiallyExpanded))
    }

    @Test
    fun aSheetIsMovingUntilItRestsOpenAndFromWhenItLeaves() {
        assertTrue(SheetMotion.moving(SheetValue.Hidden, SheetValue.Expanded, leaving = false))
        assertFalse(SheetMotion.moving(SheetValue.Expanded, SheetValue.Expanded, leaving = false))
        assertTrue(SheetMotion.moving(SheetValue.Expanded, SheetValue.Expanded, leaving = true))
    }
}
