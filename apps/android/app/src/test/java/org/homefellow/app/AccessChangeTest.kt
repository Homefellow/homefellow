package org.homefellow.app

import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.home.HomeRequests
import org.json.JSONObject
import org.junit.Assert.assertThrows
import org.homefellow.app.ask.HubAskKept
import org.homefellow.app.family.ChoresTodayKept
import org.homefellow.app.family.ListSummary
import org.homefellow.app.family.ListsPlace
import org.homefellow.app.family.PersonalDrafts
import org.homefellow.app.settings.RecoveryUnlock
import org.homefellow.app.today.RemindersAskState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate

class AccessChangeTest {
    private val personal = HomeState(
        phase = HomeState.Phase.Member,
        householdId = "riveras", thisPersonId = "sam", thisDeviceId = "tablet", role = "adult",
        accessRevision = "original", selectedTab = AppTab.Home, pendingInviteLink = "pending", pendingSearch = true,
        openSettings = true, openSettingsDevices = true, scrollChoresToGoals = true,
        tabStacks = mapOf(AppTab.Home to listOf("kitchen")), entityStack = listOf("oven"),
        pendingTodayDay = LocalDate.of(2026, 11, 25), pendingTodayTodoId = "gift", pendingTodayAllTodos = true,
        askAbout = AskAboutTarget("oven", "Oven"), undoBanner = UndoBanner(message = "Saved", onUndo = {}),
    )

    @Test fun recoveryUnlockOnlyReturnsToTheSamePersonalScreen() {
        val prompt = RecoveryUnlock(personal)
        assertTrue(prompt.isCurrent(personal.copy(coreRevision = personal.coreRevision + 1)))
        for (other in listOf(
            personal.copy(thisPersonId = "jo"), personal.copy(thisDeviceId = "phone"),
            personal.copy(householdId = "other"), personal.copy(role = "child"),
            personal.copy(familyScreen = true), personal.copy(shared = true),
            personal.copy(phase = HomeState.Phase.Removed), personal.copy(accessRevision = "back"),
            personal.copy(accessGeneration = personal.accessGeneration + 2),
        )) {
            assertFalse(prompt.isCurrent(other))
        }
        val shared = personal.copy(shared = true)
        assertFalse(RecoveryUnlock(shared).isCurrent(shared))
    }

    @Test fun onlyAFreshMergeOfMyOwnPageOffersUndoToTheSurvivingPerson() {
        val request = HomeRequests.mergePeople("sam", "other")
        assertEquals(mapOf("from" to "sam", "into" to "other"), request.fields)
        val newRevision = "a".repeat(64)
        fun fields() = JSONObject("""{"ok":true,"entry":"first","id":"other"}""")
        val before = personal.access
        val after = before.copy(personId = "other", revision = newRevision)
        val saved = request.decode(fields().put("merged_access", newRevision))
        assertEquals("first", saved.entry)
        assertTrue(saved.canOffer(before, "sam", "other", after))
        for (stale in listOf(before, after.copy(personId = "jo"), after.copy(deviceId = "other"),
            after.copy(role = "child"), after.copy(familyScreen = true), after.copy(shared = true),
            after.copy(revision = "back"), after.copy(phase = HomeState.Phase.Removed))) {
            assertFalse(saved.canOffer(before, "sam", "other", stale))
        }
        val repeated = request.decode(fields().put("merged_access", newRevision).put("repeated", true))
        assertFalse(repeated.canOffer(before, "sam", "other", after))
        assertFalse(request.decode(fields()).canOffer(before, "sam", "other", after))
        assertTrue(request.decode(fields()).canOffer(before, "twin", "other", before))
        for (bad in listOf(fields().put("id", "sam"), fields().put("entry", JSONObject.NULL),
            fields().put("merged_access", JSONObject.NULL), fields().put("merged_access", false),
            fields().put("merged_access", "unknown"))) {
            assertThrows(CoreRefusal::class.java) { request.decode(bad) }
        }
    }

    @Test fun bindingHubHistoryDoesNotResumeQuestionsAcrossAChangeOfAccess() {
        val owner = requireNotNull(HubAskKept.keys(personal.access, null))
        assertEquals(HubAskKept.CHAT_KEY, owner.chat)
        assertTrue(owner.resumes("original"))
        val back = requireNotNull(HubAskKept.keys(personal.access.copy(revision = "back"), owner.owner))
        assertEquals(owner.chat, back.chat)
        assertFalse(back.resumes("original"))
        val other = requireNotNull(HubAskKept.keys(personal.access.copy(personId = "jo"), owner.owner))
        assertFalse(owner.chat == other.chat || owner.pending == other.pending || owner.enabled == other.enabled)
        assertNull(HubAskKept.keys(personal.access.copy(shared = true), owner.owner))
        assertNull(HubAskKept.keys(personal.access.copy(familyScreen = true), owner.owner))
        assertNull(HubAskKept.keys(personal.access.copy(phase = HomeState.Phase.Removed), owner.owner))
    }

    @Test fun aNewProjectionStartsWithoutOldHouseholdData() {
        val old = personal.copy(household = "Riveras", people = listOf(PersonSummary("sam", "Sam")),
            colours = mapOf("sam" to "orange"), appAccess = personalApps(BuiltInApp.Contacts))
        val access = old.access.copy(familyScreen = true, revision = "screen")
        val blank = PageStack.reconcileMembership(old, access.opening(old))
        assertEquals(access, blank.access)
        assertTrue(blank.cannotChange && blank.people.isEmpty() && blank.colours.isEmpty())
        assertFalse(blank.contactsEnabled)
        assertTrue(blank.household.isEmpty())
        assertEquals(1L, blank.accessGeneration)
        assertEquals(blank, PageStack.reconcileMembership(blank, blank))
    }

    @Test fun newPlacesCannotPickUpAnotherOwnersKeptListsQuestionsOrPrompts() {
        val lists = ListsPlace()
        val chores = ChoresTodayKept()
        val prompt = RemindersAskState()
        val drafts = PersonalDrafts()
        lists.openList.value = "birthday"
        lists.summaries.value = listOf(ListSummary("birthday", "Surprises", null, false, true, true, 1, emptyList()))
        chores.loaded.value = true
        prompt.pending = true
        drafts.question(null, false).value = "Jo’s birthday?"

        val next = ListsPlace()
        assertNull(next.openList.value)
        assertNull(next.summaries.value)
        assertFalse(ChoresTodayKept().loaded.value)
        assertFalse(RemindersAskState().pending)
        assertEquals("", PersonalDrafts().question(null, false).value)
        assertEquals("Jo’s birthday?", drafts.question(null, false).value)
        assertEquals("Surprises", lists.summaries.value?.single { it.id == lists.openList.value }?.name)
    }

    @Test fun normalRefreshKeepsTheStackAndPendingEdits() {
        val next = personal.copy(coreRevision = 42)
        assertEquals(next, PageStack.reconcileMembership(personal, next))
    }

    @Test fun roleModeActorAndCombinedSwitchInvalidatePersonalHistory() {
        for (next in listOf(
            personal.copy(familyScreen = true),
            personal.copy(role = "shared", shared = true),
            personal.copy(role = "child", isChild = true),
            personal.copy(thisPersonId = "jo"),
            personal.copy(phase = HomeState.Phase.Removed),
            personal.copy(accessRevision = "switched twice"),
        )) {
            val changed = PageStack.reconcileMembership(personal, next)
            assertEquals(AppTab.Today, changed.selectedTab)
            assertEquals(1, changed.householdReset)
            assertTrue(changed.tabStacks.isEmpty() && changed.entityStack.isEmpty())
            assertFalse(changed.openSettings || changed.openSettingsDevices || changed.pendingSearch)
            assertFalse(changed.pendingTodayAllTodos || changed.scrollChoresToGoals)
            assertNull(changed.undoBanner)
            assertNull(changed.askAbout)
            assertNull(changed.pendingInviteLink)
            assertNull(changed.pendingTodayDay)
            assertNull(changed.pendingTodayTodoId)
            assertNull(changed.lastApp)
        }
    }
}
