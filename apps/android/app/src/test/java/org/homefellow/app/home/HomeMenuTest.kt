package org.homefellow.app.home

import org.homefellow.app.core.CoreRefusal
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class HomeMenuTest {
    @Test fun aMenuKeepsItsStableKeysAndCannotOfferAnUnidentifiedChoice() {
        val reasons = HomeReads.goneReasons(HomeEntityType.Vehicle)
        assertEquals(mapOf("type" to "vehicle"), reasons.fields)
        val detail = HomeReads.choices("fuel")
        assertEquals(mapOf("entry" to "fuel"), detail.fields)
        for (request in listOf(reasons, detail)) {
            fun menu(rows: String) = request.decode(JSONObject("""{"choices":$rows}"""))
            assertTrue(menu("[]").isEmpty())
            assertEquals(listOf(HomeChoice("a", "First"), HomeChoice("b", "Second")),
                menu("""[{"id":"a","label":"First","future":1},{"id":"b","label":"Second"}]"""))
            for (bad in listOf(
                "null", "[true]", """[{"id":"a"}]""", """[{"id":0,"label":"First"}]""",
                """[{"id":"a","label":"First"},{"id":"a","label":"Second"}]""",
            )) {
                assertTrue(bad, runCatching { menu(bad) }.exceptionOrNull() is CoreRefusal)
            }
        }
    }
}
