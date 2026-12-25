package org.homefellow.app.family

import java.time.Instant
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.countField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

/** Even before a first add, Groceries has a stable ID. A missing custom list
 * never falls through to a read or write of Groceries. */
internal object ListReads {
    val summaries = CoreRead(CoreOperation.Lists, emptyMap(), ListsJson::parseSummaries)

    fun list(id: String) = CoreRead(CoreOperation.List, mapOf("list" to id)) { reply ->
        val body = reply.optJSONObject("list") ?: unreadable("list")
        val view = ListsJson.parseListView(body)
        if (view.id != id || !view.made && !view.groceries) unreadable("list")
        view
    }
}

/** The board, Today and the full editor use the same item identities and attribution. */
internal object ListsJson {
    private data class Header(
        val id: String,
        val name: String,
        val icon: String?,
        val groceries: Boolean,
        val made: Boolean,
        val isPrivate: Boolean,
    )

    private fun header(row: JSONObject): Header {
        val groceries = row.flagField("groceries")
        // Groceries is always shared. Older rows may predate the privacy flag.
        val privateList = row.has("private") && row.flagField("private")
        return Header(
            row.textField("id"), row.textField("name"), row.optionalText("icon"),
            groceries, row.flagField("made"), !groceries && privateList,
        )
    }

    fun parseSummaries(reply: JSONObject): List<ListSummary> {
        val seen = mutableSetOf<String>()
        val lists = reply.rows("lists").map { row ->
            val h = header(row)
            if (!seen.add(h.id)) unreadable("id")
            val count = row.countField("to_get").takeIf { it <= Int.MAX_VALUE } ?: unreadable("to_get")
            ListSummary(
                h.id, h.name, h.icon, h.groceries, h.made, h.isPrivate, count.toInt(), row.words("added_by"),
            )
        }
        if (lists.count { it.groceries } > 1) unreadable("groceries")
        return lists.sortedByDescending { it.groceries }
    }

    fun parseListView(row: JSONObject): FamilyListView {
        val body = if (row.has("list")) row.optJSONObject("list") ?: unreadable("list") else row
        val h = header(body)
        val seen = mutableSetOf<String>()
        fun items(key: String, ticked: Boolean) = body.rows(key).map { item ->
            val id = item.textField("id")
            if (!seen.add(id)) unreadable("id")
            if (item.flagField("ticked") != ticked) unreadable("ticked")
            ListItem(id, item.textField("text"), ticked, adder(item))
        }
        return FamilyListView(
            h.id, h.name, h.icon, h.groceries, h.made, h.isPrivate,
            items("to_get", false), items("ticked", true),
            body.words(if (body.has("chips")) "chips" else "often", allowLabel = true),
            if (body.has("suggestions")) body.words("suggestions") else emptyList(),
        )
    }

    private fun adder(row: JSONObject): ListAdder? {
        if (row.isNull("added")) return null
        val a = row.optJSONObject("added") ?: unreadable("added")
        val at = a.textField("at")
        return ListAdder(
            a.optionalText("person"), a.optionalText("screen"),
            runCatching { Instant.parse(at) }.getOrNull() ?: unreadable("at"),
        )
    }

    private fun JSONObject.words(key: String, allowLabel: Boolean = false): List<String> {
        val values = optJSONArray(key) ?: unreadable(key)
        return List(values.length()) { i ->
            when (val value = values.opt(i)) {
                is String -> value.takeIf { it.isNotBlank() } ?: unreadable(key)
                is JSONObject -> if (allowLabel) value.textField("text") else unreadable(key)
                else -> unreadable(key)
            }
        }
    }
}
