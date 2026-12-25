package org.homefellow.app

import android.os.PowerManager
import org.homefellow.app.ask.AskChatLine
import org.homefellow.app.ask.AskDictationBuffer
import org.homefellow.app.ask.AskLog
import org.homefellow.app.ask.AskModelDownloader
import org.homefellow.app.ask.AskSpeaker
import org.homefellow.app.ask.RangeDecision
import org.homefellow.app.ask.unfoldedAnswerIds
import org.homefellow.app.screen.Listening
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Unit tests covering Phase 7 Ask deep-parity logic (WorkManager Range resume, AskLog, dictation buffer, answer folding). */
class AskParityTest {

    @Test
    fun `range header and HTTP range response classification handle resume cleanly`() {
        assertNull(AskModelDownloader.rangeHeaderFor(0L))
        assertEquals("bytes=1048576-", AskModelDownloader.rangeHeaderFor(1_048_576L))

        assertEquals(
            RangeDecision.Append,
            AskModelDownloader.classifyHttpRangeResponse(206, existingPartLen = 100L, expectedBytes = 500L),
        )
        assertEquals(
            RangeDecision.RestartFromZero,
            AskModelDownloader.classifyHttpRangeResponse(200, existingPartLen = 100L, expectedBytes = 500L),
        )
        assertEquals(
            RangeDecision.AlreadyComplete,
            AskModelDownloader.classifyHttpRangeResponse(416, existingPartLen = 500L, expectedBytes = 500L),
        )
        assertEquals(
            RangeDecision.Error,
            AskModelDownloader.classifyHttpRangeResponse(416, existingPartLen = 123L, expectedBytes = 500L),
        )
        assertEquals(
            RangeDecision.Error,
            AskModelDownloader.classifyHttpRangeResponse(503, existingPartLen = 0L, expectedBytes = 500L),
        )
    }

    @Test
    fun `remaining storage need subtracts existing part while keeping spare cushion`() {
        val spare = 2_000_000_000L
        assertEquals(
            2_500_000_000L,
            AskModelDownloader.computeRemainingNeed(modelBytes = 500_000_000L, existingPartBytes = 0L, spareBytes = spare),
        )
        assertEquals(
            2_200_000_000L,
            AskModelDownloader.computeRemainingNeed(modelBytes = 500_000_000L, existingPartBytes = 300_000_000L, spareBytes = spare),
        )
        // Never drops below the 2 GB cushion even if part equals model size.
        assertEquals(
            spare,
            AskModelDownloader.computeRemainingNeed(modelBytes = 500_000_000L, existingPartBytes = 500_000_000L, spareBytes = spare),
        )
    }

    @Test
    fun `dictation buffer accumulates settled and partial speech without clobbering prefix`() {
        var buf = AskDictationBuffer(prefix = "About Milo:")
        assertFalse(buf.hasSpoken)

        buf = buf.onPartial("when was")
        assertTrue(buf.hasSpoken)
        assertEquals("About Milo: When was", buf.commit())

        buf = buf.onFinal("when was his last vet visit")
        assertEquals("", buf.partial)
        assertEquals("when was his last vet visit", buf.settled)

        buf = buf.onPartial("and what")
        assertEquals("About Milo: When was his last vet visit and what", buf.commit())

        buf = buf.onFinal("and what shots are due")
        assertEquals("About Milo: When was his last vet visit and what shots are due", buf.commit())
    }

    @Test
    fun `dictation buffer starts empty cleanly and capitalizes first spoken letter`() {
        val buf = AskDictationBuffer()
            .onPartial("what's on")
            .onFinal("what's on Saturday")
        assertEquals("What's on Saturday", buf.commit())
    }

    @Test
    fun `rms dB normalization clamps to unit interval for audio meter`() {
        assertEquals(0f, Listening.normalizeRmsDb(-5f), 0.001f)
        assertEquals(0f, Listening.normalizeRmsDb(-2f), 0.001f)
        assertEquals(0.5f, Listening.normalizeRmsDb(4f), 0.001f)
        assertEquals(1f, Listening.normalizeRmsDb(10f), 0.001f)
        assertEquals(1f, Listening.normalizeRmsDb(20f), 0.001f)
    }

    @Test
    fun `unfoldedAnswerIds keeps only the latest two Homefellow answers unfolded`() {
        val lines = listOf(
            AskChatLine("q1", AskSpeaker.Person, "Q1", "2026-01-01T10:00:00Z"),
            AskChatLine("a1", AskSpeaker.Homefellow, "A1", "2026-01-01T10:00:05Z"),
            AskChatLine("q2", AskSpeaker.Person, "Q2", "2026-01-01T10:01:00Z"),
            AskChatLine("a2", AskSpeaker.Homefellow, "A2", "2026-01-01T10:01:05Z"),
            AskChatLine("q3", AskSpeaker.Person, "Q3", "2026-01-01T10:02:00Z"),
            AskChatLine("a3", AskSpeaker.Homefellow, "A3", "2026-01-01T10:02:05Z"),
        )
        val unfolded = unfoldedAnswerIds(lines, wholeAnswers = 2)
        assertEquals(setOf("a2", "a3"), unfolded)
        assertFalse("a1" in unfolded)
    }

    @Test
    fun `AskLog formats device name, thermal status, and tenths cleanly`() {
        assertEquals("Google Pixel 9", AskLog.formatDeviceName("Google", "Pixel 9"))
        assertEquals("Pixel 9", AskLog.formatDeviceName("Pixel", "Pixel 9"))
        assertEquals("Android", AskLog.formatDeviceName("", ""))
        assertEquals(40, AskLog.formatDeviceName("LongManufacturerName", "VeryLongModelIdentifierString1234567890").length)

        assertEquals("nominal", AskLog.mapThermalStatus(PowerManager.THERMAL_STATUS_NONE))
        assertEquals("fair", AskLog.mapThermalStatus(PowerManager.THERMAL_STATUS_LIGHT))
        assertEquals("serious", AskLog.mapThermalStatus(PowerManager.THERMAL_STATUS_SEVERE))
        assertEquals("critical", AskLog.mapThermalStatus(PowerManager.THERMAL_STATUS_CRITICAL))

        assertEquals(12.4, AskLog.roundTenths(12.36), 0.001)
        assertEquals(0.8, AskLog.roundTenths(0.84), 0.001)
    }
}
