package org.homefellow.app.today

import org.junit.Assert.assertEquals
import org.junit.Test

/** Where a day's and a week's hours open (docs/app.md section 9). */
class OpeningHourTest {
    private val dentist = 9 * 60 to 10 * 60

    @Test
    fun anotherDayOpensAtItsFirstEvent() {
        assertEquals(9, OpeningHour.startHour(listOf(dentist, 14 * 60 to 15 * 60), nowMinutes = null, inSight = 8, gridTop = 6))
        assertEquals(6, OpeningHour.startHour(emptyList(), nowMinutes = null, inSight = 8, gridTop = 6))
    }

    @Test
    fun todayOpensAtTheFirstEventWhileNowStaysInSight() {
        // 3:50 pm with 9 am's dentist: both fit in eight hours, so nothing earlier hides above.
        assertEquals(9, OpeningHour.startHour(listOf(dentist), nowMinutes = 15 * 60 + 50, inSight = 8, gridTop = 6))
    }

    @Test
    fun todayOpensAnHourBeforeNowWhenTheFirstEventIsTooFarBack() {
        assertEquals(17, OpeningHour.startHour(listOf(dentist), nowMinutes = 18 * 60 + 10, inSight = 8, gridTop = 6))
        // Nothing yet: an hour before now.
        assertEquals(10, OpeningHour.startHour(emptyList(), nowMinutes = 11 * 60, inSight = 8, gridTop = 6))
    }

    @Test
    fun anEventStillOnIsTakenInWhole() {
        // 6:10 pm, a 4:30 to 6:30 match still on: open at 4, not cut at 5.
        val match = 16 * 60 + 30 to 18 * 60 + 30
        assertEquals(16, OpeningHour.startHour(listOf(dentist, match), nowMinutes = 18 * 60 + 10, inSight = 4, gridTop = 6))
    }

    @Test
    fun aWeeksGridOpensWithinItsHours() {
        // The Riveras' week at 10:40 pm: the grid runs 7 am to 9 pm, ten hours in sight. Now isn't on it, so it
        // opens at the week's first event, today's 9 am dentist, not scrolled to its foot with Thursday's 10 am
        // grooming cut to a sliver (android-tablet-r4n002).
        val grooming = 10 * 60 to 11 * 60
        val soccer = 17 * 60 to 18 * 60
        val evening = 18 * 60 to 19 * 60
        val week = listOf(dentist, grooming, soccer, evening)
        assertEquals(9, OpeningHour.startHour(week, nowMinutes = 22 * 60 + 40, inSight = 10, gridTop = 7, gridEnd = 21))
        // At 7:30 pm an hour before now would be past the latest the grid can open (11 am), cutting the grooming:
        // it opens no later than that, then takes in whole what would peek in.
        assertEquals(9, OpeningHour.startHour(week, nowMinutes = 19 * 60 + 30, inSight = 10, gridTop = 7, gridEnd = 21))
    }

    @Test
    fun theHoursInSight() {
        assertEquals(8, OpeningHour.inSight(0, 100f))
        assertEquals(6, OpeningHour.inSight(650, 100f))
    }
}
