package org.homefellow.app.app

import org.homefellow.app.personalApps
import org.homefellow.app.core.BuiltInApp
import androidx.compose.ui.unit.dp
import org.homefellow.app.AppTab
import org.homefellow.app.HomeState
import org.homefellow.app.PageStack
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Which tier a window's width falls in, and what each tier shows. */
class WindowTierTest {
    @Test
    fun removingAVisitedPageKeepsSurvivingAncestorsAndChildrenEvenAcrossTabs() {
        val home = HomeState(selectedTab = AppTab.Home, entityStack = listOf("furnace", "service", "other-unit"),
            tabStacks = mapOf(AppTab.Today to listOf("service", "other-unit")))
        val without = PageStack.without(home, setOf("service"))
        assertEquals(listOf("furnace", "other-unit"), without.entityStack)
        assertEquals(listOf("other-unit"), PageStack.tab(without, AppTab.Today).entityStack)
        assertEquals("furnace", PageStack.without(without, setOf("other-unit")).openEntityId)
        assertEquals(listOf("furnace"), PageStack.settled(without.entityStack, "furnace"))
    }

    @Test
    fun householdHistoryIsForOneMembershipOnly() {
        val old = HomeState(householdId = "riveras", thisPersonId = "sam", thisDeviceId = "phone",
            entityStack = listOf("unit"), tabStacks = mapOf(AppTab.Home to listOf("service")))
        for (change in listOf(old.copy(householdId = null), old.copy(thisDeviceId = "new"), old.copy(thisPersonId = "lee"))) {
            val next = PageStack.reconcileMembership(old, change)
            assertTrue(next.entityStack.isEmpty())
            assertTrue(next.tabStacks.isEmpty())
            assertEquals(old.householdReset + 1, next.householdReset)
        }
        assertEquals(old, PageStack.reconcileMembership(HomeState(), old))
        assertEquals(old, PageStack.reconcileMembership(old, old))
    }

    @Test
    fun aRetapResetsHouseholdSearchButSwitchingTabsKeepsTheResult() {
        val home = HomeState(selectedTab = AppTab.Home, entityStack = listOf("furnace", "service"))
        val away = PageStack.tab(home, AppTab.Today)
        val back = PageStack.tab(away, AppTab.Home)
        assertEquals(home.householdReset, back.householdReset)
        assertEquals(home.entityStack, back.entityStack)
        val reset = back.selectPlace(RailPlace.Home)
        assertTrue(reset.entityStack.isEmpty())
        assertEquals(home.householdReset + 1, reset.householdReset)
    }

    @Test
    fun navigationFollowsTheWindowAndOnlyOffersASidebarWhenItFits() {
        assertEquals(NavigationEdge.Leading, NavigationEdge.of(1280.dp, 800.dp))
        assertEquals(NavigationEdge.Bottom, NavigationEdge.of(800.dp, 1280.dp))
        assertEquals(NavigationEdge.Bottom, NavigationEdge.of(720.dp, 720.dp))
        assertFalse(NavigationEdge.allowsSidebar(1099.dp, 744.dp))
        assertTrue(NavigationEdge.allowsSidebar(1100.dp, 744.dp))
        assertFalse(NavigationEdge.allowsSidebar(1150.dp, 1200.dp))
    }

    @Test
    fun tabletEdgesKeepTheSameEnabledPlacesInOrder() {
        val core = listOf(RailPlace.Today, RailPlace.Calendar, RailPlace.Ask, RailPlace.Home, RailPlace.Apps)
        assertEquals(core, tabletPlaces(emptySet()))
        assertEquals(core + RailPlace.AddressBook, tabletPlaces(setOf(BuiltInApp.Contacts)))
        assertEquals(core + listOf(RailPlace.Lists, RailPlace.Chores, RailPlace.AddressBook, RailPlace.Photos),
            tabletPlaces(BuiltInApp.entries.toSet()))
    }

    @Test
    fun anAppChoiceMovesDirectlyBetweenPagesAndLeavesOtherStacksIntact() {
        val today = HomeState(phase = HomeState.Phase.Member, appAccess = personalApps(BuiltInApp.Contacts, BuiltInApp.Photos, BuiltInApp.Chores), selectedTab = AppTab.Planner, entityStack = listOf("biscuit"))
        val photos = today.selectPlace(RailPlace.Photos)
        assertTrue(photos.openPhotos)
        assertFalse(photos.openCalendar)
        assertEquals(AppTab.Apps, photos.selectedTab)
        assertTrue(photos.entityStack.isEmpty())
        assertEquals(listOf("biscuit"), photos.tabStacks[AppTab.Planner])
        val contacts = photos.copy(openSettings = true).selectPlace(RailPlace.AddressBook)
        assertFalse(contacts.openSettings || contacts.openPhotos)
        assertTrue(contacts.openContacts)
        val chores = contacts.selectPlace(RailPlace.Chores)
        assertTrue(chores.openChores)
        assertFalse(chores.openContacts || chores.openCalendar)
        assertTrue(chores.entityStack.isEmpty())
        assertFalse(PageStack.tab(chores, AppTab.Home).openContacts)
        assertFalse(chores.selectPlace(RailPlace.Home).openContacts)
        val calendar = chores.selectPlace(RailPlace.Calendar)
        assertTrue(calendar.openCalendar)
        assertFalse(calendar.openChores)
    }

    @Test
    fun aStaleAppsMenuCannotOpenADisabledOrSharedPrivatePage() {
        val state = HomeState(phase = HomeState.Phase.Member, appAccess = personalApps(BuiltInApp.Contacts), shared = true)
        for (place in listOf(RailPlace.AddressBook, RailPlace.Lists, RailPlace.Photos, RailPlace.Chores)) {
            assertEquals(state, state.selectPlace(place))
        }
    }

    @Test
    fun phonesAreCompact() {
        assertEquals(WindowTier.Compact, WindowTier.of(411f, 914f))
        assertEquals(WindowTier.Compact, WindowTier.of(599.9f, 900f))
    }

    @Test
    fun aPhoneOnItsSideStaysCompact() {
        // Wide enough for the rail, too short for it: the phone's layout.
        assertEquals(WindowTier.Compact, WindowTier.of(914f, 411f))
    }

    @Test
    fun breakpointsFollowMaterial() {
        assertEquals(WindowTier.Medium, WindowTier.of(600f, 900f))
        assertEquals(WindowTier.Medium, WindowTier.of(839f, 900f))
        assertEquals(WindowTier.Expanded, WindowTier.of(840f, 900f))
        assertEquals(WindowTier.Expanded, WindowTier.of(1199f, 800f))
        assertEquals(WindowTier.Large, WindowTier.of(1200f, 800f))
        assertEquals(WindowTier.Large, WindowTier.of(1600f, 900f))
    }

    @Test
    fun aTenInchTabletIsLargeOnItsSideAndMediumUpright() {
        assertEquals(WindowTier.Large, WindowTier.of(1280.dp, 800.dp))
        assertEquals(WindowTier.Medium, WindowTier.of(800.dp, 1280.dp))
    }

    @Test
    fun whatEachTierShows() {
        assertFalse(WindowTier.Compact.hasRail)
        assertTrue(WindowTier.Medium.hasRail)
        assertFalse(WindowTier.Medium.showsListBesideDetail)
        assertFalse(WindowTier.Medium.hasSupportingPane)
        assertTrue(WindowTier.Expanded.showsListBesideDetail)
        assertTrue(WindowTier.Expanded.hasSupportingPane)
        assertFalse(WindowTier.Expanded.railExpanded)
        assertTrue(WindowTier.Large.railExpanded)
        assertEquals(360.dp, WindowTier.Expanded.listPaneWidth)
        assertEquals(412.dp, WindowTier.Large.listPaneWidth)
    }
}

/** Which place the rail shows chosen. */
class RailChoiceTest {
    @Test
    fun theExpandedSidebarSelectsTheSpecificAppAndSettingsWins() {
        val state = HomeState(appAccess = personalApps(BuiltInApp.Lists, BuiltInApp.Contacts, BuiltInApp.Photos, BuiltInApp.Chores))
        for (place in state.availablePlaces().filter { it.appKey != null }) {
            val open = state.selectPlace(place)
            assertEquals(place, open.railChoice(expanded = true))
            assertEquals(RailPlace.Apps, open.railChoice(expanded = false))
            assertEquals(RailPlace.Settings, open.copy(openSettings = true).railChoice(expanded = true))
        }
    }

    @Test
    fun plannerAndTodayHaveDistinctSelections() {
        val today = HomeState()
        assertEquals(RailPlace.Today, today.railChoice(false))
        val planner = today.selectPlace(RailPlace.Calendar)
        assertEquals(AppTab.Planner, planner.selectedTab)
        assertEquals(RailPlace.Calendar, planner.railChoice(false))
    }

    @Test
    fun appsResumesTheLastAppAndAnotherTapShowsTheLibrary() {
        val state = HomeState(appAccess = personalApps(BuiltInApp.Lists, BuiltInApp.Contacts, BuiltInApp.Photos, BuiltInApp.Chores))
        for (place in state.availablePlaces().filter { it.appKey != null }) {
            val open = state.selectPlace(place)
            val away = open.selectPlace(RailPlace.Ask)
            assertEquals(null, away.activeApp)
            val back = away.selectPlace(RailPlace.Apps)
            assertEquals(place, back.activeApp)
            val library = back.selectPlace(RailPlace.Apps)
            assertEquals(null, library.activeApp)
            assertEquals(AppTab.Apps, library.selectedTab)
            assertEquals(null, library.selectPlace(RailPlace.Today).selectPlace(RailPlace.Apps).activeApp)
        }
    }

    @Test
    fun aDisabledAppOrPrivatePageCannotBeResumed() {
        val state = HomeState(appAccess = personalApps(BuiltInApp.Lists, BuiltInApp.Contacts))
        val away = state.selectPlace(RailPlace.AddressBook).selectPlace(RailPlace.Today)
        assertEquals(null, away.copy(shared = true).selectPlace(RailPlace.Apps).activeApp)
        assertEquals(null, away.copy(familyScreen = true).selectPlace(RailPlace.Apps).activeApp)
        val lists = state.selectPlace(RailPlace.Lists).selectPlace(RailPlace.Calendar)
        assertEquals(null, lists.copy(appAccess = personalApps()).selectPlace(RailPlace.Apps).lastApp)
    }
}
