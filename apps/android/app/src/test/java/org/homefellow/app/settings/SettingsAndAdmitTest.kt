package org.homefellow.app.settings

import java.util.Locale
import org.homefellow.app.PersonSummary
import org.homefellow.app.ask.ForTestingTapTracker
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SettingsAndAdmitTest {

    @Test
    fun parsesDeviceListAndFiltersActiveDevices() {
        val json = JSONObject(
            """
            {
              "devices": [
                {
                  "device": "d1",
                  "this_device": true,
                  "name": "Sam's Pixel",
                  "person": "p1",
                  "adult": true,
                  "shared": false,
                  "family_screen": false,
                  "joined_at": 1,
                  "removed_at": null,
                  "last_entry_at": "2026-11-26T12:00:00Z"
                },
                {
                  "device": "d2",
                  "this_device": false,
                  "name": "The kitchen screen",
                  "person": null,
                  "adult": false,
                  "shared": true,
                  "family_screen": true,
                  "joined_at": 2,
                  "removed_at": null,
                  "last_entry_at": "2026-11-26T11:30:00Z"
                },
                {
                  "device": "d3",
                  "this_device": false,
                  "name": "Old tablet",
                  "person": "p2",
                  "adult": false,
                  "shared": false,
                  "family_screen": false,
                  "joined_at": 3,
                  "removed_at": 10,
                  "last_entry_at": null
                }
              ]
            }
            """.trimIndent(),
        )

        val devices = SettingsParser.parseDevices(json)
        assertEquals(3, devices.size)
        assertTrue(devices[0].thisDevice)
        assertTrue(devices[0].isActive)
        assertTrue(devices[1].shared)
        assertTrue(devices[1].familyScreen)
        assertFalse(devices[2].isActive)
        assertEquals(2, devices.count { it.isActive })
    }

    @Test
    fun parsesDeviceSettingsIncludingNightModeToggleAndCalendars() {
        val activeNight = JSONObject(
            """
            {
              "settings": {
                "device": "d2",
                "shared": true,
                "name": "The kitchen screen",
                "family_screen": true,
                "chores": true,
                "lists": true,
                "todos": false,
                "rests_after": 10,
                "night_from": 1260,
                "night_to": 390,
                "code_set": true,
                "calendars": [
                  {
                    "calendar": "c1",
                    "name": "Family",
                    "colour": "#3A7BD5",
                    "shared_as": "everything",
                    "chosen": "everything",
                    "shown_as": "everything"
                  },
                  {
                    "calendar": "c2",
                    "name": "Work",
                    "colour": "#888888",
                    "shared_as": "busy_only",
                    "chosen": null,
                    "shown_as": "busy_only"
                  }
                ]
              }
            }
            """.trimIndent(),
        )

        val settings = SettingsParser.parseDeviceSettings(activeNight)
        assertNotNull(settings)
        settings!!
        assertTrue(settings.shared)
        assertTrue(settings.familyScreen)
        assertTrue(settings.chores)
        assertFalse(settings.todos)
        assertEquals(10, settings.restsAfter)
        assertTrue(settings.nightModeEnabled)
        assertTrue(settings.codeSet)
        assertEquals("9:00 PM", SettingsRules.formatMinutesOfDay(settings.nightFrom))
        assertEquals("6:30 AM", SettingsRules.formatMinutesOfDay(settings.nightTo))
        assertEquals(2, settings.calendars.size)
        assertEquals("Busy only", SettingsRules.shownAsLabel(settings.calendars[1].shownAs))

        // Equal night_from and night_to disables night mode
        val nightOffJson = JSONObject(activeNight.toString()).apply {
            getJSONObject("settings").put("night_from", 0).put("night_to", 0)
        }
        val nightOff = SettingsParser.parseDeviceSettings(nightOffJson)!!
        assertFalse(nightOff.nightModeEnabled)
    }

    @Test
    fun validatesFourDigitPinAndNearPairingCode() {
        assertTrue(SettingsRules.isValidPin("1234"))
        assertTrue(SettingsRules.isValidPin("0000"))
        assertFalse(SettingsRules.isValidPin("123"))
        assertFalse(SettingsRules.isValidPin("12345"))
        assertFalse(SettingsRules.isValidPin("12a4"))
        assertFalse(SettingsRules.isValidPin(""))

        assertTrue(SettingsRules.isValidNearCodeFormat("hfnear2:ABCDEFGHIJKLMNOPQRSTUVWXYZ012345"))
        assertTrue(SettingsRules.isValidNearCodeFormat("  hfnear2:1234567890abcdef1234  "))
        assertFalse(SettingsRules.isValidNearCodeFormat("hfnear1:1234567890abcdef"))
        assertFalse(SettingsRules.isValidNearCodeFormat("hfnear2:short"))
        assertFalse(SettingsRules.isValidNearCodeFormat("hfnear2:has space in code 123456"))
        assertFalse(SettingsRules.isValidNearCodeFormat("homefellow://join?invite=abc"))
    }

    @Test
    fun admitRoleSelectionHandlesKindNotChildProperly() {
        val people = listOf(
            PersonSummary(id = "p1", name = "Sam", kind = "adult"),
            PersonSummary(id = "p2", name = "Nora", kind = "child"),
            PersonSummary(id = "p3", name = "Alex", kind = null), // unset kind treated as adult (kind != "child")
            PersonSummary(id = "p4", name = "Moved", kind = "adult", gone = true),
            PersonSummary(id = "p5", name = "Gran", kind = "adult", livesHere = false),
        )

        assertTrue(SettingsRules.isPersonAdult(people[0]))
        assertFalse(SettingsRules.isPersonAdult(people[1]))
        assertTrue(SettingsRules.isPersonAdult(people[2]))

        val allCandidates = SettingsRules.admitPeopleCandidates(people, childrenOnly = false)
        assertEquals(listOf("p1", "p2", "p3"), allCandidates.map { it.id })

        val childCandidates = SettingsRules.admitPeopleCandidates(people, childrenOnly = true)
        assertEquals(listOf("p2"), childCandidates.map { it.id })

        val sharedWhose = NearAdmitWhose.Shared("The kitchen screen")
        assertTrue(sharedWhose.isReady)
        assertFalse(sharedWhose.admitAsAdult)
        assertEquals(mapOf("shared" to true, "name" to "The kitchen screen"), sharedWhose.wireFields())
        assertFalse(NearAdmitWhose.Shared("   ").isReady)

        val personWhose = NearAdmitWhose.Person("p1", adult = true, name = "Sam")
        assertTrue(personWhose.isReady)
        assertTrue(personWhose.admitAsAdult)
        assertEquals(mapOf("person" to "p1", "person_name" to "Sam"), personWhose.wireFields())
    }

    @Test
    fun formatsTimeZoneDisplayNamesAndParsesBackupInfo() {
        val chicago = SettingsRules.formatTimeZoneName("America/Chicago", Locale.US)
        assertTrue("Expected Central time display name, got $chicago", chicago.contains("Central", ignoreCase = true))
        assertFalse(chicago.contains("America/Chicago"))

        val nyc = SettingsRules.formatTimeZoneName("America/New_York", Locale.US)
        assertTrue("Expected Eastern time display name, got $nyc", nyc.contains("Eastern", ignoreCase = true))
        assertEquals("New York", SettingsRules.formatTimeZoneCity("America/New_York"))

        val info = RecoveryRequests.inspect(java.io.File("example.hfbackup")).decode(
            JSONObject(
                """
                {
                  "made_by": "d1",
                  "made_at": "2026-11-26T08:00:00Z",
                  "position": 42,
                  "maker_belongs": true,
                  "this_household": true
                }
                """.trimIndent(),
            ),
        )
        assertNotNull(info)
        assertEquals("d1", info!!.madeBy)
        assertEquals(42L, info.position)
        assertTrue(info.makerBelongs)
        assertTrue(info.thisHousehold)
    }

    @Test
    fun sevenQuickTapsUnlockForTestingAndSlowGapResets() {
        var run = emptyList<Long>()
        var unlocked = false
        for (i in 0 until 6) {
            val (u, next) = ForTestingTapTracker.tap(1_000L + i * 300L, run)
            unlocked = u
            run = next
            assertFalse(unlocked)
        }
        val (u7, next7) = ForTestingTapTracker.tap(1_000L + 6 * 300L, run)
        assertTrue(u7)
        assertTrue(next7.isEmpty())

        // Gap > 1500ms resets the tap run
        val (uSlow, slowRun) = ForTestingTapTracker.tap(5_000L, listOf(1_000L, 1_200L, 1_400L))
        assertFalse(uSlow)
        assertEquals(listOf(5_000L), slowRun)
    }
}
