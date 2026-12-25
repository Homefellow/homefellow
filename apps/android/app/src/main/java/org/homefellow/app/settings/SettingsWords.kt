package org.homefellow.app.settings

import org.homefellow.app.core.BuiltInApp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.TextStyle
import java.time.temporal.ChronoUnit
import java.util.Locale
import org.homefellow.app.ThisDevice
import org.homefellow.app.today.TodayWords

/**
 * Settings' own ways of saying things, in the iPhone's words (the iOS Settings screens,
 * apps/ios/Screens/Setup/CopyWords.swift), the device named for this surface ("this phone", "this tablet").
 */
internal object SettingsWords {
    // The household.
    const val NAME_PLACEHOLDER = "The Riveras"
    const val APPS_FOOTER = "Turning an app off hides it across every phone and Family Screen without deleting anything. Turn it back on anytime."
    const val LISTS_LINE = "Groceries and shared family lists."
    const val CHORES_LINE = "Kids' chore chart, stars, and reward goals."
    const val CONTACTS_LINE = "Addresses and holiday cards, kept off family screens."
    const val PHOTOS_LINE = "Photos the family picks together, like this year's holiday card."
    const val WEATHER_HEADING = "Nearby town or city"
    const val WEATHER_PRIVACY = "Only your town's general coordinates are sent to Open-Meteo to check the forecast, never your address."
    const val WEATHER_FIELD = "City or postal code"
    const val WEATHER_NONE_FOUND = "No matching places found."
    const val WEATHER_CHOOSE = "Choose a place"
    const val WEATHER_CURRENT = "Current setting"
    const val WEATHER_SHOWING = "Showing weather for"
    const val WEATHER_TEMPERATURE = "Temperature"
    const val WEATHER_F = "Fahrenheit (°F)"
    const val WEATHER_C = "Celsius (°C)"
    const val WEATHER_OFF = "Turn off weather"
    const val DIDNT_WORK = "That didn't work. Try again."

    /** "Lists, Chores, Address book, Photos", or "Off" when none is on. */
    fun appsSummary(active: Set<BuiltInApp>): String {
        val on = BuiltInApp.entries.filter { it in active }
        return if (on.isEmpty()) "Off" else on.joinToString(", ") { it.title }
    }

    // Time zones.

    /** The system's generic name for a zone all year, "Central Time" (iOS `SettingsWords.zoneName`). */
    fun zoneName(zoneId: String, locale: Locale = Locale.getDefault()): String {
        val zone = runCatching { ZoneId.of(zoneId.trim()) }.getOrNull() ?: return zoneId.replace('_', ' ')
        // On a device, ICU's generic name (java.time's names aren't there under core library desugaring).
        if (android.os.Build.VERSION.SDK_INT >= 24) {
            runCatching {
                android.icu.util.TimeZone.getTimeZone(zone.id).getDisplayName(false, android.icu.util.TimeZone.LONG_GENERIC, locale)
            }.getOrNull()?.takeIf { it.isNotBlank() }?.let { return it }
        }
        return zone.getDisplayName(TextStyle.FULL, locale).takeIf { it.isNotBlank() && it != zone.id } ?: zoneId.replace('_', ' ')
    }

    /** The zone's city, "New York" for `America/New_York`. */
    fun zoneCity(zoneId: String): String = zoneId.substringAfterLast('/').replace('_', ' ')

    /**
     * The zones a person can choose: the world's regions as the iPhone lists them (Africa/…, America/…, Asia/…), not
     * Java's legacy and administrative aliases (`Etc/GMT+5`, `SystemV/…`, `US/Central`), plus GMT.
     */
    private val REGIONS = setOf("Africa", "America", "Antarctica", "Arctic", "Asia", "Atlantic", "Australia", "Europe", "Indian", "Pacific")

    fun isListedZone(id: String): Boolean = id == "GMT" || id.substringBefore('/') in REGIONS && id.contains('/')

    data class Zone(val id: String, val name: String, val city: String)

    /** Every listed zone by its generic name then city, filtered by [search] on the name or the city (never the raw id). */
    fun zones(ids: Collection<String>, search: String, locale: Locale = Locale.getDefault()): List<Zone> {
        val q = search.trim()
        return ids.filter(::isListedZone)
            .map { Zone(it, zoneName(it, locale), zoneCity(it)) }
            .filter { q.isEmpty() || it.name.contains(q, ignoreCase = true) || it.city.contains(q, ignoreCase = true) }
            .sortedWith(compareBy({ it.name }, { it.city }))
    }

    // Devices.

    /** "Here today", "Here yesterday", "Here 3 days ago" (iOS `SetupWords.lastSeen`), from the device's last entry. */
    fun lastSeen(lastEntryAt: String?, today: LocalDate, zone: ZoneId): String? {
        val at = parseMoment(lastEntryAt) ?: return null
        val days = ChronoUnit.DAYS.between(at.atZone(zone).toLocalDate(), today)
        return when {
            days <= 0 -> "Here today"
            days == 1L -> "Here yesterday"
            else -> "Here $days days ago"
        }
    }

    /** Whose a device is, as its row says (iOS `PhonesPage.row`): the home hub, "Shared", "Jo's", "Eli's, a child's". */
    fun whose(hub: Boolean, shared: Boolean, ownerName: String?, adult: Boolean): String? = when {
        hub -> org.homefellow.app.hub.HubWords.ALWAYS_ON
        shared -> "Shared"
        ownerName.isNullOrBlank() -> null
        adult -> "$ownerName's"
        else -> "$ownerName's, a child's"
    }

    /** A device row's line: "This phone, Sam's · Here today"; the not-caught-up line takes the place of when it was here. */
    fun deviceLine(thisDevice: Boolean, whose: String?, seen: String?, behind: String?): String {
        val what = listOfNotNull(if (thisDevice) "This ${ThisDevice.word}" else null, whose).joinToString(", ")
        return listOfNotNull(what.ifEmpty { null }, behind ?: seen).joinToString(" · ")
    }

    /**
     * A device's name as the list says it (iOS `PhonesWords.name`): after a recovery or a new phone of mine side by
     * side, this person's other phone is "Sam's old phone" (both are "Sam's phone" to the core).
     */
    fun deviceName(name: String, thisDevice: Boolean, mine: Boolean, oldPhoneOffered: Boolean, myName: String?): String {
        if (oldPhoneOffered && !thisDevice && mine && !myName.isNullOrBlank()) {
            val last = name.trim().split(' ').lastOrNull()?.takeIf { it.isNotBlank() } ?: "phone"
            return "${possessive(myName)} old $last"
        }
        return name
    }

    fun possessive(name: String): String = if (name.endsWith("s")) "$name'" else "$name's"

    /** This device, Devices' row: whether every photo is here (iOS `NearWords.allPhotosHere` / `photosStillOwed`). */
    fun photosHere(owed: Int): String = when {
        owed <= 0 -> "Every photo in your home is on this device."
        owed == 1 -> "One photo hasn't come to this device yet. Scan from another of your family's devices to bring it."
        else -> "$owed photos haven't come to this device yet. Scan from another of your family's devices to bring them."
    }

    const val BRING_PHOTOS = "Bring photos from another phone"
    const val BACKUP_FIRST = "Have a backup? Bring it in first, from Settings, Recovery code: one made by a phone that's been removed can't be loaded."
    const val CHILD_CANT_REMOVE = "A grown-up can remove a phone."
    const val REMOVING_NEEDS_CONNECTION = "Removing a phone needs a connection."

    fun removed(name: String): String = "Removed ${org.homefellow.app.setup.SetupWords.midSentence(name)}."

    /** The device's own page. */
    fun sharedLine(shared: Boolean): String =
        if (shared) "No one's own: it does less than a phone." else "Someone's own: it asks whose it is."

    fun familyScreenFooter(shared: Boolean): String =
        if (shared) "A shared device always shows the family screen, for the kitchen counter or the wall."
        else "Shows the family's day, chores and lists across the screen, for the kitchen counter or the wall."

    fun role(shared: Boolean, adult: Boolean): String =
        if (shared) "Shared by the household" else if (adult) "A grown-up's own" else "A child's own"

    const val NEVER_MORE = "It never shows more than a phone shares."
    const val NO_CALENDARS = "No calendars yet."
    val NEVER_ON_SHARED = listOf("Private notes and to-dos", "Account numbers, VINs and codes", "Ask and its chats", "Where anyone is right now")
    val ONLY_ON_A_PHONE = listOf("Removing anything", "Changing chores, rewards and lists", "Calendars, settings and who's in the household")
    const val NIGHT_FOOTER = "At night it goes almost black, with a dim clock that moves now and then so nothing marks the screen."
    const val RESTING_OTHER = "The time and today"
    const val CODE_LINE = "Four digits. On a shared device, it takes back a star or marks a reward given. Nobody sees it again."
    const val CODE_MISMATCH = "Those didn't match. Try again."

    /** What a shared device lets anyone do, with a grown-up's code (iOS `ScreenCanSections`). */
    fun anyoneCan(eventsEdit: String): List<Pair<String, String?>> = buildList {
        add("Tick their chores and get stars" to "A mis-tap can be undone for 5 seconds")
        add("Add to lists and tick things off" to null)
        add("Mark a to-do done, saying who did it" to null)
        add("Open a day, and see the week and month" to null)
        if (eventsEdit == "anyone") add("Add events to the family calendar" to "A mis-tap can be undone for 5 seconds")
    }

    fun withCode(eventsEdit: String): List<String> = buildList {
        add("Take back a star")
        add("Mark a reward given")
        when (eventsEdit) {
            "code" -> add("Add, change or remove events")
            "anyone" -> add("Change or remove events")
        }
    }

    fun eventsEditFooter(policy: String): String = when (policy) {
        "off" -> "The calendar on this screen is view only — safe from little taps."
        "anyone" -> "Anyone at this screen can add events. Changing or removing one still asks for the grown-ups' code."
        else -> "Adding, changing or removing events on this screen asks for the grown-ups' code."
    }

    fun eventsEditLabel(policy: String): String = when (policy) {
        "off" -> "Off (view only)"
        "anyone" -> "Anyone"
        else -> "With a grown-up's code"
    }

    /** Rests after: "1 minute", "5 minutes", "An hour" (iOS `DeviceScreenWords.minutes`). */
    fun restMinutes(m: Int): String = when (m) {
        1 -> "1 minute"
        60 -> "An hour"
        else -> "$m minutes"
    }

    /** Minutes after midnight as the time the household reads, "9:00 pm". */
    fun clock(minutes: Int): String {
        val m = minutes.coerceIn(0, 1439)
        return TodayWords.clock(m / 60, m % 60)
    }

    // Calendars.

    /** When a calendar was last read: "Read at 7:02 am" today, "Read November 20" before (iOS `SetupWords.readAt`). */
    fun readAt(raw: String?, today: LocalDate, zone: ZoneId): String? {
        val at = parseMoment(raw)?.atZone(zone) ?: return null
        if (at.toLocalDate() == today) return "Read at ${TodayWords.clock(at.hour, at.minute)}"
        return "Read ${TodayWords.monthDay(at.toLocalDate())}"
    }

    fun shown(raw: String?): String = when (raw) {
        "busy_only" -> "Busy only"
        "off" -> "Off"
        else -> "Everything"
    }

    /** "From Jo's phone", or "another phone" when the sender hasn't said its name (iOS `NearWords.otherDevice`). */
    fun otherDevice(name: String?): String = name?.takeIf { it.isNotBlank() } ?: "another phone"

    const val CALENDARS_FOOTER = "Each calendar comes from one phone, which keeps it up to date for everyone."
    const val CANT_SEE_CALENDARS = "Homefellow can't see your calendars."

    /** This device's calendars that nobody sends yet and that aren't another phone's: for Add a calendar. */
    fun calendarsOff(localKeys: List<String>, sentHereKeys: Set<String>, theirKeys: Set<String>): List<String> =
        localKeys.filter { it !in sentHereKeys && it !in theirKeys }

    /** "Keep it up to date from this phone" only for a calendar this device has itself, by the same key. */
    fun canTakeOver(key: String?, localKeys: Set<String>): Boolean = key != null && key in localKeys

    // Reminders.

    /** Notifications for Homefellow, as far as this device can say. */
    enum class Allowed { Yes, NotAsked, No }

    /** The line under the Reminders section (iOS `SettingsScreen.remindersSection`'s footer), or null. */
    fun remindersFooter(on: Boolean, allowed: Allowed, unconfirmed: Boolean = false, exact: Boolean = true): String? = when {
        !on -> null
        allowed == Allowed.NotAsked -> "This ${ThisDevice.word} asks first, the first time a to-do has a day."
        allowed == Allowed.No -> "Notifications are off for Homefellow in Settings."
        unconfirmed -> "Some reminders may be missing or out of date. Homefellow will check again."
        !exact -> "Android may delay reminders on this device, especially while it’s asleep."
        else -> null
    }

    // Backups.

    /** Who made a backup (iOS `BringInBackup.makerName`): "this phone", the device's name, or a household's phone. */
    fun backupMaker(madeBy: String, devices: List<DeviceInfoItem>): String {
        val d = devices.firstOrNull { it.device == madeBy } ?: return "a phone of your household's"
        return if (d.thisDevice) "this ${ThisDevice.word}" else d.name
    }

    internal fun parseMoment(raw: String?): Instant? {
        if (raw.isNullOrBlank()) return null
        return runCatching { Instant.parse(raw) }.getOrNull()
            ?: runCatching { java.time.OffsetDateTime.parse(raw).toInstant() }.getOrNull()
    }
}

/** About's rows (iOS `AboutRows`): the version, the build, when this device last caught up, diagnostics (which alone carry the address it keeps up to date through). */
internal object AboutWords {
    const val NOT_CONNECTED = "Not connected. Your changes will go out when you're back."

    /** "0.1.0 (staging)", or "0.1.0" for a build with no label. */
    fun version(name: String, label: String?): String = if (label.isNullOrBlank()) name else "$name ($label)"

    /** The mailbox's host only, or "None". */
    fun mailboxHost(url: String?): String {
        val text = url?.trim().orEmpty()
        if (text.isEmpty()) return "None"
        return runCatching { java.net.URI(text).host }.getOrNull()?.takeIf { it.isNotBlank() } ?: text
    }

    /**
     * When a successful round ended, from the model's line ("07:02:41: sent 1, received 3"; its clock is this
     * device's): today at that time, or yesterday when that time hasn't come yet today. Refused, maintenance,
     * update-required and closed rounds don't count, nor does an offline stop (it keeps no line).
     */
    fun successfulRound(lastSync: String?, now: java.time.ZonedDateTime): java.time.ZonedDateTime? {
        val raw = lastSync ?: return null
        if (!raw.drop(8).startsWith(": sent")) return null
        val t = runCatching { java.time.LocalTime.parse(raw.take(8)) }.getOrNull() ?: return null
        val at = now.with(t).withNano(0)
        return if (at.isAfter(now)) at.minusDays(1) else at
    }

    /**
     * "Today at 7:02 am", "Yesterday at 7:02 am", "November 28 at 7:02 am" (docs/app.md section 20, About), "Not
     * yet", or the not-connected words while it isn't connected.
     */
    fun lastCaughtUp(at: java.time.ZonedDateTime?, offline: Boolean, now: java.time.ZonedDateTime): String {
        if (offline) return NOT_CONNECTED
        if (at == null) return "Not yet"
        val local = at.withZoneSameInstant(now.zone)
        val day = local.toLocalDate()
        val clock = TodayWords.clock(local.hour, local.minute)
        return when (day) {
            now.toLocalDate() -> "Today at $clock"
            now.toLocalDate().minusDays(1) -> "Yesterday at $clock"
            else -> "${TodayWords.monthDay(day)} at $clock"
        }
    }

    val diagnosticsLine: String
        get() = "Has the version, the address this ${ThisDevice.word} keeps up to date through, how many phones and tablets, and when this one last caught up. Never the recovery code or anything about your family."

    /** The text copied: nothing about the family, only how this device stands (iOS `AboutRows.diagnostics`). */
    fun diagnostics(version: String, build: String, address: String, role: String, familyScreen: Boolean, devices: Int, lastCaughtUp: String): String =
        listOf(
            "Homefellow ${ThisDevice.word} diagnostics",
            "Version: $version ($build)",
            "Keeps up to date through: $address",
            "Role: $role",
            "Family screen: ${if (familyScreen) "on" else "off"}",
            "Devices known: $devices",
            "Last caught up: $lastCaughtUp",
        ).joinToString("\n")
}
