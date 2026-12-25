package org.homefellow.app.core

import org.homefellow.app.settings.matchesRelay
import org.homefellow.app.setup.InvitationLinks
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class EnrollmentTest {
    private val test = "https://mail.example.test"
    private val other = "https://elsewhere.example.test"
    private val isolated = Enrollment(test)
    private fun ticket(address: String) =
        "hf1-0123456789abcdef0123456789abcdef-abcdefghijklmnopqrstuvwxyz234567-${address.encodeToByteArray().toHexString()}"

    private fun join(address: String) = JSONObject().put("do", "join").put("invite", ticket(address))

    @Test
    fun onlyLinksFromThisBuildOpenAndTheTicketMustMatchEvenIfRepasted() {
        for (scheme in listOf("homefellow-dev", "homefellow-staging")) {
            val links = InvitationLinks(scheme)
            val invite = ticket(test)
            assertEquals(invite, links.parse("Join the Riveras\n${links.url(invite)}"))
            assertNull(links.parse("https://homefellow.org/join#$invite"))
            assertNull(links.parse("homefellow://join?invite=$invite"))
            val otherChannel = if (scheme == "homefellow-dev") "homefellow-staging" else "homefellow-dev"
            assertNull(links.parse("$otherChannel://join?invite=$invite"))
            for (value in listOf(ticket(other), links.url(ticket(other)))) {
                val pasted = JSONObject().put("do", "join").put("invite", links.parse(value))
                val failure = assertThrows(CoreRefusal::class.java) { isolated.check(pasted) }
                assertEquals("bad_invite", failure.code)
            }
        }
        isolated.check(join(test))
        isolated.check(join(test).put("invite", ticket(test).uppercase()))
        Enrollment(null).check(join(other))
        assertThrows(CoreRefusal::class.java) { Enrollment("").check(join(test)) }
        assertThrows(CoreRefusal::class.java) { isolated.check(join(other).put("shared", true)) }
    }

    @Test
    fun independentLinksUseOnlyTheirHostSchemeAndMailbox() {
        val links = InvitationLinks("riveras", "join.example.org", isolated::allowsInvite)
        val invite = ticket(test)
        assertEquals(invite, links.parse(invite))
        assertEquals("riveras://join?invite=$invite", links.url(invite))
        assertEquals(invite, links.parse("Join the Riveras\n${links.url(invite)}"))
        for (path in listOf("/join", "/join/")) {
            val url = "https://join.example.org$path"
            assertEquals(invite, links.parse("$url#$invite"))
            assertEquals(invite, links.parse("$url?invite=$invite"))
            assertNull(links.parse("$url?invite=$invite#$invite"))
            assertNull(links.parse("$url?invite=$invite&%69nvite=$invite"))
            assertNull(links.parse("$url#${ticket(other)}"))
        }
        for (authority in listOf("homefellow.org", "join.example.org.evil", "join.example.org:456",
            "join.example.org.", "sam@join.example.org", "join.example.org@evil.test")) {
            assertNull(links.parse("https://$authority/join/#$invite"))
        }
        assertNull(links.parse("homefellow://join?invite=$invite"))
        assertNull(links.parse("https://join.example.org/joined#$invite"))
        assertNull(links.parse(ticket(other)))
    }

    @Test
    fun recoveryIncludingKeptKeysAndStartingRequireAnExplicitMailbox() {
        for (operation in listOf("start", "recover")) {
            val request = JSONObject().put("do", operation).put("mailbox", JSONObject.NULL)
            assertThrows(CoreRefusal::class.java) { isolated.check(request) }
            isolated.check(request.put("mailbox", test))
            request.put("mailbox", other)
            assertThrows(CoreRefusal::class.java) { isolated.check(request) }
            Enrollment(null).check(request)
            assertThrows(CoreRefusal::class.java) { Enrollment("").check(request.put("mailbox", "")) }
        }
    }

    @Test
    fun sealedInvitesRequireTheCheckedTransportAndWatchesUseTheSameServer() {
        val near = JSONObject().put("do", "join_near").put("invite_sealed", "sealed")
        isolated.check(near)
        assertTrue(isolated.allowsPost("$test/v1/join"))
        assertTrue(isolated.allowsPost("$test/v1/recovery/use"))
        assertTrue(isolated.allowsPost("$test/v1/copy/invite/get"))
        assertTrue(isolated.allowsWatch("wss://mail.example.test/v1/watch"))
        assertFalse(isolated.allowsWatch("wss://elsewhere.example.test/v1/watch"))
        for (wrong in listOf(other, "$test.more", "$test@elsewhere.example.test", "$test/v1/..", "$test?x", "$test#x")) {
            assertFalse(isolated.allowsPost("$wrong/v1/join"))
        }
        val local = Enrollment("http://localhost:1234")
        local.check(join("http://localhost:1234"))
        assertTrue(local.allowsWatch("ws://localhost:1234/v1/watch"))
        assertThrows(CoreRefusal::class.java) { local.check(near) }
        assertThrows(CoreRefusal::class.java) { Enrollment("").check(near) }
        assertTrue(Enrollment(null).allowsPost("$other/v1/join"))
        assertTrue(Enrollment(null).allowsWatch("wss://elsewhere.example.test/v1/watch"))
    }

    @Test
    fun onlyTheExplicitMatchingRelayCanBeDialed() {
        fun code(json: String) = "hfnear2:" + java.util.Base64.getUrlEncoder().withoutPadding()
            .encodeToString(json.encodeToByteArray())
        for (expected in listOf("none", test)) {
            assertTrue(matchesRelay(code("""{"r":"$expected"}"""), expected))
            assertFalse(matchesRelay(code("{}"), expected))
            assertFalse(matchesRelay(code("""{"r":"$other"}"""), expected))
            assertFalse(matchesRelay("hfnear2:!", expected))
        }
    }
}
