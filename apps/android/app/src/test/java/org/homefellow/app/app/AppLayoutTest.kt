package org.homefellow.app.app

import org.homefellow.app.personalApps
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.HomeState
import org.homefellow.app.family.ListSummary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AppLayoutTest {
    private val items = tabletPlaces(BuiltInApp.entries.toSet()).map { it.item(false) }
    private val core = items.take(5)

    @Test
    fun everyAllowedAppHasOneEntryInThePicker() {
        val result = AppLayout(items, "", 20)
        assertEquals(core, result.primary)
        assertEquals(listOf(RailPlace.Lists, RailPlace.Chores), result.shortcuts.map { it.id })
        assertEquals(items.drop(5), result.picker)
        assertTrue(result.inPicker(RailPlace.Photos))
        assertFalse(result.inPicker(RailPlace.Chores))
        assertTrue(AppLayout(core, "", 5).picker.isEmpty())
    }

    @Test
    fun favoritesCannotRestoreAnAppWithoutAccess() {
        val allowed = items.filter { it.id != RailPlace.Photos }
        val result = AppLayout(allowed, "photos,chores,chores", 8)
        assertEquals(listOf(RailPlace.Chores, RailPlace.Lists), result.shortcuts.map { it.id })
        assertFalse(result.inPicker(RailPlace.Photos))
        assertFalse(result.picker.any { it.id == RailPlace.Photos })
    }

    @Test
    fun smallerWindowsKeepTheFirstShortcutAndThenMovePlacesToApps() {
        val choices = "photos,lists"
        val result = AppLayout(items, choices, 7)
        assertEquals(listOf(RailPlace.Photos), result.shortcuts.map { it.id })
        for (capacity in 2..12) {
            val sized = AppLayout(items, choices, capacity)
            assertTrue(sized.primary.size + sized.shortcuts.size + 1 <= capacity)
            assertEquals(items, sized.primary + sized.picker)
            assertTrue(sized.shortcuts.size <= 2)
        }
        val wide = AppLayout(items, choices, 3, expanded = true)
        assertEquals(core, wide.primary)
        assertEquals(listOf(RailPlace.Photos, RailPlace.Lists, RailPlace.Chores, RailPlace.AddressBook), wide.shortcuts.map { it.id })
        assertFalse(wide.inPicker(RailPlace.AddressBook))
    }

    @Test
    fun onlyPersonalAdultDevicesCanDiscoverDisabledApps() {
        val adult = HomeState(phase = HomeState.Phase.Member, cannotChange = false, appAccess = personalApps(BuiltInApp.Lists))
        assertEquals(listOf(RailPlace.Chores, RailPlace.AddressBook, RailPlace.Photos), adult.discoverApps())
        for (device in listOf(adult.copy(isChild = true), adult.copy(role = "shared"), adult.copy(shared = true),
            adult.copy(familyScreen = true), adult.copy(cannotChange = true))) {
            assertTrue(device.discoverApps().isEmpty())
        }
        val addressBook = RailPlace.AddressBook.item(false)
        assertTrue(addressBook.matches("CONTACTS"))
        assertTrue(addressBook.matches("holiday cards"))
        assertFalse(addressBook.matches("chores"))
    }

    @Test
    fun activeListLinksAreBoundedAndSearchAlsoFindsFinishedLists() {
        val lists = (0..5).map { ListSummary("id$it", "List $it", null, false, true, false, it, emptyList()) }
        assertEquals(lists.subList(1, 4), listLinks(lists, ""))
        assertEquals(lists, listLinks(lists, "list"))
        assertEquals(lists.take(1), listLinks(lists, "List 0"))
    }
}
