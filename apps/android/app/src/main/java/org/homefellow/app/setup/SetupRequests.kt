package org.homefellow.app.setup

import org.homefellow.app.DeviceAccess
import org.homefellow.app.HomeState
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.flagField
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

/** Setup owns the transition. Only a recognized reply can retire a draft or
 * open a member's home. Each new delivery gets its own idempotency token. */
internal object SetupRequests {
    private fun member(reply: JSONObject): DeviceAccess =
        DeviceAccess.from(reply).takeIf { it.member } ?: unreadable("state")

    fun start(
        mailbox: String,
        household: String,
        yourName: String,
        deviceName: String,
        timeZone: String,
        weekStarts: String,
        deviceType: String? = null,
        setupChildren: Boolean? = null,
    ) = CoreSave(CoreOperation.Start, buildMap {
        put("mailbox", mailbox)
        put("household", household)
        put("name", yourName)
        put("device_name", deviceName)
        put("time_zone", timeZone)
        put("week_starts", weekStarts)
        if (setupChildren != null) put("setup_children", setupChildren)
        if (deviceType != null) put("device_type", deviceType)
    }, ::member)

    fun join(
        invite: String,
        deviceName: String,
        person: String? = null,
        newName: String? = null,
        shared: Boolean = false,
        personLater: Boolean = false,
        deviceType: String? = null,
    ) = CoreSave(CoreOperation.Join, buildMap {
        put("invite", invite)
        put("device_name", deviceName)
        if (deviceType != null) put("device_type", deviceType)
        if (shared) put("shared", true) else personFields(person, newName, personLater)
    }, ::member)

    fun recover(
        mailbox: String,
        words: String,
        deviceName: String,
        person: String? = null,
        newName: String? = null,
        personLater: Boolean = false,
        deviceType: String? = null,
    ) = CoreSave(CoreOperation.Recover, buildMap {
        put("mailbox", mailbox)
        put("words", words)
        put("device_name", deviceName)
        if (deviceType != null) put("device_type", deviceType)
        personFields(person, newName, personLater)
    }, ::member)

    private fun MutableMap<String, Any?>.personFields(person: String?, newName: String?, later: Boolean) {
        when {
            person != null -> put("person", person)
            !newName.isNullOrBlank() -> put("name", newName)
            later -> put("person_later", true)
        }
    }

    fun setPerson(person: String?, newName: String?, change: Boolean) = CoreSave(
        CoreOperation.SetDevicePerson,
        buildMap {
            put("device_kind", "Android")
            personFields(person, newName, false)
            if (change) put("change", true)
        },
        { reply ->
            val saved = if (person == null) SavedRow.decode(reply) else SavedRow.forEntity(reply, person)
            reply.flagField("existing")
            val status = member(reply.optJSONObject("status") ?: unreadable("status"))
            if (saved.id != status.personId) unreadable("person")
            saved
        },
    )

    private fun left(reply: JSONObject) {
        if (DeviceAccess.from(reply).phase != HomeState.Phase.NotSetUp) unreadable("state")
    }

    fun forget() = CoreSave(CoreOperation.ForgetHousehold, emptyMap(), ::left)

    val abandon = CoreEffect(CoreOperation.AbandonRecovery, emptyMap()) {
        left(it)
        it.textField("abandoned_household")
        it.textField("still_listed")
        Unit
    }
}
