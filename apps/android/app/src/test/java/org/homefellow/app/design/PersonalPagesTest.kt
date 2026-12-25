package org.homefellow.app.design

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import org.homefellow.app.family.ListSummary
import org.homefellow.app.family.ListsWords
import org.homefellow.app.today.DueTodo
import org.homefellow.app.today.calendarWash
import org.homefellow.app.today.todoSummary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PersonalPagesTest {
    @Test
    fun boardColumnsAccountForGapsAndTextSize() {
        assertEquals(1, PageLayout.columns(615.dp, 1f))
        assertEquals(2, PageLayout.columns(616.dp, 1f))
        assertEquals(2, PageLayout.columns(931.dp, 1f))
        assertEquals(3, PageLayout.columns(932.dp, 1f))
        assertEquals(3, PageLayout.columns(1800.dp, 1f))
        assertEquals(1, PageLayout.columns(800.dp, 1.5f))
        assertEquals(2, PageLayout.columns(1000.dp, 1.5f))
    }

    @Test
    fun neitherPaneCanBorrowItsNeighboursReadingSpace() {
        assertTrue(PageLayout.split(600.dp, 1f, 300.dp))
        assertFalse(PageLayout.split(599.dp, 1f, 300.dp))
        assertFalse(PageLayout.split(840.dp, 1.4f, 360.dp))
        assertFalse(PageLayout.split(640.dp, 1f, 360.dp))
        assertTrue(PageLayout.split(1200.dp, 1.3f, 412.dp))
    }

    @Test
    fun summaryCountsOpenItemsAndDatesBeforeTodayOnly() {
        val today = LocalDate.of(2026, 12, 12)
        val done = DueTodo("a", "Buy milk", due = today.minusDays(2), done = true)
        val overdue = DueTodo("b", "Get groceries", due = today.minusDays(1))
        val due = DueTodo("c", "Walk Biscuit", due = today)
        val someday = DueTodo("d", "Plan a trip")
        assertEquals("All caught up", todoSummary(listOf(done), today))
        assertEquals("2 open", todoSummary(listOf(due, someday), today))
        assertEquals("3 open · 1 overdue", todoSummary(listOf(done, overdue, due, someday), today))
    }

    @Test
    fun listsSummaryUsesOnlyTheReturnedLists() {
        val groceries = ListSummary("a", "Groceries", null, true, true, false, 0, emptyList())
        assertEquals("1 list · Nothing to get", ListsWords.summary(listOf(groceries)))
        val trip = groceries.copy(id = "b", name = "Trip", groceries = false, toGet = 3)
        assertEquals("2 lists · 5 to get", ListsWords.summary(listOf(groceries.copy(toGet = 2), trip)))
    }

    @Test
    fun weekendsFollowDatesEvenWhenTheGridStartsOnMonday() {
        val saturday = LocalDate.of(2026, 12, 12)
        val sunday = saturday.plusDays(1)
        val monday = sunday.plusDays(1)
        assertNotEquals(Color.Transparent, calendarWash(saturday, false))
        assertEquals(calendarWash(saturday, false), calendarWash(sunday, false))
        assertEquals(Color.Transparent, calendarWash(monday, false))
        assertNotEquals(calendarWash(sunday, false), calendarWash(sunday, true))
        assertEquals(calendarWash(monday, true), calendarWash(sunday, true))
    }
}
