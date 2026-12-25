package org.homefellow.app.notify

import org.homefellow.app.DeviceAccess
import org.homefellow.app.HomeState
import org.homefellow.app.HouseholdHeader
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.core.read
import android.content.Context
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import java.util.concurrent.TimeUnit
import org.homefellow.app.core.Core
import org.homefellow.app.core.Household
import org.homefellow.app.today.AndroidCalendarProvider

/**
 * Play-Services-free periodic background sync for personal Android devices and tablets.
 * Runs every 30 minutes when network is available to:
 * 1. Sync household entries and files with the mailbox ([Household.sync])
 * 2. Sync switched-on device calendars and drain pending writes ([AndroidCalendarProvider.syncAllWithCore])
 * 3. Notify grown-ups when a new device joins the household ([JoinedDevicesTracker])
 * 4. Replan local notifications ([NotificationHelper.replanNow])
 */
class SyncWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        val session = backgroundStep { Household.core(applicationContext) } ?: return Result.success()
        val before = backgroundStep { session.read(DeviceAccess.reading) } ?: return Result.success()
        if (before.phase == HomeState.Phase.Removed || before.phase == HomeState.Phase.NeedsInvite) {
            NotificationHelper.reconcileAccess(applicationContext, null)
            NotificationHelper.cancelReminders(applicationContext)
            cancel(applicationContext)
            return Result.success()
        }
        if (!before.member) return Result.success()

        backgroundStep { Household.sync(session) }
        // The round itself can replace this membership or turn a personal device into a display.
        val access = backgroundStep { ReminderAccess.read(applicationContext, session) } ?: return Result.success()
        val core = access.core
        // A backup by itself about once a day, into the folder the parent chose.
        backgroundStep { org.homefellow.app.settings.AutoBackup.runIfDue(applicationContext, core) }
        backgroundStep { AndroidCalendarProvider.syncAllWithCore(applicationContext, core) }
        backgroundStep {
            val householdName = core.read(HouseholdHeader.reading).name.takeIf(String::isNotBlank)
            val newlyJoined = JoinedDevicesTracker.check(applicationContext, core, access.device)
            if (newlyJoined.isNotEmpty() && NotificationHelper.hasNotificationPermission(applicationContext)) {
                for ((idx, deviceName) in newlyJoined.withIndex()) {
                    NotificationHelper.postDeviceJoinedNotification(
                        context = applicationContext,
                        owner = access.owner,
                        title = org.homefellow.app.setup.SetupWords.joined(deviceName, householdName),
                        // The iPhone's one sentence, nothing more.
                        body = JoinedDevicesTracker.joinedBody,
                        notificationId = 1003 + idx,
                    )
                }
            }
        }
        if (NotificationHelper.loadPreferences(applicationContext).anyEnabled) {
            NotificationHelper.replanNow(applicationContext)
        }
        return Result.success()
    }

    companion object {
        private const val WORK_NAME = "homefellow_periodic_sync"

        fun schedule(context: Context) {
            val constraints = Constraints.Builder()
                .setRequiredNetworkType(NetworkType.CONNECTED)
                .build()
            val request = PeriodicWorkRequestBuilder<SyncWorker>(30, TimeUnit.MINUTES)
                .setConstraints(constraints)
                .build()
            WorkManager.getInstance(context.applicationContext).enqueueUniquePeriodicWork(
                WORK_NAME,
                ExistingPeriodicWorkPolicy.UPDATE,
                request,
            )
        }

        fun cancel(context: Context) {
            WorkManager.getInstance(context.applicationContext).cancelUniqueWork(WORK_NAME)
        }

        internal fun stopForReset(context: Context) {
            WorkManager.getInstance(context).cancelUniqueWork(WORK_NAME).result.get()
        }
    }
}

/**
 * Tracks active devices seen in the household so grown-ups get a one-time notice when a new device joins
 * (matching iOS `JoinedNotices.swift`). First run seeds existing devices silently.
 */
object JoinedDevicesTracker {
    private const val PREFS_NAME = "homefellow_joined_devices"
    private const val KEY_HOUSEHOLD = "household_id"
    private const val KEY_KNOWN_IDS = "known_device_ids"

    data class ActiveDevice(val id: String, val name: String, val thisDevice: Boolean)

    /** Whether a device in [role] is told when another joins: every member device (iOS `JoinedNotices` has no role check). */
    @Suppress("UNUSED_PARAMETER")
    fun isTold(role: String?): Boolean = true

    /** The notice's only words: "Jo's phone joined the Riveras." (no second line, as the iPhone's). */
    val joinedBody: String? = null

    fun diffNewlyJoined(
        activeDevices: List<ActiveDevice>,
        previouslyKnown: Set<String>?,
    ): Pair<List<String>, Set<String>> {
        val currentIds = activeDevices.map { it.id }.toSet()
        if (previouslyKnown == null) {
            // Seed silently on first observation.
            return emptyList<String>() to currentIds
        }
        val addedNames = activeDevices
            .filter { !it.thisDevice && it.id !in previouslyKnown }
            .map { it.name }
        return addedNames to (previouslyKnown + currentIds)
    }

    internal suspend fun check(context: Context, core: Core, device: DeviceAccess? = null): List<String> {
        val st = device ?: backgroundStep { core.read(DeviceAccess.reading) } ?: return emptyList()
        if (!st.member) return emptyList()
        // Every member device is told, a child's and a shared family screen too, as every iPhone member is.
        if (!isTold(st.role)) return emptyList()
        val householdId = st.householdId ?: return emptyList()

        val devices = backgroundStep { core.read(DeviceRequests.devices) } ?: return emptyList()
        // Announce a device once it has said whose it is. A shared screen never has a person.
        val active = devices.filter { it.isActive && it.person != null }.map {
            ActiveDevice(id = it.device, name = it.reportedName ?: "A new phone", thisDevice = it.thisDevice)
        }

        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val savedHousehold = prefs.getString(KEY_HOUSEHOLD, null)
        val prev: Set<String>? = if (savedHousehold == householdId) {
            prefs.getStringSet(KEY_KNOWN_IDS, null)
        } else {
            null
        }

        val (newlyJoined, nextKnown) = diffNewlyJoined(active, prev)
        if (savedHousehold != householdId || nextKnown != prev) {
            prefs.edit()
                .putString(KEY_HOUSEHOLD, householdId)
                .putStringSet(KEY_KNOWN_IDS, nextKnown)
                .apply()
        }
        return newlyJoined
    }
}
