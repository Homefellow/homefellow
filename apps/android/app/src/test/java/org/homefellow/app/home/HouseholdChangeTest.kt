package org.homefellow.app.home

import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.WeatherPlaceResult
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class HouseholdChangeTest {
    @Test fun aTownDoesNotOverwriteTheChosenUnit() {
        val place = WeatherPlaceResult("town", "Chicago", "IL", null, 41.8781, -87.6298)
        val fields = mapOf("weather_place" to "Chicago, IL", "weather_lat" to "41.88", "weather_lon" to "-87.63")
        assertEquals(fields, HouseholdChange.weather(place, null).fields())
        assertEquals(fields + ("weather_unit" to "f"), HouseholdChange.weather(place, "f").fields())
        assertEquals(fields.mapValues { null }, HouseholdChange.clearWeather().fields())
    }

    @Test fun noneIsAnAnswerAndAnAbsentKeyLeavesTheListAlone() {
        val save = HomeRequests.setHousehold(HouseholdChange.lists(people = ListAnswer.Unknown, animals = ListAnswer.None))
        assertEquals(mapOf("people_list" to "unknown", "animals_list" to "none"), save.fields["change"])
    }

    @Test fun onlyAcceptAcknowledgementOfThisHousehold() {
        val edit = HouseholdChange.name("  Riveras  ")
        val save = HomeRequests.setHousehold(edit)
        assertEquals(mapOf("name" to "Riveras"), save.fields["change"])
        assertNotEquals(save.token, HomeRequests.setHousehold(edit).token)
        val reply = JSONObject("""{"ok":true,"id":"household","entry":null}""")
        val saved = save.decode(reply)
        assertNull(saved.entry)
        assertFalse(saved.repeated)
        assertThrows(CoreRefusal::class.java) { save.decode(reply.put("id", "wrong")) }
        reply.put("id", "household").remove("entry")
        assertThrows(CoreRefusal::class.java) { save.decode(reply) }
    }
}
