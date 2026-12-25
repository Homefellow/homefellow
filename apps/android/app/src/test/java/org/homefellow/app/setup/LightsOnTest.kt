package org.homefellow.app.setup

import org.homefellow.app.home.ListAnswer
import java.time.LocalDate
import org.homefellow.app.PersonSummary
import org.homefellow.app.today.suggestedOwner
import org.homefellow.app.today.withinFirstWeek
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LightsOnTest {
    @Test fun childFirstDoesNotBecomeStarter() {
        val first = CastDraft(household = "The Riveras").add(" Eli ", SetupRow.Children)
        assertFalse(first.ready)
        assertNull(first.you)
        val draft = first.add("Sam", SetupRow.Adults).add("Jo", SetupRow.Adults)
        assertTrue(draft.ready)
        assertEquals("Sam", draft.you?.name)
        assertEquals(draft.you?.id, draft.me?.id)
        assertTrue(draft.hasChildren)
        assertEquals(ListAnswer.Unknown, draft.pets)
        assertEquals(ListAnswer.Unknown, draft.cars)
        assertEquals(draft, CastDraft.fromJson(draft.toJson()))
    }

    @Test fun noPetsIsReversibleAndColoursAreDistinct() {
        val none = CastDraft().toggleNoPets()
        assertEquals(ListAnswer.None, none.pets)
        assertEquals(ListAnswer.Unknown, none.toggleNoPets().pets)
        var draft = none.add("Biscuit", SetupRow.Pets).toggleNoPets()
        assertEquals(ListAnswer.Unknown, draft.pets)
        assertFalse(draft.hasChildren)
        repeat(9) { draft = draft.add("Pet $it", SetupRow.Pets) }
        assertEquals(10, draft.cast.mapNotNull { it.colour }.toSet().size)
        assertEquals(draft, draft.add("   ", SetupRow.Pets))
    }

    @Test fun namesAreHintsOnlyWithWholeWordsAndOneMatch() {
        val people = listOf(PersonSummary("sam", "Sam"), PersonSummary("jo", "Jo Rivera"))
        fun hint(name: String) = suggestedOwner(name, "", people, "sam")
        assertEquals("jo", hint("Jó school"))
        assertEquals("sam", hint("Jobs"))
        assertEquals("", hint("Jo and Sam · Family"))
        assertNull(suggestedOwner("Work", "", people, null))
    }

    @Test fun sevenLocalDaysOnly() {
        val first = LocalDate.of(2026, 12, 12)
        assertFalse(withinFirstWeek(null, first))
        assertFalse(withinFirstWeek(first, first.minusDays(1)))
        assertTrue(withinFirstWeek(first, first.plusDays(6)))
        assertFalse(withinFirstWeek(first, first.plusDays(7)))
    }
}
