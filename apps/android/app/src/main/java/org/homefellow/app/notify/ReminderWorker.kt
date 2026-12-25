package org.homefellow.app.notify

import org.homefellow.app.family.ChoreChart
import org.homefellow.app.core.perform
import org.homefellow.app.core.AppSurface
import org.homefellow.app.HouseholdHeader
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.read
import android.content.Context
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import java.time.Instant
import java.time.ZonedDateTime
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import org.homefellow.app.core.Household

/**
 * Periodic & on-demand worker that plans per-to-do reminders directly via core's `notification_plan`
 * and `notifications_scheduled` (matching iOS `Reminders.replan`), and checks reached chore reward
 * goals locally on this device without any push server.
 */
class ReminderWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result = ReminderCoordinator.run {
        val confirmed = try {
            reconcile()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // A locked key store, unreadable response or stale plan must not lose a due alarm.
            false
        }
        NotificationHelper.unconfirmed.value = !confirmed
        if (confirmed) Result.success() else Result.retry()
    }

    private suspend fun reconcile(): Boolean {
        val app = applicationContext
        val prefs = NotificationHelper.loadPreferences(app)
        if (!prefs.anyEnabled || !NotificationHelper.hasNotificationPermission(app)) {
            NotificationHelper.cancelTaskReminders(app)
            return true
        }

        val session = Household.core(app)
        val now = Instant.now()
        if (ReminderAlarms.stored(app).values.any { it != null && it.firesAt <= now }) {
            RingCatchUp.run(session)
        }
        val access = ReminderAccess.read(app, session) ?: return true
        val core = access.core
        val household = core.read(HouseholdHeader.reading)
        val nowZdt = ZonedDateTime.now(household.timeZone)

        var retry = false
        if (prefs.dailySummaryEnabled) {
            val deferred = ReminderDelivery.recover(app, access, prefs, nowZdt.toInstant())
            val plan = core.perform(ReminderRequests.plan(nowZdt, prefs))
            val work = currentCoroutineContext()
            retry = !plan.install(
                stored = ReminderAlarms.stored(app).keys,
                remove = {
                    work.ensureActive()
                    it !in deferred && NotificationHelper.cancelTodoReminderWork(app, access.owner, it)
                },
                arm = {
                    work.ensureActive()
                    it.id !in deferred && it.scheduled(access.owner).firesAt > nowZdt.toInstant() &&
                        NotificationHelper.scheduleTodoReminderWork(app, access.owner, it)
                },
                record = {
                    work.ensureActive()
                    check(prefs == NotificationHelper.loadPreferences(app) && NotificationHelper.canShowTask(app))
                    check(NotificationHelper.belongsTo(app, access.owner))
                    check(ReminderAlarms.stored(app) == it.schedule.associate { n -> n.id to n.scheduled(access.owner) })
                    core.perform(ReminderRequests.scheduled(it))
                },
            )
        } else {
            NotificationHelper.cancelTaskReminders(app)
        }

        val choresOn = household.appAccess[BuiltInApp.Chores] == AppSurface.Personal
        // A grown-up's own device, with Chores on, following the Reminders switch.
        if (org.homefellow.app.family.RewardNotices.tells(access.device, choresOn, prefs.choreRewardsEnabled)) {
            val day = runCatching {
                core.read(ChoreChart.on(nowZdt.toLocalDate()))
            }.getOrNull()
            if (day != null) {
                // In the iPhone's words: "Nora reached movie night: 15 stars. Mark it given once it's happened."
                val reachedByKey = org.homefellow.app.family.RewardNotices.reached(day)
                val newlyReached = RewardsTold.recordAndDiff(applicationContext, reachedByKey.keys)
                // Each reward is told on its own, once.
                newlyReached.mapNotNull { reachedByKey[it] }.forEachIndexed { idx, body ->
                    NotificationHelper.postChoreRewardNotification(
                        context = applicationContext,
                        owner = access.owner,
                        title = org.homefellow.app.today.RewardNotice.TITLE,
                        body = body,
                        notificationId = REWARD_NOTIFICATION_ID + 100 + idx,
                    )
                }
            }
        }

        return !retry
    }

    companion object {
        private const val REWARD_NOTIFICATION_ID = 1002
    }
}

/**
 * Deduplicates reached chore reward notifications (matching iOS `RewardsTold`):
 * each reached reward notifies once, and clears from the told set once it is marked given
 * (no longer reached) so reaching it again notifies fresh.
 */
object RewardsTold {
    private const val PREFS_NAME = "homefellow_rewards_told"
    private const val KEY_TOLD = "told_keys"

    fun newlyReached(currentlyReached: Set<String>, previouslyTold: Set<String>): Pair<Set<String>, Set<String>> {
        val fresh = currentlyReached - previouslyTold
        // Retain only goals that are still reached so once marked given they can notify again next time.
        val nextTold = currentlyReached
        return fresh to nextTold
    }

    fun recordAndDiff(context: Context, currentlyReached: Set<String>): Set<String> {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val prev = prefs.getStringSet(KEY_TOLD, emptySet()).orEmpty()
        val (fresh, next) = newlyReached(currentlyReached, prev)
        if (next != prev) {
            prefs.edit().putStringSet(KEY_TOLD, next).apply()
        }
        return fresh
    }
}

/** A pre-alarm WorkManager job has no access stamp. Replan from current data after upgrade. */
class TodoReminderPostWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {
    override suspend fun doWork(): Result {
        NotificationHelper.replanNow(applicationContext)
        return Result.success()
    }
}
