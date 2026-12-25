package org.homefellow.app

import org.homefellow.app.ask.AskModelDownloader
import org.homefellow.app.today.AndroidCalendarProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class Wave4HardeningTest {
    @Test
    fun allDayRecurringEventsUseDayDurationNotSeconds() {
        val dayMs = 86_400_000L
        assertEquals("P1D", AndroidCalendarProvider.recurringDuration(allDay = true, dtStartMs = 0L, dtEndMs = dayMs))
        assertEquals("P3D", AndroidCalendarProvider.recurringDuration(allDay = true, dtStartMs = 0L, dtEndMs = 3 * dayMs))
        assertEquals("P1D", AndroidCalendarProvider.recurringDuration(allDay = true, dtStartMs = 0L, dtEndMs = 0L))
        assertEquals("P3600S", AndroidCalendarProvider.recurringDuration(allDay = false, dtStartMs = 0L, dtEndMs = 3_600_000L))
        assertEquals("P60S", AndroidCalendarProvider.recurringDuration(allDay = false, dtStartMs = 0L, dtEndMs = 1_000L))
    }

    @Test
    fun ifRangeHeaderOnlySentWhenResumingWithValidator() {
        assertNull(AskModelDownloader.ifRangeHeaderFor(0L, "\"abc123\""))
        assertNull(AskModelDownloader.ifRangeHeaderFor(1024L, null))
        assertNull(AskModelDownloader.ifRangeHeaderFor(1024L, "   "))
        assertEquals("\"abc123\"", AskModelDownloader.ifRangeHeaderFor(1024L, " \"abc123\" "))
    }

    @Test
    fun versionSkewNoticeCoversHeldAndMailboxAdvisoryStops() {
        val clean = HomeState()
        assertNull(clean.versionSkewNotice)
        assertFalse(clean.hasCopyBanner)

        val held = HomeState(heldCount = 3)
        assertEquals("Update Homefellow to see newer changes.", held.versionSkewNotice)
        assertTrue(held.hasCopyBanner)

        val upgrade = HomeState(syncAdvisory = SyncAdvisory.UpgradeRequired(minVersion = "1.2.0"))
        assertTrue(upgrade.versionSkewNotice!!.contains("1.2.0"))
        assertTrue(upgrade.hasCopyBanner)

        val maint = HomeState(syncAdvisory = SyncAdvisory.Maintenance(retryAfterSeconds = 60))
        assertTrue(maint.versionSkewNotice!!.contains("paused for a little while"))
        assertTrue(maint.hasCopyBanner)

        val gone = HomeState(syncAdvisory = SyncAdvisory.HouseholdGone)
        assertTrue(gone.versionSkewNotice!!.contains("stays readable"))
        assertTrue(gone.hasCopyBanner)
    }
}
