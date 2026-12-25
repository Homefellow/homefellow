package org.homefellow.app.notify

import org.homefellow.app.HouseholdHeader
import org.homefellow.app.core.read
import org.homefellow.app.core.save
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import java.time.LocalDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.homefellow.app.core.Household

/**
 * Handles inline Android notification actions (`Done` and `Skip this time`) for planned to-do
 * reminders directly against the local Rust core (`tick` / `skip`).
 */
class ReminderActionReceiver : BroadcastReceiver() {

    override fun onReceive(context: Context, intent: Intent?) {
        if (intent == null) return
        val owner = intent.getStringExtra(REMINDER_OWNER) ?: return
        val action = intent.action ?: return
        if (action != ACTION_DONE && action != ACTION_SKIP) return
        val appContext = context.applicationContext
        val job = ScheduledReminder.decode(intent.getStringExtra(ReminderAlarms.JOB))
        if (job == null) {
            NotificationHelper.replanNow(appContext)
            return
        }

        val pending = goAsync()
        CoroutineScope(Dispatchers.IO).launch {
            try {
                val session = Household.core(appContext)
                val access = ReminderAccess.current(appContext, session, owner) ?: return@launch
                val core = access.core
                val today = LocalDate.now(core.read(HouseholdHeader.reading).timeZone)
                if (!job.canAct(access.owner, NotificationHelper.loadPreferences(appContext),
                        NotificationHelper.hasNotificationPermission(appContext))) return@launch
                core.save(job.action(today, skip = action == ACTION_SKIP))
                NotificationHelper.cancelPostedTask(appContext, job)
                Household.changed()
                runCatching { Household.sync(session) }
            } catch (_: Exception) {
                // Best effort; any refusal leaves the household store unchanged.
            } finally {
                runCatching { NotificationHelper.replanNow(appContext) }
                pending.finish()
            }
        }
    }

    companion object {
        const val ACTION_DONE = "org.homefellow.app.notify.ACTION_TODO_DONE"
        const val ACTION_SKIP = "org.homefellow.app.notify.ACTION_TODO_SKIP"
    }
}
