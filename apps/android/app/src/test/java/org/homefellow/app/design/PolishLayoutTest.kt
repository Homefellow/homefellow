package org.homefellow.app.design

import androidx.compose.ui.unit.dp
import org.homefellow.app.home.PageSummary
import org.homefellow.app.settings.SettingsRowLayout
import org.homefellow.app.today.AgendaGrid
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The layout rules the polish pass added: status-bar icons, Settings rows, the agenda grid, the foot of a scroll. */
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
    fun theOwnerCountsPaintingsInAndOut() {
        val before = StatusBarLook.overPainting.intValue
        StatusBarLook.overPainting.intValue += 1 // Home's painting arrives before Today's leaves
        StatusBarLook.overPainting.intValue += 1
        StatusBarLook.overPainting.intValue -= 1 // Today's leaves: Home's is still there
        assertFalse(StatusBarLook.darkIcons(darkTheme = false, overPaintingCount = StatusBarLook.overPainting.intValue))
        StatusBarLook.overPainting.intValue -= 1
        assertEquals(before, StatusBarLook.overPainting.intValue)
    }

    @Test
    fun aSettingsRowsNameKeepsItsLineAndOnlyTheValueYields() {
        assertTrue(SettingsRowLayout.fits(available = 300, title = 120, value = 100, gap = 24))
        assertTrue(SettingsRowLayout.fits(available = 244, title = 120, value = 100, gap = 24))
        // Too long side by side: the value goes under the name instead of the name wrapping.
        assertFalse(SettingsRowLayout.fits(available = 243, title = 120, value = 100, gap = 24))
    }

    @Test
    fun aSettingsRowsWordsHaveWhatMaterialsListItemLeavesThem() {
        // Its two 16 dp sides; a leading symbol and its gap; a chevron and the step before it.
        assertEquals(32.dp, SettingsRowLayout.chrome(leadingIcon = false, trailingIcon = false))
        assertEquals(72.dp, SettingsRowLayout.chrome(leadingIcon = true, trailingIcon = false))
        assertEquals(32.dp + 24.dp + Space.xxs, SettingsRowLayout.chrome(leadingIcon = false, trailingIcon = true))
    }

    @Test
    fun aTodosTitleInAnAgendaLandsOnTheEventsTitleEdge() {
        // An event: 3 dp rule, 12 dp gap, the time column, 12 dp gap, then its title.
        val eventTitle = 3.dp + 12.dp + AgendaGrid.TIME + 12.dp
        // A to-do: its check padded into the time column, then the same 12 dp gap.
        val todoTitle = AgendaGrid.CHECK_START + 44.dp + AgendaGrid.CHECK_END + 12.dp
        assertEquals(eventTitle, todoTitle)
        // The check's ring (10 dp inside its 44 dp target) starts where the times do, after the rule and its gap.
        assertEquals(3.dp + 12.dp, AgendaGrid.CHECK_START + 10.dp)
    }

    @Test
    fun theSunWaitsAtFortyPercentWithItsWordsAtSeventy() {
        assertEquals(0.4f, SUN_WAITING_ALPHA, 0.0001f)
        assertEquals(0.7f, WORDS_WAITING_ALPHA, 0.0001f)
    }

    @Test
    fun aPetsLineIsALineNotASentence() {
        assertEquals("4 years old", PageSummary.petAgeWords("4"))
        assertEquals("1 year old", PageSummary.petAgeWords("1"))
        assertEquals("8 months old", PageSummary.petAgeWords("8 months"))
        assertEquals("1 month old", PageSummary.petAgeWords("1 month"))
    }

    @Test
    fun aTodosTextStartsAfterItsCheck() {
        assertEquals(52.dp, TODO_TEXT_INSET)
    }
}
