package org.homefellow.app.design

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Where a two-line line breaks: at a phrase's edge, the lines as even as they can be (aphone-026, aphone-059). */
class PhraseBreakTest {
    // A width per character, so the tests read in characters.
    private val width: (String) -> Int = { it.length }

    @Test
    fun aLineThatFitsIsLeftAlone() {
        assertNull(PhraseBreak.at("Due today", 20, width))
    }

    @Test
    fun breaksAfterTheCommaNotMidPhrase() {
        assertEquals(
            "Every 8 weeks,\nnext the week of December 6",
            PhraseBreak.at("Every 8 weeks, next the week of December 6", 30, width),
        )
    }

    @Test
    fun theBreakStandsForTheSeparator() {
        assertEquals(
            "6 on the list · 1 missing an address\n3 sent · 3 received",
            PhraseBreak.at("6 on the list · 1 missing an address · 3 sent · 3 received", 40, width),
        )
    }

    @Test
    fun noEdgeThatFitsBothLinesLetsItWrap() {
        assertNull(PhraseBreak.at("A week before Take Biscuit to the groomer", 20, width))
    }

    @Test
    fun breaksAfterAColonToo() {
        assertEquals(
            "Hold it next to this one:\nyour home goes straight across.",
            PhraseBreak.at("Hold it next to this one: your home goes straight across.", 40, width),
        )
    }

    @Test
    fun breaksBetweenTwoSentencesFirst() {
        val line = "Your calendars, to-dos and the family's pages. It looks things up and tells you where it looked."
        assertEquals(
            "Your calendars, to-dos and the family's pages.\nIt looks things up and tells you where it looked.",
            PhraseBreak.at(line, 52, width),
        )
    }

    @Test
    fun aTitleIsNoSentencesEnd() {
        assertEquals(
            "Ask Dr. Lee about Biscuit,\nthen book the groomer",
            PhraseBreak.at("Ask Dr. Lee about Biscuit, then book the groomer", 30, width),
        )
    }
}
