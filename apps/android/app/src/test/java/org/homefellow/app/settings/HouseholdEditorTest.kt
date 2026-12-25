package org.homefellow.app.settings

import kotlinx.coroutines.runBlocking
import org.homefellow.app.home.HouseholdChange
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class HouseholdEditorTest {
    @Test fun ambiguousReceiptReusesTheSameRequestUntilAcknowledgementOrAnotherEdit() = runBlocking {
        val tokens = mutableListOf<String>()
        val failures = mutableListOf<String>()
        val day = HouseholdChange.weekStarts("sunday")
        lateinit var editor: HouseholdEditor
        editor = HouseholdEditor { request ->
            tokens += request.token
            assertFalse(editor.save(day) { failures += it })
            val id = if (tokens.size == 2) "household" else "member"
            request.decode(JSONObject().put("ok", true).put("id", id).put("entry", JSONObject.NULL))
        }
        assertFalse(editor.save(day) { failures += it })
        assertTrue(editor.save(HouseholdChange.weekStarts("sunday")) { failures += it })
        assertFalse(editor.save(day) { failures += it })
        assertFalse(editor.save(HouseholdChange.weekStarts("monday")) { failures += it })
        assertEquals(4, tokens.size)
        assertEquals(tokens[0], tokens[1])
        assertNotEquals(tokens[1], tokens[2])
        assertNotEquals(tokens[2], tokens[3])
        assertEquals(3, failures.size)
    }
}
