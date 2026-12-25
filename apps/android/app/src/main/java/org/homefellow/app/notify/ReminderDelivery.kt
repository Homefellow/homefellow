package org.homefellow.app.notify

import android.content.Context
import java.time.Instant
import java.time.LocalDate
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.Household
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.read
import org.homefellow.app.core.refusalCode
import org.homefellow.app.today.TodoSheet

/** Called under ReminderCoordinator. An exception keeps the reviewed job available for the next worker. */
internal object ReminderDelivery {
    suspend fun ring(
        app: Context,
        job: ScheduledReminder,
        now: Instant = Instant.now(),
        open: suspend () -> Core = { Household.core(app) },
        catchUp: suspend (Core) -> Unit = { RingCatchUp.run(it) },
    ): Boolean {
        if (!ReminderAlarms.current(app, job)) return true
        if (!NotificationHelper.canShowTask(app) || !job.matches(NotificationHelper.loadPreferences(app))) {
            ReminderAlarms.complete(app, job)
            return false
        }
        // A queued broadcast may already have the replacement alarm's extras.
        if (job.firesAt > now) return ReminderAlarms.schedule(app, job)
        val session = open()
        catchUp(session)
        val access = ReminderAccess.read(app, session, job.owner) ?: return false
        return deliver(app, access, job)
    }

    private suspend fun reviewed(access: ReminderAccess, job: ScheduledReminder, day: LocalDate): TodoSheet? {
        if (job.owner != access.owner) return null
        return try {
            access.core.read(job.sheet(day))
        } catch (e: CoreRefusal) {
            if (e.refusalCode != RefusalCode.RecordChanged) throw e
            null
        }
    }

    private suspend fun deliver(app: Context, access: ReminderAccess, job: ScheduledReminder): Boolean {
        val today = LocalDate.now(job.zone)
        val sheet = reviewed(access, job, today)
        if (sheet != null && !NotificationHelper.postTodoReminder(app, job, today, sheet.title, sheet.due?.repeats == true)) {
            return false
        }
        return ReminderAlarms.complete(app, job)
    }

    /** A fresh core plan omits elapsed times. Review those alarms first, even after a cold start. */
    suspend fun recover(app: Context, access: ReminderAccess, prefs: ReminderPreferences, now: Instant): Set<String> {
        val retry = mutableSetOf<String>()
        for (job in ReminderAlarms.stored(app).values.filterNotNull()) {
            if (job.firesAt > now || !job.matches(prefs) || job.owner != access.owner) continue
            if (backgroundStep { deliver(app, access, job) } != true) retry += job.plan
        }
        for (job in NotificationHelper.postedTasks(app)) {
            if (reviewed(access, job, LocalDate.now(job.zone)) == null) NotificationHelper.cancelPostedTask(app, job)
        }
        return retry
    }
}
