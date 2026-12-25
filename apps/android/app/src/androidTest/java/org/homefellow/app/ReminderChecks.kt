package org.homefellow.app

import android.Manifest
import android.os.Build
import android.os.ParcelFileDescriptor
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeout
import org.homefellow.app.core.Core
import org.homefellow.app.notify.NotificationHelper
import org.homefellow.app.notify.ReminderAccess
import org.homefellow.app.notify.ReminderAlarms
import org.homefellow.app.notify.ReminderCoordinator
import org.homefellow.app.notify.ReminderDelivery
import org.homefellow.app.notify.ScheduledReminder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue

/** Uses only the private emulator installed by the harness. The household under test has its own keys. */
internal suspend fun checkInstalledReminder(
    session: Core,
    job: ScheduledReminder,
    replacement: ScheduledReminder,
    record: suspend () -> Unit,
) = ReminderCoordinator.run {
    check(InstrumentationRegistry.getArguments().getString("disposable") == "true")
    val runner = InstrumentationRegistry.getInstrumentation()
    val app = runner.targetContext
    val access = requireNotNull(ReminderAccess.read(app, session, job.owner))
    val automation = runner.uiAutomation
    try {
        NotificationHelper.ensureChannel(app)
        if (Build.VERSION.SDK_INT >= 33 && !NotificationHelper.hasNotificationPermission(app)) {
            assertTrue(ReminderAlarms.schedule(app, job))
            assertFalse(ReminderDelivery.ring(app, job, job.firesAt, open = { error("Permission denied") }))
            assertFalse(ReminderAlarms.current(app, job))
            automation.grantRuntimePermission(app.packageName, Manifest.permission.POST_NOTIFICATIONS)
        }
        assertTrue(NotificationHelper.canShowTask(app))
        assertTrue(ReminderAlarms.schedule(app, job))
        assertTrue(ReminderAlarms.schedule(app, replacement))
        assertFalse(ReminderAlarms.complete(app, job))
        assertTrue(ReminderAlarms.current(app, replacement))
        ReminderAlarms.rearm(app)
        // Inspect the emulator's alarm service without copying the diagnostic into test logs.
        val alarm = automation.executeShellCommand("dumpsys alarm")
        val armed = ParcelFileDescriptor.AutoCloseInputStream(alarm).bufferedReader().use { reader ->
            reader.readText().contains("org.homefellow.app.notify.REMINDER_ALARM")
        }
        assertTrue("AlarmManager has no Homefellow alarm", armed)
        record()
        assertTrue(ReminderAlarms.schedule(app, job))
        val locked = runCatching {
            ReminderDelivery.ring(app, job, job.firesAt, open = { throw java.io.IOException("Locked") })
        }
        assertTrue(locked.exceptionOrNull() is java.io.IOException)
        assertTrue(ReminderAlarms.current(app, job))
        assertTrue(NotificationHelper.postedTasks(app).isEmpty())
        // Read the persisted job again, as a restarted worker does before fetching the next plan.
        val prefs = NotificationHelper.loadPreferences(app)
        assertTrue(ReminderDelivery.recover(app, access, prefs, job.firesAt).isEmpty())
        withTimeout(5000) { while (job !in NotificationHelper.postedTasks(app)) delay(50) }
        assertFalse(ReminderAlarms.current(app, job))
        assertTrue(ReminderDelivery.ring(app, job, job.firesAt, open = { error("Duplicate") }))
        assertEquals(listOf(job), NotificationHelper.postedTasks(app))
    } finally {
        ReminderAlarms.cancel(app, job.plan)
        NotificationHelper.reconcileAccess(app, null)
    }
}
