package org.homefellow.app.home

/** Only changed answers go to the core, in one save for columns and typed details. */
internal object EditPlan {
    data class Plan(val fields: Map<String, Any?>, val setTyped: Map<String, Any>, val removeTyped: List<String>)

    fun changed(start: Map<String, Any?>, now: Map<String, Any?>, order: List<String>): List<Pair<String, Any?>> =
        order.mapNotNull { id ->
            val a = start[id]
            val b = now[id]
            if (a == b) null else id to b
        }

    fun plan(type: HomeEntityType, start: Map<String, Any?>, now: Map<String, Any?>, order: List<String>): Plan {
        val changed = changed(start, now, order)
        val fields = LinkedHashMap<String, Any?>()
        val set = LinkedHashMap<String, Any>()
        val remove = mutableListOf<String>()
        for ((id, v) in changed) {
            // The core replaces the estimate in the same save as Installed.
            if (id == "installed_between" && now["installed"] != null) continue
            if (HomeDetailRules.isColumn(id, type)) {
                fields[id] = v
            } else if (v == null) {
                remove += id
            } else {
                set[id] = v
            }
        }
        return Plan(fields, set, remove.distinct())
    }

    /** A new make's or model's drawing, as the picture only when the picture is a drawing or none (and it differs). */
    fun drawing(current: String?, newDrawing: VehicleBodyStyle?): String? {
        val d = newDrawing ?: return null
        if (current != null && VehicleBodyStyle.fromPicture(current) == null) return null
        return d.picture.takeIf { it != current }
    }
}

/** A thing's rough age, as adding asks it: the years it lies between. */
internal object RoughAge {
    fun ranges(thisYear: Int): List<Pair<String, String>> = listOf(
        "Under 5 years" to "${thisYear - 5}/",
        "5 to 10 years" to "${thisYear - 10}/${thisYear - 5}",
        "More than 10" to "/${thisYear - 10}",
    )
}
