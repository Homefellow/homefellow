package org.homefellow.app.setup

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class InviteLinkTest {
    @Test
    fun onlyAnUnambiguousInviteCanOpenJoin() {
        val publicLinks = InvitationLinks("homefellow")
        val stream = requireNotNull(javaClass.getResourceAsStream("/invite-links.json"))
        val examples = stream.bufferedReader().use { JSONObject(it.readText()) }
        val code = examples.getString("invite")
        for (group in listOf("accept", "reject")) {
            val links = examples.getJSONArray(group)
            val expected = if (group == "accept") code else null
            for (i in 0 until links.length()) {
                assertEquals("$group example $i", expected, publicLinks.parse(links.getString(i)))
            }
        }
        assertNull(publicLinks.parse("a".repeat(publicLinks.LONGEST) + " " + code))
    }
}
