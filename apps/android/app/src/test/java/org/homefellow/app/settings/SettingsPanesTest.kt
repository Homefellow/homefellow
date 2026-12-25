package org.homefellow.app.settings

import org.homefellow.app.PersonSummary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Settings as a list and its page (medium and wider). */
class SettingsPanesTest {
    @Test
    fun theHouseholdsFirstPageShowsFirst() {
        // Household (Name, Time zone, First day of the week), as the iPad opens.
        assertEquals(SettingsRoute.Household, SettingsPanes.first(grownUp = true))
        assertTrue(SettingsPanes.isSection(SettingsPanes.first(grownUp = true)))
        // A device that can't open the household's rows opens on the first page it can.
        assertEquals(SettingsRoute.Devices(), SettingsPanes.first(grownUp = false))
    }

    @Test
    fun aPageWithinDevicesKeepsDevicesChosen() {
        val dev = DeviceInfoItem(device = "d1", thisDevice = true, name = "Sam tablet", person = null, adult = true, shared = false, familyScreen = false, joinedAt = null, removedAt = null, lastEntryAt = null)
        assertEquals(SettingsRoute.Devices(), SettingsPanes.section(SettingsRoute.DeviceDetail(dev)))
        assertTrue(SettingsPanes.isChosen(SettingsPanes.section(SettingsRoute.AdmitDevice()), SettingsRoute.Devices()))
        assertFalse(SettingsPanes.isSection(SettingsRoute.DeviceDetail(dev)))
    }

    @Test
    fun nameAndTimeZoneOpenWithinHousehold() {
        assertEquals(SettingsRoute.Household, SettingsPanes.section(SettingsRoute.HouseholdName))
        assertEquals(SettingsRoute.Household, SettingsPanes.section(SettingsRoute.TimeZone))
        assertFalse(SettingsPanes.isSection(SettingsRoute.HouseholdName))
        assertEquals(SettingsRoute.Household, SettingsPanes.parent(SettingsRoute.TimeZone))
        assertEquals(SettingsRoute.Root, SettingsPanes.parent(SettingsRoute.Household))
    }

    @Test
    fun aSectionsOwnPageHasNoBackArrow() {
        assertTrue(SettingsPanes.isSection(SettingsRoute.Recovery))
        assertTrue(SettingsPanes.isSection(SettingsRoute.Devices()))
        assertFalse(SettingsPanes.isChosen(SettingsRoute.Recovery, SettingsRoute.Calendars))
        assertTrue(SettingsPanes.isSection(SettingsRoute.People))
        assertTrue(SettingsPanes.isChosen(SettingsRoute.People, SettingsRoute.People))
    }

    @Test
    fun peopleListsWhoLivesHereInTheHouseholdsOrder() {
        val people = listOf(
            PersonSummary(id = "jo", name = "Jo", kind = "adult"),
            PersonSummary(id = "gran", name = "Gran", kind = "adult", livesHere = false),
            PersonSummary(id = "sam", name = "Sam", kind = "child", livesHere = true),
            PersonSummary(id = "old", name = "Old", gone = true),
        )
        assertEquals(listOf("jo", "sam"), SettingsRules.roster(people).map { it.id })
    }
}
