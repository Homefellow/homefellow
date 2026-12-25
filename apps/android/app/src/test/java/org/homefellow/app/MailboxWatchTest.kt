package org.homefellow.app

import org.homefellow.app.core.ScreenActivity
import org.homefellow.app.core.WatchPolicy
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MailboxWatchTest {
    @Test
    fun parseWatchAuthEnforcesWssWhenHttpsOnly() {
        val wsReply = JSONObject()
            .put("url", "ws://127.0.0.1:8790/v1/watch")
            .put(
                "headers",
                JSONObject()
                    .put("Homefellow-Household", "h1")
                    .put("Homefellow-Device", "d1"),
            )
        assertNull(WatchPolicy.parseWatchAuth(wsReply, httpsOnly = true))
        val parsedWs = WatchPolicy.parseWatchAuth(wsReply, httpsOnly = false)
        assertNotNull(parsedWs)
        assertEquals("ws://127.0.0.1:8790/v1/watch", parsedWs!!.url)
        assertEquals("h1", parsedWs.headers["Homefellow-Household"])

        val wssReply = JSONObject()
            .put("url", "wss://mailbox.homefellow.org/v1/watch")
            .put("headers", JSONObject().put("Homefellow-Household", "h1"))
        val parsedWss = WatchPolicy.parseWatchAuth(wssReply, httpsOnly = true)
        assertNotNull(parsedWss)
        assertEquals("wss://mailbox.homefellow.org/v1/watch", parsedWss!!.url)

        val httpReply = JSONObject()
            .put("url", "https://mailbox.homefellow.org/v1/watch")
            .put("headers", JSONObject().put("Homefellow-Household", "h1"))
        assertNull(WatchPolicy.parseWatchAuth(httpReply, httpsOnly = false))
    }

    @Test
    fun classifyHttpStatusTreats400AsUnsupported503AsBackoffAndAuthErrorsAsRetry() {
        assertEquals(WatchPolicy.HandshakeAction.DisableForSession, WatchPolicy.classifyHttpStatus(400))
        assertEquals(WatchPolicy.HandshakeAction.DisableForSession, WatchPolicy.classifyHttpStatus(404))
        assertEquals(WatchPolicy.HandshakeAction.DisableForSession, WatchPolicy.classifyHttpStatus(426))
        assertEquals(WatchPolicy.HandshakeAction.RetryAfterSync, WatchPolicy.classifyHttpStatus(401))
        assertEquals(WatchPolicy.HandshakeAction.RetryAfterSync, WatchPolicy.classifyHttpStatus(403))
        assertEquals(WatchPolicy.HandshakeAction.RetryAfterSync, WatchPolicy.classifyHttpStatus(409))
        assertEquals(WatchPolicy.HandshakeAction.ReconnectWithBackoff, WatchPolicy.classifyHttpStatus(429))
        assertEquals(WatchPolicy.HandshakeAction.ReconnectWithBackoff, WatchPolicy.classifyHttpStatus(500))
        assertEquals(WatchPolicy.HandshakeAction.ReconnectWithBackoff, WatchPolicy.classifyHttpStatus(502))
        assertEquals(WatchPolicy.HandshakeAction.ReconnectWithBackoff, WatchPolicy.classifyHttpStatus(503))
    }

    @Test
    fun classifyCloseCodeStopsOnRemovedAndReplaced() {
        assertEquals(WatchPolicy.CloseAction.SyncAndStop, WatchPolicy.classifyCloseCode(4003))
        assertEquals(WatchPolicy.CloseAction.Stop, WatchPolicy.classifyCloseCode(4004))
        assertEquals(WatchPolicy.CloseAction.Reconnect, WatchPolicy.classifyCloseCode(1000))
        assertEquals(WatchPolicy.CloseAction.Reconnect, WatchPolicy.classifyCloseCode(1006))
        assertEquals(WatchPolicy.CloseAction.Reconnect, WatchPolicy.classifyCloseCode(null))
    }

    @Test
    fun reconnectBackoffUsesInitialJitterThenExponentialCap() {
        assertEquals(12_345L, WatchPolicy.nextBackoffMs(0, 12_345L))
        assertEquals(30_000L, WatchPolicy.nextBackoffMs(0, 99_999L))
        assertEquals(4_000L, WatchPolicy.nextBackoffMs(1, 0L))
        assertEquals(8_000L, WatchPolicy.nextBackoffMs(2, 0L))
        assertEquals(16_000L, WatchPolicy.nextBackoffMs(3, 0L))
        assertEquals(32_000L, WatchPolicy.nextBackoffMs(4, 0L))
        assertEquals(60_000L, WatchPolicy.nextBackoffMs(5, 0L))
        assertEquals(60_000L, WatchPolicy.nextBackoffMs(10, 0L))
    }

    @Test
    fun adaptivePollIntervalsMatchWatchAndScreenRest() {
        assertEquals(600_000L, SyncBackoff.pollDelayMs(0, watchConnected = true, activity = ScreenActivity.Awake))
        assertEquals(600_000L, SyncBackoff.pollDelayMs(0, watchConnected = true, activity = ScreenActivity.Resting))
        assertNull(SyncBackoff.pollDelayMs(0, watchConnected = true, activity = ScreenActivity.Night))

        assertEquals(60_000L, SyncBackoff.pollDelayMs(0, watchConnected = false, activity = ScreenActivity.Awake))
        assertEquals(300_000L, SyncBackoff.pollDelayMs(0, watchConnected = false, activity = ScreenActivity.Resting))
        assertNull(SyncBackoff.pollDelayMs(0, watchConnected = false, activity = ScreenActivity.Night))

        val backedOff = SyncBackoff.pollDelayMs(2, watchConnected = false, activity = ScreenActivity.Awake)!!
        assertTrue(backedOff >= 240_000L)
    }
}
