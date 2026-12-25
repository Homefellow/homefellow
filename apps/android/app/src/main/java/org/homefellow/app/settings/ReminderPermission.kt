package org.homefellow.app.settings

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.ActivityCompat
import org.homefellow.app.notify.NotificationHelper
import androidx.core.content.ContextCompat
import org.homefellow.app.notify.ReminderPreferences
import org.homefellow.app.screen.findActivity

/**
 * How Homefellow's notifications stand on this device, for the line under Settings' Reminders (the
 * switch is Homefellow's own; the system is asked the first time a to-do gets a day, never from Settings).
 */
internal object ReminderPermission {
    /** Whether the system has been asked yet: the first to-do with a day asks (`today/RemindersAsk`). */
    private fun asked(context: Context): Boolean = org.homefellow.app.today.RemindersAsk.systemAsked(context)

    fun allowed(context: Context): SettingsWords.Allowed {
        val enabled = NotificationHelper.hasNotificationPermission(context)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            return if (enabled) SettingsWords.Allowed.Yes else SettingsWords.Allowed.No
        }
        val granted = ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        if (granted) return if (enabled) SettingsWords.Allowed.Yes else SettingsWords.Allowed.No
        val refusedOnce = context.findActivity()?.let {
            ActivityCompat.shouldShowRequestPermissionRationale(it, Manifest.permission.POST_NOTIFICATIONS)
        } == true
        return state(granted = false, refusedOnce = refusedOnce, asked = asked(context))
    }

    /** Without the permission: refused (once, or after being asked) is off; never asked yet is "asks first". */
    fun state(granted: Boolean, refusedOnce: Boolean, asked: Boolean): SettingsWords.Allowed = when {
        granted -> SettingsWords.Allowed.Yes
        refusedOnce || asked -> SettingsWords.Allowed.No
        else -> SettingsWords.Allowed.NotAsked
    }

    /** The Reminders switch: to-do reminders and reward-reached notices together. */
    fun switched(prefs: ReminderPreferences, on: Boolean): ReminderPreferences =
        prefs.copy(dailySummaryEnabled = on, choreRewardsEnabled = on)
}
