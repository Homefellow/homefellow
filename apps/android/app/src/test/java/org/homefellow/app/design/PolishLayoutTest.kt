package org.homefellow.app.design

import org.homefellow.app.settings.SettingsRowLayout
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Status bar contrast and settings row layout. */
class PolishLayoutTest {
    @Test
    fun statusBarIconsFollowWhetherAPaintingIsUnderThem() {
        // Light mode: dark icons on the page, cream ones over a painting, whoever asked last.
        assertTrue(StatusBarLook.darkIcons(darkTheme = false, overPaintingCount = 0))
        assertFalse(StatusBarLook.darkIcons(darkTheme = false, overPaintingCount = 1))
        assertFalse(StatusBarLook.darkIcons(darkTheme = false, overPaintingCount = 2))
        // Dark mode: cream icons everywhere.
        assertFalse(StatusBarLook.darkIcons(darkTheme = true, overPaintingCount = 0))
        assertFalse(StatusBarLook.darkIcons(darkTheme = true, overPaintingCount = 1))
    }

    @Test
    fun aSettingsRowsNameKeepsItsLineAndOnlyTheValueYields() {
        assertTrue(SettingsRowLayout.fits(available = 300, title = 120, value = 100, gap = 24))
        assertTrue(SettingsRowLayout.fits(available = 244, title = 120, value = 100, gap = 24))
        // Too long side by side: the value goes under the name instead of the name wrapping.
        assertFalse(SettingsRowLayout.fits(available = 243, title = 120, value = 100, gap = 24))
    }
}
