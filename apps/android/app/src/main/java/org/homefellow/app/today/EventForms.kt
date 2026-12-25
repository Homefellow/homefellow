package org.homefellow.app.today

import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedEntry
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

/** An appointment belongs to the round the editor opened. */
internal data class AppointmentBooking(val todo: String, val revision: String) {
    init { require(todo.isNotBlank() && revision.isNotBlank()) }

    fun fields() = mapOf("todo" to todo, "revision" to revision)
}

/** A personal or shared addition. When the zone is absent, use the household's. */
internal data class EventCreation(
    val title: String,
    val starts: String,
    val ends: String,
    val allDay: Boolean,
    val place: String? = null,
    val whom: List<String> = emptyList(),
    val timeZone: String? = null,
    val repeats: String? = null,
    val kind: String? = null,
    val note: String? = null,
    val booking: AppointmentBooking? = null,
    val code: String? = null,
) {
    fun fields() = buildMap<String, Any> {
        put("title", title.trim())
        put("starts", starts)
        put("ends", ends)
        put("all_day", allDay)
        place?.trim()?.takeIf { it.isNotEmpty() }?.let { put("place", it) }
        put("for", whom.distinct().sorted())
        timeZone?.let { put("time_zone", it) }
        repeats?.let { put("repeats", it) }
        kind?.let { put("kind", it) }
        note?.let { put("note", it) }
        booking?.let { put("booking", it.fields()) }
        code?.let { put("code", it) }
    }
}

internal data class EventAdded(
    val event: String,
    val entry: String,
    val write: CalendarWrite?,
    val repeated: Boolean,
) {
    companion object {
        fun decode(reply: JSONObject): EventAdded {
            val event = reply.textField("event")
            val receipt = SavedEntry.decode(reply)
            val entry = receipt.entry ?: unreadable("entry")
            if (!reply.has("write")) unreadable("write")
            val write = if (reply.isNull("write")) null else {
                val record = reply.optJSONObject("write") ?: unreadable("write")
                CalendarWrite.decode(record).also { if (it.event != event) unreadable("event") }
            }
            return EventAdded(event, entry, write, receipt.repeated)
        }
    }
}

internal class EventDelivery {
    private var pending: CoreSave<EventAdded>? = null

    fun request(draft: EventCreation): CoreSave<EventAdded> {
        val next = TodayRequests.addEvent(draft)
        pending?.let { if (it.fields == next.fields) return it }
        pending = next.takeIf { draft.code == null }
        return next
    }
}

/** The assignment and time included in this patch are compared with the opened sheet. */
internal object EventRequests {
    fun read(event: String, occurrence: String?) = CoreRead(
        CoreOperation.Event,
        buildMap {
            put("event", event)
            occurrence?.takeIf { it.isNotEmpty() }?.let { put("occurrence", it) }
        },
    ) { reply ->
        val view = TodayJson.parseEventView(reply) ?: unreadable("event")
        if (view.item.event != event || (view.item.repeats && !occurrence.isNullOrBlank() && view.item.occurrence != occurrence)) {
            unreadable("event")
        }
        view
    }

    private fun save(
        operation: CoreOperation,
        opening: EventView,
        code: String? = null,
        fields: MutableMap<String, Any?>.() -> Unit = {},
    ): CoreSave<SavedRow> {
        val id = opening.item.event
        val args = buildMap {
            put("event", id)
            put("revision", opening.editRevision)
            code?.let { put("code", it) }
            fields()
        }
        return CoreSave(operation, args, { reply ->
            SavedRow.decode(reply).also { if (it.id != id) unreadable("id") }
        })
    }

    fun note(opening: EventView, text: String?) = save(CoreOperation.SetEventNote, opening) {
        put("note", text?.trim()?.takeIf { it.isNotEmpty() })
    }

    fun whom(opening: EventView, ids: List<String>) = save(CoreOperation.SetEventWhom, opening) {
        put("for", ids.distinct().sorted())
    }

    fun remove(opening: EventView, code: String? = null) = save(CoreOperation.RemoveOwnEvent, opening, code)

    fun edit(
        opening: EventView,
        draft: EventCreation,
        repeatChosen: Boolean,
    ) = save(CoreOperation.ChangeOwnEvent, opening, draft.code) {
        val item = opening.item
        val title = draft.title.trim()
        val place = draft.place?.trim()?.takeIf { it.isNotEmpty() }
        val moved = draft.allDay != item.allDay || draft.starts != item.starts || draft.ends != item.ends
        val change = buildMap<String, Any?> {
            if (title != item.title) put("title", title)
            if (place != item.place) put("place", place)
            if (moved) {
                val keepsRule = opening.ownRepeat != null && draft.repeats == opening.ownRepeat
                require(!item.repeats || repeatChosen || keepsRule)
                put("time", buildMap<String, Any> {
                    put("starts", draft.starts)
                    put("ends", draft.ends)
                    put("all_day", draft.allDay)
                    draft.timeZone?.let { put("time_zone", it) }
                    draft.repeats?.let { put("repeats", it) }
                })
            } else if (repeatChosen) {
                val was = if (item.repeats) RepeatWords.choiceFor(item.repeatRule, item.startTime?.day) else EventRepeatChoice.Never
                if (was == null || draft.repeats != was.pattern) put("repeats", draft.repeats)
            }
        }
        put("change", change)
        val ids = draft.whom.distinct().sorted()
        if (ids != item.forWhom.map { it.entity }.sorted()) put("for", ids)
    }

    fun tie(sheet: TodoSheet, event: AgendaItem): CoreSave<SavedRow> {
        val round = AppointmentBooking(sheet.id, sheet.editRevision)
        val fields = round.fields() + mapOf("event" to event.event, "starts" to event.starts)
        return CoreSave(CoreOperation.TieAppointment, fields, { reply ->
            SavedRow.decode(reply).also { if (it.id != sheet.id) unreadable("id") }
        })
    }
}
