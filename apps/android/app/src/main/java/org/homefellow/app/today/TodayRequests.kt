// Generated from crates/commands/src/catalog.rs by scripts/contracts/clients.py --write.
package org.homefellow.app.today

import java.time.Instant
import java.time.LocalDate
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.HouseholdTime
import org.homefellow.app.core.SavedRow

internal object TodayRequests {
    fun addEvent(draft: EventCreation): CoreSave<EventAdded> =
        CoreSave(CoreOperation.AddEvent, draft.fields(), EventAdded.Companion::decode)

    fun addTodo(draft: NewTodo): CoreSave<SavedRow> =
        CoreSave(CoreOperation.AddTodo, draft.fields(), ::decodeAddedTodo)

    fun changeTodo(todo: String, change: TodoChange): CoreSave<SavedRow> =
        CoreSave(CoreOperation.ChangeTodo, buildMap {
            put("todo", todo)
            put("change", change.fields())
        }, SavedRow.Companion::decode)

    fun tick(todo: String, on: LocalDate, doneBy: String?, reminder: ReminderReview?): CoreSave<TodoCompletion> =
        CoreSave(CoreOperation.Tick, buildMap {
            put("todo", todo)
            put("on", on.toString())
            doneBy?.let { put("done_by", it) }
            reminder?.fields()?.let { put("reminder", it) }
        }, { decodeCompletion(it, todo, skip = false) })

    fun skip(todo: String, on: LocalDate, reminder: ReminderReview?): CoreSave<TodoCompletion> =
        CoreSave(CoreOperation.Skip, buildMap {
            put("todo", todo)
            put("on", on.toString())
            reminder?.fields()?.let { put("reminder", it) }
        }, { decodeCompletion(it, todo, skip = true) })

    fun removeTodo(todo: String, revision: String): CoreSave<SavedRow> =
        CoreSave(CoreOperation.RemoveTodo, buildMap {
            put("todo", todo)
            put("revision", revision)
        }, SavedRow.Companion::decode)

    fun agenda(from: Instant, to: Instant, includeCancelled: Boolean, includeGone: Boolean, forDisplay: Boolean): CoreRead<AgendaData> =
        CoreRead(CoreOperation.Agenda, buildMap {
            put("from", HouseholdTime.moment(from))
            put("to", HouseholdTime.moment(to))
            put("include_cancelled", includeCancelled)
            put("include_gone", includeGone)
            put("for_display", forDisplay)
        }, TodayJson::parseAgenda)
}
