package org.homefellow.app.notify

import android.Manifest
import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import java.time.LocalDate
import java.time.Duration
import java.time.ZonedDateTime
import java.util.concurrent.TimeUnit
import org.homefellow.app.MainActivity
import org.homefellow.app.R

/**
 * Local reminder preferences stored on this device only. On from the start, as the iPhone's Reminders switch is: only
 * Android's own permission stands between a dated to-do and its reminder (reward notices follow it).
 */
data class ReminderPreferences(
    val dailySummaryEnabled: Boolean = true,
    val choreRewardsEnabled: Boolean = true,
    val morningHour: Int = 8,
    val morningMinute: Int = 0,
) {
    val anyEnabled: Boolean
        get() = dailySummaryEnabled || choreRewardsEnabled
}

/**
 * Manages the `"homefellow_reminders"` notification channel, Android 13+ notification permissions,
 * local preferences, core `notification_plan` WorkManager scheduling, and deep-linked / actionable
 * notifications (`open_todo_id`, `open_chores` + `scroll_to_goals`, `open_devices`, Done & Skip actions).
 */
object NotificationHelper {
    /**
     * A reminder shows as a banner even with the app in front, and quietly, as the iPhone's (no sound of its own).
     * A channel's importance can't change once made, so this is a new one; the first is taken away.
     */
    internal val unconfirmed = kotlinx.coroutines.flow.MutableStateFlow(false)

    internal fun exactAvailable(context: Context): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.S || context.getSystemService(android.app.AlarmManager::class.java)
            ?.canScheduleExactAlarms() == true

    const val CHANNEL_ID = "homefellow_reminders_quiet"
    private const val OLD_CHANNEL_ID = "homefellow_reminders"
    const val CHANNEL_NAME = "Homefellow Reminders"
    const val WORK_NAME = "homefellow_daily_reminders"
    const val REPLAN_WORK_NAME = "homefellow_replan_now"
    const val TODO_WORK_TAG = "homefellow_todo_reminder"

    private const val PREFS_NAME = "homefellow_notify_prefs"
    private const val KEY_DAILY_SUMMARY = "daily_summary_enabled"
    private const val KEY_CHORE_REWARDS = "chore_rewards_enabled"
    private const val KEY_MORNING_HOUR = "morning_hour"
    private const val KEY_MORNING_MINUTE = "morning_minute"
    private const val KEY_OWNER = "reminder_owner"

    fun needsRuntimePermission(): Boolean = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

    /**
     * Posts [notification]. Every caller returns first when [hasNotificationPermission] is false, and a permission
     * taken back in the meantime is caught.
     */
    @SuppressLint("MissingPermission")
    @Synchronized
    private fun post(context: Context, owner: String, id: Int, notification: Notification, tag: String? = null): Boolean {
        if (!belongsTo(context, owner) || !hasNotificationPermission(context)) return false
        return runCatching { NotificationManagerCompat.from(context).notify(tag, id, notification) }.isSuccess
    }

    fun hasNotificationPermission(context: Context): Boolean {
        if (!NotificationManagerCompat.from(context).areNotificationsEnabled()) return false
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && context.getSystemService(NotificationManager::class.java)
                ?.getNotificationChannel(CHANNEL_ID)?.importance == NotificationManager.IMPORTANCE_NONE) return false
        if (!needsRuntimePermission()) return true
        return ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.POST_NOTIFICATIONS,
        ) == PackageManager.PERMISSION_GRANTED
    }

    fun loadPreferences(context: Context): ReminderPreferences {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return ReminderPreferences(
            dailySummaryEnabled = prefs.getBoolean(KEY_DAILY_SUMMARY, true),
            choreRewardsEnabled = prefs.getBoolean(KEY_CHORE_REWARDS, true),
            morningHour = prefs.getInt(KEY_MORNING_HOUR, 8).coerceIn(0, 23),
            morningMinute = prefs.getInt(KEY_MORNING_MINUTE, 0).coerceIn(0, 59),
        )
    }

    @Synchronized
    fun savePreferences(context: Context, prefs: ReminderPreferences) {
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putBoolean(KEY_DAILY_SUMMARY, prefs.dailySummaryEnabled)
            .putBoolean(KEY_CHORE_REWARDS, prefs.choreRewardsEnabled)
            .putInt(KEY_MORNING_HOUR, prefs.morningHour.coerceIn(0, 23))
            .putInt(KEY_MORNING_MINUTE, prefs.morningMinute.coerceIn(0, 59))
            .apply()
        if (prefs.anyEnabled) {
            if (!prefs.dailySummaryEnabled) cancelTaskReminders(context)
            ensureChannel(context)
            scheduleReminders(context, prefs)
            replanNow(context)
        } else {
            cancelReminders(context)
        }
    }

    fun ensureChannel(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
        if (manager.getNotificationChannel(OLD_CHANNEL_ID) != null) runCatching { manager.deleteNotificationChannel(OLD_CHANNEL_ID) }
        if (manager.getNotificationChannel(CHANNEL_ID) != null) return
        val channel = NotificationChannel(
            CHANNEL_ID,
            CHANNEL_NAME,
            NotificationManager.IMPORTANCE_HIGH,
        ).apply {
            description = "To-do and chore reward reminders, and when someone joins"
            setSound(null, null)
        }
        manager.createNotificationChannel(channel)
    }

    fun scheduleReminders(context: Context, prefs: ReminderPreferences = loadPreferences(context)) {
        if (!prefs.anyEnabled) {
            cancelReminders(context)
            return
        }
        ensureChannel(context)
        val initialDelayMinutes = minutesUntilNextRun(prefs.morningHour, prefs.morningMinute)
        val request = PeriodicWorkRequestBuilder<ReminderWorker>(6, TimeUnit.HOURS)
            .setInitialDelay(initialDelayMinutes, TimeUnit.MINUTES)
            .build()
        WorkManager.getInstance(context.applicationContext).enqueueUniquePeriodicWork(
            WORK_NAME,
            ExistingPeriodicWorkPolicy.UPDATE,
            request,
        )
    }

    /** Runs [ReminderWorker] immediately to sync core's `notification_plan` into scheduled work. */
    fun replanNow(context: Context) {
        // Reminders are on from the start: the regular look ahead is kept going without a visit to Settings.
        val prefs = loadPreferences(context)
        if (prefs.anyEnabled) {
            val periodic = PeriodicWorkRequestBuilder<ReminderWorker>(6, TimeUnit.HOURS)
                .setInitialDelay(minutesUntilNextRun(prefs.morningHour, prefs.morningMinute), TimeUnit.MINUTES)
                .build()
            WorkManager.getInstance(context.applicationContext)
                .enqueueUniquePeriodicWork(WORK_NAME, ExistingPeriodicWorkPolicy.KEEP, periodic)
        }
        val request = OneTimeWorkRequestBuilder<ReminderWorker>().build()
        WorkManager.getInstance(context.applicationContext).enqueueUniqueWork(
            REPLAN_WORK_NAME,
            ExistingWorkPolicy.REPLACE,
            request,
        )
    }

    internal fun belongsTo(context: Context, owner: String) =
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).getString(KEY_OWNER, null) == owner

    /** Retire only Homefellow reminder work and delivered reminders. Sync and downloads keep running. */
    @Synchronized
    internal fun reconcileAccess(context: Context, owner: String?): Boolean {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        if (prefs.getString(KEY_OWNER, null) == owner.orEmpty()) return false
        prefs.edit().putString(KEY_OWNER, owner.orEmpty()).apply()
        unconfirmed.value = false
        ReminderAlarms.cancelAll(context)
        WorkManager.getInstance(context.applicationContext).cancelAllWorkByTag(TODO_WORK_TAG)
        val manager = context.getSystemService(NotificationManager::class.java)
        runCatching {
            manager?.activeNotifications?.forEach { notice ->
                val reminder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    notice.notification.channelId == CHANNEL_ID || notice.notification.channelId == OLD_CHANNEL_ID
                } else {
                    (notice.tag == null || notice.tag?.startsWith(TASK_TAG) == true) &&
                        notice.id in 1001..(2000 + 0x7FFF)
                }
                if (reminder) manager.cancel(notice.tag, notice.id)
            }
        }
        return true
    }

    fun cancelReminders(context: Context) {
        val wm = WorkManager.getInstance(context.applicationContext)
        wm.cancelUniqueWork(WORK_NAME)
        wm.cancelUniqueWork(REPLAN_WORK_NAME)
        cancelTaskReminders(context)
    }

    private const val TASK_TAG = "org.homefellow.app.reminder."

    internal fun canShowTask(context: Context) =
        loadPreferences(context).dailySummaryEnabled && hasNotificationPermission(context)

    @Synchronized
    internal fun cancelTaskReminders(context: Context) {
        ReminderAlarms.cancelAll(context)
        WorkManager.getInstance(context.applicationContext).cancelAllWorkByTag(TODO_WORK_TAG)
        val manager = context.getSystemService(NotificationManager::class.java)
        manager?.activeNotifications?.filter { it.tag?.startsWith(TASK_TAG) == true }?.forEach {
            manager.cancel(it.tag, it.id)
        }
    }

    /** Report a successful plan to the core only once every alarm has been set. */
    @Synchronized
    internal fun scheduleTodoReminderWork(context: Context, owner: String, item: PlannedNotification): Boolean {
        if (!belongsTo(context, owner) || !canShowTask(context)) return false
        WorkManager.getInstance(context.applicationContext).cancelUniqueWork(todoWorkName(item.id))
        val job = item.scheduled(owner)
        return job.matches(loadPreferences(context)) && ReminderAlarms.schedule(context, job)
    }

    @Synchronized
    internal fun cancelTodoReminderWork(context: Context, owner: String, planId: String): Boolean {
        if (!belongsTo(context, owner)) return false
        WorkManager.getInstance(context.applicationContext).cancelUniqueWork(todoWorkName(planId))
        // A passed alarm leaves the plan even when the delivered task is still current.
        return ReminderAlarms.cancel(context, planId)
    }

    internal fun postedTasks(context: Context): List<ScheduledReminder> {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return emptyList()
        return manager.activeNotifications.mapNotNull { notice ->
            if (notice.tag?.startsWith(TASK_TAG) != true) return@mapNotNull null
            val job = ScheduledReminder.decode(notice.notification.extras.getString(ReminderAlarms.JOB))
            if (job == null || notice.tag != TASK_TAG + job.plan) {
                manager.cancel(notice.tag, notice.id)
                return@mapNotNull null
            }
            job
        }
    }

    private fun todoWorkName(planId: String): String = "hf_todo_$planId"

    /** Computes minutes until the next target wall-clock time (minimum 1 minute). */
    fun minutesUntilNextRun(targetHour: Int, targetMinute: Int, now: ZonedDateTime = ZonedDateTime.now()): Long {
        var next = now.withHour(targetHour.coerceIn(0, 23))
            .withMinute(targetMinute.coerceIn(0, 59))
            .withSecond(0)
            .withNano(0)
        if (!next.isAfter(now)) {
            next = next.plusDays(1)
        }
        return Duration.between(now, next).toMinutes().coerceAtLeast(1L)
    }

    private fun immutablePendingFlags(): Int =
        PendingIntent.FLAG_UPDATE_CURRENT or
            (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) PendingIntent.FLAG_IMMUTABLE else 0)

    internal fun cancelPostedTask(context: Context, job: ScheduledReminder) {
        NotificationManagerCompat.from(context).cancel(TASK_TAG + job.plan, NotificationPlanParser.notificationIdFor(job.plan))
    }

    /** The tap, Done and Skip all carry the same reviewed task. Android compares categories
     * when updating pending intents, even when request codes for two alerts coincide. */
    @Synchronized
    internal fun postTodoReminder(context: Context, job: ScheduledReminder, today: LocalDate, title: String, repeats: Boolean): Boolean {
        if (!belongsTo(context, job.owner) || !canShowTask(context) || !job.matches(loadPreferences(context)) ||
            !ReminderAlarms.current(context, job)) return false
        if (job in postedTasks(context)) return true
        ensureChannel(context)
        val notificationId = NotificationPlanParser.notificationIdFor(job.plan)
        val flags = immutablePendingFlags()
        val body = NotificationPlanParser.reminderBody(job.review.due, today, repeats)
        fun Intent.reviewed() {
            forOwner(job.owner)
            addCategory(TASK_TAG + job.actionKey)
            putExtra(ReminderAlarms.JOB, job.encode())
        }

        val tapIntent = Intent(context, MainActivity::class.java).apply {
            reviewed()
            this.flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra("open_todo_id", job.todo)
        }
        val tapPending = PendingIntent.getActivity(context, notificationId, tapIntent, flags)
        fun action(name: String): PendingIntent {
            val intent = Intent(context, ReminderActionReceiver::class.java).apply {
                reviewed()
                action = name
            }
            return PendingIntent.getBroadcast(context, notificationId, intent, flags)
        }

        val builder = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setSilent(true)
            .setAutoCancel(true)
            .setOnlyAlertOnce(true)
            .addExtras(android.os.Bundle().apply { putString(ReminderAlarms.JOB, job.encode()) })
            .setContentIntent(tapPending)
            .addAction(0, "Done", action(ReminderActionReceiver.ACTION_DONE))
        if (repeats) builder.addAction(0, "Skip this time", action(ReminderActionReceiver.ACTION_SKIP))
        return post(context, job.owner, notificationId, builder.build(), TASK_TAG + job.plan)
    }

    /** Posts a chore reward reached notification deep-linking to Chores → Saving for (`open_chores` + `scroll_to_goals`). */
    @Synchronized
    fun postChoreRewardNotification(
        context: Context,
        owner: String,
        title: String,
        body: String,
        notificationId: Int = 1002,
    ) {
        if (!belongsTo(context, owner) || !hasNotificationPermission(context)) return
        ensureChannel(context)
        val launchIntent = Intent(context, MainActivity::class.java).apply {
            forOwner(owner)
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra("open_chores", true)
            putExtra("scroll_to_goals", true)
        }
        val pendingIntent = PendingIntent.getActivity(context, notificationId, launchIntent, immutablePendingFlags())
        val notification = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setSilent(true)
            .setAutoCancel(true)
            .setContentIntent(pendingIntent)
            .build()
        post(context, owner, notificationId, notification)
    }

    /** Posts a device notice deep-linking directly to Settings → Devices (`open_devices`). */
    @Synchronized
    fun postDeviceJoinedNotification(
        context: Context,
        owner: String,
        title: String,
        body: String?,
        notificationId: Int = 1003,
    ) {
        if (!belongsTo(context, owner) || !hasNotificationPermission(context)) return
        ensureChannel(context)
        val launchIntent = Intent(context, MainActivity::class.java).apply {
            forOwner(owner)
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra("open_devices", true)
        }
        val pendingIntent = PendingIntent.getActivity(context, notificationId, launchIntent, immutablePendingFlags())
        val notification = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .apply { if (!body.isNullOrBlank()) setContentText(body).setStyle(NotificationCompat.BigTextStyle().bigText(body)) }
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setSilent(true)
            .setAutoCancel(true)
            .setContentIntent(pendingIntent)
            .build()
        post(context, owner, notificationId, notification)
    }
}
