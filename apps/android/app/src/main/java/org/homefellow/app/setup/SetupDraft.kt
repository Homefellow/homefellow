package org.homefellow.app.setup

import android.content.Context
import org.homefellow.app.HomeState

/** Pure helper logic for vehicle faces, invite prompts, and duplicate-person detection (JVM-testable). */
object SetupParityLogic {
    /** Default painted face id for a vehicle kind during onboarding (matches iOS `SetupDraft.vehicleFace`). */
    fun vehicleFace(kind: String?): String? = when (kind?.lowercase()?.trim()) {
        "car" -> "thing-vehicle-car"
        "motorcycle", "scooter" -> "thing-vehicle-motorbike"
        "bicycle" -> "vehicle-bike"
        else -> null
    }

    /** Heading and body line for Invite (iOS `SetupWords.invite`). */
    fun inviteCopy(otherGrownUpNames: List<String>, forChild: Boolean): Pair<String, String> =
        SetupWords.invite(otherGrownUpNames, forChild)

    /** Share sheet text (iOS `SetupWords.shareMessage`), the link on its own line. */
    fun shareMessage(householdName: String?, shareLink: String): String =
        "${SetupWords.shareMessage(householdName)}\n$shareLink"

    /**
     * Returns the duplicate person's name when someone added themselves by name before the household
     * copy arrived and a second person with the same name later arrived (matches iOS `AddedBeforeCopy.twin`).
     */
    fun duplicatePersonName(peopleNames: List<String>, addedName: String?): String? {
        val target = addedName?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        val matches = peopleNames.count { it.trim().equals(target, ignoreCase = true) }
        return if (matches > 1) target else null
    }

    /** Finds the other person's ID matching [name] (the one that came with the household copy, not [myId]). */
    fun otherMatchingPersonId(people: List<Pair<String, String>>, myId: String, name: String): String? =
        people.firstOrNull { (id, personName) ->
            id != myId && personName.trim().equals(name.trim(), ignoreCase = true)
        }?.first

    /**
     * Orders "Which one are you?" answers: people without an active device first, those who already
     * have a phone second (skipped when recovering a lost phone). Matches iOS `JoinScreen.orderedAnswers`.
     */
    fun <T> orderPersonChoices(
        people: List<T>,
        isChildDevice: Boolean,
        withPhoneIds: Set<String>,
        recovered: Boolean,
        idOf: (T) -> String,
        kindOf: (T) -> String?,
    ): Pair<List<T>, List<T>> {
        val eligible = people.filter { p ->
            if (isChildDevice) {
                kindOf(p) == "child" || idOf(p) !in withPhoneIds
            } else {
                kindOf(p) != "child"
            }
        }
        if (recovered) return eligible to emptyList()
        val first = eligible.filter { idOf(it) !in withPhoneIds }
        val hasPhone = eligible.filter { idOf(it) in withPhoneIds }
        return first to hasPhone
    }

    /** Encodes/decodes [HomeState.SetupStep] for persistence across process restarts. */
    fun encodeSetupStep(step: HomeState.SetupStep): String = step.name

    fun decodeSetupStep(raw: String?): HomeState.SetupStep =
        HomeState.SetupStep.entries.firstOrNull { it.name == raw } ?: HomeState.SetupStep.Done
}

/** How long Not now hides an offer on Today: a week (iOS `OfferHiding`). */
object OfferHiding {
    fun until(swipedOn: java.time.LocalDate): java.time.LocalDate = swipedOn.plusDays(7)

    fun hidden(until: String?, today: java.time.LocalDate): Boolean =
        until?.let { runCatching { today < java.time.LocalDate.parse(it) }.getOrNull() } ?: false
}

/** SharedPreferences storage for setup draft, persisted setup step, recovery takeover, and invite offer. */
object SetupPrefs {
    private const val PREFS = "homefellow_setup_prefs"
    private const val KEY_DRAFT = "pre_start_draft"
    private const val KEY_CAST_DRAFT = "cast_draft"
    private const val KEY_STEP = "setup_step"
    private const val KEY_RECOVERED = "recovered_pending_takeover"
    private const val KEY_ADDED_BEFORE_COPY = "added_before_copy_name"
    private const val KEY_INVITE_OFFER_DISMISSED = "today_invite_offer_dismissed"
    private const val KEY_OFFER_REMOVE_OLD = "offer_remove_old_phone"
    private const val KEY_SETUP_PETS_ANSWER = "setup_pets_answer"
    private const val KEY_SETUP_CARS_ANSWER = "setup_cars_answer"

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun resetConnections(context: Context) {
        org.homefellow.app.today.DeviceCalendarPrefs.clear(context)
        org.homefellow.app.settings.AutoBackup.reset(context)
        org.homefellow.app.settings.BackupLog.reset(context)
        org.homefellow.app.settings.RecoveryMade.reset(context)
        prefs(context).edit().remove("firstDay").remove("order").apply()
    }

    fun recordOrder(context: Context, ids: List<String>) {
        prefs(context).edit().putString("order", ids.joinToString(",")).apply()
    }

    fun people(context: Context, state: HomeState): List<org.homefellow.app.PersonSummary> {
        val ids = prefs(context).getString("order", null)?.split(",").orEmpty()
        return state.people.filter { !it.gone && it.livesHere != false }.sortedWith(
            compareBy({ if (it.id == state.thisPersonId) 0 else if (it.kind == "child") 2 else 1 },
                { ids.indexOf(it.id).takeIf { i -> i >= 0 } ?: Int.MAX_VALUE }),
        )
    }

    fun firstDay(context: Context, device: String?): java.time.LocalDate? {
        val value = prefs(context).getString("firstDay", null) ?: return null
        if (device == null || value.substringBefore("|") != device) return null
        return runCatching { java.time.LocalDate.parse(value.substringAfter("|")) }.getOrNull()
    }

    fun begin(context: Context, state: HomeState) {
        if (state.role == "adult" && !state.shared && !state.familyScreen && state.thisDeviceId != null) {
            prefs(context).edit().putString("firstDay", "${state.thisDeviceId}|${state.today()}").apply()
        }
    }

    fun dismissFirstDay(context: Context) {
        prefs(context).edit().remove("firstDay").apply()
    }

    /** What was said on the cast page before the app was last closed, if setup was under way. */
    fun loadCastDraft(context: Context): CastDraft? =
        CastDraft.fromJson(prefs(context).getString(KEY_CAST_DRAFT, null))

    fun saveCastDraft(context: Context, draft: CastDraft) {
        prefs(context).edit().putString(KEY_CAST_DRAFT, draft.toJson()).remove(KEY_DRAFT).apply()
    }

    fun clearCastDraft(context: Context) {
        prefs(context).edit().remove(KEY_CAST_DRAFT).remove(KEY_DRAFT).apply()
    }

    /** Forgets the cast page's draft (kept for callers that cleared the older one-page draft). */
    fun clearDraft(context: Context) = clearCastDraft(context)

    fun loadSetupStep(context: Context): HomeState.SetupStep =
        SetupParityLogic.decodeSetupStep(prefs(context).getString(KEY_STEP, null))

    fun saveSetupStep(context: Context, step: HomeState.SetupStep) {
        prefs(context).edit().putString(KEY_STEP, SetupParityLogic.encodeSetupStep(step)).apply()
    }

    fun isRecovered(context: Context): Boolean =
        prefs(context).getBoolean(KEY_RECOVERED, false)

    fun setRecovered(context: Context, value: Boolean) {
        prefs(context).edit().putBoolean(KEY_RECOVERED, value).apply()
    }

    fun addedBeforeCopyName(context: Context): String? =
        prefs(context).getString(KEY_ADDED_BEFORE_COPY, null)?.takeIf { it.isNotBlank() }

    fun setAddedBeforeCopyName(context: Context, name: String?) {
        prefs(context).edit().apply {
            if (name.isNullOrBlank()) remove(KEY_ADDED_BEFORE_COPY)
            else putString(KEY_ADDED_BEFORE_COPY, name.trim())
        }.apply()
    }

    /** After recovering, or a new phone of mine side by side: Devices offers once to remove the old phone. */
    fun offersRemoveOld(context: Context): Boolean = prefs(context).getBoolean(KEY_OFFER_REMOVE_OLD, false)

    fun setOffersRemoveOld(context: Context, value: Boolean) {
        prefs(context).edit().putBoolean(KEY_OFFER_REMOVE_OLD, value).apply()
    }

    /** "Photos stay on your family's phones." has been shown under a fitted photo once (iOS `home.photoLineShown`). */
    fun photoLineShown(context: Context): Boolean = prefs(context).getBoolean("photo_line_shown", false)

    fun setPhotoLineShown(context: Context) {
        prefs(context).edit().putBoolean("photo_line_shown", true).apply()
    }

    /** Today's invite offer, hidden by Not now for a week (iOS `OfferHiding`), then offered again. */
    fun isInviteOfferDismissed(context: Context, today: java.time.LocalDate = java.time.LocalDate.now()): Boolean =
        OfferHiding.hidden(prefs(context).getString(KEY_INVITE_OFFER_DISMISSED + "_until", null), today)

    fun dismissInviteOffer(context: Context, today: java.time.LocalDate = java.time.LocalDate.now()) {
        prefs(context).edit().putString(KEY_INVITE_OFFER_DISMISSED + "_until", OfferHiding.until(today).toString()).apply()
    }

    fun resetAll(context: Context) {
        prefs(context).edit().clear().apply()
    }
}
