package org.homefellow.app.core

import android.content.Context
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import org.homefellow.app.LocalReset

/** Activity state of a Family Screen tablet (personal phones stay [Awake] while resumed). */
enum class ScreenActivity { Awake, Resting, Night }

/**
 * The one open household in this process: the screens and (in debug builds) the test channel share it. Opened on
 * first use, in the app's no-backup folder, with its keys sealed by the Android Keystore.
 */
object Household {
    @Volatile private var owner: CopyOwner<Core>? = null
    private val _revision = MutableStateFlow(0L)
    private val _photosVersion = MutableStateFlow(0L)
    private val _screenActivity = MutableStateFlow(ScreenActivity.Awake)

    private val rounds = SyncRounds()

    /** Goes up after a change made outside a screen or brought in by sync, so views read afresh. */
    val revision: StateFlow<Long> = _revision

    /** Goes up when new photo files arrive via fetch_files or near-join, so Face composables re-load them. */
    val photosVersion: StateFlow<Long> = _photosVersion

    /** Current Family Screen activity state, observed by the foreground sync loop for adaptive fallback polling. */
    val screenActivity: StateFlow<ScreenActivity> = _screenActivity

    fun setScreenActivity(activity: ScreenActivity) {
        _screenActivity.value = activity
    }

    fun changed() {
        _revision.update { it + 1 }
    }

    fun photosChanged() {
        _photosVersion.update { it + 1 }
    }

    @Synchronized
    private fun owner(context: Context): CopyOwner<Core> {
        owner?.let { return it }
        val app = context.applicationContext
        return CopyOwner(AndroidCopy(app, { LocalReset.pauseWork(app) }, { LocalReset.forgetPreferences(app) }))
            .also { owner = it }
    }

    suspend fun core(context: Context): Core = owner(context).acquire()

    /** A Family Screen belongs to the current open session. It never starts a new one. */
    internal fun current(): Core? = owner?.current()

    internal suspend fun resetLocalHousehold(context: Context, permit: ResetPermit) {
        owner(context).reset(permit)
        setScreenActivity(ScreenActivity.Awake)
        photosChanged()
    }

    /** Wait for a fresh round before reading status, writing calendars or planning reminders. */
    suspend fun sync(core: Core): SyncSummary? = rounds.run {
        val report = core.perform(SyncRequests.sync)
        if (report.received > 0 || report.membershipChanged) changed()

        var fetched = 0
        if (report.mayTransferFiles) {
            core.tryFiles(SyncRequests.sendFiles)
            fetched = core.tryFiles(SyncRequests.fetchFiles)
            if (fetched > 0) {
                photosChanged()
                changed()
            }
        }
        report.copy(fetchedFiles = fetched)
    }

    // A file may have to wait for the next connection. Cancellation still ends this round.
    private suspend fun Core.tryFiles(request: CoreEffect<Int>): Int =
        try {
            perform(request)
        } catch (e: CancellationException) {
            throw e
        } catch (_: CoreRefusal) {
            0
        }
}
