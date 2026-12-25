package org.homefellow.app.notify

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import java.time.Instant
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/**
 * A to-do's reminder at the minute the core planned it, as the iPhone's are scheduled ahead (iOS `Reminders`):
 * the app declares USE_EXACT_ALARM for Android 13 and later. With exact alarms available,
 * the platform can schedule delivery for the planned time
 * even while the phone dozes. Below Android 12 exact alarms need no permission. Android 12 and 12L have no
 * USE_EXACT_ALARM and SCHEDULE_EXACT_ALARM is deliberately not declared, so there it is an inexact allow-while-idle
 * alarm, which Android may deliver up to an hour after the planned minute (75% of the time until it, capped at one
 * hour), later still in deep Doze. Alarms don't survive a restart, so the planned ones are kept here and set again
 * when the phone starts ([ReminderBootReceiver]).
 */
object ReminderAlarms {
    private const val PREFS = "homefellow_reminder_alarms"

    /** On Android 12 and 12L only (inexact): how late a reminder can be, at most, outside deep Doze. */
    const val INEXACT_MAX_LATE_MINUTES = 60

    private fun prefs(context: Context) = context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** The alarm's request code for a plan id (the same one cancels it). */
    fun requestCode(planId: String): Int = 7000 + (planId.hashCode() and 0x3FFF)

    /** Exact below Android 12, and from Android 13 on (USE_EXACT_ALARM, granted at install); Android 12/12L: inexact. */
    fun exactAllowed(sdk: Int, canScheduleExact: Boolean): Boolean = sdk < Build.VERSION_CODES.S || canScheduleExact

    /** Android's own grant for this app: USE_EXACT_ALARM exists from Android 13; below 12 nothing is needed. */
    fun exactGranted(sdk: Int): Boolean = sdk < Build.VERSION_CODES.S || sdk >= Build.VERSION_CODES.TIRAMISU

    /** The most a reminder can come late (outside deep Doze), by Android version: 0 where it's exact. */
    fun maxLateMinutes(sdk: Int): Int = if (exactGranted(sdk)) 0 else INEXACT_MAX_LATE_MINUTES

    @Synchronized
    internal fun schedule(context: Context, job: ScheduledReminder): Boolean {
        val raw = job.encode()
        // Persist the reviewed job before AlarmManager can deliver the broadcast.
        val saved = prefs(context).edit().putString(job.plan, raw).commit()
        return saved && arm(context, job, raw)
    }

    @Synchronized
    internal fun stored(context: Context): Map<String, ScheduledReminder?> =
        prefs(context).all.mapValues { (id, value) ->
            ScheduledReminder.decode(value as? String)?.takeIf { it.plan == id }
        }

    @Synchronized
    internal fun current(context: Context, job: ScheduledReminder): Boolean =
        ScheduledReminder.decode(prefs(context).getString(job.plan, null)) == job

    private fun disarm(context: Context, id: String): Boolean = runCatching {
        val am = context.getSystemService(AlarmManager::class.java) ?: return false
        val intent = pending(context, id, null)
        am.cancel(intent)
        intent.cancel()
    }.isSuccess

    @Synchronized
    fun cancel(context: Context, planId: String): Boolean =
        disarm(context, planId) && prefs(context).edit().remove(planId).commit()

    @Synchronized
    fun cancelAll(context: Context) {
        val jobs = prefs(context)
        jobs.all.keys.forEach { disarm(context, it) }
        jobs.edit().clear().apply()
    }

    /** Retire only after posting or a definitive refusal. An old broadcast never consumes a replacement. */
    @Synchronized
    internal fun complete(context: Context, job: ScheduledReminder): Boolean =
        current(context, job) && cancel(context, job.plan)

    /** Re-arm only future jobs on restart. The worker reviews elapsed jobs before replacing the plan. */
    @Synchronized
    fun rearm(context: Context) {
        val now = Instant.now()
        for ((id, job) in stored(context)) {
            if (job == null) cancel(context, id)
            else if (job.firesAt > now) arm(context, job, job.encode())
        }
    }

    private fun pending(context: Context, planId: String, raw: String?): PendingIntent {
        val intent = Intent(context, ReminderAlarmReceiver::class.java).apply {
            action = "org.homefellow.app.notify.REMINDER_ALARM"
            // Android compares categories, not extras. Two plan IDs can hash to the same request code.
            addCategory("org.homefellow.app.alarm.$planId")
            if (raw != null) putExtra(JOB, raw)
        }
        return PendingIntent.getBroadcast(context, requestCode(planId), intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }

    private fun arm(context: Context, job: ScheduledReminder, raw: String): Boolean {
        val am = context.getSystemService(Context.ALARM_SERVICE) as? AlarmManager ?: return false
        val at = job.firesAt.toEpochMilli()
        val pi = pending(context, job.plan, raw)
        return runCatching {
            val canExact = Build.VERSION.SDK_INT < Build.VERSION_CODES.S || am.canScheduleExactAlarms()
            if (exactAllowed(Build.VERSION.SDK_INT, canExact)) {
                am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
            } else {
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
            }
        }.isSuccess
    }

    internal const val JOB = "reviewed_reminder"
}

/** Refresh when possible and ask the local store which round is still due, even offline. */
class ReminderAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val app = context.applicationContext
        val raw = intent?.getStringExtra(ReminderAlarms.JOB)
        val job = ScheduledReminder.decode(raw)
        if (job == null || raw == null) {
            NotificationHelper.replanNow(app)
            return
        }
        val pending = goAsync()
        CoroutineScope(Dispatchers.IO).launch {
            try {
                // The durable job also survives process death after the alarm fired.
                // A worker retries a locked copy or a race with a running installation.
                val finished = runCatching {
                    ReminderCoordinator.tryRing { ReminderDelivery.ring(app, job) }
                }.getOrDefault(false)
                if (!finished) runCatching { NotificationHelper.replanNow(app) }
            } finally {
                pending.finish()
            }
        }
    }
}

/** After a restart: planned reminders are set again, and the plan is read afresh. */
class ReminderBootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        if (intent?.action != Intent.ACTION_BOOT_COMPLETED && intent?.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        val pending = goAsync()
        val app = context.applicationContext
        CoroutineScope(Dispatchers.IO).launch {
            try {
                ReminderCoordinator.tryRing {
                    if (NotificationHelper.canShowTask(app)) ReminderAlarms.rearm(app)
                    true
                }
            } finally {
                runCatching { NotificationHelper.replanNow(app) }
                pending.finish()
            }
        }
    }
}
