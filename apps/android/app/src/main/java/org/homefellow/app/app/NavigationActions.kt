package org.homefellow.app.app

import android.net.Uri
import org.homefellow.app.setup.InviteLink
import androidx.lifecycle.viewModelScope
import java.time.LocalDate
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.PageStack
import org.homefellow.app.HomeState
import org.homefellow.app.AppTab
import org.homefellow.app.AskAboutTarget

/** External destinations, personal paths and Back all update the same retained state. */
internal class NavigationActions(private val model: HomeModel) {
    // ---- Deep links ----

    /** Captures `homefellow://join?invite=...` deep links so Setup/Join auto-fills them. */
    fun handleDeepLink(uri: Uri?) {
        val link = uri?.let { InviteLink.fromURL(it.toString()) }?.takeIf(InviteLink::looksLikeInvite) ?: return
        // Someone already in the household: said once, and nothing else happens.
        if (model.state.value.phase == HomeState.Phase.Member) {
            model.showToast(ShellWords.alreadyIn(model.state.value.household))
            return
        }
        model.update { it.copy(pendingInviteLink = link) }
    }

    fun consumePendingInviteLink() {
        model.update { it.copy(pendingInviteLink = null) }
    }

    // ---- Navigation & overlays ----

    fun navigateToTab(tab: AppTab) = model.update { PageStack.tab(it, tab) }

    /** Opening a household app and selecting Apps happen in one state change. */
    internal fun navigateToPlace(place: RailPlace) = model.update { it.selectPlace(place) }

    fun openSettingsScreen() = model.update { it.copy(openSettings = true, openSettingsDevices = false) }
    fun openDevicesInSettings() = model.update { it.copy(openSettings = true, openSettingsDevices = true) }
    fun consumeSettingsDevices() = model.update { it.copy(openSettingsDevices = false) }
    fun closeSettingsScreen() = model.update { it.copy(openSettings = false, openSettingsDevices = false) }

    fun openChoresScreen(scrollToGoals: Boolean = false) {
        // A reward notification can arrive on cold start, before the enabled apps have loaded.
        model.presentation.scope.launch {
            model.state.first { it.phase != HomeState.Phase.Opening }
            model.update {
                val next = it.selectPlace(RailPlace.Chores)
                if (next.openChores) next.copy(scrollChoresToGoals = scrollToGoals) else next
            }
        }
    }

    fun openContactsScreen() = navigateToPlace(RailPlace.AddressBook)
    fun openPhotosScreen() = navigateToPlace(RailPlace.Photos)

    fun closeChoresScreen() = navigateToTab(AppTab.Apps)
    fun closeContactsScreen() = navigateToTab(AppTab.Apps)
    fun closePhotosScreen() = navigateToTab(AppTab.Apps)

    fun openEntityPage(id: String) = model.update {
        it.copy(entityStack = PageStack.settled(it.entityStack, id), pendingSearch = false)
    }

    fun closeEntityPage() = model.update {
        it.copy(entityStack = it.entityStack.dropLast(1))
    }

    internal fun removeMissingPages(ids: Set<String>) {
        if (ids.isNotEmpty()) model.update { PageStack.without(it, ids) }
    }

    fun openAskAbout(entityId: String, name: String) = model.update {
        it.copy(askAbout = AskAboutTarget(entityId, name))
    }

    fun closeAskAbout() = model.update { it.copy(askAbout = null) }

    fun openSearch() = model.update { it.copy(pendingSearch = true) }
    fun closeSearch() = model.update { it.copy(pendingSearch = false) }

    /** Navigates to Today and opens [day]'s timeline screen. */
    fun openDayOnToday(day: LocalDate) {
        model.update {
            it.copy(
                selectedTab = AppTab.Today,
                openSettings = false,
                openSettingsDevices = false,
                entityStack = emptyList(),
                askAbout = null,
                pendingSearch = false,
                pendingTodayDay = day,
                pendingTodayAllTodos = false,
                pendingTodayTodoId = null,
            )
        }
    }

    /** Navigates to Today and opens the All To-dos screen. */
    fun openTodosOnToday() {
        model.update {
            it.copy(
                selectedTab = AppTab.Today,
                openSettings = false,
                openSettingsDevices = false,
                entityStack = emptyList(),
                askAbout = null,
                pendingSearch = false,
                pendingTodayDay = null,
                pendingTodayAllTodos = true,
                pendingTodayTodoId = null,
            )
        }
    }

    /** Navigates to Today and opens the detail sheet for [todoId]. */
    fun openTodoOnToday(todoId: String) {
        val clean = todoId.trim()
        if (clean.isEmpty()) return
        model.update {
            it.copy(
                selectedTab = AppTab.Today,
                openSettings = false,
                openSettingsDevices = false,
                entityStack = emptyList(),
                askAbout = null,
                pendingSearch = false,
                pendingTodayDay = null,
                pendingTodayAllTodos = false,
                pendingTodayTodoId = clean,
            )
        }
    }

    fun consumeTodayNavigation() {
        model.update {
            it.copy(
                pendingTodayDay = null,
                pendingTodayAllTodos = false,
                pendingTodayTodoId = null,
            )
        }
    }

    /** Lets a removed device browse its local copy read-only (matching iOS `RemovedScreen`). */
    fun enterReadOnlyBrowse() {
        model.update { it.copy(readOnlyBrowse = true, cannotChange = true) }
        model.viewModelScope.launch { model.refresh() }
    }

    fun exitReadOnlyBrowse() {
        model.update {
            it.copy(
                readOnlyBrowse = false,
                lastApp = null,
                tabStacks = emptyMap(),
                openSettings = false,
                openSettingsDevices = false,
                entityStack = emptyList(),
                askAbout = null,
                pendingSearch = false,
            )
        }
    }

    /** Back dismisses overlays before leaving an app, its library, and finally Today. */
    fun handleBackPress(): Boolean {
        val s = model.state.value
        return when {
            s.pendingSearch -> {
                closeSearch()
                true
            }
            s.askAbout != null -> {
                closeAskAbout()
                true
            }
            s.openEntityId != null -> {
                closeEntityPage()
                true
            }
            s.openSettings -> {
                closeSettingsScreen()
                true
            }
            s.activeApp != null -> {
                navigateToTab(AppTab.Apps)
                true
            }
            s.selectedTab != AppTab.Today -> {
                navigateToTab(AppTab.Today)
                true
            }
            else -> false
        }
    }

    companion object {
        /** Parses an `open_day` ISO date extra (`YYYY-MM-DD`), returning null on malformed input. */
        fun parseOpenDay(raw: String?): LocalDate? =
            raw?.trim()?.takeIf { it.isNotEmpty() }?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    }
}
