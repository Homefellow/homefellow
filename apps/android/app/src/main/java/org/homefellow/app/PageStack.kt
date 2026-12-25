package org.homefellow.app

import org.homefellow.app.app.RailPlace
import org.homefellow.app.app.availablePlaces

internal fun HomeState.reconcileApps(): HomeState =
    if (lastApp == null || lastApp in availablePlaces()) this
    else copy(lastApp = null, scrollChoresToGoals = false, tabStacks = tabStacks - AppTab.Apps,
        entityStack = if (selectedTab == AppTab.Apps) emptyList() else entityStack)

/** The pages pushed on a place (the iPhone's `PageStack`). */
object PageStack {
    /** A removed ancestor never takes its still-visible descendants with it. */
    internal fun without(state: HomeState, ids: Set<String>): HomeState = state.copy(
        entityStack = state.entityStack.filterNot(ids::contains),
        tabStacks = state.tabStacks.mapValues { (_, stack) -> stack.filterNot(ids::contains) },
    )

    internal fun reconcileMembership(old: HomeState, next: HomeState): HomeState {
        if (!next.access.replaces(old.access)) return next
        return next.copy(
            accessGeneration = old.accessGeneration + 1, householdReset = old.householdReset + 1,
            selectedTab = AppTab.Today, lastApp = null, tabRetapNonce = 0, entityStack = emptyList(), tabStacks = emptyMap(),
            openSettings = false, openSettingsDevices = false, scrollChoresToGoals = false, pendingSearch = false,
            pendingTodayDay = null, pendingTodayTodoId = null, pendingTodayAllTodos = false, askAbout = null,
            pendingShare = null, pendingInviteLink = null, undoBanner = null,
            changingDevicePerson = false, justJoinedScreen = false, readOnlyBrowse = false,
        )
    }

    internal fun tab(state: HomeState, tab: AppTab, launch: RailPlace? = null): HomeState {
        val (stack, kept) = onTab(state.selectedTab, state.entityStack, state.tabStacks, tab)
        val retap = state.selectedTab == tab && launch == null && !state.openSettings &&
            state.entityStack.isEmpty() && state.askAbout == null && !state.pendingSearch
        val app = when {
            launch != null -> launch
            tab == AppTab.Apps && state.selectedTab == tab -> null
            else -> state.lastApp
        }
        return state.copy(
            selectedTab = tab,
            lastApp = app,
            scrollChoresToGoals = state.scrollChoresToGoals && app == RailPlace.Chores && launch == null,
            tabRetapNonce = if (retap) state.tabRetapNonce + 1 else state.tabRetapNonce,
            householdReset = if (tab == AppTab.Home && state.selectedTab == tab) state.householdReset + 1 else state.householdReset,
            openSettings = false,
            openSettingsDevices = false,
            entityStack = if (launch == null) stack else emptyList(),
            tabStacks = kept,
            askAbout = null,
            pendingSearch = false,
        ).reconcileApps()
    }

    /**
     * A place tapped: another place's own pages come back and these are kept for later; the place already showing
     * goes back to its top. Returns the stack now showing and what's kept for the others.
     */
    fun onTab(
        from: AppTab,
        stack: List<String>,
        kept: Map<AppTab, List<String>>,
        to: AppTab,
    ): Pair<List<String>, Map<AppTab, List<String>>> =
        if (from == to) emptyList<String>() to kept
        else kept[to].orEmpty() to (kept + (from to stack) - to)

    /** Opening a page already on the stack goes back to it rather than pushing another. */
    fun settled(stack: List<String>, id: String): List<String> {
        val at = stack.indexOf(id)
        return if (at >= 0) stack.take(at + 1) else stack + id
    }
}
