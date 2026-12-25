package org.homefellow.app

import org.homefellow.app.core.deliver
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.family.FamilyRequests
import org.homefellow.app.home.HomeRequests
import org.homefellow.app.core.save
import org.homefellow.app.family.PendingListItem
import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.homefellow.app.app.NotConnectedTiming
import org.homefellow.app.ask.AskRequests
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.Household
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.core.perform
import org.homefellow.app.core.read
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.OpenFailure
import org.homefellow.app.core.OpenProblem
import org.homefellow.app.core.ResetPermit
import org.homefellow.app.hub.HubAddressStore
import org.homefellow.app.notify.NotificationHelper
import org.homefellow.app.notify.reminderOwner
import org.homefellow.app.setup.SetupPrefs
import org.homefellow.app.setup.SetupSession
import org.homefellow.app.share.PendingShare

/**
 * Shared household store for the personal phone & tablet app: opens the core, refreshes household metadata and
 * navigation state, provides `read`/`save` helpers for feature modules, and coordinates mailbox sync with backoff.
 */
class HomeModel(app: Application) : AndroidViewModel(app) {
    private val _state = MutableStateFlow(HomeState())
    val state: StateFlow<HomeState> = _state

    internal val navigation = org.homefellow.app.app.NavigationActions(this)
    internal val setup = org.homefellow.app.setup.SetupActions(this)
    internal val pairing = org.homefellow.app.setup.PairingActions(this)

    internal var presentation = HomePresentation(this, viewModelScope)
        private set
    internal val todayController get() = presentation.today
    internal val drafts get() = presentation.drafts
    private val uiScope get() = presentation.scope

    /** A typed item belongs to its list even if its composable is gone when the save finishes. */
    internal fun submitItem(listId: String, retry: PendingListItem? = null) {
        if (state.value.cannotChange || state.value.shared || state.value.familyScreen) return
        val owner = drafts
        val entry = owner.list(listId)
        val item = entry.take(retry) ?: return
        uiScope.launch {
            try {
                val result = save(item.request)
                if (drafts === owner && owner.holds(listId, entry) && result.entry != null) buzzSuccess()
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                if (drafts === owner && owner.holds(listId, entry)) {
                    entry.recover(item)
                    showToast("Couldn’t save that item. Try again.")
                }
            }
        }
    }

    private val _syncWakeup = MutableSharedFlow<Unit>(extraBufferCapacity = 4)
    val syncWakeup: SharedFlow<Unit> = _syncWakeup

    private val _watchConnected = MutableStateFlow(false)
    val watchConnected: StateFlow<Boolean> = _watchConnected

    @Volatile
    private var burstSyncUntilMs: Long = 0L
    private var coalesceSyncJob: Job? = null
    /** When a change of this device's first waited to go out (iOS `firstUnsentAt`); null with none waiting. */
    private var firstUnsentAt: Long? = null

    fun setWatchConnected(connected: Boolean) {
        if (_watchConnected.value != connected) {
            _watchConnected.value = connected
        }
    }

    /** Called by [org.homefellow.app.core.MailboxWatch] when a `"poke"` frame arrives or socket opens. */
    fun onWatchPoke() {
        _syncWakeup.tryEmit(Unit)
    }

    /**
     * Leading-edge save coalescing: sends the first edit immediately (0 ms delay for <200 ms UX), and coalesces
     * rapid follow-up taps within a 2 s burst into one trailing sync 1.5 s later.
     */
    private fun syncAfterSave() {
        val now = System.currentTimeMillis()
        if (now >= burstSyncUntilMs) {
            coalesceSyncJob?.cancel()
            coalesceSyncJob = null
            burstSyncUntilMs = now + 2_000L
            viewModelScope.launch { sync() }
            return
        }
        burstSyncUntilMs = now + 2_000L
        coalesceSyncJob?.cancel()
        coalesceSyncJob = viewModelScope.launch {
            delay(1_500L)
            coalesceSyncJob = null
            sync()
        }
    }

    /** Flushes any pending coalesced save immediately (called when backgrounding the app). */
    fun flushCoalescedSync() {
        val job = coalesceSyncJob ?: return
        job.cancel()
        coalesceSyncJob = null
        viewModelScope.launch { sync() }
    }

    @Volatile
    private var core: Core? = null
    private var toastJob: Job? = null
    private var revisionCollectorStarted = false
    private var calendarSyncJob: Job? = null
    private val refreshLock = Mutex()

    // Main.immediate runs open up to its first suspension in this constructor.
    // The refresh lock and all coordinator state must already exist.
    init {
        viewModelScope.launch { open() }
        // The one place that offers Homefellow as the tablet's home app: whenever what this device shows changes, as
        // the family screen comes and goes (screen/HomeApp.kt). Only a change is acted on, and acting is idempotent.
        viewModelScope.launch {
            state
                .map { s ->
                    org.homefellow.app.screen.HomeAppRules.offer(
                        s.phase,
                        s.shared,
                        s.familyScreen,
                        org.homefellow.app.setup.DeviceKind.effective(s.deviceType),
                    )
                }
                .distinctUntilChanged()
                .collect { offer -> withContext(Dispatchers.IO) { org.homefellow.app.screen.HomeApp.apply(getApplication(), offer) } }
        }
    }

    internal fun update(f: (HomeState) -> HomeState) {
        // A share waiting while the household opened is set aside, saying nothing, if it opens into setup.
        val previous = _state.value
        _state.value = PageStack.reconcileMembership(previous, f(previous)).let { s ->
            if (s.pendingShare != null && !org.homefellow.app.share.ShareRouting.keepsShare(s)) s.copy(pendingShare = null) else s
        }
    }

    private suspend fun open() {
        try {
            core = Household.core(getApplication())
            update { it.copy(openNeedsUpdate = false, resetPermit = null, statusUnavailable = false, problem = null) }
            val savedStep = withContext(Dispatchers.IO) { SetupPrefs.loadSetupStep(getApplication()) }
            refresh()
            if (state.value.statusUnavailable) return
            // A device from before devices said their kind: tell the core once (docs/ffi.md, set_device_type).
            core?.let { c -> viewModelScope.launch { org.homefellow.app.setup.DeviceKind.ensureRecorded(getApplication(), c) } }
            if (_state.value.phase == HomeState.Phase.Member && savedStep != HomeState.SetupStep.Done) {
                update { it.copy(setupStep = savedStep) }
            }
            sync()
            // A change from the debug channel, another tab, or the family screen: read afresh.
            if (!revisionCollectorStarted) {
                revisionCollectorStarted = true
                viewModelScope.launch { Household.revision.collect { refresh() } }
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            val issue = e as? OpenFailure
            update {
                it.copy(
                    phase = HomeState.Phase.Closed,
                    openNeedsUpdate = issue?.problem == OpenProblem.Update,
                    resetPermit = if (core == null) issue?.permit else null,
                    problem = null,
                )
            }
        }
    }

    fun retryOpen() {
        if (state.value.phase != HomeState.Phase.Closed) return
        update { it.copy(phase = HomeState.Phase.Opening, problem = null, resetPermit = null) }
        viewModelScope.launch { open() }
    }

    /** The owner rechecks the exact failed open before touching any local data. */
    fun resetLocalHouseholdAfterFailure(permit: ResetPermit) {
        if (state.value.phase != HomeState.Phase.Closed || state.value.resetPermit !== permit || core != null) return
        update { it.copy(phase = HomeState.Phase.Opening, problem = null, resetPermit = null) }
        viewModelScope.launch {
            try {
                Household.resetLocalHousehold(getApplication(), permit)
                coalesceSyncJob?.cancel()
                retirePresentation()
                SetupSession.forgetDraft()
                org.homefellow.app.screen.Pictures.useAccess(null)
                update { HomeState() }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                // Re-read the current failure. A durable marker prevents a fresh open
                // over partial removal. A recovered store opens intact.
            }
            open()
        }
    }

    /** Exposes the opened [Core] for feature ViewModels/composables running domain-specific commands. */
    fun coreOrNull(): Core? = core?.at(state.value.accessRevision)

    /** Suspends until [Core] is open, for typed `CoreCalls` helpers across feature packages. */
    internal suspend fun core(): Core {
        val access = state.value.accessRevision
        return requireCore().at(access)
    }

    private suspend fun requireCore(): Core =
        core ?: Household.core(getApplication()).also { core = it }

    internal suspend fun <T> read(query: CoreRead<T>): T = core().read(query)

    internal suspend fun <T> perform(request: CoreEffect<T>): T = core().perform(request)

    private suspend fun refreshAfterSave() {
        Household.changed()
        syncAfterSave()
        refresh()
    }

    /** The editor may disappear when a merge changes this device's person.
     * Deliver a new note from the model after retiring the old presentation. */
    internal fun mergePeople(
        from: String,
        into: String,
        message: String,
        onSaved: () -> Unit = {},
        onRefused: ((CoreRefusal) -> Unit)? = null,
        afterUndo: () -> Unit = {},
    ) = act { c ->
        val before = state.value.access
        val receipt = try {
            c.deliver(HomeRequests.mergePeople(from, into)) { refreshAfterSave() }
        } catch (e: CoreRefusal) {
            if (e.refusalCode in setOf(RefusalCode.RecordChanged, RefusalCode.DeviceRemoved, RefusalCode.DeviceNeedsInvite)) {
                refresh()
            }
            if (before != state.value.access) return@act
            if (onRefused == null) throw e
            onRefused(e)
            return@act
        }
        val owner = state.value.access
        if (!receipt.canOffer(before, from, into, owner)) return@act
        replanNotificationsIfEnabled()
        onSaved()
        showUndo(message) {
            if (owner != state.value.access) return@showUndo
            c.at(owner.revision).save(FamilyRequests.undo(receipt.entry))
            if (owner == state.value.access) afterUndo()
            // The normal banner refresh may itself retire this UI scope.
            Household.changed()
            syncAfterSave()
        }
    }

    internal suspend fun undo(entry: String) {
        save(FamilyRequests.undo(entry))
    }

    /**
     * Runs a saving command with a fresh token (or the original on retry), refreshes shared state, notifies
     * listeners via [Household.changed], and kicks off a background sync.
     */
    internal suspend fun <T> save(request: CoreSave<T>): T {
        val access = state.value.accessRevision
        val c = requireCore().at(access)
        return try {
            c.deliver(request) {
                refreshAfterSave()
                if (access != state.value.accessRevision) throw CancellationException("Device access changed")
                replanNotificationsIfEnabled()
            }
        } catch (e: CoreRefusal) {
            if (e.refusalCode in setOf(RefusalCode.RecordChanged, RefusalCode.DeviceRemoved, RefusalCode.DeviceNeedsInvite)) {
                refresh()
            }
            throw e
        }
    }

    /**
     * Runs a saving command with a fresh idempotency token like [save], but reads nothing afresh: for one save of a
     * batch (several photos picked at once), followed by one [settle].
     */
    internal suspend fun <T> saveQuietly(request: CoreSave<T>): T {
        val access = state.value.accessRevision
        val c = requireCore().at(access)
        return try {
            val reply = c.save(request)
            if (access != state.value.accessRevision) throw CancellationException("Device access changed")
            reply
        } catch (e: CoreRefusal) {
            if (e.refusalCode in setOf(RefusalCode.RecordChanged, RefusalCode.DeviceRemoved, RefusalCode.DeviceNeedsInvite)) {
                refresh()
            }
            throw e
        }
    }

    /** After a batch of [saveQuietly]: reads afresh, tells every screen, and keeps in step, once. */
    suspend fun settle() {
        refresh()
        Household.changed()
        replanNotificationsIfEnabled()
        viewModelScope.launch { sync() }
    }

    /** Keeps this phone's local address for the hub [device] (blank forgets it) and returns what's kept. */
    fun setHubAddress(device: String, text: String?): String? {
        val ctx = getApplication<Application>()
        val kept = HubAddressStore.save(ctx, device, text)
        viewModelScope.launch { refresh() }
        return kept
    }

    internal fun replanNotificationsIfEnabled() {
        val ctx = getApplication<Application>()
        if (NotificationHelper.loadPreferences(ctx).anyEnabled) {
            NotificationHelper.replanNow(ctx)
        }
    }

    /** Syncs switched-on Android calendars and pending calendar writes when this device is a household member. */
    fun syncDeviceCalendarsNow() {
        val c = coreOrNull() ?: return
        if (!_state.value.access.personal) return
        if (calendarSyncJob?.isActive == true) return
        calendarSyncJob = viewModelScope.launch {
            val saved = runCatching {
                org.homefellow.app.today.AndroidCalendarProvider.syncAllWithCore(
                    context = getApplication(),
                    core = c,
                    model = this@HomeModel,
                )
            }.getOrDefault(false)
            if (saved) sync()
        }
    }

    /** Carries on without waiting for a household copy (recording any missing range as a gap). */
    fun carryOnWithoutCopy() = act { core ->
        core.save(DeviceRequests.continueWithoutCopy())
        refresh()
        sync()
        Household.changed()
    }

    /** An older suspended read must never finish after a newer membership projection. */
    suspend fun refresh() = withContext(Dispatchers.Main.immediate) {
        refreshLock.withLock { refreshSnapshot() }
    }

    private fun retirePresentation() {
        org.homefellow.app.ask.AskReadyKeeper.stop(this)
        presentation.cancel()
        pairing.cancelNearJoin()
        releaseAskResources()
        presentation = HomePresentation(this, viewModelScope)
        toastJob?.cancel()
        calendarSyncJob?.cancel()
        firstUnsentAt = null
    }

    private suspend fun refreshSnapshot(retry: Boolean = true) {
        val session = core ?: return
        try {
            val opening = session.read(HomeSnapshot.opening)
            val access = opening.access
            if (access != state.value.access) org.homefellow.app.screen.Pictures.useAccess(access.revision)
            if (access != state.value.access) {
                NotificationHelper.reconcileAccess(getApplication(), access.reminderOwner)
                if (access.reminderOwner != null) replanNotificationsIfEnabled()
            }
            if (access.personal && access != state.value.access) {
                org.homefellow.app.ask.PrefsHubAskKeeper.bindOriginalOwner(getApplication(), access)
            }
            if (access.replaces(state.value.access)) {
                retirePresentation()
                update { access.opening(it) }
            }
            val snapshot = HomeSnapshot.read(session, opening, getApplication())
            firstUnsentAt = NotConnectedTiming.since(firstUnsentAt, snapshot.unsent, System.currentTimeMillis())
            update { current ->
                snapshot.project(current, firstUnsentAt).also { next ->
                    presentation.reconcileApps(current.deviceApps, next.deviceApps)
                }
            }
        } catch (e: CoreRefusal) {
            // A concurrent round can change access between status and the last read.
            if (retry && e.refusalCode == RefusalCode.RecordChanged) return refreshSnapshot(retry = false)
            update { it.copy(problem = e.friendlyMessage()) }
        }
    }

    /**
     * Sends and collects entries and files using the shared [Household] sync coordinator.
     * Returns `true` when sync succeeded (or no sync was needed), `false` when it failed so the polling loop backs off.
     */
    suspend fun sync(): Boolean {
        coalesceSyncJob?.cancel()
        coalesceSyncJob = null
        val core = core ?: return true
        val p = _state.value.phase
        if (p != HomeState.Phase.Member && p != HomeState.Phase.PersonNeeded && p != HomeState.Phase.Recovering) return true
        var ok = true
        val slow = viewModelScope.launch {
            delay(2_000)
            update { it.copy(catchingUp = true) }
        }
        try {
            val summary = Household.sync(core)
            if (summary != null) {
                val time = ZonedDateTime.now().format(DateTimeFormatter.ofPattern("HH:mm:ss"))
                when {
                    summary.isRecoveryRefused -> {
                        ok = false
                        update {
                            it.copy(
                                lastSync = "$time: recovery refused",
                                offline = false,
                                recoveryRefused = true,
                                problem = org.homefellow.app.core.RECOVERY_REFUSED_WORDS,
                            )
                        }
                    }
                    summary.isUpgradeRequired -> {
                        ok = false
                        update {
                            it.copy(
                                lastSync = "$time: update required",
                                offline = false,
                                syncAdvisory = SyncAdvisory.UpgradeRequired(summary.minVersion),
                                problem = null,
                            )
                        }
                    }
                    summary.isMaintenance -> {
                        ok = false
                        update {
                            it.copy(
                                lastSync = "$time: maintenance",
                                offline = false,
                                syncAdvisory = SyncAdvisory.Maintenance(summary.retryAfterSeconds),
                                problem = null,
                            )
                        }
                    }
                    summary.isHouseholdGone -> {
                        ok = false
                        update {
                            it.copy(
                                lastSync = "$time: household closed",
                                offline = false,
                                syncAdvisory = SyncAdvisory.HouseholdGone,
                                problem = null,
                            )
                        }
                    }
                    summary.isOfflineStop -> {
                        ok = false
                        update {
                            it.copy(
                                offline = true,
                                problem = null,
                            )
                        }
                    }
                    // An unrecognized stop cannot clear an earlier advisory or mark the round complete.
                    summary.stoppedReason != null -> ok = false
                    else -> {
                        update {
                            it.copy(
                                lastSync = "$time: sent ${summary.sent}, received ${summary.received}",
                                offline = false,
                                recoveryRefused = false,
                                syncAdvisory = null,
                                problem = null,
                            )
                        }
                        if (summary.received > 0 || summary.membershipChanged) refresh()
                        val owner = state.value.access.reminderOwner
                        if (owner != null) {
                            if (summary.received > 0 || summary.membershipChanged) replanNotificationsIfEnabled()
                            val personal = core.at(owner)
                            if (summary.sent > 0 || summary.received > 0 || summary.membershipChanged) {
                                viewModelScope.launch {
                                    if (org.homefellow.app.settings.AutoBackup.runIfDue(getApplication(), personal)) refresh()
                                }
                            }
                            runCatching {
                                org.homefellow.app.today.AndroidCalendarProvider.drainPendingWrites(getApplication(), personal)
                            }
                            runCatching {
                                val joined = org.homefellow.app.notify.JoinedDevicesTracker.check(getApplication(), personal)
                                joined.firstOrNull()?.takeIf { owner == state.value.access.reminderOwner }?.let { devName ->
                                    showToast(org.homefellow.app.setup.SetupWords.joined(devName, _state.value.household))
                                }
                            }
                        }
                    }
                }
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: CoreRefusal) {
            ok = false
            val isOffline = e.refusalCode.isNoConnection
            update {
                it.copy(
                    offline = isOffline,
                    problem = if (isOffline) null else e.friendlyMessage(),
                )
            }
        } catch (_: Exception) {
            ok = false
            update { it.copy(offline = true) }
        } finally {
            slow.cancel()
            // When the line "Not connected" may show: from the first round that couldn't get through.
            update { it.copy(catchingUp = false) }
        }
        refresh()
        return ok
    }

    /** Called by [MainActivity]'s ConnectivityManager callback when the device regains network connectivity. */
    fun onNetworkAvailable() {
        update { it.copy(offline = false, offlineSince = null) }
        _syncWakeup.tryEmit(Unit)
    }

    fun syncNow() {
        viewModelScope.launch {
            sync()
            _syncWakeup.tryEmit(Unit)
        }
    }

    // ---- Shared from another app ----

    /**
     * A CSV file or photos shared to Homefellow: kept until the app is open to look at it. On a phone that doesn't
     * belong yet, or is still in setup, it's set aside saying nothing, as the iPhone does; while the household is
     * still opening it waits.
     */
    fun receiveShare(share: PendingShare) {
        update { if (org.homefellow.app.share.ShareRouting.keepsShare(it)) it.copy(pendingShare = share) else it }
    }

    fun consumeShare() {
        update { it.copy(pendingShare = null) }
    }

    internal suspend fun setHouseholdApp(app: BuiltInApp, enabled: Boolean) {
        save(state.value.deviceApps.change(app, enabled))
    }

    /** Turns a household app on (a grown-up's), as a share's prompt asks; true when it's on. */
    suspend fun turnOnHouseholdApp(app: BuiltInApp): Boolean = try {
        setHouseholdApp(app, true)
        app in state.value.deviceApps.active
    } catch (e: CoreRefusal) {
        showToast(e.friendlyMessage())
        false
    }

    fun clearProblem() {
        update { it.copy(problem = null) }
    }

    /** Releases any warmed on-device Ask model safely when backgrounded or under memory pressure. */
    fun releaseAskModel() {
        presentation.ask.onAppBackgrounded(getApplication(), this)
        releaseAskResources()
    }

    private fun releaseAskResources() {
        val c = core ?: return
        viewModelScope.launch {
            runCatching { c.perform(AskRequests.pause) }
            runCatching { c.perform(AskRequests.warmStop) }
            runCatching { c.perform(AskRequests.release) }
        }
    }

    // ---- Toast & Undo banner ----

    /** The iPhone's `Haptics.success()` for something done or added where no tap is at hand (after a save). */
    fun buzzSuccess() = update { it.copy(successBuzz = it.successBuzz + 1) }

    fun showToast(message: String) {
        showBanner(UndoBanner(message = message, onUndo = null))
    }

    fun showUndo(message: String, undoLabel: String = "Undo", onUndo: suspend () -> Unit) {
        showBanner(UndoBanner(message = message, undoLabel = undoLabel, onUndo = onUndo))
    }

    /** A note with Undo and, optionally, somewhere to go or a tap on its words. */
    fun showNote(banner: UndoBanner) = showBanner(banner)

    private fun showBanner(banner: UndoBanner) {
        toastJob?.cancel()
        update { it.copy(undoBanner = banner) }
        toastJob = uiScope.launch {
            // A note stays eight seconds, twenty with TalkBack on (docs/app.md, the iPhone's).
            val talkBack = runCatching {
                (getApplication<Application>().getSystemService(android.content.Context.ACCESSIBILITY_SERVICE) as android.view.accessibility.AccessibilityManager)
                    .isTouchExplorationEnabled
            }.getOrDefault(false)
            delay(UndoBanner.showsForMillis(talkBack))
            if (_state.value.undoBanner?.id == banner.id) {
                update { it.copy(undoBanner = null) }
            }
        }
    }

    fun dismissUndoBanner() {
        toastJob?.cancel()
        toastJob = null
        update { it.copy(undoBanner = null) }
    }

    fun runUndoBanner() {
        val current = _state.value.undoBanner ?: return
        dismissUndoBanner()
        val action = current.onUndo ?: return
        uiScope.launch {
            try {
                action()
                refresh()
                Household.changed()
                sync()
            } catch (e: CoreRefusal) {
                update { it.copy(problem = e.friendlyMessage()) }
            }
        }
    }

    // ---- Actions ----

    internal fun act(body: suspend (Core) -> Unit) {
        val core = coreOrNull() ?: return
        viewModelScope.launch {
            update { it.copy(busy = true, problem = null) }
            try {
                body(core)
            } catch (e: CoreRefusal) {
                update { it.copy(problem = e.friendlyMessage()) }
            } finally {
                update { it.copy(busy = false) }
            }
        }
    }

    override fun onCleared() {
        pairing.cancelNearJoin()
        toastJob?.cancel()
        org.homefellow.app.ask.AskReadyKeeper.stop(this)
        super.onCleared()
    }
}
