package org.homefellow.app.family

import org.homefellow.app.core.CoreRefusal
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ListReadsTest {
    private fun packing() = JSONObject("""
        {"id":"camp","name":"Camping","groceries":false,"made":true,"private":false,
         "to_get":[{"id":"tent","text":"Tent","ticked":false,"added":null}],
         "ticked":[],"chips":["Torch"]}
    """.trimIndent())

    private fun refused(read: () -> Any) {
        val error = runCatching { read() }.exceptionOrNull()
        assertTrue(error is CoreRefusal)
        assertEquals("unreadable", (error as CoreRefusal).code)
    }

    @Test fun readAndRetryKeepTheSameTargetEvenBeforeGroceriesIsMade() {
        val query = ListReads.list("camp")
        val list = packing()
        val reply = JSONObject().put("list", list)
        assertEquals("camp", query.decode(reply).id)
        refused { ListReads.list("other").decode(reply) }
        refused { query.decode(list) }
        list.put("made", false)
        refused { query.decode(reply) }
        list.put("groceries", true).put("to_get", JSONArray())
        assertTrue(query.decode(reply).groceries)
        val request = ListChanges.add("camp", listOf("Milk"))
        assertEquals(query.fields["list"], request.fields["list"])
        assertEquals(listOf("Milk"), request.fields["texts"])
        refused { request.decode(JSONObject("""{"ok":true,"id":"milk"}""")) }
        refused { request.decode(JSONObject("""{"ok":true,"id":"milk","entry":1}""")) }
    }

    @Test fun aBadSummaryDoesNotChooseBetweenTwoDifferentGroceries() {
        val row = packing().put("groceries", true).put("to_get", 1).put("added_by", JSONArray())
        val lists = JSONArray().put(row)
        val reply = JSONObject().put("lists", lists)
        assertTrue(ListReads.summaries.decode(reply).single().groceries)
        lists.put(JSONObject(row.toString()).put("id", "other"))
        refused { ListReads.summaries.decode(reply) }
        lists.put(1, row)
        refused { ListReads.summaries.decode(reply) }
        refused { ListReads.summaries.decode(JSONObject()) }
    }

    @Test fun anItemCannotBeOpenAndTickedAtOnce() {
        val list = packing().put("ticked", JSONArray("""[{"id":"tent","text":"Tent","ticked":true}]"""))
        refused { ListsJson.parseListView(list) }
        val wrong = packing()
        wrong.getJSONArray("to_get").getJSONObject(0).put("ticked", true)
        refused { ListsJson.parseListView(wrong) }
    }

    @Test fun unreadablePrivacyAndInventedIdentitiesDoNotBecomeSharedRows() {
        refused { ListsJson.parseListView(packing().put("private", 1)) }
        refused { ListsJson.parseListView(packing().put("id", JSONObject.NULL)) }
        refused { ListsJson.parseListView(packing().put("to_get", "not items")) }
        refused { ListsJson.parseListView(packing().put("chips", JSONArray().put(1))) }
    }
}
