package org.homefellow.app

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LaunchRevealTest {
    private val member = HomeState(phase = HomeState.Phase.Member)

    @Test
    fun theSplashStaysWhileTheHouseholdOpensAndUntilTodayHasDrawnItsFirstRead() {
        assertTrue(LaunchReveal.holds(HomeState(phase = HomeState.Phase.Opening), todayDrawn = false, sinceOpenMs = 0))
        // Opening holds however long it takes: the household isn't there to show yet.
        assertTrue(LaunchReveal.holds(HomeState(phase = HomeState.Phase.Opening), todayDrawn = true, sinceOpenMs = 10_000))
        assertTrue(LaunchReveal.holds(member, todayDrawn = false, sinceOpenMs = 300))
        assertFalse(LaunchReveal.holds(member, todayDrawn = true, sinceOpenMs = 300))
    }

    @Test
    fun aSlowReadNeverStrandsTheSplash() {
        assertFalse(LaunchReveal.holds(member, todayDrawn = false, sinceOpenMs = LaunchReveal.MAX_HOLD_MS))
    }

    @Test
    fun onlyTodayIsWaitedFor() {
        assertFalse(LaunchReveal.holds(HomeState(phase = HomeState.Phase.NotSetUp), todayDrawn = false, sinceOpenMs = 0))
        assertFalse(LaunchReveal.holds(member.copy(setupStep = HomeState.SetupStep.Meet), todayDrawn = false, sinceOpenMs = 0))
        assertFalse(LaunchReveal.holds(member.copy(selectedTab = AppTab.Home), todayDrawn = false, sinceOpenMs = 0))
        assertFalse(LaunchReveal.holds(member.copy(changingDevicePerson = true), todayDrawn = false, sinceOpenMs = 0))
    }
}
