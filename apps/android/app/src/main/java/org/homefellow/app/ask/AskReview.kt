package org.homefellow.app.ask

import java.time.LocalDate
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.flagField
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

/** Core sends the editable fields for this card. Keep the reviewed values off the command. */
data class AskCardField(
    val key: String,
    val label: String,
    val kind: Kind,
    val initial: String,
) {
    enum class Kind(val wire: String) {
        Text("text"), Multiline("multiline"), Phone("phone"), Email("email"),
        Items("items"), Day("day"), EventTime("event_time"),
    }

    val prompt: String
        get() = when (kind) {
            Kind.Items -> "$label (comma-separated)"
            Kind.Day -> "$label (YYYY-MM-DD)"
            Kind.EventTime -> "$label (YYYY-MM-DD or YYYY-MM-DDTHH:MM)"
            else -> label
        }

    companion object {
        /** An older reply without a schema can still be confirmed or dismissed. */
        internal fun fromCard(card: JSONObject): List<AskCardField> {
            val inputs = card.optJSONArray("edit_fields") ?: return emptyList()
            val payload = card.optJSONObject("payload") ?: return emptyList()
            val seen = mutableSetOf<String>()
            return (0 until inputs.length()).map { index ->
                val input = inputs.optJSONObject(index) ?: return emptyList()
                val key = (input.opt("key") as? String)?.takeIf { it.isNotBlank() && seen.add(it) }
                    ?: return emptyList()
                val label = (input.opt("label") as? String)?.takeIf { it.isNotBlank() } ?: return emptyList()
                val kind = Kind.entries.firstOrNull { it.wire == input.opt("kind") } ?: return emptyList()
                val value = when {
                    key == "ends" && input.has("last_day") -> input.opt("last_day") as? String ?: return emptyList()
                    kind == Kind.Items -> {
                        val items = payload.optJSONArray(key) ?: return emptyList()
                        (0 until items.length()).map { items.opt(it) as? String ?: return emptyList() }.joinToString(", ")
                    }
                    payload.isNull(key) -> ""
                    else -> payload.opt(key) as? String ?: return emptyList()
                }
                AskCardField(key, label, kind, value)
            }
        }
    }
}

class AskCardEdit private constructor(internal val fields: Map<String, Any>) {
    companion object {
        fun from(inputs: List<AskCardField>, values: Map<AskCardField, String>): AskCardEdit? {
            if (inputs.isEmpty()) return null
            val changes = mutableMapOf<String, Any>()
            for (input in inputs) {
                val text = values[input]?.trim() ?: continue
                if (text == input.initial) continue
                if (text.isEmpty()) return null
                var key = input.key
                val value = when (input.kind) {
                    AskCardField.Kind.Items -> text.split(',', '\n').map(String::trim)
                        .filter(String::isNotEmpty).ifEmpty { return null }
                    AskCardField.Kind.Day, AskCardField.Kind.EventTime -> {
                        val date = text.replace(' ', 'T')
                        try {
                            if (input.kind == AskCardField.Kind.EventTime && date.length == 16) {
                                LocalDateTime.parse(date, DateTimeFormatter.ISO_LOCAL_DATE_TIME)
                            } else {
                                LocalDate.parse(date, DateTimeFormatter.ISO_LOCAL_DATE)
                                if (key == "ends") key = "last_day"
                            }
                        } catch (_: DateTimeParseException) {
                            return null
                        }
                        date
                    }
                    else -> text
                }
                changes[key] = value
            }
            return AskCardEdit(changes.toMap())
        }
    }
}

/** One action addresses one proposal on one message in one device's chat. */
internal data class AskReview(val chat: String, val message: String, val proposal: String) {
    private fun target() = mapOf("chat" to chat, "message" to message, "proposal" to proposal)

    private fun card(reply: JSONObject): AskProposal {
        if (!reply.flagField("ok")) unreadable("ok")
        return AskParser.parseProposal(reply.optJSONObject("proposal"))
            ?.takeIf { it.id == proposal } ?: unreadable("proposal")
    }

    fun confirm(today: String, edit: AskCardEdit? = null): CoreSave<AskProposal> {
        val fields = buildMap<String, Any> {
            putAll(target())
            put("today", today)
            if (edit != null) put("payload", edit.fields)
        }
        return CoreSave(CoreOperation.AskConfirmProposal, fields, { reply ->
            val card = card(reply)
            val status = card.status as? AskProposalStatus.Applied ?: unreadable("status")
            val done = reply.optJSONObject("done") ?: unreadable("done")
            done.textField("id")
            done.flagField("repeated")
            if (!done.has("entry")) unreadable("entry")
            val entry = if (done.isNull("entry")) "" else done.textField("entry")
            if (status.auto || status.entryId != entry) unreadable("entry_id")
            card
        })
    }

    fun dismiss() = CoreEffect(CoreOperation.AskDismissProposal, target()) { reply ->
        card(reply).takeIf { it.status == AskProposalStatus.Dismissed } ?: unreadable("status")
    }

    fun undo() = CoreSave(CoreOperation.AskUndoProposal, target(), { reply ->
        reply.textField("undoes")
        card(reply).takeIf { it.status == AskProposalStatus.Undone } ?: unreadable("status")
    })
}
