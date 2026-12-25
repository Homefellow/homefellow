package org.homefellow.app.today

import org.homefellow.app.core.unreadable
import java.time.LocalDate
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.SavedRow
import org.json.JSONObject

/** The entry restores the full change, including any appointment detached by a tick. */
internal data class TodoCompletion(val tick: String, val entry: String?, val next: DueTodo?)

/** A scheduled task must still be due in the same round and household zone. */
internal data class ReminderReview(val revision: String, val due: LocalDate, val timeZone: String) {
    fun fields() = mapOf("revision" to revision, "due" to due.toString(), "time_zone" to timeZone)
}

internal fun completeTodo(todo: String, on: LocalDate, doneBy: String? = null) =
    TodayRequests.tick(todo, on, doneBy?.takeIf { it.isNotBlank() }, null)

internal fun skipRound(todo: String, on: LocalDate) =
    TodayRequests.skip(todo, on, null)

internal fun decodeCompletion(reply: JSONObject, todo: String, skip: Boolean): TodoCompletion {
    val row = SavedRow.decode(reply)
    val next = reply.optJSONObject("next")
    if ((!skip && reply.opt("tick") != row.id) || !reply.has("next") ||
        (!reply.isNull("next") && (next?.opt("id") != todo || next.opt("title") !is String))) {
        throw CoreRefusal(RefusalCode.Unreadable.wire, "Malformed completion reply", null)
    }
    return TodoCompletion(row.id, row.entry, next?.let(TodayJson::parseDueTodo))
}

internal fun notNeeded(todo: String) = CoreSave(CoreOperation.NotNeeded, mapOf("todo" to todo), { reply ->
    SavedRow.decode(reply).also { if (it.id != todo) unreadable("todo") }
})
