package org.homefellow.app

import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreOperation
import org.json.JSONObject

/** One presentation lifetime. A sync can switch away and back between consecutive reads. */
internal data class DeviceAccess(
    val phase: HomeState.Phase,
    val householdId: String?,
    val deviceId: String?,
    val personId: String?,
    val role: String,
    val familyScreen: Boolean,
    val shared: Boolean,
    val revision: String?,
) {
    val member get() = phase == HomeState.Phase.Member || phase == HomeState.Phase.PersonNeeded
    val personal get() = phase == HomeState.Phase.Member && !shared && !familyScreen && (role == "adult" || role == "child")

    fun replaces(old: DeviceAccess) = old.householdId != null && old != this

    /** Drop the last projection before suspending to load the new one. */
    fun opening(previous: HomeState) = HomeState(
        phase = phase,
        statusUnavailable = phase == HomeState.Phase.Closed,
        householdId = householdId,
        thisDeviceId = deviceId,
        thisPersonId = personId,
        role = role,
        isChild = role == "child",
        familyScreen = familyScreen,
        shared = shared,
        accessRevision = revision,
        deviceType = if (previous.thisDeviceId == deviceId) previous.deviceType else "unknown",
        coreRevision = previous.coreRevision,
        householdReset = previous.householdReset,
        accessGeneration = previous.accessGeneration,
    )

    companion object {
        val reading = CoreRead(CoreOperation.Status, emptyMap(), ::from)

        fun phaseForStatus(status: JSONObject): HomeState.Phase = when (status.opt("state") as? String) {
            "not_set_up" -> HomeState.Phase.NotSetUp
            "needs_invite" -> HomeState.Phase.NeedsInvite
            "removed" -> HomeState.Phase.Removed
            "recovering" -> HomeState.Phase.Recovering
            "member" -> if (status.opt("person_needed") == true) HomeState.Phase.PersonNeeded else HomeState.Phase.Member
            else -> HomeState.Phase.Closed
        }

        /** Normalizes core role strings (`"grown_up"`, `"child"`, `"shared"`) to `"adult"`, `"child"`, `"shared"`. */
        fun normalizeRole(rawRole: String?, adultFlag: Boolean?): String = when (rawRole?.lowercase()) {
            "grown_up", "adult" -> "adult"
            "child" -> "child"
            "shared" -> "shared"
            null -> when (adultFlag) {
                true -> "adult"
                false -> "child"
                null -> "unknown"
            }
            else -> "unknown"
        }

        private val unavailable = DeviceAccess(HomeState.Phase.Closed, null, null, null, "unknown", false, false, null)

        fun from(status: JSONObject): DeviceAccess {
            val phase = phaseForStatus(status)
            if (phase == HomeState.Phase.Closed) return unavailable

            // Old replies used an explicit adult flag. Malformed fields are
            // never equivalent to an omitted flag or a personal device.
            for (key in listOf("family_screen", "person_needed")) {
                if (status.has(key) && status.opt(key) !is Boolean) return unavailable
            }
            fun id(key: String) = (status.opt(key) as? String)?.takeIf { it.isNotBlank() && it == it.trim() }
            val household = id("household")
            val device = id("device")
            val person = id("person")
            val revision = id("access_revision")
            val adult = if (status.isNull("adult")) null else status.opt("adult") as? Boolean ?: return unavailable
            val role = if (status.has("role") && !status.isNull("role")) {
                normalizeRole(status.opt("role") as? String ?: return unavailable, null)
            } else normalizeRole(null, adult)
            if (phase == HomeState.Phase.Member || phase == HomeState.Phase.PersonNeeded) {
                if (household == null || device == null || role == "unknown") return unavailable
                if (adult != null && adult != (role == "adult")) return unavailable
                if (phase == HomeState.Phase.Member && role != "shared" && person == null) return unavailable
                if (status.has("access_revision") && revision == null) return unavailable
            }
            return DeviceAccess(
                phase, household, device, person, role,
                status.opt("family_screen") == true, role == "shared", revision,
            )
        }
    }
}

internal val HomeState.access get() = DeviceAccess(
    phase, householdId, thisDeviceId, thisPersonId, role, familyScreen, shared, accessRevision,
)
