package org.homefellow.app.home

import org.homefellow.app.core.CoreRefusal
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class HomeLookupTest {
    private fun provider() = JSONObject()
        .put("id", "clinic").put("entity_type", "provider").put("kind", "vet")
        .put("name", "Valley Vets").put("matched", "vet").put("score", 100).put("gone", false)

    private fun reply(vararg rows: JSONObject) = JSONObject().put("found", JSONArray(rows.toList()))

    @Test fun keepsKnownEntitiesWithoutOfferingNewKindsAsPeople() {
        val hits = decodeHomeHits(reply(provider(), provider().put("id", "garden").put("entity_type", "garden")))
        val hit = hits.single()
        assertEquals(HomeEntityType.Provider, hit.entityType)
        assertEquals("clinic", hit.id)
        assertEquals("vet", hit.matched)
        assertEquals(100, hit.score)
        assertEquals(emptyList<HomeSearchHit>(), decodeHomeHits(reply()))
    }

    @Test fun malformedResultsAreNeitherAnEmptySearchNorAnEditableRow() {
        for (bad in listOf(
            JSONObject(), reply(provider(), provider()), reply(provider().put("id", "")),
            reply(provider().put("gone", "false")), reply(provider().put("name", JSONObject.NULL)),
            reply(provider().put("score", "99")), reply(provider().put("score", 101)),
        )) {
            assertThrows(CoreRefusal::class.java) { decodeHomeHits(bad) }
        }
    }
}
