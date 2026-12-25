package org.homefellow.app.screen

import org.homefellow.app.HomeState.Phase
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** When Homefellow is offered as the tablet's home app, and how the sheet asks for it (HomeApp.kt). */
class HomeAppRulesTest {
    private fun offer(phase: Phase, shared: Boolean = false, familyScreen: Boolean = false, deviceType: String = "tablet") =
        HomeAppRules.offer(phase, shared, familyScreen, deviceType)

    @Test
    fun offeredWhileTheFamilyScreenShows() {
        // The household's shared tablet, and someone's own with its Family screen switch on.
        assertEquals(HomeAppOffer.On, offer(Phase.Member, shared = true))
        assertEquals(HomeAppOffer.On, offer(Phase.Member, familyScreen = true))
        assertEquals(HomeAppOffer.On, offer(Phase.Member, shared = true, familyScreen = true))
        // A picture frame too.
        assertEquals(HomeAppOffer.On, offer(Phase.Member, shared = true, deviceType = "frame"))
    }

    @Test
    fun notOfferedWhenTheSwitchIsOffOrOnAPhone() {
        assertEquals(HomeAppOffer.Off, offer(Phase.Member))
        // A phone or a computer is never a family screen, shared or not, whatever an old setting says.
        assertEquals(HomeAppOffer.Off, offer(Phase.Member, shared = true, familyScreen = true, deviceType = "phone"))
        assertEquals(HomeAppOffer.Off, offer(Phase.Member, shared = true, deviceType = "computer"))
    }

    @Test
    fun takenBackWhenItCanNoLongerShowTheFamilyScreen() {
        // Removed, needing a fresh invite, forgotten or reset (setup), recovering, or without a person: a tablet is
        // never left on a home screen that shows any of them, whatever it was before.
        for (phase in listOf(Phase.Removed, Phase.NeedsInvite, Phase.NotSetUp, Phase.Recovering, Phase.PersonNeeded)) {
            assertEquals(phase.name, HomeAppOffer.Off, offer(phase, shared = true, familyScreen = true))
            assertEquals(phase.name, HomeAppOffer.Off, offer(phase))
        }
    }

    @Test
    fun leftAsItIsWhileOpeningOrWhenItCouldNotOpen() {
        // Every start passes through Opening; a household that couldn't be opened shows Retry. Neither takes it away.
        for (phase in listOf(Phase.Opening, Phase.Closed)) {
            assertEquals(phase.name, HomeAppOffer.Unchanged, offer(phase, shared = true))
            assertEquals(phase.name, HomeAppOffer.Unchanged, offer(phase))
        }
    }

    @Test
    fun asksAndroidFirstThenItsSettings() {
        assertEquals(HomeAppAsk.Role, HomeAppRules.ask(roleAsks = true, settingsOpen = true, declined = false))
        assertEquals(HomeAppAsk.Role, HomeAppRules.ask(roleAsks = true, settingsOpen = false, declined = false))
        // Before Android 10, or where the question isn't there.
        assertEquals(HomeAppAsk.Settings, HomeAppRules.ask(roleAsks = false, settingsOpen = true, declined = false))
        // Answered without Homefellow (or silently, after "Don't ask again"): the settings, when they open.
        assertEquals(HomeAppAsk.Settings, HomeAppRules.ask(roleAsks = true, settingsOpen = true, declined = true))
        assertEquals(HomeAppAsk.Role, HomeAppRules.ask(roleAsks = true, settingsOpen = false, declined = true))
        // Neither (a Fire tablet may have neither): not offered.
        assertNull(HomeAppRules.ask(roleAsks = false, settingsOpen = false, declined = false))
        assertNull(HomeAppRules.ask(roleAsks = false, settingsOpen = false, declined = true))
    }

    @Test
    fun wordsStayPlainAndShort() {
        assertEquals("Back by itself after a restart", KeepOnWords.HOME_TITLE)
        assertEquals("Make it home", KeepOnWords.HOME_BUTTON)
        assertEquals("Make Homefellow the tablet's home app.", KeepOnWords.HOME_LINE)
        assertEquals("Homefellow is the tablet's home app.", KeepOnWords.HOME_DONE)
    }
}
