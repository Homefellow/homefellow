package org.homefellow.app

import org.homefellow.app.today.CalendarRequests
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.Locale
import org.homefellow.app.core.AppSurface
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.HouseholdTime
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class HomeSnapshotTest {
    private val old = HomeState(
        phase = HomeState.Phase.Member, householdId = "riveras", thisDeviceId = "phone",
        thisPersonId = "sam", role = "adult", cannotChange = false, accessRevision = "member",
    )

    @Test fun finishingAnEarlierReadKeepsTheNewlyOpenedPage() {
        val snapshot = HomeSnapshot(old.access, HouseholdHeader(name = "The Riveras"), people = listOf(PersonSummary("sam", "Sam")))
        val editing = old.copy(entityStack = listOf("fridge"), pendingSearch = true, coreRevision = 7, selectedTab = AppTab.Home)
        val next = snapshot.project(editing, null)
        assertEquals("fridge", next.openEntityId)
        assertEquals(AppTab.Home, next.selectedTab)
        assertTrue(next.pendingSearch)
        assertEquals("Sam", next.person("sam")?.name)
        assertEquals(8L, next.coreRevision)
        assertEquals("The Riveras", next.household)
    }

    @Test fun aSwitchCannotGrantAccessAndNewIdsAndSurfacesStayUnavailable() {
        val header = HouseholdHeader.from(JSONObject("""{
          "apps":{"lists":true,"contacts":true,"photos":false},
          "app_access":{"lists":"board","contacts":"unknown","photos":"frame","other":"personal"},
          "can_manage_apps":"true"
        }"""))
        val next = HomeSnapshot(old.access, header).project(old, null)
        assertEquals(true, next.appAccess.enabled(BuiltInApp.Contacts))
        assertFalse(next.contactsEnabled)
        assertFalse(next.listsEnabled)
        assertTrue(next.deviceApps.active.isEmpty())
        assertEquals(AppSurface.Board, next.appAccess[BuiltInApp.Lists])
        assertEquals(AppSurface.Hidden, next.appAccess[BuiltInApp.Contacts])
        assertEquals(AppSurface.Hidden, next.appAccess[BuiltInApp.Chores])
        assertEquals(AppSurface.Frame, next.appAccess[BuiltInApp.Photos])
        assertFalse(next.appAccess.canManage)
        assertNull(BuiltInApp.from("other"))
    }

    @Test fun onlyExplicitBooleanFlagsExposeAppsAndUnsaidWeatherStaysUnsaid() {
        val header = HouseholdHeader.from(JSONObject("""{
          "apps":{"lists":true,"chores":"true","photos":null,"unknown":true},
          "time_zone":"America/Chicago","week_starts":"sunday","weather_lat":null
        }"""))
        val next = HomeSnapshot(old.access, header).project(old, null)
        assertEquals(true, next.appAccess.enabled(BuiltInApp.Lists))
        assertNull(next.appAccess.enabled(BuiltInApp.Chores))
        assertFalse(next.listsEnabled)
        assertFalse(next.choresEnabled || next.contactsEnabled || next.photosEnabled)
        assertEquals(ZoneId.of("America/Chicago"), next.timeZone)
        assertEquals("sunday", next.weekStarts)
        assertNull(next.weatherLat)
        assertNull(next.weatherPlace)
    }

    @Test fun calendarDestinationAndRemindersFollowTheHouseholdZoneAndChoices() {
        val reply = JSONObject("""{"household":{"time_zone":"America/Chicago","new_events_calendar":"shared",
            "apps":{"chores":true},"app_access":{"chores":"personal"}}}""")
        val header = HouseholdHeader.reading.decode(reply)
        assertEquals(ZoneId.of("America/Chicago"), header.timeZone)
        assertEquals(true, header.appAccess.enabled(BuiltInApp.Chores))
        assertEquals("shared", CalendarRequests.destination.decode(reply))
        reply.getJSONObject("household").put("new_events_calendar", JSONObject.NULL)
        assertNull(CalendarRequests.destination.decode(reply))
    }

    @Test fun formatCalendarAndHouseholdBoundariesExactlyAcrossBothClockChanges() {
        val zone = ZoneId.of("America/Chicago")
        for ((day, expected) in mapOf("2026-03-08" to 23L, "2026-11-01" to 25L)) {
            val date = LocalDate.parse(day)
            val start = date.atStartOfDay(zone)
            val a = HouseholdTime.moment(start)
            val b = HouseholdTime.moment(date.plusDays(1).atStartOfDay(zone))
            assertEquals(a, HouseholdTime.moment(start.toInstant()))
            assertTrue(a.endsWith(".000Z"))
            assertEquals(expected, java.time.Duration.between(Instant.parse(a), Instant.parse(b)).toHours())
        }
        assertEquals("sunday", HouseholdTime.weekStarts(Locale.US))
        assertEquals("monday", HouseholdTime.weekStarts(Locale.UK))
    }
}
