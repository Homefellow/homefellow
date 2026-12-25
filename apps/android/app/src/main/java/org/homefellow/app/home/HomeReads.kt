package org.homefellow.app.home

import org.homefellow.app.core.rows
import java.time.Instant
import java.time.LocalDate
import java.time.format.DateTimeParseException
import org.homefellow.app.PersonSummary
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.flagField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

internal data class HomeColours(
    val words: Map<String, String>,
    val picked: Set<String>,
    val choices: List<String>,
)

internal data class SetBy(
    val how: String,
    val person: String?,
    val name: String?,
    val actor: String?,
    val on: LocalDate?,
    val at: Instant,
    val entry: String,
)

internal fun HomeEntitySummary.summary() = PersonSummary(
    id, name, if (entityType == HomeEntityType.Person) kind else entityType.wire,
    kindLabel, picture, colour, isGone, livesHere,
)

/** Rust filters the lists for this device. Never fill absent pages or faces from a previous reading. */
internal object HomeReads {
    fun find(query: String, limit: Int) = CoreRead(
        CoreOperation.Find, mapOf("query" to query, "limit" to limit), ::decodeHomeHits,
    )

    fun goneReasons(type: HomeEntityType) =
        CoreRead(CoreOperation.GoneReasons, mapOf("type" to type.wire), ::menu)

    fun choices(entry: String) =
        CoreRead(CoreOperation.DetailChoices, mapOf("entry" to entry), ::menu)

    private fun menu(reply: JSONObject): List<HomeChoice> {
        val seen = mutableSetOf<String>()
        return reply.rows("choices").map { row ->
            val id = row.textField("id")
            if (!seen.add(id)) unreadable("choices")
            HomeChoice(id, row.textField("label"))
        }
    }

    fun lists(colours: Map<String, String> = emptyMap()) = CoreRead(CoreOperation.HomeLists, emptyMap()) { reply ->
        val lists = reply.optJSONObject("lists") ?: unreadable("lists")
        for (group in listOf("people", "animals", "vehicles", "appliances", "providers", "gone")) {
            if (lists.optJSONArray(group) == null) unreadable(group)
        }
        HomeParser.parseHomeLists(reply, colours)
    }

    val colours = CoreRead(CoreOperation.Colours, emptyMap()) { reply ->
        val rows = reply.optJSONObject("colours") ?: unreadable("colours")
        val picked = mutableSetOf<String>()
        val words = rows.keys().asSequence().associateWith { id ->
            if (id.isBlank()) unreadable("id")
            when (val item = rows.opt(id)) {
                null -> unreadable("colour")
                is JSONObject -> {
                    if (item.flagField("picked")) picked.add(id)
                    item.textField("colour")
                }
                is String -> rows.textField(id) // Older replies gave just the colour word.
                else -> unreadable("colour")
            }
        }
        val choices = reply.optJSONArray("choices") ?: unreadable("choices")
        HomeColours(words, picked, List(choices.length()) {
            (choices.opt(it) as? String)?.takeIf(String::isNotBlank) ?: unreadable("choices")
        })
    }

    fun setBy(table: String, row: String, column: String) = CoreRead(
        CoreOperation.WhoSet, mapOf("table" to table, "row" to row, "column" to column),
    ) { reply ->
        if (!reply.has("set_by")) unreadable("set_by")
        if (reply.isNull("set_by")) return@CoreRead null
        val set = reply.optJSONObject("set_by") ?: unreadable("set_by")
        val by = if (set.isNull("by")) null else set.optJSONObject("by") ?: unreadable("by")
        try {
            SetBy(
                set.textField("how"), by?.textField("entity"), by?.optionalText("name"),
                set.optionalText("actor"), set.optionalText("on")?.let(LocalDate::parse),
                Instant.parse(set.textField("at")), set.textField("entry"),
            )
        } catch (_: DateTimeParseException) {
            unreadable("set_by")
        }
    }
}
