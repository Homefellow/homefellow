package org.homefellow.app.home

import org.json.JSONArray
import org.json.JSONObject

/** Projected IDs refer to the same visible Home read. Selection, text and review choices stay local. */
data class HomeAreaGuide(
    val areas: Map<String, Panel> = emptyMap(),
    val bookmarkAreas: Map<String, String> = emptyMap(),
    val filterUnits: Set<String> = emptySet(),
) {
    data class Panel(val visible: Boolean, val rows: List<String>, val suggestions: List<Prompt>)

    sealed interface Prompt {
        val kind: String
        data class Appliance(override val kind: String) : Prompt
        data class Vehicle(override val kind: String) : Prompt
        data class Coverage(override val kind: String) : Prompt
        data class Provider(override val kind: String, val subject: String?) : Prompt
    }

    companion object {
        private fun word(value: Any?): String? = (value as? String)?.takeIf { it.isNotBlank() }

        private fun ids(rows: JSONArray?): List<String> {
            if (rows == null) return emptyList()
            return (0 until rows.length()).mapNotNull { word(rows.opt(it)) }.distinct()
        }

        private fun prompt(item: JSONObject): Prompt? {
            val kind = word(item.opt("kind")) ?: return null
            return when (item.opt("action")) {
                "vehicle" -> Prompt.Vehicle(kind)
                "appliance" -> Prompt.Appliance(kind)
                "coverage" -> Prompt.Coverage(kind)
                "provider" -> {
                    val id = item.opt("subject") ?: return null
                    Prompt.Provider(kind, if (id == JSONObject.NULL) null else word(id) ?: return null)
                }
                else -> null
            }
        }

        private fun panel(data: JSONObject): Panel? {
            val shown = data.opt("visible") as? Boolean ?: return null
            val rows = data.optJSONArray("rows") ?: return null
            val items = data.optJSONArray("suggestions") ?: return null
            val prompts = (0 until items.length()).mapNotNull { items.optJSONObject(it)?.let(::prompt) }
            return Panel(shown, ids(rows), prompts)
        }

        fun from(data: JSONObject?): HomeAreaGuide {
            val groups = data?.optJSONObject("areas") ?: return HomeAreaGuide()
            val owners = data.optJSONObject("bookmark_areas") ?: return HomeAreaGuide()
            val areas = groups.keys().asSequence().mapNotNull { key ->
                groups.optJSONObject(key)?.let(::panel)?.let { key to it }
            }.toMap()
            val bookmarks = owners.keys().asSequence().mapNotNull { key ->
                word(owners.opt(key))?.takeIf { key in areas[it]?.rows.orEmpty() }?.let { key to it }
            }.toMap()
            return HomeAreaGuide(areas, bookmarks, ids(data.optJSONArray("filter_units")).toSet())
        }
    }
}
