package org.homefellow.app.today

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Test

/** The month's day pane reads on through the days after the chosen one that have something on. */
class CalendarMonthColumnTest {
    @Test
    fun theSixDaysAfterTheChosenOneWithSomethingOn() {
        val chosen = LocalDate.of(2026, 12, 2)
        val busy = setOf(LocalDate.of(2026, 12, 3), LocalDate.of(2026, 12, 6), LocalDate.of(2026, 12, 8), LocalDate.of(2026, 12, 9))
        assertEquals(
            listOf(LocalDate.of(2026, 12, 3), LocalDate.of(2026, 12, 6), LocalDate.of(2026, 12, 8)),
            CalendarMonthColumn.following(chosen) { it in busy },
        )
        assertEquals(emptyList<LocalDate>(), CalendarMonthColumn.following(chosen) { false })
    }

    @Test
    fun aMonthCellUnder92DropsToDots() {
        assertEquals(true, MonthCell.showsTitles(androidx.compose.ui.unit.Dp(7 * 92f)))
        assertEquals(false, MonthCell.showsTitles(androidx.compose.ui.unit.Dp(7 * 91f)))
    }
}
