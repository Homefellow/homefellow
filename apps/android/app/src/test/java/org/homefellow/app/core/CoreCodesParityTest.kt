package org.homefellow.app.core

import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Compare every compiled Rust wire word with the live Kotlin decoder.
 * The Rust contract test checks the manifest against Code::ALL. */
class CoreCodesParityTest {

    private fun refusalWords(): List<String> {
        val manifest = listOf(File("../.."), File("../../.."), File("."))
            .map { File(it, "crates/commands/contract.json") }
            .first { it.isFile }
        val names = JSONObject(manifest.readText()).getJSONArray("refusals")
        return List(names.length()) { names.getString(it) }
    }

    @Test
    fun everyRustRefusalCodeMapsToKnownTypedRefusalCode() {
        val rustWireCodes = refusalWords()
        assertEquals(rustWireCodes.size, rustWireCodes.toSet().size)
        assertEquals(rustWireCodes.size, RefusalCode.ALL.size)
        assertTrue(RefusalCode.fromWire("newer_code") is RefusalCode.Unknown)
        assertTrue(rustWireCodes.containsAll(listOf("keys", "storage", "damaged_keys", "damaged_store")))

        val unknown = mutableListOf<String>()
        for (word in rustWireCodes) {
            val parsed = RefusalCode.fromWire(word)
            if (parsed is RefusalCode.Unknown) {
                unknown += word
            } else {
                assertEquals(word, parsed.wire)
            }
        }
        assertTrue("Unmapped Rust refusal codes: $unknown", unknown.isEmpty())

        val kotlinWires = RefusalCode.ALL.map { it.wire }.toSet()
        assertEquals("Kotlin RefusalCode.ALL wire set must equal Rust's set", rustWireCodes.toSet(), kotlinWires)
    }

    @Test
    fun inviteRefusalsHandleMailboxDetailErrorAccurately() {
        val expected = "This invite has been used or has run out. Ask for a new one."

        for (mailboxErr in listOf("ticket_used", "expired", "unknown_ticket")) {
            val refusal = CoreRefusal(
                code = "refused",
                message = "the mailbox refused: $mailboxErr",
                detail = JSONObject("""{"error":"$mailboxErr"}"""),
            )
            assertEquals(RefusalCode.Refused, refusal.refusalCode)
            assertEquals(mailboxErr, refusal.mailboxSaid)
            assertEquals(expected, refusal.friendlyMessage())
            assertEquals(expected, refusal.words(CoreAction.Joining))
        }

        // Hallucinated legacy invite codes are NOT valid Rust codes and must map to Unknown.
        assertTrue(RefusalCode.fromWire("invite_expired") is RefusalCode.Unknown)
        assertTrue(RefusalCode.fromWire("invite_used") is RefusalCode.Unknown)
    }

    @Test
    fun unverifiedChoreRefusesBothWaysToMergePeople() {
        val reason = CoreRefusal("chore_origin_unknown", "internal", null)
        val expected = "These people are still separate. We couldn't verify where some chore stars came from. Let your devices catch up, then review the chore chart."
        assertEquals(RefusalCode.ChoreOriginUnknown, reason.refusalCode)
        assertEquals(expected, reason.friendlyMessage())
        assertEquals(expected, reason.words(CoreAction.Saving))
    }

    @Test
    fun contextAwareWordsAndDetailExtractorsMatchDesign() {
        val noAnswer = CoreRefusal("no_answer", "timeout", null)
        assertTrue(noAnswer.refusalCode.isNoConnection)
        assertEquals("Joining needs a connection. Try again when you're online.", noAnswer.words(CoreAction.Joining))
        assertNull(noAnswer.words(CoreAction.Saving))

        val badInvite = CoreRefusal("bad_invite", "bad", null)
        assertEquals("That isn't a Homefellow invite.", badInvite.words(CoreAction.Joining))

        val looksLike = CoreRefusal("looks_like_calendar", "match", JSONObject("""{"calendar":"cal-123"}"""))
        assertEquals("cal-123", looksLike.looksLikeCalendarId)

        val codeWait = CoreRefusal("code_wait", "wait", JSONObject("""{"seconds":45}"""))
        assertEquals(45, codeWait.waitSeconds)
        assertEquals("Too many tries. Try again in 45 seconds.", codeWait.friendlyMessage())

        val codeWaitMin = CoreRefusal("code_wait", "wait", JSONObject("""{"seconds":90}"""))
        assertEquals("Too many tries. Try again in 2 minutes.", codeWaitMin.friendlyMessage())

        assertEquals(
            "That question is too long. Try a shorter one.",
            CoreRefusal("ask_question_too_long", "ask refused: ask_question_too_long", null).friendlyMessage(),
        )

        val storageFull = CoreRefusal("storage", "database or disk is full", null)
        assertTrue(storageFull.friendlyMessage().contains("out of space"))
        assertFalse(CoreRefusal("other", "raw", null).refusalCode.isNoConnection)

        // friendlyMessage() must never leak raw Rust internal strings on generic/storage/refused errors.
        val rawStorage = CoreRefusal("storage", "sqlite error 11: database disk image is malformed", null)
        assertFalse(rawStorage.friendlyMessage().contains("sqlite"))
        val rawOther = CoreRefusal("other", "panicked at crates/core/src/store.rs:42", null)
        assertFalse(rawOther.friendlyMessage().contains("crates/core"))
        val rawRefused = CoreRefusal("refused", "mailbox internal trace xyz", null)
        assertFalse(rawRefused.friendlyMessage().contains("trace xyz"))

        // Upgrade / maintenance / schema_too_new copy.
        assertTrue(CoreRefusal("schema_too_new", "schema 2 > 1", null).friendlyMessage().contains("Update Homefellow"))
        assertTrue(CoreRefusal("rules_version_lower", "rules 2 > 1", null).friendlyMessage().contains("Update Homefellow"))
        assertTrue(
            CoreRefusal("refused", "upgrade", JSONObject("""{"error":"upgrade_required"}"""))
                .friendlyMessage()
                .contains("Update Homefellow"),
        )
        assertTrue(
            CoreRefusal("refused", "maint", JSONObject("""{"error":"maintenance"}"""))
                .friendlyMessage()
                .contains("paused for a little while"),
        )
    }
}
