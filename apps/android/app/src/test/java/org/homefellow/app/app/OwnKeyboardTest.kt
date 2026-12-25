package org.homefellow.app.app

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OwnKeyboardTest {
    @Test
    fun aKeyboardRaisedWhileThisWindowHasFocusIsItsOwn() {
        assertTrue(OwnKeyboard.next(own = false, lastBottom = 0, imeBottom = 400, focused = true))
        // Still rising or going down: still its own.
        assertTrue(OwnKeyboard.next(own = true, lastBottom = 400, imeBottom = 800, focused = true))
        assertTrue(OwnKeyboard.next(own = true, lastBottom = 800, imeBottom = 200, focused = false))
        assertFalse(OwnKeyboard.next(own = true, lastBottom = 200, imeBottom = 0, focused = true))
    }

    @Test
    fun aSheetsKeyboardIsNot() {
        // Raised in a sheet's window, this one unfocused beneath it: the bar stays.
        assertFalse(OwnKeyboard.next(own = false, lastBottom = 0, imeBottom = 400, focused = false))
        // And this window getting focus back while that keyboard is still going down doesn't make it its own.
        assertFalse(OwnKeyboard.next(own = false, lastBottom = 400, imeBottom = 120, focused = true))
    }
}
