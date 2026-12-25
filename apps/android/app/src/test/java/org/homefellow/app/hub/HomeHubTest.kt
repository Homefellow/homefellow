package org.homefellow.app.hub

import org.homefellow.app.core.Core
import org.homefellow.app.core.nodeSettingsFields
import org.homefellow.app.settings.DeviceInfoItem
import org.homefellow.app.settings.NodeWrites
import org.homefellow.app.settings.SettingsParser
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The household's always-on Homefellow (`node`): the devices' and a device's settings with and without it, the
 * `set_node_settings` command's fields, this phone's local address for it, and which device is the hub. For the
 * invented Riveras: Sam's and Jo's phones, Nora's tablet, and their home hub.
 */
class HomeHubTest {

    private val sam = "d0000000000000000000000000000001"
    private val hubId = "d0000000000000000000000000000009"
    private val oldHub = "d0000000000000000000000000000008"

    /** A command's fields as the core gets them (`Core.call` wraps them the same way). */
    private fun wire(args: Map<String, Any?>): JSONObject = Core.wrap(args) as JSONObject

    private fun JSONObject.keyNames(): Set<String> = keys().asSequence().toSet()

    @Test
    fun screenPrefersAReachableCurrentHubWithoutRosterOrWritePermissions() {
        val chosen = HubRules.forScreen(listOf(oldHub, hubId)) { if (it == oldHub) null else "http://home.local:7420" }
        assertEquals(hubId, chosen?.device)
        assertEquals("", chosen?.name)
        assertEquals(NodeWrites(), chosen?.writes)
        assertNull(HubRules.forScreen(emptyList()) { "http://home.local:7420" })
    }

    // ---- devices and device_settings ----

    @Test
    fun devicesSayWhichIsTheHubAndWhatItMayWrite() {
        val reply = JSONObject(
            """
            {"ok": true, "devices": [
              {"device": "$sam", "this_device": true, "name": "Sam's Pixel", "person": "p1", "adult": true,
               "shared": false, "family_screen": false, "node": false,
               "node_writes": {"lists": false, "calendars": false, "todos": false, "home": false},
               "joined_at": 1, "removed_at": null, "last_entry_at": "2026-11-26T12:00:00Z"},
              {"device": "$hubId", "this_device": false, "name": "The Riveras' home hub", "person": null, "adult": false,
               "shared": false, "family_screen": false, "node": true,
               "node_writes": {"lists": true, "calendars": true, "todos": false, "home": false},
               "joined_at": 4, "removed_at": null, "last_entry_at": null}
            ]}
            """.trimIndent(),
        )
        val devices = SettingsParser.parseDevices(reply)
        assertFalse(devices[0].node)
        assertEquals(NodeWrites(), devices[0].nodeWrites)
        assertTrue(devices[1].node)
        assertEquals(NodeWrites(lists = true, calendars = true), devices[1].nodeWrites)
    }

    @Test
    fun anOlderReplyWithoutTheHubFieldsHasNoHub() {
        val reply = JSONObject(
            """
            {"devices": [{"device": "$sam", "this_device": true, "name": "Sam's Pixel", "adult": true,
              "shared": false, "family_screen": false, "joined_at": 1, "removed_at": null}]}
            """.trimIndent(),
        )
        val d = SettingsParser.parseDevices(reply).single()
        assertFalse(d.node)
        assertEquals(NodeWrites(), d.nodeWrites)
        assertNull(HubRules.pick(listOf(d)) { "http://home.local:7420" })
    }

    @Test
    fun aDevicesSettingsSayWhatTheHubMayWrite() {
        val withHub = SettingsParser.parseDeviceSettings(
            JSONObject(
                """
                {"settings": {"device": "$hubId", "shared": false, "name": "The Riveras' home hub",
                  "family_screen": false, "chores": true, "lists": true, "todos": true, "events_edit": "code",
                  "rests_after": 5, "night_from": 1260, "night_to": 390, "code_set": false, "node": true,
                  "node_writes": {"lists": false, "calendars": true, "todos": true, "home": true}, "calendars": []}}
                """.trimIndent(),
            ),
        )!!
        assertTrue(withHub.node)
        assertEquals(NodeWrites(calendars = true, todos = true, home = true), withHub.nodeWrites)

        val without = SettingsParser.parseDeviceSettings(
            JSONObject("""{"settings": {"device": "$sam", "shared": false, "name": "Sam's Pixel", "calendars": []}}"""),
        )!!
        assertFalse(without.node)
        assertEquals(NodeWrites(), without.nodeWrites)
    }

    // ---- set_node_settings ----

    @Test
    fun nodeSettingsSendOnlyWhatsSet() {
        val one = wire(nodeSettingsFields(hubId, writeLists = true))
        assertEquals(setOf("device", "change"), one.keyNames())
        assertEquals(hubId, one.getString("device"))
        assertEquals(setOf("write_lists"), one.getJSONObject("change").keyNames())
        assertTrue(one.getJSONObject("change").getBoolean("write_lists"))

        val off = wire(nodeSettingsFields(hubId, writeHome = false)).getJSONObject("change")
        assertEquals(setOf("write_home"), off.keyNames())
        assertFalse(off.getBoolean("write_home"))

        val all = wire(
            nodeSettingsFields(hubId, node = true, writeLists = true, writeCalendars = false, writeTodos = true, writeHome = false),
        ).getJSONObject("change")
        assertEquals(setOf("node", "write_lists", "write_calendars", "write_todos", "write_home"), all.keyNames())

        val none = wire(nodeSettingsFields(hubId)).getJSONObject("change")
        assertEquals(0, none.length())
    }

    // ---- The local address ----

    @Test
    fun aLocalAddressIsTidiedAsItsKept() {
        assertEquals("http://home.local:7420", HubAddress.normalize("http://home.local:7420"))
        assertEquals("http://home.local:7420", HubAddress.normalize("  home.local:7420/  "))
        assertEquals("http://home.local:7420", HubAddress.normalize("http://home.local:7420///"))
        assertEquals("https://home.local:7420", HubAddress.normalize("https://home.local:7420/"))
        assertEquals("http://home.local:7420/photos", HubAddress.normalize("home.local:7420/photos/"))
        assertNull(HubAddress.normalize(""))
        assertNull(HubAddress.normalize("   "))
        assertNull(HubAddress.normalize(null))
        assertNull("a scheme alone is no address", HubAddress.normalize("http://"))
    }

    @Test
    fun anAwayFromHomeAddressIsKeptAsGiven() {
        val endpoint = "ab".repeat(32)
        assertEquals("iroh://$endpoint", HubAddress.normalize("iroh://$endpoint"))
        assertEquals("iroh://$endpoint", HubAddress.normalize("  iroh://$endpoint/  "))
        assertEquals(
            "its relay and direct hints stay as they are",
            "iroh://$endpoint?relay=none&addr=192.0.2.20:7423",
            HubAddress.normalize("iroh://$endpoint?relay=none&addr=192.0.2.20:7423"),
        )
        assertNull("a scheme alone is no address", HubAddress.normalize("iroh://"))
        val hub = HubRules.pick(listOf(device(hubId, node = true))) { "iroh://$endpoint" }!!
        assertTrue("an away-from-home address is as ready as a home one", hub.ready)
    }

    // ---- Which device is the hub ----

    private fun device(id: String, node: Boolean, removedAt: Long? = null, name: String = "Device") = DeviceInfoItem(
        device = id, thisDevice = false, name = name, person = null, adult = false, shared = false, familyScreen = false,
        joinedAt = 1, removedAt = removedAt, lastEntryAt = null, node = node,
    )

    @Test
    fun theHubIsTheFirstThatBelongsPreferringOneWithAnAddress() {
        val phone = device(sam, node = false)
        val first = device(oldHub, node = true, name = "The old hub")
        val second = device(hubId, node = true, name = "The Riveras' home hub")

        // No hub at all: nothing about a hub shows anywhere.
        assertNull(HubRules.pick(listOf(phone)) { null })

        // A hub with no address here yet: there, but its home library isn't ready.
        val bare = HubRules.pick(listOf(phone, first, second)) { null }!!
        assertEquals(oldHub, bare.device)
        assertFalse(bare.ready)

        // The one this phone has an address for wins.
        val addressed = HubRules.pick(listOf(phone, first, second)) { if (it == hubId) "http://home.local:7420" else null }!!
        assertEquals(hubId, addressed.device)
        assertEquals("http://home.local:7420", addressed.address)
        assertTrue(addressed.ready)

        // A removed hub is no hub.
        val gone = HubRules.pick(listOf(phone, device(oldHub, node = true, removedAt = 9))) { "http://home.local:7420" }
        assertNull(gone)
    }

    // ---- The hub's page ----

    @Test
    fun theHubsPageOffersOnlyWhatThisPhoneMayChange() {
        assertEquals("a grown-up's phone", HubPage(switches = true, address = true), HubRules.page(isGrownUp = true, cannotChange = false, settingsRead = true))
        assertEquals("before its settings are read", HubPage(switches = false, address = true), HubRules.page(isGrownUp = true, cannotChange = false, settingsRead = false))
        assertEquals("a child's phone sets only its own address", HubPage(switches = false, address = true), HubRules.page(isGrownUp = false, cannotChange = false, settingsRead = true))
        assertEquals(
            "only looking: nothing to edit, as on the iPhone",
            HubPage(switches = false, address = false),
            HubRules.page(isGrownUp = false, cannotChange = true, settingsRead = true),
        )
        assertEquals(HubPage(switches = false, address = false), HubRules.page(isGrownUp = true, cannotChange = true, settingsRead = true))
    }

    // ---- Words ----

    @Test
    fun theHubsWords() {
        assertEquals("Always-on Homefellow", HubWords.ALWAYS_ON)
        assertEquals("It never removes anything.", HubWords.NEVER_REMOVES)
        assertEquals(HubWords.ADDRESS_FOOTER, HubWords.addressFooter(HubWords.PHONE))
        assertEquals(
            "Where this tablet finds the home hub: its address at home, or its iroh:// address for when you're away. Kept on this tablet only.",
            HubWords.addressFooter(HubWords.TABLET),
        )
        assertEquals("Can add to lists and tick them off", HubWords.LISTS_DETAIL)
        assertTrue("the address can be the hub's away-from-home one", HubWords.ADDRESS_EXAMPLE.contains("iroh://"))
        assertTrue(HubWords.addressFooter(HubWords.TABLET).contains("iroh://"))
        HubWords.ALL.forEach { words ->
            assertFalse("no exclamation marks: $words", words.contains('!'))
            listOf("node", "server", "sync", "api", "llm", "token", "device", "items").forEach { never ->
                assertFalse("never \"$never\": $words", Regex("\\b$never\\b").containsMatchIn(words.lowercase()))
            }
        }
    }
}
