package org.homefellow.app.home

import android.content.Context
import java.time.LocalDate
import org.homefellow.app.core.AssetLists
import org.homefellow.app.core.BrandCatalog
import org.homefellow.app.core.VehicleCatalog

/** Action triggered when tapping a result in universal `+` AddSearch. */
sealed interface AddSearchAction : java.io.Serializable {
    data class OpenExisting(val entityId: String) : AddSearchAction
    data class Helper(val job: String?, val focus: String? = null, val company: String? = null) : AddSearchAction
    data class Vehicle(val kind: String?, val make: String? = null, val model: String? = null) : AddSearchAction
    data class Appliance(val kind: String?, val brand: String? = null, val name: String? = null) : AddSearchAction
    data class PetOf(val kind: String?) : AddSearchAction
    data object Pet : AddSearchAction
    data object Person : AddSearchAction
    data object AirFilter : AddSearchAction
}

/** One ranked result from universal `+` AddSearch. */
data class AddSearchResult(
    val title: String,
    val detail: String,
    val action: AddSearchAction,
    val isExisting: Boolean = false,
)

/**
 * Universal `+` search engine ported from `apps/ios/Screens/Home/Add/AddSearch.swift`:
 * surfaces existing household items first ("Already here, vet") to prevent duplicates, then ranks
 * helper kinds, vehicle kinds/makes/models, appliance kinds/brands, pets, and people using synonyms.
 */
object AddSearchEngine {
    private data class Entry(
        val result: AddSearchResult,
        val keys: List<String>,
        val isModel: Boolean = false,
    )

    /** The other words each kind of help is found by: one list with the iPhone (iOS `HelperKinds.otherWords`). */
    private val HELPER_SYNONYMS: Map<String, List<String>> = mapOf(
        "vet" to listOf("veterinarian", "animal"),
        "doctor" to listOf("gp", "physician", "clinic"),
        "dentist" to listOf("dental"),
        "school" to listOf("preschool", "kindergarten"),
        "childcare" to listOf("daycare", "nursery", "babysitter", "nanny", "sitter"),
        "plumber" to listOf("plumbing", "pipes", "drain"),
        "electrician" to listOf("electrical", "wiring"),
        "handyman" to listOf("odd jobs", "repairs", "handyperson"),
        "heating_and_cooling" to listOf("hvac", "heating", "cooling", "air conditioning", "furnace repair", "heat pump"),
        "mechanic" to listOf("garage", "auto", "car repair", "tires"),
        "cleaning" to listOf("cleaner", "housekeeper", "maid"),
        "landscaping" to listOf("lawn", "gardener", "yard", "garden", "snow"),
        "internet" to listOf("wifi", "broadband", "cable", "isp"),
        "electricity" to listOf("power", "electric"),
        "insurer" to listOf("insurance", "policy"),
        "phone" to listOf("mobile", "cell"),
        "groomer" to listOf("grooming"),
        "gas" to emptyList(),
        "water" to emptyList(),
    )

    /** Each kind of help in the iPhone's words, in its tiles' order. */
    private val HELPER_LABELS: List<Pair<String, String>> = HelperKinds.GROUPS.flatMap { it.second }.map { it to HelperKinds.label(it) }

    private val VEHICLE_KINDS: List<Triple<String, String, List<String>>> = listOf(
        Triple("car", "A car", listOf("car", "auto", "vehicle", "suv", "truck", "minivan")),
        Triple("motorcycle", "A motorcycle", listOf("motorcycle", "motorbike", "bike", "scooter")),
        Triple("bicycle", "A bicycle", listOf("bicycle", "bike", "ebike", "e-bike", "cycle")),
        Triple("boat", "A boat", listOf("boat")),
        Triple("trailer", "A trailer", listOf("trailer")),
    )

    private val APPLIANCE_SYNONYMS: Map<String, List<String>> = mapOf(
        "fridge" to listOf("refrigerator", "water filter", "fridge filter", "refrigerator filter"),
        "air_conditioner" to listOf("ac", "hvac", "air con", "aircon", "cooling", "heat pump"),
        "furnace" to listOf("heater", "heating", "hvac"),
        "water_heater" to listOf("hot water", "tank"),
        "solar_panels" to listOf("solar", "pv", "photovoltaic", "solar array"),
        "inverter" to listOf("solar inverter", "microinverter", "micro inverter"),
        "home_battery" to listOf("battery backup", "powerwall", "energy storage"),
        "smoke_alarm" to listOf("smoke detector", "detector", "alarm", "co alarm", "carbon monoxide"),
        "washer" to listOf("washing machine", "laundry"),
        "dryer" to listOf("tumble dryer", "laundry"),
        "oven" to listOf("stove", "range", "cooker"),
        "dishwasher" to listOf("dish"),
    )

    /** The pet's kind a search names ("dog", "kitten", "rabb"), when it names exactly one. */
    private val PET_KEY_KINDS = mapOf("dog" to "dog", "puppy" to "dog", "cat" to "cat", "kitten" to "cat", "bird" to "bird", "fish" to "fish", "rabbit" to "rabbit")

    fun petKind(query: String): String? {
        val q = query.trim().lowercase()
        if (q.isEmpty()) return null
        val kinds = PET_KEY_KINDS.filter { score(q, it.key) >= 2 }.values.toSet()
        return kinds.singleOrNull()
    }

    /** The kind of help the words found first, for "Or go straight to" a search or Contacts. */
    fun helperFound(results: List<AddSearchResult>): String? =
        results.firstNotNullOfOrNull { (it.action as? AddSearchAction.Helper)?.job?.takeIf { j -> j.isNotEmpty() } }

    private fun buildEntries(vehicles: VehicleCatalog, brands: BrandCatalog, providers: AssetLists.ProviderCatalog): List<Entry> {
        val out = ArrayList<Entry>(256)
        for ((job, choices) in providers.profiles) {
            for (focus in choices.filter { it != "other" }) {
                val label = HelperKinds.focusLabel(focus)
                val alias = when (focus) {
                    "health_insurance" -> "medical insurance"
                    "car_insurance" -> "auto insurance"
                    "home_insurance" -> "homeowners insurance"
                    "pediatrician" -> "pediatrics"
                    else -> null
                }
                out += Entry(AddSearchResult(label, HelperKinds.label(job), AddSearchAction.Helper(job, focus)), listOfNotNull(label.lowercase(), alias))
            }
        }
        for (name in providers.companies.values.flatten().distinct().sorted()) {
            out += Entry(AddSearchResult(name, "Insurance company", AddSearchAction.Helper("insurer", company = name)), listOf(name.lowercase()), isModel = true)
        }
        for ((id, label) in HELPER_LABELS) {
            out += Entry(
                result = AddSearchResult(label, "Someone who helps", AddSearchAction.Helper(id)),
                keys = listOf(label.lowercase(), id.replace('_', ' ')) + HELPER_SYNONYMS[id].orEmpty(),
            )
        }
        for ((id, title, keys) in VEHICLE_KINDS) {
            out += Entry(
                result = AddSearchResult(title, "A car or bike", AddSearchAction.Vehicle(kind = id)),
                keys = keys,
            )
        }
        out += Entry(AddSearchResult("Air filter", "Furnace or air conditioner", AddSearchAction.AirFilter),
            listOf("filter", "air filter", "filter size", "air filter size", "furnace filter", "hvac filter", "ac filter", "air conditioner filter"))
        for (name in listOf("Microwave", "Freezer", "Boiler")) {
            out += Entry(AddSearchResult(name, "Something at home", AddSearchAction.Appliance("other", name = name)),
                listOf(name.lowercase()))
        }
        for (spec in ApplianceKinds.systems + ApplianceKinds.appliances) {
            out += Entry(
                result = AddSearchResult(spec.label, "Something at home", AddSearchAction.Appliance(kind = spec.id)),
                keys = listOf(spec.label.lowercase()) + APPLIANCE_SYNONYMS[spec.id].orEmpty(),
            )
            for (b in brands.brandsFor(spec.id)) {
                out += Entry(
                    result = AddSearchResult(
                        title = "$b ${spec.label.lowercase()}",
                        detail = "Something at home",
                        action = AddSearchAction.Appliance(kind = spec.id, brand = b),
                    ),
                    keys = listOf(b.lowercase(), "$b ${spec.label}".lowercase()),
                    isModel = true,
                )
            }
        }
        for (make in vehicles.carMakes) {
            out += Entry(
                result = AddSearchResult(make.name, "A car", AddSearchAction.Vehicle(kind = "car", make = make.name)),
                keys = listOf(make.name.lowercase()),
            )
            for (mod in make.models) {
                out += Entry(
                    result = AddSearchResult(
                        title = "${make.name} ${mod.name}",
                        detail = "A car",
                        action = AddSearchAction.Vehicle(kind = "car", make = make.name, model = mod.name),
                    ),
                    keys = listOf(mod.name.lowercase(), "${make.name} ${mod.name}".lowercase()),
                    isModel = true,
                )
            }
        }
        val carMakeSet = vehicles.carMakes.map { it.name.lowercase() }.toSet()
        for (moto in vehicles.motorcycleMakes) {
            if (moto.lowercase() !in carMakeSet) {
                out += Entry(
                    result = AddSearchResult(moto, "A motorcycle", AddSearchAction.Vehicle(kind = "motorcycle", make = moto)),
                    keys = listOf(moto.lowercase()),
                )
            }
        }
        out += Entry(
            result = AddSearchResult("A pet", "Dog, cat or another animal", AddSearchAction.Pet),
            keys = listOf("pet", "dog", "cat", "bird", "fish", "rabbit", "puppy", "kitten"),
        )
        out += Entry(
            result = AddSearchResult("Someone", "Family, at home or not", AddSearchAction.Person),
            keys = listOf("someone", "person", "grandparent", "grandma", "grandpa", "baby"),
        )
        return out
    }

    internal fun score(query: String, key: String): Int {
        if (key == query) return 3
        if (key.startsWith(query)) return 2
        if (key.split(' ', '-').any { it.startsWith(query) }) return 1
        return 0
    }

    // Exact aliases only. Never strip an ending from a brand, model or family name.
    private val aliases = mapOf(
        "filters" to "filter", "air filters" to "air filter", "water filters" to "water filter",
        "hvac filters" to "hvac filter", "furnace filters" to "furnace filter",
        "washers" to "washer", "washing machines" to "washing machine", "dryers" to "dryer",
        "fridges" to "fridge", "refrigerators" to "refrigerator", "furnaces" to "furnace",
        "air conditioners" to "air conditioner", "cars" to "car", "vets" to "vet",
        "veterinarian" to "vet", "veterinarians" to "vet", "groomers" to "groomer", "grooming" to "groomer",
        "doctors" to "doctor", "physician" to "doctor", "dentists" to "dentist", "mechanics" to "mechanic",
        "car repair" to "mechanic", "policies" to "insurance", "policy" to "insurance"
    )

    fun search(
        query: String,
        existingHits: List<HomeSearchHit> = emptyList(),
        localEntities: List<HomeEntitySummary> = emptyList(),
        context: Context? = null,
        vehicles: VehicleCatalog = AssetLists.vehicles(context),
        brands: BrandCatalog = AssetLists.brands(context),
    ): List<AddSearchResult> {
        val text = query.trim().lowercase()
        if (text.isEmpty()) return emptyList()
        val q = aliases[text] ?: text

        // 1. What's already here (up to 3), as the core's search ranks it.
        val seenExisting = LinkedHashSet<String>()
        val existingResults = mutableListOf<AddSearchResult>()
        for (hit in existingHits) {
            if (hit.gone || !seenExisting.add(hit.id)) continue
            val word = HomeWords.kindTap(hit.entityType, hit.kind)?.takeIf { !HomeWords.isOther(it) }
            val entity = localEntities.firstOrNull { it.id == hit.id }
            val reason = HomeSearchWords.line(hit, entity?.let(HomeLines::line), entity?.location)
                ?.takeUnless { HomeSearchWords.sameWords(it, hit.kind.orEmpty()) }
            existingResults += AddSearchResult(
                title = hit.name,
                detail = reason ?: word?.let { "Already here, ${it.lowercase()}" } ?: "Already here",
                action = AddSearchAction.OpenExisting(hit.id),
                isExisting = true,
            )
            if (existingResults.size >= 3) break
        }

        // 2. Ranked kinds, brands, makes, and models.
        val entries = buildEntries(vehicles, brands, AssetLists.providers(context))
        val kindResults = entries.mapIndexedNotNull { idx, entry ->
            val best = entry.keys.maxOfOrNull { score(q, it) } ?: 0
            if (best > 0) Triple(best * 2 - if (entry.isModel) 1 else 0, idx, entry.result) else null
        }.sortedWith(compareByDescending<Triple<Int, Int, AddSearchResult>> { it.first }.thenBy { it.second })
            .map { it.third }
            // "dog" opens New pet with Dog already chosen.
            .map { r -> if (r.action == AddSearchAction.Pet) r.copy(action = AddSearchAction.PetOf(petKind(q))) else r }

        return (existingResults + kindResults).take(9)
    }
}

/**
 * A car's registration as adding it says it (iOS `VehicleSaving`): kept as its month (`YYYY-MM`), and the to-do the
 * core sets from it, due two weeks before the month ends (crates/core/src/registration.rs, `registration_due`).
 */
object VehicleRegistration {
    /** The month a picked day falls in, as the core keeps it: `"2027-03-09"` is `"2027-03"`. */
    fun month(pickedIso: String): String? =
        runCatching { LocalDate.parse(pickedIso.take(10)) }.getOrNull()?.let { String.format(java.util.Locale.US, "%04d-%02d", it.year, it.monthValue) }

    /** Format the due day returned by the same rule as Save. */
    fun line(name: String, due: LocalDate): Pair<String, String> {
        val n = name.trim().let { if (it.startsWith("The ")) "the " + it.removePrefix("The ") else it }
        return "Renew ${HomeFormatter.possessive(n)} registration" to
            "A to-do on ${HomeFormatter.formatPartialDate(due.toString())}, two weeks before it runs out."
    }
}
