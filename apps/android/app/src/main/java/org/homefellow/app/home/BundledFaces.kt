package org.homefellow.app.home

import android.content.Context
import org.homefellow.app.core.nonBlankString
import org.json.JSONArray

/** One bundled illustrated face from `assets/faces/avatars.json` (shared with iOS `Faces.swift`). */
data class BundledFace(
    val id: String,
    val kind: String,
    val file: String,
    val label: String,
    val group: String,
    val order: Int,
)

/** Loader and filter for the 88 bundled faces in `assets/faces/avatars.json`. */
object BundledFaces {
    @Volatile
    private var cached: List<BundledFace>? = null

    fun load(context: Context): List<BundledFace> {
        cached?.let { return it }
        val parsed = runCatching {
            val raw = context.assets.open("faces/avatars.json").bufferedReader().use { it.readText() }
            parseJson(raw)
        }.getOrDefault(emptyList())
        if (parsed.isNotEmpty()) cached = parsed
        return parsed
    }

    internal fun parseJson(raw: String): List<BundledFace> {
        val arr = JSONArray(raw)
        val out = ArrayList<BundledFace>(arr.length())
        for (i in 0 until arr.length()) {
            val o = arr.optJSONObject(i) ?: continue
            val id = o.nonBlankString("id") ?: continue
            val file = o.nonBlankString("file") ?: "$id.jpg"
            out += BundledFace(
                id = id,
                kind = o.nonBlankString("kind") ?: "person",
                file = file,
                label = o.nonBlankString("label") ?: id,
                group = o.nonBlankString("group") ?: "",
                order = o.optInt("order", i),
            )
        }
        return out.sortedBy { it.order }
    }

    /** The household's own picture, the lit house: never offered for anyone (iOS `Faces.household`). */
    const val HOUSEHOLD = "thing-01"

    /** Every face of the type's catalogue kind (cars are things in the "vehicles" group), the household's left out. */
    fun forEntityType(all: List<BundledFace>, entityType: HomeEntityType): List<BundledFace> {
        val offered = all.filter { it.id != HOUSEHOLD }
        return when (entityType) {
            HomeEntityType.Person -> offered.filter { it.kind == "person" }
            HomeEntityType.Animal -> offered.filter { it.kind == "animal" }
            HomeEntityType.Vehicle -> offered.filter { it.group == "vehicles" }
            else -> offered.filter { it.kind == "thing" && it.group.isEmpty() }
        }
    }

    /**
     * Only the kind's own faces, for the tray (iOS `FaceTrayOrder.own`): a dog is offered dogs, a grown-up grown-ups,
     * a child children, a car cars, a bike bikes. [kind] is the page's kind (`role` for a person).
     */
    fun own(all: List<BundledFace>, entityType: HomeEntityType, kind: String?): List<BundledFace> {
        val offered = all.filter { it.id != HOUSEHOLD }
        return when (entityType) {
            HomeEntityType.Person -> {
                val groups = if (kind == "child") setOf("children", "babies", "teenagers") else setOf("grown-ups", "older", "teenagers")
                offered.filter { it.kind == "person" && it.group in groups }
            }
            HomeEntityType.Animal -> {
                val animals = offered.filter { it.kind == "animal" }
                val words = ANIMAL_WORDS[kind ?: ""] ?: return animals
                animals.filter { f -> words.any { f.label.lowercase().contains(it) } }.ifEmpty { animals }
            }
            HomeEntityType.Vehicle -> {
                val vehicles = offered.filter { it.group == "vehicles" }
                val words = VEHICLE_WORDS[kind ?: ""] ?: return vehicles
                vehicles.filter { f -> words.any { f.id.contains(it) } }.ifEmpty { vehicles }
            }
            HomeEntityType.Appliance, HomeEntityType.Provider -> offered.filter { it.kind == "thing" && it.group.isEmpty() }
        }
    }

    /** How each kind of animal is said in the faces' descriptions (iOS `FaceTrayOrder.animalWords`). */
    private val ANIMAL_WORDS = mapOf(
        "dog" to listOf("dog", "spaniel", "terrier", "whippet", "puppy"),
        "cat" to listOf("cat"),
        "bird" to listOf("budgie", "hen", "bird"),
        "fish" to listOf("fish"),
        "rabbit" to listOf("rabbit", "guinea pig"),
    )

    /** Which painted vehicles go with each kind (iOS `FaceTrayOrder.vehicleWords`). */
    private val VEHICLE_WORDS = mapOf(
        "car" to listOf("car", "suv", "van", "pickup", "camper"),
        "motorcycle" to listOf("motorbike"),
        "bicycle" to listOf("bike"),
    )

    /**
     * `change_entity`'s arguments for a new picture: a face's id, or null for their letter. The picture is the
     * change's own field (`EntityChange.picture`, crates/core/src/home/types.rs), never one of the kind's `fields`,
     * which the core refuses (`unknown_field`).
     */
    fun pictureChange(entity: String, picture: String?): Map<String, Any?> =
        mapOf("entity" to entity, "change" to mapOf("picture" to picture))
}
/** All faces' groups, the kind's own group first (iOS `AllFacesSheet.groups`). */
internal object AllFaces {
    fun groups(all: List<BundledFace>, firstGroupOf: BundledFace?): List<Pair<String, List<BundledFace>>> {
        val names: List<Pair<String, (BundledFace) -> Boolean>> = listOf(
            "Grown-ups" to { f -> f.group == "grown-ups" },
            "Older" to { f -> f.group == "older" },
            "Teenagers" to { f -> f.group == "teenagers" },
            "Children" to { f -> f.group == "children" },
            "Babies" to { f -> f.group == "babies" },
            "Animals" to { f -> f.kind == "animal" },
            "Cars and bikes" to { f -> f.group == "vehicles" },
            "Things" to { f -> f.kind == "thing" && f.group.isEmpty() },
        )
        val made = names.map { (t, test) -> t to all.filter(test) }.filter { it.second.isNotEmpty() }
        val firstId = firstGroupOf?.id ?: return made
        return made.filter { g -> g.second.any { it.id == firstId } } + made.filterNot { g -> g.second.any { it.id == firstId } }
    }
}
