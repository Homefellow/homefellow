package org.homefellow.app

import org.homefellow.app.today.CalendarWrite
import android.Manifest
import android.content.ContentProvider
import android.content.ContentResolver
import android.content.ContentValues
import android.content.ContextWrapper
import android.content.pm.PackageManager
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.provider.CalendarContract.Events
import android.provider.CalendarContract.Instances
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import java.time.LocalDate
import java.time.ZoneOffset
import org.homefellow.app.today.AndroidCalendarProvider
import org.homefellow.app.today.DeviceCalendar
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** No device calendar or runtime permission is used. Only the provider below can receive a query. */
@RunWith(AndroidJUnit4::class)
@SdkSuppress(minSdkVersion = 29)
class CalendarProviderTest {
    private val calendar = DeviceCalendar("android-cal-4", 4, "Work", "Sam", "local", null, false)
    private val day = LocalDate.of(2026, 11, 26)

    private class Provider : ContentProvider() {
        var queries = 0
        var inserted = 0
        var respond: (Uri, Array<out String>) -> Cursor? = { _, columns -> MatrixCursor(columns) }

        override fun onCreate() = true
        override fun query(
            uri: Uri, projection: Array<out String>?, selection: String?,
            selectionArgs: Array<out String>?, sortOrder: String?,
        ): Cursor? {
            queries++
            return respond(uri, requireNotNull(projection))
        }
        override fun getType(uri: Uri): String? = null
        override fun insert(uri: Uri, values: ContentValues?): Uri {
            inserted++
            return Uri.withAppendedPath(uri, "42")
        }
        override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?) = error("Read only")
        override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?) = error("Read only")
    }

    private val provider = Provider()
    private val context = object : ContextWrapper(InstrumentationRegistry.getInstrumentation().targetContext) {
        override fun getContentResolver(): ContentResolver = ContentResolver.wrap(provider)
        override fun checkPermission(permission: String, pid: Int, uid: Int): Int =
            if (permission == Manifest.permission.READ_CALENDAR || permission == Manifest.permission.WRITE_CALENDAR) PackageManager.PERMISSION_GRANTED else PackageManager.PERMISSION_DENIED
    }

    private fun read(busyOnly: Boolean = false) =
        AndroidCalendarProvider.readCalendarPayloads(context, calendar, day, day, ZoneOffset.UTC, busyOnly)

    private val start = day.atTime(10, 0).toInstant(ZoneOffset.UTC).toEpochMilli()
    private fun oneEvent(columns: Array<out String>) = MatrixCursor(columns).apply {
        val values = mapOf(
            Instances.EVENT_ID to 17L, Instances.BEGIN to start, Instances.END to start + 3_600_000L,
            Events._ID to 17L, Events.DTSTART to start, Events.DTEND to start + 3_600_000L,
            Events.ALL_DAY to 0, Events.TITLE to "Dentist", Events.EVENT_LOCATION to "Office",
            Events.DESCRIPTION to "Private calendar note", Events.EVENT_TIMEZONE to "UTC",
            Events.CUSTOM_APP_URI to "https://example.org/private-event",
        )
        addRow(columns.map { values[it] })
    }

    @Test
    fun busyOnlyExcludesPrivateColumnsFromBothProviderQueries() {
        val requested = mutableSetOf<String>()
        provider.respond = { _, columns -> requested.addAll(columns); oneEvent(columns) }
        val busy = read(busyOnly = true).single()
        assertEquals(2, provider.queries)
        assertTrue(requested.intersect(setOf(Events.TITLE, Events.EVENT_LOCATION, Events.DESCRIPTION)).isEmpty())
        val item = (busy["events"] as List<*>).single() as Map<*, *>
        assertEquals("2026-11-26T10:00", item["starts"])
        assertTrue(item["title"] == null && item["place"] == null && item["notes"] == "")
        assertNull(item["link"])
        val normal = (read().single()["events"] as List<*>).single() as Map<*, *>
        assertEquals("Dentist", normal["title"])
        assertEquals("Office", normal["place"])
        assertEquals("Private calendar note", normal["notes"])
        assertEquals("https://example.org/private-event", normal["link"])
    }

    @Test
    fun retryingAProviderWriteWaitsForACompleteLinkLookup() {
        val write = CalendarWrite(
            "id", calendar.key, "homefellow://example/visit", "2026-11-26", "2026-11-27", true,
            null, "Dentist", null, null,
        )
        provider.respond = { _, _ -> throw SecurityException("Access changed") }
        assertNull(AndroidCalendarProvider.writeEvent(context, write))
        provider.respond = { _, _ -> null }
        assertNull(AndroidCalendarProvider.writeEvent(context, write))
        assertEquals(0, provider.inserted)
        provider.respond = { _, columns -> MatrixCursor(columns) }
        assertEquals("android-ev-42", AndroidCalendarProvider.writeEvent(context, write))
        provider.respond = { _, columns -> MatrixCursor(columns).apply { addRow(listOf(42L)) } }
        assertEquals("android-ev-42", AndroidCalendarProvider.writeEvent(context, write))
        assertEquals(1, provider.inserted)
    }

    @Test
    fun anIncompleteReadingIsNotADeletion() {
        provider.respond = { _, columns -> MatrixCursor(columns.filter { it != Instances.EVENT_ID }.toTypedArray()) }
        assertTrue(read().isEmpty())
        provider.respond = { _, columns -> if (Instances.EVENT_ID in columns) oneEvent(columns) else null }
        assertTrue(read().isEmpty())
        provider.respond = { _, columns -> if (Instances.EVENT_ID in columns) oneEvent(columns) else MatrixCursor(columns) }
        assertTrue(read().isEmpty())
    }

    @Test
    fun anInterruptedQueryCannotReportAnEmptyFinishedCalendar() {
        val empty = read().single()
        assertEquals(emptyList<Any>(), empty["events"])
        assertEquals(true, empty["finished"])
        assertEquals(1, provider.queries)
        provider.respond = { _, _ -> throw SecurityException("Permission changed") }
        assertTrue("Denied calendar was marked finished", read().none { it["finished"] == true })
        provider.respond = { _, _ -> null }
        assertTrue("Missing cursor was marked finished", read().none { it["finished"] == true })
        assertEquals(3, provider.queries)
    }
}
