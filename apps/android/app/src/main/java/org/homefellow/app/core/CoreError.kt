package org.homefellow.app.core

import org.homefellow.app.ThisDevice
import org.json.JSONObject

/** What a person was doing when a refusal came, so the words fit it (mirroring iOS `CoreAction`). */
enum class CoreAction {
    Joining,
    Recovering,
    Inviting,
    RemovingPhone,
    NewRecoveryCode,
    Saving,
    Other,
}

private const val UNVERIFIED_CHORE = "These people are still separate. We couldn't verify where some chore stars came from. Let your devices catch up, then review the chore chart."

private val INVITE_MAILBOX_ERRORS = setOf("ticket_used", "expired", "unknown_ticket")

/**
 * Refused recovery words, one honest sentence whether they were wrong or replaced by a newer code:
 * the core can't tell the two apart.
 */
const val RECOVERY_REFUSED_WORDS = "These words don't open a household. If someone made a new code, ask them for an invite."

/** Typed [RefusalCode] parsed from [CoreRefusal.code]. */
val CoreRefusal.refusalCode: RefusalCode
    get() = RefusalCode.fromWire(code)

/** The mailbox's own refusal when `code` is `"refused"`: `"ticket_used"`, `"expired"`, `"unknown_ticket"`, etc. */
val CoreRefusal.mailboxSaid: String?
    get() = (detail as? JSONObject)?.nonBlankString("error")

/** For [RefusalCode.LooksLikeCalendar]: the household calendar id it looks like. */
val CoreRefusal.looksLikeCalendarId: String?
    get() = (detail as? JSONObject)?.let { it.nonBlankString("calendar") ?: it.nonBlankString("looks_like") }

/** For [RefusalCode.CodeWait]: how many seconds a family screen waits before the next try. */
val CoreRefusal.waitSeconds: Int?
    get() = (detail as? JSONObject)?.optIntOrNull("seconds")

/** `"Too many tries. Try again in 45 seconds."` / `"…in 2 minutes."` */
fun formatCodeWaitWords(seconds: Int?): String {
    if (seconds == null || seconds <= 0) return "Too many tries. Try again in a minute."
    if (seconds < 60) return "Too many tries. Try again in $seconds second${if (seconds == 1) "" else "s"}."
    val minutes = (seconds + 59) / 60
    return "Too many tries. Try again in $minutes minute${if (minutes == 1) "" else "s"}."
}

/**
 * Context-aware refusal copy matching `apps/ios/Core/CoreError.swift`, or `null` when an ordinary wait
 * needs no alarm on screen.
 */
fun CoreRefusal.words(forAction: CoreAction = CoreAction.Other): String? {
    val typed = refusalCode
    return when {
        forAction == CoreAction.Joining && typed.isNoConnection ->
            "Joining needs a connection. Try again when you're online."
        typed == RefusalCode.Refused && mailboxSaid in INVITE_MAILBOX_ERRORS ->
            "This invite has been used or has run out. Ask for a new one."
        forAction == CoreAction.Joining && (typed == RefusalCode.BadInvite || typed == RefusalCode.BadWelcome) ->
            "That isn't a Homefellow invite."
        forAction == CoreAction.Recovering && typed.isNoConnection ->
            "Recovering needs a connection. Try again when you're online."
        forAction == CoreAction.Recovering &&
            (typed == RefusalCode.BadRecoveryCode || typed == RefusalCode.RecoveryRefused || typed == RefusalCode.Refused) ->
            RECOVERY_REFUSED_WORDS
        forAction == CoreAction.Inviting && typed.isNoConnection ->
            "Inviting needs a connection."
        forAction == CoreAction.RemovingPhone && typed.isNoConnection ->
            "Removing a phone needs a connection."
        forAction == CoreAction.NewRecoveryCode && typed.isNoConnection ->
            "Making a new recovery code needs a connection."
        typed == RefusalCode.DeviceRemoved || typed == RefusalCode.Removed ->
            "This ${ThisDevice.word} was removed from the household."
        typed == RefusalCode.DeviceNeedsInvite || typed == RefusalCode.NeedsInvite ->
            "Ask someone in the household for an invite to join again."
        typed == RefusalCode.NoPerson -> "Say which one you are first."
        typed == RefusalCode.StillBelongs -> "This ${ThisDevice.word} still belongs to the household."
        typed == RefusalCode.PersonAlreadySet -> "This ${ThisDevice.word} already says who it is."
        typed == RefusalCode.ChoreOriginUnknown -> UNVERIFIED_CHORE
        typed == RefusalCode.MergeWithItself -> "Choose two different people to put together."
        typed == RefusalCode.BadCopy -> "That copy of your household didn't come through whole. Try again."
        typed == RefusalCode.NoRecoveryCode -> "There's no recovery code on this ${ThisDevice.word}. Enter the 24 words instead."
        typed == RefusalCode.BadHello -> "That isn't a phone this one can add. Try again side by side."
        typed == RefusalCode.BackupFromEarlierKey -> "This backup is from before the recovery words changed."
        typed == RefusalCode.ChildsDevice -> "A grown-up can do that on their phone."
        typed == RefusalCode.NotOnAScreen -> "That needs a personal phone or tablet."
        typed == RefusalCode.NeedsCode -> "That needs the grown-ups' code."
        typed == RefusalCode.WrongCode -> "That isn't the code. Try again."
        typed == RefusalCode.NoScreenCode -> "No grown-ups' code is set yet."
        typed == RefusalCode.CodeWait -> formatCodeWaitWords(waitSeconds)
        typed == RefusalCode.RulesVersionLower || typed == RefusalCode.SchemaTooNew ->
            "Update Homefellow to open this household."
        typed == RefusalCode.Refused && mailboxSaid == "upgrade_required" ->
            "Update Homefellow to keep your home up to date."
        typed == RefusalCode.Refused && mailboxSaid == "maintenance" ->
            "Keeping up to date is paused for a little while. Your changes stay safe here."
        typed == RefusalCode.Storage && message?.contains("full", ignoreCase = true) == true ->
            "Your ${ThisDevice.word} is out of space, so this wasn't saved."
        typed.isNoConnection -> null
        else -> "That didn't work. Try again."
    }
}

/** Only a tablet or a frame can be a family screen: the core's `not_a` on `set_device_settings`. */
const val NOT_A_SCREEN_WORDS = "Only a tablet or a frame can be a family screen."

/** The words for a refusal while changing a device's settings (iOS `wordsForDeviceSettings`). */
fun CoreRefusal.wordsForDeviceSettings(): String =
    if (refusalCode == RefusalCode.NotA) NOT_A_SCREEN_WORDS else friendlyMessage()

/** Human-readable refusal words for personal app screens, optionally scoped to [action]. */
fun CoreRefusal.friendlyMessage(action: CoreAction): String =
    words(action) ?: friendlyMessage()

/**
 * Converts any [Throwable] into calm, user-facing copy without leaking raw Rust or exception strings.
 * [CoreRefusal] errors use [CoreRefusal.friendlyMessage]; other exceptions fall back to [fallback].
 */
fun Throwable.userFacingMessage(
    fallback: String,
    action: CoreAction = CoreAction.Other,
): String = when (this) {
    is CoreRefusal -> if (action == CoreAction.Other) friendlyMessage() else friendlyMessage(action)
    else -> fallback
}

/** Human-readable refusal words for personal app screens (never leaks raw Rust internal strings). */
fun CoreRefusal.friendlyMessage(): String = when (refusalCode) {
    RefusalCode.NotForThisQuestion -> "Check who this is for. If the provider is already saved, choose them and edit their address on their page."
    RefusalCode.RecordChanged -> "This record changed. Reopen it to review the latest version before trying again."
    RefusalCode.Offline, RefusalCode.NoAnswer ->
        "Not connected. Your changes will go out when you're back."
    RefusalCode.WaitUntil -> "Please wait a moment and try again."
    RefusalCode.Refused -> when (mailboxSaid) {
        in INVITE_MAILBOX_ERRORS ->
            "This invite has been used or has run out. Ask for a new one."
        "upgrade_required" ->
            "Update Homefellow to keep your home up to date."
        "maintenance" ->
            "Keeping up to date is paused for a little while. Your changes stay safe here."
        else -> "Something didn't go through. Try again."
    }
    RefusalCode.RulesVersionLower, RefusalCode.SchemaTooNew ->
        "Update Homefellow to open this household."
    RefusalCode.BadInvite, RefusalCode.BadWelcome ->
        "That isn't a Homefellow invite. Ask a grown-up for a fresh one."
    RefusalCode.BadRecoveryCode, RefusalCode.RecoveryRefused ->
        RECOVERY_REFUSED_WORDS
    RefusalCode.NotOnAScreen -> "That needs a personal phone or tablet."
    RefusalCode.RepeatsUndated -> "Say when it was last done, or when it's first due."
    RefusalCode.DeviceRemoved, RefusalCode.Removed -> "This ${ThisDevice.word} was removed from the household."
    RefusalCode.DeviceNeedsInvite, RefusalCode.NeedsInvite -> "This ${ThisDevice.word} needs a fresh invite to rejoin."
    RefusalCode.NeedsCode -> "That needs the grown-ups' code."
    RefusalCode.WrongCode -> "That isn't the code. Try again."
    RefusalCode.NoScreenCode -> "No grown-ups' code is set for this screen."
    RefusalCode.CodeWait -> formatCodeWaitWords(waitSeconds)
    RefusalCode.NotAdult -> "Only a grown-up's phone can do that."
    RefusalCode.ChildsDevice -> "A grown-up can do that on their phone."
    RefusalCode.AskQuestionTooLong -> "That question is too long. Try a shorter one."
    RefusalCode.NoPerson -> "Say which one you are first."
    RefusalCode.StillBelongs -> "This ${ThisDevice.word} still belongs to the household."
    RefusalCode.PersonAlreadySet -> "This ${ThisDevice.word} already says who it is."
    RefusalCode.ChoreOriginUnknown -> UNVERIFIED_CHORE
    RefusalCode.MergeWithItself -> "Choose two different people to put together."
    RefusalCode.BadCopy -> "That copy of your household didn't come through whole. Try again."
    RefusalCode.NoRecoveryCode -> "There's no recovery code on this ${ThisDevice.word}. Enter the 24 words instead."
    RefusalCode.BadHello -> "That isn't a phone this one can add. Try again side by side."
    RefusalCode.BackupFromEarlierKey -> "This backup is from before the recovery words changed."
    RefusalCode.Storage -> if (message?.contains("full", ignoreCase = true) == true) {
        "Your ${ThisDevice.word} is out of space, so this wasn't saved."
    } else {
        "Something didn't go through. Try again."
    }
    else -> "Something didn't go through. Try again."
}
