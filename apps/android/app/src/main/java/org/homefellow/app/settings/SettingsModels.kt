package org.homefellow.app.settings

import org.homefellow.app.core.ScreenTimes
import java.util.Locale
import org.homefellow.app.PersonSummary
import org.json.JSONArray
import org.json.JSONObject
import org.homefellow.app.core.jsonObjects
import org.homefellow.app.core.nonBlankString
import org.homefellow.app.core.optLongOrNull

/** What a grown-up has let the household's home hub write (`node_writes`); it never removes anything. */
data class NodeWrites(
    val lists: Boolean = false,
    val calendars: Boolean = false,
    val todos: Boolean = false,
    val home: Boolean = false,
)

/** One device returned by `devices`. */
data class DeviceInfoItem(
    val device: String,
    val thisDevice: Boolean,
    val name: String,
    val person: String?,
    val adult: Boolean,
    val shared: Boolean,
    val familyScreen: Boolean,
    val joinedAt: Long?,
    val removedAt: Long?,
    val lastEntryAt: String?,
    /** The household's always-on home hub ("Always-on Homefellow" in the app's words). */
    val node: Boolean = false,
    val nodeWrites: NodeWrites = NodeWrites(),
    /** `phone`, `tablet`, `computer`, `frame`, or `unknown` for one that never said. */
    val deviceType: String = "unknown",
    val reportedName: String? = name,
) {
    val isActive: Boolean get() = removedAt == null
}

/** One calendar row inside `device_settings`. */
data class ScreenCalendarItem(
    val calendar: String,
    val name: String,
    val colour: String?,
    val sharedAs: String,
    val chosen: String?,
    val shownAs: String,
)

/** One device's full settings returned by `device_settings`. */
data class DeviceSettingsData(
    val device: String,
    val shared: Boolean,
    val name: String,
    val familyScreen: Boolean,
    val chores: Boolean,
    val lists: Boolean,
    val todos: Boolean,
    val times: ScreenTimes,
    val deviceType: String?,
    val hubDevices: List<String>,
    val codeSet: Boolean,
    val eventsEdit: String = "code",
    val calendars: List<ScreenCalendarItem>,
    /** The household's always-on home hub, and what it may write. */
    val node: Boolean = false,
    val nodeWrites: NodeWrites = NodeWrites(),
) {
    val restsAfter get() = times.restsAfterMinutes
    val nightFrom get() = times.nightFrom ?: 21 * 60
    val nightTo get() = times.nightTo ?: 6 * 60 + 30
    /** Night mode is off when start and end minutes are equal (matching `ScreenTimes.isNight`). */
    val nightModeEnabled: Boolean get() = times.nightFrom != null && times.nightTo != null && nightFrom != nightTo
}

/** Recovery & backup status extracted from `status`. */
data class RecoveryStatus(
    val hasRecoveryCode: Boolean = false,
    val recoveryWaiting: Boolean = false,
    val recoveryWordsChanged: Boolean = false,
    val backupWanted: Boolean = false,
    val keyPending: Boolean = false,
)

/** Header summary returned by `backup_info` without decrypting the backup. */
data class BackupInfoData(
    val madeBy: String,
    val madeAt: String,
    val position: Long,
    val makerBelongs: Boolean,
    val thisHousehold: Boolean,
    /** Sealed to the household's current recovery words; false when written before them (`current_key`). */
    val currentKey: Boolean = true,
)

/**
 * What a chosen backup's header says before anything is loaded (iOS `BringInBackup.check`): not a backup, another
 * household's, one whose maker was removed, or one from before the recovery words changed; null when it can be
 * brought in.
 */
object BackupCheck {
    const val NOT_A_BACKUP = "That isn't a Homefellow backup."
    const val OTHER_HOUSEHOLD = "This backup is of another household."
    const val MAKER_GONE = "The phone that made this backup has been removed, so it can't be loaded. Load a backup before removing the phone that made it."
    const val EARLIER_KEY = "This backup is from before the recovery words changed."

    fun refusal(info: BackupInfoData?): String? = when {
        info == null -> NOT_A_BACKUP
        !info.thisHousehold -> OTHER_HOUSEHOLD
        !info.makerBelongs -> MAKER_GONE
        !info.currentKey -> EARLIER_KEY
        else -> null
    }
}

/** Result of `near_check` on the admitting device. */
data class NearCheckInfo(
    val device: String,
    val name: String,
    val belongs: Boolean,
    val confirmation: String,
    val nonce: String,
)

/** Whose device is being admitted side by side (matching iOS `NearWhose`). */
sealed interface NearAdmitWhose {
    data class Person(val id: String, val adult: Boolean, val name: String) : NearAdmitWhose
    data class Shared(val name: String) : NearAdmitWhose

    fun wireFields(): Map<String, Any> = when (this) {
        is Person -> buildMap {
            put("person", id)
            if (name.isNotBlank()) put("person_name", name)
        }
        is Shared -> mapOf("shared" to true, "name" to name.trim())
    }

    val isReady: Boolean
        get() = when (this) {
            is Person -> id.isNotBlank()
            is Shared -> name.trim().isNotEmpty()
        }

    val admitAsAdult: Boolean
        get() = when (this) {
            is Person -> adult
            is Shared -> false
        }
}

/** Live stage of admitting a device side by side over iroh. */
sealed interface NearAdmitStage {
    data object Idle : NearAdmitStage
    data object Finding : NearAdmitStage
    data class Asking(val check: NearCheckInfo, val formattedDigits: String?) : NearAdmitStage
    data object Admitted : NearAdmitStage
    data class SendingCopy(val have: Long, val total: Long) : NearAdmitStage
    data class SendingPhotos(val done: Int, val total: Int) : NearAdmitStage
    data class Done(val deviceId: String, val refilled: Boolean, val whose: NearAdmitWhose?) : NearAdmitStage
    data class Failed(val message: String, val offerLinkFallback: Boolean = false) : NearAdmitStage
}

/** Pure JSON parsers for Settings, Devices, Calendars, Recovery, and Near Admit. */
object SettingsParser {
    fun parseDevices(reply: JSONObject): List<DeviceInfoItem> {
        val arr = reply.optJSONArray("devices") ?: return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val id = o.nonBlankString("device") ?: return@mapNotNull null
            DeviceInfoItem(
                device = id,
                thisDevice = o.optBoolean("this_device", false),
                name = o.nonBlankString("name") ?: "Device",
                person = o.nonBlankString("person"),
                adult = o.optBoolean("adult", false),
                shared = o.optBoolean("shared", false),
                familyScreen = o.optBoolean("family_screen", false),
                joinedAt = o.optLongOrNull("joined_at"),
                removedAt = o.optLongOrNull("removed_at"),
                lastEntryAt = o.nonBlankString("last_entry_at"),
                node = o.optBoolean("node", false),
                nodeWrites = parseNodeWrites(o.optJSONObject("node_writes")),
                deviceType = o.nonBlankString("device_type") ?: "unknown",
                reportedName = (o.opt("name") as? String)?.trim()?.takeIf { it.isNotEmpty() },
            )
        }
    }

    /** `node_writes`: each kind false when it isn't said. */
    fun parseNodeWrites(o: JSONObject?): NodeWrites = if (o == null) {
        NodeWrites()
    } else {
        NodeWrites(
            lists = o.opt("lists") == true,
            calendars = o.opt("calendars") == true,
            todos = o.opt("todos") == true,
            home = o.opt("home") == true,
        )
    }

    fun parseDeviceSettings(reply: JSONObject): DeviceSettingsData? {
        val s = reply.optJSONObject("settings") ?: reply
        val device = s.nonBlankString("device") ?: return null
        return DeviceSettingsData(
            device = device,
            shared = s.optBoolean("shared", false),
            name = s.nonBlankString("name") ?: "Device",
            familyScreen = s.optBoolean("family_screen", false),
            chores = s.optBoolean("chores", true),
            lists = s.optBoolean("lists", true),
            todos = s.optBoolean("todos", true),
            times = ScreenTimes.decode(s),
            deviceType = s.opt("device_type") as? String,
            hubDevices = s.optJSONArray("hub_devices")?.let { hubs ->
                (0 until hubs.length()).mapNotNull { hubs.opt(it) as? String }
            }.orEmpty(),
            codeSet = s.optBoolean("code_set", false),
            eventsEdit = s.nonBlankString("events_edit") ?: "code",
            calendars = parseScreenCalendars(s.optJSONArray("calendars")),
            node = s.optBoolean("node", false),
            nodeWrites = parseNodeWrites(s.optJSONObject("node_writes")),
        )
    }

    private fun parseScreenCalendars(arr: JSONArray?): List<ScreenCalendarItem> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val id = o.nonBlankString("calendar") ?: return@mapNotNull null
            ScreenCalendarItem(
                calendar = id,
                name = o.nonBlankString("name") ?: "Calendar",
                colour = o.nonBlankString("colour"),
                sharedAs = o.nonBlankString("shared_as") ?: "off",
                chosen = o.nonBlankString("chosen"),
                shownAs = o.nonBlankString("shown_as") ?: "off",
            )
        }
    }

}

/** Pure validation and formatting rules for Settings, PIN codes, and Side-by-Side Admit. */
object SettingsRules {
    /** A shared device's names to pick from (iOS `NearWords.sharedNames`). */
    val SHARED_NAME_PRESETS: List<String> = org.homefellow.app.setup.NearWords.SHARED_NAMES

    val REST_MINUTE_OPTIONS: List<Int> = listOf(1, 2, 5, 10, 15, 30, 60)

    /** A grown-ups' screen PIN is strictly 4 ASCII digits. */
    fun isValidPin(pin: String): Boolean =
        pin.length == 4 && pin.all { it in '0'..'9' }

    /** Quick syntactic check for an `hfnear2:` side-by-side pairing code before handing to UniFFI `nearParseCode`. */
    fun isValidNearCodeFormat(raw: String): Boolean {
        val trimmed = raw.trim()
        if (!trimmed.startsWith("hfnear2:")) return false
        val body = trimmed.removePrefix("hfnear2:")
        return body.length >= 16 && body.none { it.isWhitespace() }
    }

    /**
     * Settings' People: the household's people, in the household's order, each with a face and a role, above Invite
     * someone and Someone moving out (as on the iPhone and the Mac). Those gone or who don't live here aren't listed.
     */
    fun roster(people: List<PersonSummary>): List<PersonSummary> = people.filter { !it.gone && it.livesHere != false }

    /** Matches iOS `NearWhosePicker.isAdult`: anyone not explicitly marked `"child"` gets a grown-up's device. */
    fun isPersonAdult(person: PersonSummary): Boolean =
        !person.kind.equals("child", ignoreCase = true)

    /** Active people eligible for side-by-side admission (matching iOS `NearWhosePicker.people`). */
    fun admitPeopleCandidates(
        allPeople: List<PersonSummary>,
        childrenOnly: Boolean = false,
    ): List<PersonSummary> = allPeople.filter { p ->
        // Only people who live here (iOS `NearWhosePicker`): someone marked as not living here isn't offered.
        !p.gone && p.livesHere != false && (!childrenOnly || p.kind.equals("child", ignoreCase = true))
    }

    fun formatDigits(raw: String?): String? {
        if (raw.isNullOrBlank()) return null
        val clean = raw.filter(Char::isDigit)
        return if (clean.length == 6) "${clean.substring(0, 3)} ${clean.substring(3)}" else raw
    }

    fun shownAsLabel(raw: String?): String = when (raw) {
        "everything" -> "Everything"
        "busy_only" -> "Busy only"
        "off" -> "Off"
        else -> "Everything"
    }

    fun formatRestMinutes(minutes: Int): String = SettingsWords.restMinutes(minutes)

    /** Formats minutes after midnight (`0..1439`) as 12-hour wall time (`9:00 PM`, `6:30 AM`). */
    fun formatMinutesOfDay(minutes: Int): String {
        val clamped = minutes.coerceIn(0, 1439)
        val h24 = clamped / 60
        val m = clamped % 60
        val amPm = if (h24 < 12) "AM" else "PM"
        val h12 = when {
            h24 == 0 -> 12
            h24 > 12 -> h24 - 12
            else -> h24
        }
        return "%d:%02d %s".format(h12, m, amPm)
    }

    /** A zone's name as Settings says it: the system's generic name all year, "Central Time". */
    fun formatTimeZoneName(zoneId: String, locale: Locale = Locale.getDefault()): String = SettingsWords.zoneName(zoneId, locale)

    /** Extracts the friendly city/region portion of an IANA zone id (`"America/New_York"` -> `"New York"`). */
    fun formatTimeZoneCity(zoneId: String): String =
        zoneId.substringAfterLast('/').replace('_', ' ')
}

/**
 * Removing a device asks first, in the iPhone's words (`RemovalWords`, PeoplePages.swift): "Remove Jo's phone? It
 * will stop getting anything new from the Riveras. What's on it already stays." A grown-up's device carries the
 * recovery words, so removing one changes them, and the question says so.
 */
object DeviceRemovalWords {
    /** iOS `NearWords.wordsChangeOnRemoval`. */
    const val WORDS_CHANGE = "If you wrote down the recovery words, they change. You can write the new ones down in Settings."

    /** A device's name in the middle of a sentence: "The kitchen screen" becomes "the kitchen screen" (iOS `midSentence`). */
    fun mid(name: String): String = org.homefellow.app.setup.SetupWords.midSentence(name)

    fun title(name: String): String = "Remove ${mid(name)}?"

    fun message(household: String?, adult: Boolean): String {
        val h = household?.trim().orEmpty().ifEmpty { "the household" }
        val mid = if (h.startsWith("The ")) "the " + h.removePrefix("The ") else h
        val base = "It will stop getting anything new from $mid. What's on it already stays."
        return if (adult) "$base $WORDS_CHANGE" else base
    }

    fun button(name: String): String = "Remove ${mid(name)}"
}
