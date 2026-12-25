package org.homefellow.app.today

import java.time.LocalDate
import java.time.ZoneId
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.SavedEntry
import org.homefellow.app.core.ShownAs
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class CalendarRequestsTest {
    @Test
    fun eventChangesKeepTheReviewedPeopleAndSeriesAndRejectAnUnusableSheet() {
        val version = "1".repeat(64)
        val get = EventRequests.read("e", null)
        val item = JSONObject(
            """{"event":"e","title":"Trip","starts":"2026-12-19","ends":"2026-12-22","all_day":true,
                "gone":false,"repeats":true,"for_whom":[{"entity":"nora"}],"place":"Shop"}""",
        )
        val event = JSONObject("""{"edit_revision":"$version","own":true,"skipped":false,"can_change":true}""").put("item", item)
        val reply = JSONObject().put("event", event)
        val view = get.decode(reply)
        val draft = EventCreation("Visit", "2026-12-19", "2026-12-22", allDay = true, whom = listOf("eli"))
        val update = EventRequests.edit(view, draft, repeatChosen = false)
        assertEquals(mapOf("event" to "e", "revision" to version, "for" to listOf("eli"),
            "change" to mapOf("title" to "Visit", "place" to null)), update.fields)
        assertEquals(version, EventRequests.remove(view).fields["revision"])
        assertEquals(version, EventRequests.note(view, "Leash").fields["revision"])
        assertEquals(version, EventRequests.whom(view, emptyList()).fields["revision"])
        assertThrows(IllegalArgumentException::class.java) {
            EventRequests.edit(view, draft.copy(ends = "2026-12-23"), repeatChosen = false)
        }
        val changed = EventRequests.edit(view, draft.copy(ends = "2026-12-23", repeats = "FREQ=WEEKLY"), repeatChosen = true)
        val time = (changed.fields["change"] as Map<*, *>)["time"] as Map<*, *>
        assertEquals("FREQ=WEEKLY", time["repeats"])
        assertThrows(CoreRefusal::class.java) {
            update.decode(JSONObject("""{"ok":true,"id":"other","entry":"entry"}"""))
        }
        assertThrows(CoreRefusal::class.java) { EventRequests.read("other", null).decode(reply) }
        for ((field, invalid) in listOf("edit_revision" to "", "own" to 1, "can_change" to "true")) {
            val old = event.get(field)
            event.put(field, invalid)
            assertThrows(CoreRefusal::class.java) { get.decode(reply) }
            event.put(field, old)
        }
        item.put("for_whom", org.json.JSONArray("""[{"entity":1}]"""))
        assertThrows(CoreRefusal::class.java) { get.decode(reply) }
    }

    @Test
    fun oneBookingUsesAStableEventDeliveryAndChecksTheWriteBeforeUsingIt() {
        val form = EventCreation(
            "Grooming", "2026-12-19", "2026-12-19", allDay = true, whom = listOf("biscuit"),
            booking = AppointmentBooking("groom", "round"),
        )
        val delivery = EventDelivery()
        val request = delivery.request(form)
        assertEquals(request.token, delivery.request(form.copy()).token)
        assertEquals(mapOf("todo" to "groom", "revision" to "round"), request.fields["booking"])
        assertEquals(listOf("biscuit"), request.fields["for"])
        assertFalse(request.fields.containsKey("draft"))
        assertTrue(request.token != delivery.request(form.copy(booking = AppointmentBooking("groom", "next"))).token)
        assertThrows(IllegalArgumentException::class.java) { AppointmentBooking("groom", "") }
        val reply = JSONObject("""{"ok":true,"event":"e","entry":"entry","write":null}""")
        assertEquals("e", request.decode(reply).event)
        val write = JSONObject("""{"event":"other","calendar":"c","calendar_key":"k","link":"l"}""")
        assertThrows(CoreRefusal::class.java) { request.decode(reply.put("write", write)) }
        write.put("event", "e")
        assertEquals("e", request.decode(reply).write?.event)
        reply.remove("write")
        assertThrows(CoreRefusal::class.java) { request.decode(reply) }
        reply.put("write", JSONObject.NULL).put("entry", JSONObject.NULL)
        assertThrows(CoreRefusal::class.java) { request.decode(reply) }
    }

    @Test
    fun aSharingChoiceRequiresAReceiptAndAnExplicitKnownValue() {
        val change = CalendarRequests.share("work", ShownAs.BusyOnly)
        assertEquals("busy_only", change.fields["shown_as"])
        assertEquals(SavedEntry(null, false), change.decode(JSONObject("""{"ok":true,"entry":null}""")))
        for (invalid in listOf("""{"ok":true}""", """{"ok":true,"entry":" "}""", """{"ok":true,"entry":null,"repeated":0}""")) {
            assertThrows(CoreRefusal::class.java) { change.decode(JSONObject(invalid)) }
        }
        val read = CalendarRequests.sharing("work")
        assertEquals(ShownAs.Off, read.decode(JSONObject("""{"shown_as":"off"}""")))
        assertThrows(CoreRefusal::class.java) { read.decode(JSONObject()) }
        for (bad in listOf("UNKNOWN", false, "Busy_Only", "", JSONObject.NULL)) {
            assertThrows(CoreRefusal::class.java) { read.decode(JSONObject().put("shown_as", bad)) }
        }
        assertEquals(ShownAs.Everything, ShownAs.stored(null))
        assertEquals(ShownAs.Off, ShownAs.stored("UNKNOWN"))
    }

    @Test
    fun aMatchNamesAnOfferedCalendarExactlyOnceAndLinksConfirmBothKeys() {
        val offered = DeviceCalendar("work", 4, "Work", "Sam", "local", null, true)
        val read = CalendarRequests.matches(listOf(offered))
        val valid = """{"key":"work","calendar":"c","restore_from":"old"}"""
        val match = read.decode(JSONObject("""{"matches":[$valid]}""")).single()
        assertEquals("old", match.restoreFrom)
        assertFalse(CalendarRequests.takeOver("c", "work").fields.containsKey("restore_from"))
        assertEquals("old", CalendarRequests.takeOver("c", "work", match.restoreFrom).fields["restore_from"])
        for (bad in listOf(valid.replace("work", "other"), valid.replace("\"old\"", "null"), "$valid,$valid")) {
            assertThrows(CoreRefusal::class.java) { read.decode(JSONObject("""{"matches":[$bad]}""")) }
        }
        val link = CalendarRequests.link("c", "work")
        assertThrows(CoreRefusal::class.java) { link.decode(JSONObject("""{"key":"home","calendar":"c"}""")) }
        link.decode(JSONObject(valid))
    }

    @Test
    fun invalidVisibilityAndFlagsCannotSelectAPersonalCalendar() {
        val read = CalendarRequests.calendars
        val valid = """{"id":"a","sent_here":true,"sender_removed":false}"""
        val legacy = read.decode(JSONObject("""{"calendars":[$valid]}""")).single()
        assertNull(legacy.shownAs)
        assertTrue(legacy.sentHere)
        for (bad in listOf(valid.replace("true", "\"true\""), "$valid,$valid", valid.dropLast(1) + ""","shown_as":"new"}""")) {
            assertThrows(CoreRefusal::class.java) { read.decode(JSONObject("""{"calendars":[$bad]}""")) }
        }
        assertThrows(CoreRefusal::class.java) { CalendarRequests.written("a", "s").decode(JSONObject("""{"state":"written","event":"a","source_id":"different"}""")) }
        assertThrows(CoreRefusal::class.java) { CalendarRequests.takeReading(emptyMap()).decode(JSONObject("""{"taken":true}""")) }
    }

    @Test
    fun aBusyItemNeverCarriesPersonalDetailsIntoAnyAgenda() {
        val date = LocalDate.parse("2026-11-26")
        val query = CalendarRequests.agenda(date, date, ZoneId.of("UTC"))
        val item = JSONObject(
            """{"event":"e","starts":"$date","ends":"$date","all_day":true,"title":"Dentist","place":"Office",
               "note":"Family note","calendar_notes":"Private","calendar_notes_cut":true,"calendar":{"id":"work","busy_only":true}}""",
        )
        fun read() = query.decode(JSONObject("""{"agenda":{"items":[$item]}}""")).items.single()
        val busy = read()
        assertTrue(busy.isBusyOnly)
        assertNull(busy.title)
        assertNull(busy.place)
        assertNull(busy.note)
        assertNull(busy.calendarNotes)
        assertTrue(!busy.calendarNotesCut)
        item.put("all_day", false)
        assertThrows(CoreRefusal::class.java) { read() }
        item.put("all_day", true)
        for (malformed in listOf("hidden", JSONObject(), JSONObject("""{"busy_only":true}"""))) {
            item.put("calendar", malformed)
            assertThrows(CoreRefusal::class.java) { read() }
        }
    }

    @Test
    fun localMidnightsRespectBothChicagoTransitions() {
        val zone = ZoneId.of("America/Chicago")
        for ((date, end, start) in listOf(Triple("2026-03-08", "05", "06"), Triple("2026-11-01", "06", "05"))) {
            val day = LocalDate.parse(date)
            val query = CalendarRequests.agenda(day, day, zone)
            assertEquals(date + "T" + start + ":00:00.000Z", query.fields["from"])
            assertEquals(day.plusDays(1).toString() + "T" + end + ":00:00.000Z", query.fields["to"])
            assertThrows(CoreRefusal::class.java) { query.decode(JSONObject("""{"agenda":{}}""")) }
            val malformed = """{"event":"s","starts":"$date","ends":"$date","all_day":true,"calendar":{"id":"work","busy_only":"yes"}}"""
            assertThrows(CoreRefusal::class.java) { query.decode(JSONObject("""{"agenda":{"items":[$malformed]}}""")) }
        }
    }
}
