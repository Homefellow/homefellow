package org.homefellow.app

import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.AppAccess
import java.time.LocalDate
import java.time.ZoneId
import org.homefellow.app.hub.HomeHub
import org.homefellow.app.app.RailPlace
import org.homefellow.app.share.PendingShare

/** Top-level personal & tablet app tabs. */
enum class AppTab(val label: String) {
    Today("Today"),
    Planner("Planner"),
    Ask("Ask"),
    Home("Household"),
    Apps("Apps"),
}

/** Someone at home, as `home_lists` and `colours` report them. */
data class PersonSummary(
    val id: String,
    val name: String,
    val kind: String? = null,
    val kindLabel: String? = null,
    val picture: String? = null,
    val colour: String? = null,
    val gone: Boolean = false,
    /** Whether they live here (`lives_here`); null when it hasn't been said. */
    val livesHere: Boolean? = null,
)

/** Target for the contextual "Ask about X" modal sheet. */
data class AskAboutTarget(
    val id: String,
    val name: String,
)

/** Transient toast / undo pill shown above the bottom navigation bar. */
data class UndoBanner(
    val id: Long = System.nanoTime(),
    val message: String,
    val undoLabel: String = "Undo",
    val onUndo: (suspend () -> Unit)? = null,
    /** A second button that goes somewhere ("See it under No longer here"). */
    val goLabel: String? = null,
    val onGo: (() -> Unit)? = null,
    /** What a tap on the note's words opens (a helper's page after a Home question). */
    val onTap: (() -> Unit)? = null,
) {
    companion object {
        /** How long a note stays: eight seconds, twenty with TalkBack (the iPhone's eight and twenty with VoiceOver). */
        fun showsForMillis(talkBack: Boolean): Long = if (talkBack) 20_000L else 8_000L
    }
}

/** Copy, recovery, and backup notices parsed from `status` for `CopyStateBanner` and `DevicesScreen`. */
data class CopyStateInfo(
    val recoveryWordsChanged: Boolean = false,
    val recoveryWordsChangedBy: String? = null,
    val recoveryWordsChangedRemoved: Boolean = true,
    val filesOwed: Int = 0,
    val backupWanted: Boolean = false,
    val copyState: String? = null,
    val gapBefore: String? = null,
    val waitingSince: String? = null,
    val copyTooLarge: Boolean = false,
    val copiesRefused: Int = 0,
    val holdingBack: Map<String, String> = emptyMap(),
)

/** Non-destructive advisory sync states reported by the mailbox or version skew. */
sealed interface SyncAdvisory {
    data class UpgradeRequired(val minVersion: String? = null) : SyncAdvisory
    data class Maintenance(val retryAfterSeconds: Int? = null) : SyncAdvisory
    /** Strictly advisory: an untrusted mailbox never causes a device to delete local data. */
    data object HouseholdGone : SyncAdvisory
}

/** Shared state observed by the adaptive shell, setup flow, and all feature tabs. */
data class HomeState(
    val phase: Phase = Phase.Opening,
    val household: String = "",
    val householdId: String? = null,
    val timeZone: ZoneId = ZoneId.systemDefault(),
    val weekStarts: String = "monday",
    val weatherPlace: String? = null,
    val weatherLat: String? = null,
    val weatherLon: String? = null,
    val weatherUnit: String? = null,
    val appAccess: AppAccess = AppAccess(),
    /** The household's always-on home hub and this phone's address for it; null when there's none (nothing shows). */
    val hub: HomeHub? = null,
    /** A file or photos shared to Homefellow from another app, waiting to be looked at. */
    val pendingShare: PendingShare? = null,
    val thisDeviceId: String? = null,
    val accessGeneration: Long = 0L,
    val accessRevision: String? = null,
    val thisPersonId: String? = null,
    /** A recognized role (adult, child or shared), or unknown for a newer role. */
    val role: String = "adult",
    val isChild: Boolean = false,
    /** True whenever the device cannot currently save changes (`phase != Phase.Member`). */
    val cannotChange: Boolean = true,
    /** True when a removed device is browsing its local copy read-only. */
    val readOnlyBrowse: Boolean = false,
    /** This device's layout: the family screen (docs/app.md, "The family screen"). */
    val familyScreen: Boolean = false,
    /** The household's, shared, with no person. */
    val shared: Boolean = false,
    val people: List<PersonSummary> = emptyList(),
    /** Map of entity id -> core colour word (e.g. `"teal"`, `"orange"`). */
    val colours: Map<String, String> = emptyMap(),
    /** Ordered colour choices offered by the core. */
    val colourChoices: List<String> = emptyList(),
    /** Monotonic revision bumped whenever core data refreshes or changes. */
    val coreRevision: Long = 0L,
    /** Invite link/code captured from a `homefellow://join?invite=...` deep link. */
    val pendingInviteLink: String? = null,
    val busy: Boolean = false,
    val lastSync: String? = null,
    val offline: Boolean = false,
    /** Since when a change of this phone's has been waiting to go out (`status.unsent` > 0, millis); null with none. */
    val offlineSince: Long? = null,
    /** Bringing in what's new has taken more than two seconds: Today's header says "Catching up…". */
    val catchingUp: Boolean = false,
    val recoveryRefused: Boolean = false,
    val problem: String? = null,
    /** True when `open()` failed because the local database was written by a newer Homefellow build. */
    val openNeedsUpdate: Boolean = false,
    val resetPermit: org.homefellow.app.core.ResetPermit? = null,
    /** An unrecognized status can be retried without discarding a readable household. */
    val statusUnavailable: Boolean = false,
    /** Count of newer-version entries held locally until Homefellow is updated (`status.held`). */
    val heldCount: Int = 0,
    /** Non-destructive advisory notice from the mailbox (upgrade required, maintenance, household gone). */
    val syncAdvisory: SyncAdvisory? = null,
    /** CopyStateBanner fields parsed from `status`. */
    val recoveryWordsChanged: Boolean = false,
    val recoveryWordsChangedBy: String? = null,
    val recoveryWordsChangedRemoved: Boolean = true,
    val filesOwed: Int = 0,
    val backupWanted: Boolean = false,
    /** The recovery code hasn't been kept yet (none made, or words waiting): Settings says so until it is. */
    val recoveryNudge: Boolean = false,
    val copyState: String? = null,
    val gapBefore: String? = null,
    val waitingSince: String? = null,
    val copyTooLarge: Boolean = false,
    val copiesRefused: Int = 0,
    val holdingBack: Map<String, String> = emptyMap(),
    /** Live reverse-joining over iroh (showing a QR code for a grown-up's phone to scan). */
    val nearJoin: NearJoinState = NearJoinState.Idle,
    /** Brief welcome transition right after joining as a family screen. */
    val justJoinedScreen: Boolean = false,
    /** Multi-step onboarding continuation right after starting or joining a household. */
    val setupStep: SetupStep = SetupStep.Done,
    /** True when the user tapped "Not Jo?" during post-join onboarding to pick another person. */
    val changingDevicePerson: Boolean = false,
    // Navigation & overlays
    val selectedTab: AppTab = AppTab.Today,
    /** The last destination inside Apps survives a switch to another tab. */
    val lastApp: RailPlace? = null,
    val tabRetapNonce: Int = 0,
    /** An intentional return to the Household board, including from a pushed result. */
    val householdReset: Int = 0,
    val openSettings: Boolean = false,
    val openSettingsDevices: Boolean = false,
    /** This device's kind as the core records it (`device_type` on its own `devices` row); `unknown` until said. */
    val deviceType: String = "unknown",
    val scrollChoresToGoals: Boolean = false,
    /** Navigation back-stack of open entity pages (supports pushing person -> helper -> pet -> Back). */
    val entityStack: List<String> = emptyList(),
    /** The pages pushed on the other places, kept while away (the iPhone keeps each tab's own pages). */
    val tabStacks: Map<AppTab, List<String>> = emptyMap(),
    /** Counts things done or added away from a screen's own taps: each is the iPhone's success buzz (MainShell). */
    val successBuzz: Int = 0,
    val askAbout: AskAboutTarget? = null,
    val pendingTodayDay: LocalDate? = null,
    val pendingTodayAllTodos: Boolean = false,
    val pendingTodayTodoId: String? = null,
    val pendingSearch: Boolean = false,
    val undoBanner: UndoBanner? = null,
) {
    /** Currently visible top entity page ID on [entityStack], or null when no entity page is open. */
    val openEntityId: String?
        get() = entityStack.lastOrNull()
    enum class Phase { Opening, NotSetUp, Member, PersonNeeded, Recovering, NeedsInvite, Removed, Closed }

    enum class SetupStep {
        Done,
        /** The household is started and the cast page's people, pets and cars are still going in. */
        Meet,
        ConnectCalendars,
        ChooseApps,
        InviteOtherParent,
        JoinWelcome,
        JoinCalendars,
    }

    internal val deviceApps = DeviceApps.resolve(
        appAccess,
        wall = familyScreen || shared || role == "shared",
        adult = phase == Phase.Member && role == "adult" && !isChild && !cannotChange,
    )
    val canManageHouseholdApps get() = deviceApps.canManage
    val listsEnabled get() = BuiltInApp.Lists in deviceApps.active
    val choresEnabled get() = BuiltInApp.Chores in deviceApps.active
    val contactsEnabled get() = BuiltInApp.Contacts in deviceApps.active
    val photosEnabled get() = BuiltInApp.Photos in deviceApps.active

    val openCalendar get() = selectedTab == AppTab.Planner
    val activeApp get() = lastApp.takeIf { selectedTab == AppTab.Apps }
    val openChores get() = activeApp == RailPlace.Chores
    val openContacts get() = activeApp == RailPlace.AddressBook
    val openPhotos get() = activeApp == RailPlace.Photos

    /** Today's date in the household's time zone. */
    fun today(): LocalDate = LocalDate.now(timeZone)

    /** Finds a person by id, if present. */
    fun person(id: String?): PersonSummary? = if (id == null) null else people.firstOrNull { it.id == id }

    /** Calm non-blocking banner text for version skew or mailbox advisory stops; null when none applies. */
    val versionSkewNotice: String?
        get() = when (val adv = syncAdvisory) {
            is SyncAdvisory.UpgradeRequired -> if (!adv.minVersion.isNullOrBlank()) {
                "Update Homefellow to version ${adv.minVersion} or newer to keep your home up to date."
            } else {
                "Update Homefellow to keep your home up to date."
            }
            is SyncAdvisory.Maintenance -> "Keeping up to date is paused for a little while. Your changes stay safe here."
            is SyncAdvisory.HouseholdGone -> "This home can no longer be kept up to date. Everything already here stays readable."
            null -> if (heldCount > 0) "Update Homefellow to see newer changes." else null
        }

    /** True when any CopyStateBanner notice should be shown on Today or the shell. */
    val hasCopyBanner: Boolean
        get() = versionSkewNotice != null || recoveryWordsChanged || backupWanted || copyState == "waiting" || copyState == "gap" || copyTooLarge || copiesRefused >= 3
}
