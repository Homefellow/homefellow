package org.homefellow.app.home

/** Units belong to the field, so a precise size keeps the family's decimal separator. */
internal enum class EnergyField(val id: String, val label: String, val choices: List<Pair<String, String>> = emptyList()) {
    Panels("panel_count", "Number of panels", listOf("12", "16", "20", "24", "32").map { it to it }),
    Power("system_size", "System size (kW)", listOf("4", "6", "8", "10").map { it to "$it kW" }),
    Storage("storage_capacity", "Capacity (kWh)", listOf("5", "10", "13.5", "15").map { it to "$it kWh" }),
    Inverter(
        "inverter_type", "Inverter type",
        listOf("string" to "String", "microinverter" to "Microinverter", "hybrid" to "Hybrid", "other" to "Other"),
    ),
    App("monitoring_app", "Monitoring app");

    val action: String get() = when (this) {
        Panels -> "Add panel count"
        Power -> "Add system size (kW)"
        Storage -> "Add capacity (kWh)"
        Inverter -> "Choose inverter type"
        App -> "Add monitoring app"
    }

    companion object {
        fun fieldsFor(kind: String): List<EnergyField> = when (kind) {
            "solar_panels" -> listOf(Panels, Power, App)
            "inverter" -> listOf(Inverter, App)
            "home_battery" -> listOf(Storage, App)
            else -> emptyList()
        }

        fun fromId(id: String?) = entries.firstOrNull { it.id == id }

        fun invalidCount(raw: String) = raw.isNotBlank() && (detailNumber(raw) ?: 0L) <= 0

        /** A blank is unknown. An invalid count must be corrected or cleared before saving. */
        fun detailsFor(kind: String, answers: Map<EnergyField, String>): Map<String, Any>? {
            val details = mutableMapOf<String, Any>()
            for (field in fieldsFor(kind)) {
                val text = answers[field]?.trim()?.takeIf { it.isNotEmpty() } ?: continue
                details[field.id] = when (field) {
                    Panels -> detailNumber(text)?.takeIf { it > 0 } ?: return null
                    Inverter -> text.takeIf { id -> field.choices.any { it.first == id } } ?: return null
                    else -> text
                }
            }
            return details
        }
    }
}
