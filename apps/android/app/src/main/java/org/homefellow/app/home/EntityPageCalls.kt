package org.homefellow.app.home

import org.homefellow.app.core.textField
import org.homefellow.app.core.countField
import java.time.LocalDate
import java.time.format.DateTimeParseException
import org.homefellow.app.core.ClientLimits
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.read
import org.json.JSONArray
import org.json.JSONObject

internal suspend fun Core.entityPage(entity: String, today: LocalDate): HomeEntityPageData =
    read(HomeRequests.entityPage(entity, today))

/** A live entity page must identify its owner and include the requested sections.
 * Keep the lenient parser for partial legacy values and unknown added members.
 * In particular, never treat an unknown type as a person in the editor. */
internal fun decodeEntityPage(reply: JSONObject, requested: String, today: LocalDate): HomeEntityPageData {
    fun invalid(): Nothing = throw CoreRefusal(RefusalCode.Unreadable.wire, "Malformed Household page", null)
    if (reply.opt("ok") != true) invalid()
    val page = reply.optJSONObject("page") ?: invalid()
    val id = page.opt("id") as? String ?: invalid()
    if (id.isBlank() || id != requested || page.opt("name") !is String) invalid()
    if (HomeEntityType.entries.none { it.wire == page.opt("entity_type") }) invalid()
    for (key in listOf("columns", "typed", "typed_unfilled", "free", "other_names", "providers", "looks_after", "notes", "todos", "events")) {
        val section = page.opt(key) as? JSONArray ?: invalid()
        if ((0 until section.length()).any { section.optJSONObject(it) == null }) invalid()
    }
    for (key in listOf("columns", "typed", "typed_unfilled")) {
        val details = page.getJSONArray(key)
        for (index in 0 until details.length()) {
            val detail = details.getJSONObject(index)
            if ((detail.opt("id") as? String).isNullOrBlank() || detail.opt("label") !is String) invalid()
            val kind = detail.opt("value_kind") as? String ?: invalid()
            when (val raw = detail.opt("value")) {
                null -> invalid()
                JSONObject.NULL -> Unit
                is Boolean -> if (kind != "yes_no") invalid()
                is Int, is Long -> if (kind != "number" ||
                    (raw as Number).toLong() !in -ClientLimits.MAX_SAFE_INTEGER..ClientLimits.MAX_SAFE_INTEGER
                ) invalid()
                is String -> if (kind == "yes_no" || kind == "number") invalid()
                else -> invalid()
            }
        }
    }
    val result = HomeParser.parseEntityPage(reply) ?: invalid()
    if (!page.has("next_birthday")) return result
    if (result.entityType != HomeEntityType.Person) invalid()
    val next = page.optJSONObject("next_birthday") ?: invalid()
    val day = try {
        LocalDate.parse(next.textField("day"))
    } catch (_: DateTimeParseException) {
        invalid()
    }
    if (day < today || day.year !in 0..9999 || !next.has("turns")) invalid()
    val turns = if (next.isNull("turns")) null else {
        next.countField("turns").takeIf { it in 1..9999L }?.toInt() ?: invalid()
    }
    return result.copy(nextBirthday = NextBirthday(next.textField("event"), day, turns))
}
