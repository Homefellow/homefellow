package org.homefellow.app

import android.content.Context
import androidx.work.WorkManager
import org.homefellow.app.notify.NotificationHelper
import org.homefellow.app.notify.ReminderAlarms
import org.homefellow.app.notify.SyncWorker

/** Called on the copy owner's IO dispatcher with new opens excluded. */
internal object LocalReset {
    fun pauseWork(context: Context) {
        SyncWorker.stopForReset(context)
        val work = WorkManager.getInstance(context)
        work.cancelUniqueWork(NotificationHelper.WORK_NAME).result.get()
        work.cancelUniqueWork(NotificationHelper.REPLAN_WORK_NAME).result.get()
        work.cancelAllWorkByTag(NotificationHelper.TODO_WORK_TAG).result.get()
        NotificationHelper.reconcileAccess(context, null)
        ReminderAlarms.cancelAll(context)
    }

    /** Only household preferences. Do not delete external copies or the family's photo library. */
    fun forgetPreferences(context: Context) {
        for (name in listOf(
            "homefellow_setup_prefs", "homefellow_calendars", "homefellow_auto_backup", "homefellow_backups",
            "homefellow_recovery_made", "homefellow_ask_prefs", "homefellow_home_questions", "homefellow.hub",
            "homefellow_notify_prefs", "homefellow_reminder_alarms", "homefellow_joined_devices",
            "homefellow_rewards_told", "homefellow_copy_state", "homefellow_home", "homefellow_screen",
            "homefellow_resting_photos", "homefellow_devices_prefs",
        )) {
            val prefs = context.getSharedPreferences(name, Context.MODE_PRIVATE)
            check(prefs.edit().clear().commit() && prefs.all.isEmpty())
        }
    }
}
