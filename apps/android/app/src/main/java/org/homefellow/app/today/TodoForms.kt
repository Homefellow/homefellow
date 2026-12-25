package org.homefellow.app.today

import java.time.LocalDate
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

internal data class NewTodo(
    val title: String,
    val who: String? = null,
    val note: String? = null,
    val about: List<String> = emptyList(),
    val timing: TodoTiming = TodoTiming.None,
    val showsBefore: TodoLength? = null,
    val lastDone: LocalDate? = null,
    val isPrivate: Boolean = false,
) {
    val trimmedNote get() = note?.trim()?.takeIf { it.isNotEmpty() }

    fun fields() = buildMap<String, Any> {
        put("title", title.trim())
        who?.takeIf { it.isNotBlank() }?.let { put("who", it) }
        trimmedNote?.let { put("note", it) }
        put("about", about.distinct().sorted())
        put("timing", timing.toCoreMap())
        showsBefore?.let { put("shows_before", it.toCoreText()) }
        lastDone?.let { put("last_done", it.toString()) }
        put("private", isPrivate)
    }
}

internal fun decodeAddedTodo(reply: JSONObject): SavedRow = SavedRow.decode(reply).also {
    if (it.id != reply.textField("todo")) unreadable("todo")
}

/** Only the editor can build a patch. Omitting a key keeps that field.
 * Null clears a person, note or lead time. Empty about and "none" clear relationships and timing. */
internal class TodoChange private constructor(private val values: Map<String, Any?>) {
    fun fields() = values

    companion object {
        private fun edit(sheet: TodoSheet, fields: MutableMap<String, Any?>.() -> Unit) = TodoChange(
            buildMap {
                put("revision", sheet.editRevision)
                fields()
            },
        )

        fun correctCompletion(sheet: TodoSheet, person: String?) = edit(sheet) { put("done_by", person) }
        fun assign(sheet: TodoSheet, who: String?) = edit(sheet) { put("who", who) }
        fun visibility(sheet: TodoSheet, hidden: Boolean) = edit(sheet) { put("private", hidden) }
        fun about(sheet: TodoSheet, ids: List<String>) = edit(sheet) { put("about", ids.distinct().sorted()) }

        fun form(sheet: TodoSheet, draft: NewTodo, keepDone: Boolean) = edit(sheet) {
            val title = draft.title.trim()
            if (title != sheet.title) put("title", title)
            if (draft.who != sheet.who) put("who", draft.who)
            if (draft.trimmedNote != sheet.note) put("note", draft.trimmedNote)
            if (draft.showsBefore != sheet.showsBefore) put("shows_before", draft.showsBefore?.toCoreText())
            if (draft.about.toSet() != sheet.about.toSet()) put("about", draft.about.distinct().sorted())
            if (draft.isPrivate != sheet.isPrivate) put("private", draft.isPrivate)
            if (draft.timing != sheet.timing) {
                put("timing", draft.timing.toCoreMap())
                if (keepDone) put("keep_done", true)
                draft.lastDone?.let { put("last_done", it.toString()) }
            }
        }
    }
}

/** Reuse one token for a retry of a single sheet, never across editors. */
internal class TodoDelivery {
    private var pending: CoreSave<SavedRow>? = null

    fun request(draft: NewTodo, sheet: TodoSheet? = null, keepDone: Boolean = false): CoreSave<SavedRow> {
        val next = if (sheet == null) TodayRequests.addTodo(draft)
        else TodayRequests.changeTodo(sheet.id, TodoChange.form(sheet, draft, keepDone))
        pending?.let { if (it.operation == next.operation && it.fields == next.fields) return it }
        pending = next
        return next
    }
}

internal object TodoReads {
    fun sheet(todo: String, day: LocalDate, reminder: ReminderReview? = null) = CoreRead(
        CoreOperation.Todo, buildMap {
            put("todo", todo)
            put("today", day.toString())
            if (reminder != null) put("reminder", reminder.fields())
        },
    ) { reply ->
        val sheet = TodayJson.parseTodoSheet(reply) ?: unreadable("todo")
        if (sheet.id != todo || (sheet.due != null && sheet.due.id != todo)) unreadable("todo")
        if (reminder != null && (sheet.editRevision != reminder.revision || sheet.due?.due != reminder.due)) {
            unreadable("reminder")
        }
        sheet
    }

    fun due(day: LocalDate) = CoreRead(CoreOperation.Due, mapOf("today" to day.toString()), TodayJson::parseDueTodos)

    fun today(day: LocalDate, everyone: Boolean) = CoreRead(
        CoreOperation.Today, mapOf("today" to day.toString(), "everyone" to everyone), TodayJson::parseDueTodos,
    )

    fun forEvent(event: String, occurrence: String?, day: LocalDate) = CoreRead(
        CoreOperation.EventTodos,
        buildMap {
            put("event", event)
            put("today", day.toString())
            if (!occurrence.isNullOrBlank()) put("occurrence", occurrence)
        },
        TodayJson::parseDueTodos,
    )
}
