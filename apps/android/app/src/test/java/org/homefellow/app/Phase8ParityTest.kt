package org.homefellow.app

import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.core.userFacingMessage
import org.homefellow.app.design.DateDraft
import org.homefellow.app.design.DateWheelMode
import org.homefellow.app.home.PageWashBlur
import org.homefellow.app.screen.Painting
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Unit tests for Phase 8 polish: Painting NightAtRest, DateWheels partial dates, PageWash blur, and friendly CoreRefusal wiring. */
class Phase8ParityTest {

    @Test
    fun `Painting forHour returns NightAtRest after 9pm when nothing needs you`() {
        assertEquals(Painting.Morning, Painting.forHour(7, nothingNeedsYou = true))
        assertEquals(Painting.LateMorning, Painting.forHour(11, nothingNeedsYou = true))
        assertEquals(Painting.Afternoon, Painting.forHour(15, nothingNeedsYou = true))
        assertEquals(Painting.Evening, Painting.forHour(19, nothingNeedsYou = true))
        assertEquals(Painting.Night, Painting.forHour(22, nothingNeedsYou = false))
        assertEquals(Painting.NightAtRest, Painting.forHour(22, nothingNeedsYou = true))
        assertEquals(Painting.NightAtRest, Painting.forHour(2, nothingNeedsYou = true))
    }

    @Test
    fun `DateDraft parses and formats all four partial-date wire shapes cleanly`() {
        // Full date
        val full = DateDraft.parse("2018-06-14")
        assertEquals(DateDraft(2018, 6, 14), full)
        assertEquals("2018-06-14", full.toWire(DateWheelMode.Full))

        // Birthday without year (--MM-DD)
        val birthdayNoYear = DateDraft.parse("--03-14")
        assertEquals(DateDraft(null, 3, 14), birthdayNoYear)
        assertEquals("--03-14", birthdayNoYear.toWire(DateWheelMode.YearOptional))
        assertEquals("--03-14", birthdayNoYear.toWire(DateWheelMode.AnyDate))
        assertNull(birthdayNoYear.toWire(DateWheelMode.Full))

        // Month + year (YYYY-MM)
        val monthYear = DateDraft.parse("2021-06")
        assertEquals(DateDraft(2021, 6, null), monthYear)
        assertEquals("2021-06", monthYear.toWire(DateWheelMode.DayOptional))
        assertEquals("2021-06", monthYear.toWire(DateWheelMode.AnyDate))

        // Year only (YYYY)
        val yearOnly = DateDraft.parse("2019")
        assertEquals(DateDraft(2019, null, null), yearOnly)
        assertEquals("2019", yearOnly.toWire(DateWheelMode.DayOptional))
        assertEquals("2019", yearOnly.toWire(DateWheelMode.AnyDate))

        // Clamps invalid days (e.g. Feb 30 -> Feb 28 in non-leap year, Feb 29 allowed when year omitted)
        assertEquals("2023-02-28", DateDraft(2023, 2, 30).toWire(DateWheelMode.Full))
        assertEquals("--02-29", DateDraft(null, 2, 29).toWire(DateWheelMode.YearOptional))
    }

    @Test
    fun `PageWashBlur box blur averages contrasting pixels smoothly across all API levels`() {
        val w = 8
        val h = 8
        val pixels = IntArray(w * h) { idx ->
            val x = idx % w
            if (x < 4) 0xFFFF0000.toInt() else 0xFF0000FF.toInt()
        }
        val blurred = PageWashBlur.boxBlurPixels(pixels, w, h, radius = 2)
        // Seam pixels blend red and blue into purple-ish intermediate tones
        val seam = blurred[4 * w + 3]
        val r = (seam shr 16) and 0xFF
        val b = seam and 0xFF
        assertTrue("Expected red channel blended: $r", r in 60..220)
        assertTrue("Expected blue channel blended: $b", b in 30..200)
        assertNotEquals(pixels[4 * w + 3], seam)
    }

    @Test
    fun `the dark page wash is the blurred picture at 36 percent`() {
        assertEquals(0.36f, PageWashBlur.alpha(gone = false))
        assertEquals(0.14f, PageWashBlur.alpha(gone = true))
    }

    @Test
    fun `CoreRefusal friendlyMessage with CoreAction and Throwable userFacingMessage never leak raw exception strings`() {
        val offline = CoreRefusal(code = "offline", message = "rust: transport offline", detail = null)
        assertEquals(
            "Joining needs a connection. Try again when you're online.",
            offline.friendlyMessage(CoreAction.Joining),
        )
        assertEquals(
            "Recovering needs a connection. Try again when you're online.",
            offline.friendlyMessage(CoreAction.Recovering),
        )

        val badRecovery = CoreRefusal(code = "recovery_refused", message = "raw core error", detail = null)
        assertEquals(
            "These words don't open a household. If someone made a new code, ask them for an invite.",
            badRecovery.userFacingMessage("Fallback", CoreAction.Recovering),
        )

        val genericException = RuntimeException("internal sqlite panic stack details")
        assertEquals(
            "Couldn't save changes.",
            genericException.userFacingMessage("Couldn't save changes."),
        )
    }
}
