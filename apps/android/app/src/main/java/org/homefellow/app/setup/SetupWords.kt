package org.homefellow.app.setup

import org.homefellow.app.ThisDevice
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.mailboxSaid
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.words

// The ways setup, joining and side by side say things, in the iPhone's words (iOS `SetupWords` and `NearWords`),
// with the device named for the surface ("this phone", "this tablet"). Pure, so they're checked by tests.

object SetupWords {
    /** "The Riveras' week", "The Lees' home", "Sam's week". */
    fun possessive(name: String): String {
        val n = name.trim()
        return if (n.lowercase().endsWith("s")) "$n'" else "$n's"
    }

    /** "Bringing in the Riveras' home…": the household's name with its "The" in lower case mid-sentence. */
    fun midSentence(household: String): String {
        val n = household.trim()
        return if (n.startsWith("The ")) "the " + n.removePrefix("The ") else n
    }

    /** "Bringing in the Riveras' home…", or "Bringing in your home…" before its name is known. */
    fun bringingIn(household: String?): String {
        val h = household?.trim().orEmpty()
        if (h.isEmpty()) return "Bringing in your home…"
        return "Bringing in ${possessive(midSentence(h))} home…"
    }

    /** What a grown-up's phone can do, said on its invite: a partner is a full co-owner. */
    const val GROWN_UP_CAN = "They'll be able to do everything you can, including removing phones and making a new recovery code."

    /**
     * The invite's heading and line (section 5): "Invite Jo" and "Send Jo a link. It works once, for a day." when
     * there's exactly one other grown-up; otherwise "Invite someone" and "Send a link. It works once, for a day.".
     */
    fun invite(otherGrownUps: List<String>, child: Boolean): Pair<String, String> {
        if (child) {
            return "Invite a child's device" to
                "They'll see the family's week, to-dos and home, and can add and tick things. They can't invite or remove phones. The link works once, for a day."
        }
        if (otherGrownUps.size == 1) {
            val jo = otherGrownUps.first()
            return "Invite $jo" to "Send $jo a link. It works once, for a day."
        }
        return "Invite someone" to "Send a link. It works once, for a day."
    }

    /** Under the code to scan. Nothing is inferred from a name: no pronoun. */
    fun scanLine(otherGrownUps: List<String>, child: Boolean): String {
        if (!child && otherGrownUps.size == 1) return "${otherGrownUps.first()} scans this with their phone's camera."
        return if (child) "Scan this with the camera on the child's phone or tablet." else "Scan this with the other phone's camera."
    }

    /** The message with the link: "Join the Riveras on Homefellow". */
    fun shareMessage(household: String?): String {
        val h = household?.trim().orEmpty()
        return if (h.isEmpty()) "Join us on Homefellow" else "Join ${midSentence(h)} on Homefellow"
    }

    /** The 24 words as text for Save or print: numbered, one to a line. */
    fun wordsAsText(words: List<String>): String =
        words.mapIndexed { i, w -> "${i + 1}. $w" }.joinToString("\n")

    /** "Jo's phone joined the Riveras." on the other devices. */
    fun joined(device: String, household: String?): String {
        val h = household?.trim().orEmpty()
        return if (h.isEmpty()) "$device joined your home." else "$device joined ${midSentence(h)}."
    }
}

/** Every sentence for the household travelling by copy (iOS `NearWords`), the device named for this surface. */
object NearWords {
    const val HOLD_TOGETHER = "Hold your devices together"
    const val HOLD_TOGETHER_LINE =
        "On a device that's already in your home, open Settings, Devices, and tap Add a device side by side. Then scan this code."
    const val REFILL_LINE =
        "On another of your family's devices, open Settings, Devices, and tap Add a device side by side. Then scan this code."
    const val ASKING_OTHER = "Say yes on the other device."
    const val KEEP_CLOSE = "Keep both screens open until it's done."
    const val CHECK_THEY_MATCH = "Check the other device shows the same numbers."
    const val OR_A_LINK = "Or open a link you were sent"
    const val OR_A_LINK_LINE = "Open it in Messages or Mail, or paste it here."
    const val ADD_SIDE_BY_SIDE = "Add a device side by side"
    const val ADD = "Add"
    const val NOT_NOW = "Not now"
    val SHARED_NAMES = listOf("The kitchen screen", "The hall screen", "The family room screen")
    const val SHARED_CAN =
        "Shared by the household: it ticks chores, adds to lists and says who did a to-do. Anything more needs a grown-up's code or a phone."
    const val JOINED_WITHOUT_ALL =
        "That device joined, but not everything came across. Scan again from Devices on that device to bring the rest."
    const val STOPPED_AFTER_ADMITTING =
        "The devices lost each other before your home came across, so that device wasn't added. Try again side by side."
    const val NOT_A_PHONE_CODE = "That isn't a Homefellow phone's code."

    // Joining by link, and a phone too far behind.
    const val WAITING = "Waiting for another device in your home"
    /** The wait's line, the device named for this surface ("and on this tablet"). */
    fun waitingLine(device: String = ThisDevice.word): String =
        "Your home comes across from one of your family's phones while Homefellow is open on it. Keep Homefellow open on the other phone, and on this $device."
    const val OR_A_BACKUP = "No other phone in your home? Bring in a backup you saved."
    const val CARRY_ON = "Carry on without it"
    fun carryOnLine(device: String = ThisDevice.word): String =
        "You keep everything this $device has. What's missing comes across when one of your family's phones has it."
    const val UP_TO_DATE = "Your home is up to date."
    const val NOBODY_HERE_YET =
        "Nobody's here yet: your home's people come with its copy from another phone. Add yourself by name for now."
    const val SAME_PERSON = "They're the same person"
    const val DIFFERENT_PEOPLE = "They're different people"
    const val TOO_LARGE = "This home is too big to send this way. Hold the phones together, or use a backup."
    const val KEY_PENDING = "The recovery key will arrive from another phone."

    fun merged(name: String) = "$name is one person again."

    /**
     * The recovery words changed (iOS `NearWords.wordsChanged`), by its cause: a phone's removal, or someone choosing
     * new ones. [by] is the device's name.
     */
    fun wordsChanged(by: String?, removed: Boolean, changed: Boolean = true): String = when {
        !changed || by.isNullOrBlank() -> "The recovery words changed. If you keep them on paper, write the new ones down."
        removed -> "The recovery words changed when $by was removed. If you keep them on paper, write the new ones down."
        else -> "The recovery words changed: $by chose new ones. If you keep them on paper, write the new ones down."
    }
    fun twoOf(name: String, device: String = ThisDevice.word) =
        "There are two ${name}s in your home now: the one added on this $device, and one that came with the home's copy."
    fun gap(beforeDay: String) = "Some changes from before $beforeDay may be missing"
    fun copiesRefused(n: Int) = "A copy of your home didn't check out $n times. Homefellow keeps asking."

    fun photosComing(done: Int, total: Int): String =
        if (total == 1) "Bringing the photo across…" else "Bringing photos across: $done of $total…"

    fun arrived(household: String?): String {
        val h = household?.trim().orEmpty()
        return if (h.isEmpty()) "Your home is here." else "${SetupWords.possessive(h)} home is here."
    }

    fun photosLeft(n: Int): String = if (n == 1) {
        "One photo didn't come across. Bring it from Settings, Devices, when you're ready."
    } else {
        "$n photos didn't come across. Bring them from Settings, Devices, when you're ready."
    }

    /** "Add a new phone to the Riveras?". */
    fun addQuestion(name: String, household: String?, device: String = ThisDevice.word): String {
        val who = when {
            name.isEmpty() -> "this $device"
            name.startsWith("A ") -> "a " + name.removePrefix("A ")
            else -> SetupWords.midSentence(name)
        }
        return "Add $who to ${SetupWords.midSentence(household ?: "your home")}?"
    }

    fun checkShows(digits: String) = "Check it shows $digits."

    /** "481205" as "481 205". */
    fun digits(code: String): String {
        val d = code.filter { it.isDigit() }
        return if (d.length == 6) "${d.take(3)} ${d.takeLast(3)}" else code
    }

    /** The member side's ending: "Their device has the Riveras' home.", or the shared screen's name. */
    fun sent(household: String?, sharedName: String?, mine: Boolean = false): String {
        val home = household?.trim()?.takeIf { it.isNotEmpty() }
            ?.let { "${SetupWords.possessive(SetupWords.midSentence(it))} home" } ?: "your home"
        if (mine) return "Your new device has $home."
        if (sharedName != null) return "${sharedName.trim().ifEmpty { "The shared screen" }} has $home."
        return "Their device has $home."
    }
}

/** Why an invite couldn't be used, with whether Try again is offered (iOS `JoinScreen.Failure`). */
data class JoinFailure(val words: String, val retry: Boolean) {
    /** Said in ink 2, an ordinary wait: no connection. */
    val isWait: Boolean get() = retry

    companion object {
        const val NEEDS_CONNECTION = "Joining needs a connection. Try again when you're online."
        const val NOT_AN_INVITE = "That isn't a Homefellow invite."
        const val USED = "This invite has been used or has run out. Ask for a new one."

        /**
         * The design's three: used or run out, not an invite, or no connection. Whatever else stopped it (a mailbox
         * that doesn't answer as one should) is said as no connection, with Try again.
         */
        fun of(code: String, mailboxSaid: String?): JoinFailure = when {
            code == "bad_invite" || code == "bad_welcome" -> JoinFailure(NOT_AN_INVITE, retry = false)
            code == "refused" && mailboxSaid in setOf("ticket_used", "expired", "unknown_ticket") -> JoinFailure(USED, retry = false)
            else -> JoinFailure(NEEDS_CONNECTION, retry = true)
        }

        fun of(e: CoreRefusal): JoinFailure = of(e.refusalCode.wire, e.mailboxSaid)
    }
}

/** "Some changes from before November 3 may be missing", for a phone that carried on without its copy. */
object CopyGapWords {
    fun line(gapBefore: String?): String {
        val day = gapBefore?.let { raw ->
            runCatching { org.homefellow.app.today.TodayWords.monthDay(java.time.LocalDate.parse(raw.take(10))) }.getOrNull()
        } ?: org.homefellow.app.today.TodayWords.monthDay(java.time.LocalDate.now())
        return NearWords.gap(day)
    }
}

/** What a refused recovery says (iOS `RecoverScreen.recover`): no connection, or a single recovery failure message. */
object RecoveringWords {
    const val NEEDS_CONNECTION = "Recovering needs a connection. Try again when you're online."

    fun forRefusal(e: CoreRefusal): String =
        if (e.refusalCode.isNoConnection) NEEDS_CONNECTION
        else e.words(org.homefellow.app.core.CoreAction.Recovering) ?: NEEDS_CONNECTION
}
