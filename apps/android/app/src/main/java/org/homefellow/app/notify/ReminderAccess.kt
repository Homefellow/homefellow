package org.homefellow.app.notify

import org.homefellow.app.core.read
import android.content.Context
import android.content.Intent
import org.homefellow.app.DeviceAccess
import org.homefellow.app.core.Core

/** An OS alarm can outlive this process, its household and its owner. */
internal val DeviceAccess.reminderOwner: String?
    get() = revision?.takeIf {
        personal && it.isNotBlank() &&
            !personId.isNullOrBlank() && !householdId.isNullOrBlank() && !deviceId.isNullOrBlank()
    }

internal const val REMINDER_OWNER = "access_revision"

/** The category keeps Android from updating another membership's PendingIntent in place. */
internal fun Intent.forOwner(owner: String) {
    putExtra(REMINDER_OWNER, owner)
    addCategory("org.homefellow.app.reminder.$owner")
}

internal class ReminderAccess private constructor(val core: Core, val device: DeviceAccess, val owner: String) {
    companion object {
        suspend fun current(context: Context, session: Core, expected: String? = null): ReminderAccess? {
            return backgroundStep { read(context, session, expected) }
        }

        /** A temporary read error must not be mistaken for removal. */
        suspend fun read(context: Context, session: Core, expected: String? = null): ReminderAccess? {
            val device = session.read(DeviceAccess.reading)
            val owner = device.reminderOwner
            NotificationHelper.reconcileAccess(context, owner)
            if (owner == null || (expected != null && owner != expected)) return null
            return ReminderAccess(session.at(owner), device, owner)
        }
    }
}
