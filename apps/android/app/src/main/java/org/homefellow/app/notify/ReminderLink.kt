package org.homefellow.app.notify

import android.content.Intent
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.access

internal sealed interface ReminderDestination {
    data class Todo(val id: String) : ReminderDestination
    data class Chores(val goals: Boolean) : ReminderDestination
    data object Devices : ReminderDestination

    fun open(model: HomeModel) = when (this) {
        is Todo -> model.navigation.openTodoOnToday(id)
        is Chores -> model.navigation.openChoresScreen(goals)
        Devices -> model.navigation.openDevicesInSettings()
    }
}

internal data class ReminderLink(
    val owner: String,
    val destination: ReminderDestination,
    val reminder: ScheduledReminder? = null,
) {
    suspend fun open(model: HomeModel) {
        val state = model.state.value
        if (resolve(state) == null) return
        if (destination is ReminderDestination.Todo) {
            val job = reminder ?: return
            if (job.owner != owner || job.todo != destination.id || !NotificationHelper.canShowTask(model.getApplication())) return
            if (runCatching { model.read(job.sheet(state.today())) }.isFailure) return
        }
        resolve(model.state.value)?.open(model)
    }

    fun resolve(state: HomeState): ReminderDestination? {
        if (state.access.reminderOwner != owner || state.cannotChange) return null
        if (destination is ReminderDestination.Chores && !state.choresEnabled) return null
        return destination
    }

    companion object {
        fun from(intent: Intent): ReminderLink? {
            val owner = intent.getStringExtra(REMINDER_OWNER) ?: return null
            val todo = intent.getStringExtra("open_todo_id")
            val destination = when {
                intent.getBooleanExtra("open_chores", false) ->
                    ReminderDestination.Chores(intent.getBooleanExtra("scroll_to_goals", false))
                !todo.isNullOrBlank() -> ReminderDestination.Todo(todo)
                intent.getBooleanExtra("open_devices", false) -> ReminderDestination.Devices
                else -> return null
            }
            val job = if (destination is ReminderDestination.Todo) {
                ScheduledReminder.decode(intent.getStringExtra(ReminderAlarms.JOB)) ?: return null
            } else null
            return ReminderLink(owner, destination, job)
        }
    }
}
