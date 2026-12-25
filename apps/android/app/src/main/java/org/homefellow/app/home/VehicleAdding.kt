package org.homefellow.app.home

import org.homefellow.app.core.VehicleModelSpec

/** The steps of adding a car or bike. */
internal enum class VehicleStep { Kind, Make, AllMakes, Model, Year, Review }

/** Adding a car or bike's words (iOS `AddVehiclePages`, `AddDraft`). Checked in HomeWordsTest.kt. */
internal object VehicleAdding {
    fun typedYear(text: String): Int? = text.toIntOrNull()?.takeIf { text.length == 4 && it in 1000..9999 }

    fun offersSaveNow(step: VehicleStep, editingChoice: Boolean): Boolean =
        !editingChoice && step != VehicleStep.Kind && step != VehicleStep.Review

    fun firstStep(kind: String?, make: String?, model: String?): VehicleStep = when {
        kind == null -> VehicleStep.Kind
        !asksMake(kind) || (kind == "bicycle" && make != null) -> VehicleStep.Review
        model != null -> VehicleStep.Year
        make != null -> VehicleStep.Model
        else -> VehicleStep.Make
    }

    val KINDS = HomeWords.kindTaps(HomeEntityType.Vehicle)

    /** A boat, a trailer or something else is enough: no make is asked. */
    fun asksMake(kind: String): Boolean = kind in setOf("car", "motorcycle", "bicycle")

    /** "The Pilot", "The Honda", "The car". */
    fun defaultName(kind: String, make: String?, model: String?): String = when {
        !model.isNullOrBlank() && kind != "motorcycle" -> "The ${model.trim()}"
        !make.isNullOrBlank() -> "The ${make.trim()}"
        else -> "The " + (KINDS.firstOrNull { it.first == kind }?.second?.lowercase()?.takeIf { kind != "other" } ?: "vehicle")
    }

    /** A model's line: "SUV", "Hatchback, until 2020". */
    fun modelLine(body: String, years: List<IntRange>, thisYear: Int): String {
        val label = VehicleBodyStyle.fromPicture("body-$body")?.label ?: body.replaceFirstChar { it.uppercase() }
        val last = years.maxOfOrNull { it.last } ?: return label
        return if (last < thisYear - 1) "$label, until $last" else label
    }

    /** Keep the saved choice and favor the saved year, then long-running recent lines, without excluding others. */
    fun prioritizedModels(models: List<VehicleModelSpec>, current: String?, thisYear: Int, year: Int?): List<VehicleModelSpec> {
        if (models.size <= 10 && year == null) return models
        fun recent(m: VehicleModelSpec) = m.years.any { it.last >= thisYear - 1 }
        return models.sortedWith(compareBy(
            { it.name != current },
            { m -> year != null && m.years.none { year in it } },
            { !recent(it) },
            { m -> if (recent(m)) m.years.minOf { it.first } else 0 },
            { it.name },
        ))
    }

    /** Every car make under its letter, matching the search. */
    fun allMakes(makes: List<String>, query: String): List<Pair<String, List<String>>> {
        val q = query.trim()
        return makes.filter { q.isEmpty() || it.contains(q, ignoreCase = true) }.sortedBy { it.lowercase() }
            .groupBy { it.first().uppercaseChar().toString() }.toList()
    }

    /** What Search more sends, said before it's asked. */
    fun searchMoreLine(make: String): String =
        "This asks a public list of models online (NHTSA, the US road safety agency). It sends the make, “$make”, and nothing else."

    /** "From the VIN: 2019 Honda." */
    fun fromVin(v: DecodedVin): String? = listOfNotNull(v.year?.toString(), v.make).joinToString(" ").takeIf { it.isNotEmpty() }?.let { "From the VIN: $it." }
}

/** Bind a reply to the choices the person was reviewing, including an offline year or a typed make. */
internal data class VehicleQuestion(
    val kind: String,
    val make: String,
    val model: String,
    val year: Int?,
    val vin: String,
) {
    fun suggestion(current: VehicleQuestion?, reply: NhtsaVinResult?): NhtsaVinResult? {
        if (this != current || reply?.model == null || model.isNotBlank()) return null
        return reply.copy(make = make.ifBlank { reply.make }, year = year ?: reply.year)
    }
}

internal sealed interface MoreModels {
    data object Idle : MoreModels
    data object Asking : MoreModels
    data object Looking : MoreModels
    data object Failed : MoreModels
    data class Found(val names: List<String>) : MoreModels

    companion object {
        fun from(names: List<String>?, listed: List<VehicleModelSpec>): MoreModels {
            if (names == null) return Failed
            val alreadyListed = listed.mapTo(mutableSetOf()) { it.name.lowercase() }
            return Found(names.filterNot { it.lowercase() in alreadyListed })
        }
    }
}
