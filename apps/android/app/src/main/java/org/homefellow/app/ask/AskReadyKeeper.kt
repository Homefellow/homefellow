package org.homefellow.app.ask

import android.content.Context
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.access

/** What [AskReadyKeeper] should do next (pure decision, matching iOS `AskReadyStep`). */
sealed interface AskReadyStep {
    /** Nothing to do: no household yet, Ask points at a remote computer, keep is off, or device can't run a model. */
    data object Nothing : AskReadyStep

    /** Start or resume downloading the selected on-device model. */
    data object Download : AskReadyStep

    /** Wait quietly and report why. */
    data class Wait(val reason: AskReadyWait) : AskReadyStep

    /** The model file is verified on disk and Ask should use it now. */
    data object Use : AskReadyStep
}

/** Why [AskReadyKeeper] is waiting (matching iOS `AskReadyWait`). */
sealed interface AskReadyWait {
    data object ForWiFi : AskReadyWait
    data object LowDataMode : AskReadyWait
    data class Room(val moreBytes: Long) : AskReadyWait
    data object Working : AskReadyWait
}

/** Pure decision table and preference store for automatic on-device Ask readiness. */
object AskReady {
    private const val PREFS_NAME = "homefellow_ask_prefs"
    private const val KEY_KEEP = "ask.keepReady"

    fun keep(context: Context): Boolean {
        val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return if (!prefs.contains(KEY_KEEP)) true else prefs.getBoolean(KEY_KEEP, true)
    }

    fun setKeep(context: Context, keep: Boolean) {
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putBoolean(KEY_KEEP, keep)
            .apply()
    }

    /**
     * Pure readiness decision function (exact port of iOS `AskReady.next`), so every branch
     * can be verified deterministically in JVM unit tests.
     */
    fun next(
        hasHousehold: Boolean,
        keep: Boolean,
        chosen: AskModelConfig?,
        fits: Boolean,
        file: String,
        state: DownloadState,
        network: AskNetwork,
        free: Long?,
        needed: Long,
    ): AskReadyStep {
        if (!hasHousehold || !fits) return AskReadyStep.Nothing
        when (chosen) {
            is AskModelConfig.Address -> return AskReadyStep.Nothing
            is AskModelConfig.OnDevice -> if (chosen.file == file && state == DownloadState.Ready) {
                return AskReadyStep.Nothing
            }
            null -> Unit
        }
        if (state == DownloadState.Ready) {
            return if (chosen == null || chosen.isOnDevice) AskReadyStep.Use else AskReadyStep.Nothing
        }
        if (!keep) return AskReadyStep.Nothing
        if (state is DownloadState.Downloading || state == DownloadState.Checking) {
            return AskReadyStep.Wait(AskReadyWait.Working)
        }
        when (network) {
            AskNetwork.Wifi -> Unit
            AskNetwork.LowData -> return AskReadyStep.Wait(AskReadyWait.LowDataMode)
            AskNetwork.Unknown, AskNetwork.Offline, AskNetwork.MobileOnly -> {
                return AskReadyStep.Wait(AskReadyWait.ForWiFi)
            }
        }
        if (free != null && free < needed) {
            return AskReadyStep.Wait(AskReadyWait.Room(needed - free))
        }
        return AskReadyStep.Download
    }
}

/**
 * Coordinates automatic Wi-Fi download, `set_ask_model` registration, cleanup, and background warming
 * of Ask's recommended on-device model once a household is open (port of iOS `AskReadyKeeper`).
 */
object AskReadyKeeper {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private val _changed = MutableStateFlow(0)
    /** Monotonic counter incremented when the keeper configures `set_ask_model` so Ask UI refreshes. */
    val changed: StateFlow<Int> = _changed

    private val _waiting = MutableStateFlow<AskReadyWait?>(null)
    /** Current quiet waiting reason shown on Ask tab / Ask uses when not yet ready. */
    val waiting: StateFlow<AskReadyWait?> = _waiting

    @Volatile
    private var appContext: Context? = null

    @Volatile
    private var homeModel: HomeModel? = null

    @Volatile
    private var lookJob: Job? = null

    @Volatile
    private var warmJob: Job? = null

    @Volatile
    private var again = false

    @Volatile
    private var done = false

    /** Keep the files and any requested download. Stop observing and warming for the old owner. */
    fun stop(model: HomeModel) {
        if (homeModel !== model) return
        homeModel = null
        appContext = null
        done = true
        again = false
        AskModelDownloader.onChanged = null
        lookJob?.cancel()
        lookJob = null
        warmJob?.cancel()
        warmJob = null
        _waiting.value = null
    }

    /** Starts keeping Ask ready for [model]. Safe to call repeatedly (e.g. from `Screens.kt` or Ask uses). */
    fun start(context: Context, model: HomeModel) {
        val app = context.applicationContext
        appContext = app
        homeModel = model
        done = false
        AskModelDownloader.init(app)
        AskModelDownloader.onChanged = { look() }
        look()
    }

    /** Re-evaluates what to do next based on household state, model choice, disk, and network. */
    fun look() {
        val app = appContext ?: return
        val model = homeModel ?: return
        if (done) return
        if (lookJob?.isActive == true) {
            again = true
            return
        }
        lookJob = scope.launch {
            decide(app, model)
            lookJob = null
            if (again) {
                again = false
                look()
            }
        }
    }

    private suspend fun decide(app: Context, model: HomeModel) {
        val state = model.state.value
        val hasHousehold = state.access.personal
        if (!hasHousehold) return
        val chosen = runCatching { model.read(AskRequests.model) }.getOrElse { return }
        // No model chosen (the catalogue has none): nothing to keep ready.
        val target = AskModelDownloader.model.value ?: return
        val dlState = AskModelDownloader.state.value
        val net = AskModelDownloader.network.value
        val fits = SmallModel.fitting(app).isNotEmpty() && AskModelDownloader.isAvailable
        val keep = AskReady.keep(app)
        val needed = target.bytes + AskModelDownloader.SPARE_BYTES

        var step = AskReady.next(
            hasHousehold = hasHousehold,
            keep = keep,
            chosen = chosen,
            fits = fits,
            file = target.file,
            state = dlState,
            network = net,
            free = null,
            needed = needed,
        )
        if (step == AskReadyStep.Download) {
            val free = withContext(Dispatchers.IO) { AskModelDownloader.freeSpace(app) }
            step = AskReady.next(
                hasHousehold = hasHousehold,
                keep = keep,
                chosen = chosen,
                fits = fits,
                file = target.file,
                state = dlState,
                network = net,
                free = free,
                needed = needed,
            )
        }

        if (homeModel !== model || state.accessRevision != model.state.value.accessRevision ||
            AskModelDownloader.model.value != target || dlState != AskModelDownloader.state.value ||
            keep != AskReady.keep(app) || net != AskModelDownloader.network.value
        ) return
        _waiting.value = (step as? AskReadyStep.Wait)?.reason

        when (step) {
            AskReadyStep.Download -> {
                AskModelDownloader.start(app, mobileData = false)
            }
            AskReadyStep.Use -> {
                val actions = AskModelActions.forAccess(model, state.accessRevision)
                runCatching { actions.use(app, target, chosen) }.getOrElse { return }
                _changed.value += 1
                finish()
                warmSoon(app, model)
            }
            AskReadyStep.Nothing -> {
                if (chosen is AskModelConfig.OnDevice && chosen.file == target.file && dlState == DownloadState.Ready) {
                    finish()
                }
            }
            is AskReadyStep.Wait -> Unit
        }
    }

    private fun finish() {
        done = true
    }

    private fun warmSoon(app: Context, model: HomeModel) {
        warmJob?.cancel()
        warmJob = scope.launch {
            delay(2_500L)
            val st = model.state.value
            if (!st.access.personal) return@launch
            runCatching {
                model.perform(AskRequests.warm(st.today().toString(), AskModelDownloader.modelsFolder(app).absolutePath))
            }
        }
    }
}
