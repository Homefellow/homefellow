package org.homefellow.app.home

import java.time.Instant
import java.time.LocalDate
import org.homefellow.app.ask.AskRequests
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.refusalCode
import org.homefellow.app.family.ListsWords
import org.homefellow.app.screen.PersonKind
import org.homefellow.app.screen.ScreenReading
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class HomeReadsTest {
    private fun reply() = JSONObject("""{"lists":{
        "people":[{"id":"p","name":"Sam","lives_here":null},{"id":"j","name":"Jo","kind":"adult"},
                  {"id":"a","name":"Lee","kind":"adult","lives_here":false},{"id":"c","name":"Eli","kind":"child"}],
        "animals":[{"id":"b","name":"Biscuit","kind":"dog","picture":"dog-01"}],
        "vehicles":[{"id":"v","name":"The Honda"}],"appliances":[{"id":"partial","name":""}],
        "providers":[{"id":"h","name":"Sam"},{"id":"vet","name":"Old office","kind":"vet","left":{"on":"2026-03-01"}}],
        "gone":[{"id":"f","name":"The old car","entity_type":"vehicle","left":{"why":"sold"}}]
    }}""")

    @Test fun theSameReadingServesTheScreenTodayAskAndListVocabulary() {
        val colours = mapOf("b" to "teal")
        val lists = HomeReads.lists(colours).decode(reply())
        val spoken = AskRequests.household(colours).decode(reply())
        assertEquals(listOf("Sam", "Jo", "Lee", "Eli", "Biscuit", "The Honda", "Sam"), spoken.everyone)
        assertEquals(spoken.everyone.distinct(), ListsWords.everyoneNames(lists))
        assertFalse(spoken.hasVet)
        assertEquals("teal", spoken.animals.single().colour)
        assertEquals("animal", lists.animals.single().summary().kind)
        assertEquals("dog-01", lists.animals.single().summary().picture)
        assertEquals("partial", lists.appliances.single().id)
        assertEquals(HomeEntityType.Vehicle, lists.gone.single().entityType)
        val family = ScreenReading.orderChildrenByChart(ScreenReading.family(lists), listOf("c"))
        assertEquals(listOf("j", "p", "c", "b"), family.map { it.id })
        assertEquals(listOf(PersonKind.Adult, PersonKind.Other, PersonKind.Child, PersonKind.Animal), family.map { it.kind })
        assertNull(lists.people.first().summary().livesHere)
    }

    @Test fun pickedAndAutomaticColoursComeFromTheCurrentReply() {
        val palette = HomeReads.colours.decode(JSONObject("""{
            "choices":["teal","plum"], "colours":{"p":{"colour":"teal","picked":true},"q":"plum"}
        }"""))
        assertEquals(setOf("p"), palette.picked)
        assertEquals("plum", palette.words["q"])
        assertEquals(listOf("teal", "plum"), palette.choices)
        unreadable { HomeReads.colours.decode(JSONObject("""{"colours":{"p":{"colour":"teal","picked":"true"}},"choices":[]}""")) }
    }

    @Test fun doNotCoerceIdentityOrInventAnAdultWhenAReadingIsBroken() {
        val request = HomeReads.lists()
        for ((field, value) in listOf("id" to 1, "name" to 3, "kind" to true, "lives_here" to "false",
            "id" to "v", "entity_type" to "animal", "entity_type" to "unknown", "left" to 0)) {
            val bad = reply()
            bad.getJSONObject("lists").getJSONArray("people").getJSONObject(0).put(field, value)
            unreadable { request.decode(bad) }
        }
        val missing = reply()
        missing.getJSONObject("lists").remove("vehicles")
        unreadable { request.decode(missing) }
    }

    @Test fun provenanceRetainsTheEntryHouseholdDayAndAnUnnamedPerson() {
        val request = HomeReads.setBy("event", "e", "note")
        assertEquals(mapOf("table" to "event", "row" to "e", "column" to "note"), request.fields)
        val reading = JSONObject("""{"set_by":{"by":{"entity":"p","name":null},"how":"calendar","actor":"calendar:c",
            "entry":"s","on":"2026-03-08","at":"2026-03-09T02:01:00.000Z"}}""")
        val set = requireNotNull(request.decode(reading))
        assertEquals("s", set.entry)
        assertEquals("p", set.person)
        assertNull(set.name)
        assertEquals("calendar:c", set.actor)
        assertEquals(LocalDate.of(2026, 3, 8), set.on)
        assertEquals(Instant.parse("2026-03-09T02:01:00Z"), set.at)
        assertTrue(set.how == "calendar")
        assertNull(request.decode(JSONObject("""{"set_by":null}""")))
        reading.getJSONObject("set_by").put("on", "2026-03-40")
        unreadable { request.decode(reading) }
        unreadable { request.decode(JSONObject()) }
    }

    private fun unreadable(read: () -> Any?) {
        try {
            read()
            fail("Expected an unreadable reply")
        } catch (failure: CoreRefusal) {
            assertEquals(RefusalCode.Unreadable, failure.refusalCode)
        }
    }
}
