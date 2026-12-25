package org.homefellow.app.today

import android.content.Context
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.homefellow.app.HomeModel
import org.homefellow.app.access
import org.homefellow.app.core.Household
import org.homefellow.app.core.ShownAs
import org.homefellow.app.settings.DeviceRequests

internal data class SharedCalendar(val calendar: String, val sender: String)

/** Setup, Today and Settings use the same permission, recovery and provider handoff. */
internal object CalendarConnections {
    private val changes = Mutex()

    private fun checkAccess(model: HomeModel, generation: Long) {
        val state = model.state.value
        if (state.accessGeneration != generation || !state.access.personal) {
            throw CancellationException("Calendar access changed")
        }
    }

    suspend fun share(
        context: Context,
        model: HomeModel,
        key: String,
        shown: ShownAs,
        confirmedNew: Boolean = false,
    ) = change(context, model, key, confirmedNew) {
        model.save(CalendarRequests.share(key, shown))
        shown
    }

    suspend fun takeOver(
        context: Context,
        model: HomeModel,
        calendar: String,
        key: String,
        restoreFrom: String? = null,
    ) = change(context, model, key, false) {
        model.save(CalendarRequests.takeOver(calendar, key, restoreFrom))
        // The core may have retained a stricter choice on either copy.
        model.read(CalendarRequests.sharing(key))
    }

    private suspend fun change(
        context: Context,
        model: HomeModel,
        key: String,
        confirmedNew: Boolean,
        save: suspend () -> ShownAs,
    ) {
        val generation = model.state.value.accessGeneration
        changes.withLock {
            checkAccess(model, generation)
            // Pause immediately. A refused or lost reply must not permit a broader reading.
            DeviceCalendarPrefs.setSwitchedOn(context, key, false)
            val effective = save()
            checkAccess(model, generation)
            if (effective == ShownAs.Off) return
            DeviceCalendarPrefs.enable(context, key, effective)
            AndroidCalendarProvider.readSingleCalendar(context, model, key, confirmedNew)
            checkAccess(model, generation)
        }
    }

    suspend fun link(context: Context, model: HomeModel, calendar: String, key: String) {
        val generation = model.state.value.accessGeneration
        changes.withLock {
            checkAccess(model, generation)
            model.perform(CalendarRequests.link(calendar, key))
            checkAccess(model, generation)
            DeviceCalendarPrefs.setSwitchedOn(context, key, false)
            DeviceCalendarPrefs.setAlreadyHereKeys(context, DeviceCalendarPrefs.alreadyHereKeys(context) + key)
            Household.changed()
        }
    }

    data class Choices(val mine: List<CalendarInfo>, val shared: Map<String, SharedCalendar>)

    suspend fun choices(
        context: Context,
        model: HomeModel,
        local: List<DeviceCalendar>,
        recovering: Boolean,
    ): Choices {
        val generation = model.state.value.accessGeneration
        checkAccess(model, generation)
        val matches = model.read(CalendarRequests.matches(local))
        if (recovering) {
            val on = DeviceCalendarPrefs.switchedOnKeys(context)
            for (match in matches) {
                val sender = match.restoreFrom ?: continue
                if (match.key in on) continue
                checkAccess(model, generation)
                takeOver(context, model, match.calendar, match.key, sender)
            }
        }
        val calendars = model.read(CalendarRequests.calendars)
        val devices = model.read(DeviceRequests.devices)
        checkAccess(model, generation)
        val on = DeviceCalendarPrefs.switchedOnKeys(context)
        val keys = local.mapTo(mutableSetOf()) { it.key }
        val shared = buildMap {
            for (info in calendars) {
                if (info.sentHere) continue
                val key = info.key ?: matches.firstOrNull { it.calendar == info.id }?.key ?: continue
                if (key !in keys || key in on) continue
                val from = devices.firstOrNull { it.device == info.sentBy }?.reportedName ?: "another phone"
                put(key, SharedCalendar(info.id, from))
            }
        }
        return Choices(calendars.filter { it.sentHere }, shared)
    }
}
