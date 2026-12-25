package org.homefellow.app.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class SyncRequestsTest {
    private fun read(extra: String) =
        SyncRequests.sync.decode(JSONObject("""{"sent":[],"received":[],$extra}"""))

    @Test fun syncRequestsOnlyTheDeliveryReport() {
        assertEquals(mapOf("include_hash" to false), SyncRequests.sync.fields)
    }

    @Test fun aMembershipChangeArrivedEvenThoughTheMailboxPaused() {
        val input = requireNotNull(javaClass.getResourceAsStream("/sync.json"))
        val report = SyncRequests.sync.decode(JSONObject(input.bufferedReader().use { it.readText() }))
        assertTrue(report.membershipChanged)
        assertTrue(report.isMaintenance)
        assertEquals(42, report.retryAfterSeconds)
        assertFalse(report.mayTransferFiles)
    }

    @Test fun retryDelayUsesTheMailboxFieldIncludingZeroAndExplicitNull() {
        val pause = read(""""stopped":{"reason":"maintenance","retry_after_secs":42,"retry_after_seconds":1}""")
        assertTrue(pause.isMaintenance)
        assertEquals(42, pause.retryAfterSeconds)
        assertFalse(pause.mayTransferFiles)
        assertNull(read(""""stopped":{"reason":"maintenance","retry_after_secs":null,"retry_after_seconds":1}""").retryAfterSeconds)
        assertEquals(0, read(""""stopped":{"reason":"maintenance","retry_after_seconds":0}""").retryAfterSeconds)
        assertEquals("2", read(""""stopped":{"reason":"upgrade_required","min_version":"2"}""").minVersion)
        assertTrue(read(""""offline":true""").isOfflineStop)
    }

    @Test fun aContinuationKeepsEarlierMembershipEntriesAndFilesButUsesTheLastStop() {
        val first = SyncRequests.sync.decode(
            JSONObject("""{"sent":["e"],"received":["f"],"events":[{"type":"joined"}],"stopped":{"reason":"more_to_do"}}"""),
        ).copy(fetchedFiles = 2)
        assertTrue(first.mayTransferFiles)
        val second = SyncRequests.sync.decode(JSONObject("""{"sent":2,"received":0,"events":[]}"""))
        val delivered = second.after(first)
        assertEquals(SyncSummary(3, 1, 2, true), delivered)
        val paused = read(""""stopped":{"reason":"maintenance","retry_after_secs":7}""").after(delivered)
        assertEquals(7, paused.retryAfterSeconds)
        assertTrue(paused.membershipChanged)
        assertFalse(paused.mayTransferFiles)
        assertThrows(CoreRefusal::class.java) { first.after(second.copy(sent = Int.MAX_VALUE)) }
    }

    @Test fun newStopReasonsArePreservedWithoutStartingFileTransfers() {
        for (name in listOf("joined", "removed", "this_device_removed", "recovery_changed")) {
            assertTrue(read(""""events":[{"type":"$name"}]""").membershipChanged)
        }
        assertFalse(read(""""events":[{"type":"future"}]""").membershipChanged)
        for (reason in listOf(
            "no_answer", "offline", "wait_until", "removed", "not_a_member", "upgrade_required",
            "maintenance", "household_gone", "unreadable_response", "recovery_refused", "future",
        )) {
            val report = read(""""stopped":{"reason":"$reason"}""")
            assertEquals(reason, report.stoppedReason)
            assertFalse(report.mayTransferFiles)
            assertEquals(reason in listOf("no_answer", "offline", "wait_until"), report.isOfflineStop)
        }
        assertTrue(read(""""stopped":null""").mayTransferFiles)
    }

    @Test fun malformedReportsNeverDecodeAsQuietRounds() {
        for (broken in listOf(
            """{"received":[]}""",
            """{"sent":[" "],"received":[]}""",
            """{"sent":[],"received":[1]}""",
            """{"sent":[],"received":"1"}""",
            """{"sent":-1,"received":0}""",
            """{"sent":4294967297,"received":0}""",
            """{"sent":[],"received":[],"offline":"true"}""",
            """{"sent":[],"received":[],"events":null}""",
            """{"sent":[],"received":[],"events":[{}]}""",
            """{"sent":[],"received":[],"events":[{"type":"joined"},{"type":" "}]}""",
            """{"sent":[],"received":[],"stopped":true}""",
            """{"sent":[],"received":[],"stopped":{"reason":""}}""",
            """{"sent":[],"received":[],"stopped":{"reason":"maintenance","retry_after_secs":-1}}""",
            """{"sent":[],"received":[],"stopped":{"reason":"maintenance","retry_after_secs":"1"}}""",
        )) {
            val error = assertThrows(broken, CoreRefusal::class.java) { SyncRequests.sync.decode(JSONObject(broken)) }
            assertEquals(RefusalCode.Unreadable.wire, error.code)
        }
    }

    @Test fun transferReportsRequireTheRequestedDirectionAndRealIds() {
        val sent = JSONObject("""{"sent":["photo"],"waiting":[]}""")
        val got = JSONObject("""{"fetched":["album","picture"],"waiting":["photo"]}""")
        assertEquals(1, SyncRequests.sendFiles.decode(sent))
        assertEquals(2, SyncRequests.fetchFiles.decode(got))
        assertThrows(CoreRefusal::class.java) { SyncRequests.fetchFiles.decode(sent) }
        assertThrows(CoreRefusal::class.java) { SyncRequests.sendFiles.decode(got) }
        assertThrows(CoreRefusal::class.java) { SyncRequests.fetchFiles.decode(got.put("fetched", true)) }
        assertThrows(CoreRefusal::class.java) { SyncRequests.sendFiles.decode(sent.put("waiting", JSONObject.NULL)) }
    }
}
