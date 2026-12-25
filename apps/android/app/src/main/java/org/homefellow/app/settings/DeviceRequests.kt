package org.homefellow.app.settings

import org.homefellow.app.core.nodeSettingsFields
import org.homefellow.app.DeviceAccess
import org.homefellow.app.HomeState
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.ShownAs
import org.homefellow.app.core.countField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable

internal enum class EventAccess(val wire: String) {
    Off("off"), Code("code"), Anyone("anyone"),
}

internal enum class NightTime { Start, End }

/** A setting is a patch. A switch the person didn't touch must not overwrite another phone's edit. */
internal class DeviceChange(
    shared: Boolean? = null,
    name: String? = null,
    familyScreen: Boolean? = null,
    chores: Boolean? = null,
    lists: Boolean? = null,
    todos: Boolean? = null,
    events: EventAccess? = null,
    restsAfter: Int? = null,
    nightFrom: Int? = null,
    nightTo: Int? = null,
) {
    val fields = buildMap<String, Any> {
        shared?.let { put("shared", it) }
        name?.let { put("name", it) }
        familyScreen?.let { put("family_screen", it) }
        chores?.let { put("chores", it) }
        lists?.let { put("lists", it) }
        todos?.let { put("todos", it) }
        events?.let { put("events_edit", it.wire) }
        restsAfter?.let { put("rests_after", it) }
        nightFrom?.let { put("night_from", it) }
        nightTo?.let { put("night_to", it) }
    }
}

/** Shared by setup, device management, reminders, calendar senders and the Family Screen. */
internal object DeviceRequests {
    fun continueWithoutCopy() = CoreSave(CoreOperation.CarryOnWithoutCopy, emptyMap(), {
        val next = DeviceAccess.from(it)
        if (next.phase == HomeState.Phase.Closed) unreadable("state")
        next
    })

    fun node(
        device: String,
        node: Boolean? = null,
        writeLists: Boolean? = null,
        writeCalendars: Boolean? = null,
        writeTodos: Boolean? = null,
        writeHome: Boolean? = null,
    ) = CoreSave(
        CoreOperation.SetNodeSettings,
        nodeSettingsFields(device, node, writeLists, writeCalendars, writeTodos, writeHome),
        { reply -> SavedRow.decode(reply).also { if (it.id != device) unreadable("id") } },
    )

    val currentDevice = CoreRead(CoreOperation.Status, emptyMap()) { it.textField("device") }
    val mailbox = CoreRead(CoreOperation.Status, emptyMap()) { it.optionalText("mailbox") }

    val devices = CoreRead(CoreOperation.Devices, emptyMap()) { reply ->
        val rows = reply.optJSONArray("devices") ?: unreadable("devices")
        val seen = mutableSetOf<String>()
        for (index in 0 until rows.length()) {
            val row = rows.optJSONObject(index) ?: unreadable("devices")
            if (!seen.add(row.textField("device"))) unreadable("device")
            row.flagField("this_device")
            row.flagField("adult")
            if (!row.has("removed_at")) unreadable("removed_at")
            if (!row.isNull("removed_at")) row.countField("removed_at")
            if (!row.isNull("person")) row.textField("person")
            for (key in listOf("shared", "family_screen", "node")) if (row.has(key)) row.flagField(key)
        }
        SettingsParser.parseDevices(reply)
    }

    fun settings(device: String? = null) = CoreRead(
        CoreOperation.DeviceSettings, if (device == null) emptyMap() else mapOf("device" to device),
    ) { reply ->
        val record = reply.optJSONObject("settings") ?: unreadable("settings")
        val id = record.textField("device")
        if (device != null && id != device) unreadable("device")
        for (key in listOf("shared", "family_screen", "code_set", "todos", "chores", "lists")) record.flagField(key)
        if (record.has("events_edit") && EventAccess.entries.none { it.wire == record.opt("events_edit") }) {
            unreadable("events_edit")
        }
        SettingsParser.parseDeviceSettings(reply) ?: unreadable("settings")
    }

    val missingFiles = CoreRead(CoreOperation.MissingFiles, emptyMap()) {
        it.optJSONArray("files")?.length() ?: unreadable("files")
    }

    fun invite(adult: Boolean) = CoreEffect(CoreOperation.Invite, mapOf("adult" to adult)) { it.textField("invite") }

    fun remove(device: String) = CoreSave(CoreOperation.Remove, mapOf("device" to device), {
        if (it.textField("removed") != device) unreadable("removed")
    })

    fun change(device: String, change: DeviceChange) = CoreSave(
        CoreOperation.SetDeviceSettings,
        mapOf("device" to device, "change" to change.fields), SavedRow.Companion::decode,
    )

    fun type(kind: String) = CoreSave(CoreOperation.SetDeviceType, mapOf("device_type" to kind), {
        if (it.textField("device_type") != kind) unreadable("device_type")
    })

    fun calendar(device: String, calendar: String, visibility: ShownAs) = CoreSave(
        CoreOperation.SetScreenCalendar,
        mapOf("device" to device, "calendar" to calendar, "shown_as" to visibility.wireValue), SavedRow.Companion::decode,
    )

    fun code(device: String, code: String) = CoreSave(
        CoreOperation.SetScreenCode, mapOf("device" to device, "code" to code), SavedRow.Companion::decode,
    )

    // Checking a PIN can consume an attempt. Never cache the result or automatically replay it.
    fun checkCode(code: String) = CoreEffect(CoreOperation.CheckScreenCode, mapOf("code" to code)) {
        if (!it.flagField("right")) unreadable("right")
    }

    fun movingOut(person: String) = CoreSave(
        CoreOperation.ChangeEntity,
        mapOf("entity" to person, "change" to mapOf("fields" to mapOf("type" to "person", "lives_here" to false))),
        SavedRow.Companion::decode,
    )
}
