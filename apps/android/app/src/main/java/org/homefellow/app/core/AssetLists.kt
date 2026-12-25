package org.homefellow.app.core

import android.content.Context
import java.io.File
import org.json.JSONObject

/** One vehicle model entry from `assets/lists/vehicles.json`. */
data class VehicleModelSpec(
    val name: String,
    val body: String,
    val years: List<IntRange>,
)

/** One car make and its models from `assets/lists/vehicles.json`. */
data class VehicleMakeSpec(
    val name: String,
    val models: List<VehicleModelSpec>,
)

/** Bundled vehicle makes, models, and VIN WMI table (`assets/lists/vehicles.json`). */
data class VehicleCatalog(
    val version: Int = 0,
    val commonCarMakes: List<String> = emptyList(),
    val carMakes: List<VehicleMakeSpec> = emptyList(),
    val motorcycleMakes: List<String> = emptyList(),
    val motorcycleStyles: List<String> = emptyList(),
    val bicycleMakes: List<String> = emptyList(),
    val vinMakes: Map<String, String> = emptyMap(),
) {
    /** The makes shown first for a kind of vehicle (matching iOS `VehicleLists.gridMakes`). */
    fun gridMakes(kind: String?): List<String> = when (kind?.lowercase()?.trim()) {
        "motorcycle", "scooter" -> motorcycleMakes
        "bicycle" -> bicycleMakes
        "car", null, "" -> commonCarMakes
        else -> emptyList()
    }

    /** Every car make, A to Z. */
    val allCarMakes: List<String>
        get() = carMakes.map { it.name }.sorted()

    /** A make's models for [kind]; motorcycle styles stand in for models. */
    fun modelsFor(kind: String?, make: String?): List<VehicleModelSpec> {
        if (kind.equals("motorcycle", ignoreCase = true) || kind.equals("scooter", ignoreCase = true)) {
            // A Scooter is drawn as a scooter; every other style as a motorcycle.
            return motorcycleStyles.map { style ->
                VehicleModelSpec(name = style, body = if (style.equals("Scooter", ignoreCase = true)) "scooter" else "motorcycle", years = listOf(1980..2027))
            }
        }
        val clean = make?.trim()?.takeIf { it.isNotEmpty() } ?: return emptyList()
        return carMakes.firstOrNull { it.name.equals(clean, ignoreCase = true) }?.models.orEmpty()
    }
}

/** Bundled appliance brands by kind (`assets/lists/brands.json`). */
data class BrandCatalog(
    val version: Int = 0,
    val brands: Map<String, List<String>> = emptyMap(),
) {
    /** Returns brands for [kind], normalizing common aliases like `"ac"` and `"refrigerator"`. */
    fun brandsFor(kind: String?): List<String> {
        val norm = when (kind?.lowercase()?.trim()) {
            "ac" -> "air_conditioner"
            "refrigerator" -> "fridge"
            else -> kind?.lowercase()?.trim()
        } ?: return emptyList()
        return brands[norm].orEmpty()
    }
}

/** One small on-device Ask model entry from `assets/lists/models.json`. */
data class AskModelSpec(
    val id: String,
    val name: String,
    val file: String,
    val bytes: Long,
    val sha256: String,
    val sizeWords: String,
    val line: String,
    val notice: String,
    val memoryNeeded: Long,
    val canThink: Boolean,
    val recommended: Boolean,
    val platforms: List<String>? = null,
    val url: String? = null,
)

/** Bundled Ask small-model catalog (`assets/lists/models.json`). */
data class ModelCatalog(
    val models: List<AskModelSpec> = emptyList(),
)

/** One curated preset voice offered by a local TTS model in `assets/lists/voice_models.json`. */
data class VoicePresetSpec(
    val id: String,
    val name: String,
    val line: String,
)

/** One downloadable on-device voice model entry from `assets/lists/voice_models.json`. */
data class VoiceModelSpec(
    val id: String,
    val role: String,
    val name: String,
    val file: String,
    val bytes: Long,
    val sha256: String,
    val sizeWords: String,
    val line: String,
    val notice: String,
    val memoryNeeded: Long,
    val languages: List<String>,
    val recommended: Boolean,
    val platforms: List<String>? = null,
    val url: String? = null,
    val voices: List<VoicePresetSpec> = emptyList(),
)

/** Bundled Ask voice model catalog (`assets/lists/voice_models.json`). */
data class VoiceModelCatalog(
    val models: List<VoiceModelSpec> = emptyList(),
)

/**
 * Single-source-of-truth loader for `assets/lists/vehicles.json`, `brands.json`, and `models.json`
 * mounted into the APK by `build.gradle.kts` (`assets.directories += "../../../assets"`).
 *
 * Pure JSON parsers (`parseVehiclesJson`, `parseBrandsJson`, `parseModelsJson`) work on the JVM
 * without Android APIs; [vehicles], [brands], and [models] read lazily and cache from Android assets
 * when given a [Context] (or from `assets/lists/` on disk in JVM unit tests).
 */
object AssetLists {
    data class ProviderCatalog(
        val profiles: Map<String, List<String>> = emptyMap(),
        val companies: Map<String, List<String>> = emptyMap(),
    ) {
        fun suggestions(focus: String?, query: String): List<String> {
            val names = when {
                focus != null -> companies[focus].orEmpty()
                query.length >= 2 -> companies.values.flatten().distinct().sorted()
                else -> return emptyList()
            }
            return names.filter { it.contains(query, ignoreCase = true) }
        }
    }

    @Volatile
    private var cachedProviders: ProviderCatalog? = null

    fun providers(context: Context? = null): ProviderCatalog {
        cachedProviders?.let { return it }
        val raw = readText("lists/providers.json", context ?: appContext) ?: return ProviderCatalog()
        val catalog = JSONObject(raw)
        fun choices(field: String): Map<String, List<String>> {
            val rows = catalog.getJSONObject(field)
            return rows.keys().asSequence().associateWith { rows.getJSONArray(it).stringList() }
        }
        return ProviderCatalog(choices("profiles"), choices("companies")).also { cachedProviders = it }
    }

    const val VEHICLES_ASSET = "lists/vehicles.json"
    const val BRANDS_ASSET = "lists/brands.json"
    const val MODELS_ASSET = "lists/models.json"
    const val VOICE_MODELS_ASSET = "lists/voice_models.json"

    @Volatile
    private var appContext: Context? = null

    @Volatile
    private var cachedVehicles: VehicleCatalog? = null

    @Volatile
    private var cachedBrands: BrandCatalog? = null

    @Volatile
    private var cachedModels: ModelCatalog? = null

    @Volatile
    private var cachedVoiceModels: VoiceModelCatalog? = null

    /** Captures [Context.getApplicationContext] early (e.g. from `MainActivity.onCreate`). */
    fun init(context: Context) {
        appContext = context.applicationContext
    }

    /** Clears cached catalogs (useful for unit tests). */
    internal fun resetForTests() {
        cachedProviders = null
        cachedVehicles = null
        cachedBrands = null
        cachedModels = null
        cachedVoiceModels = null
    }

    fun vehicles(context: Context? = null): VehicleCatalog {
        cachedVehicles?.let { return it }
        val raw = readText(VEHICLES_ASSET, context ?: appContext) ?: return VehicleCatalog()
        return parseVehiclesJson(raw).also { cachedVehicles = it }
    }

    fun brands(context: Context? = null): BrandCatalog {
        cachedBrands?.let { return it }
        val raw = readText(BRANDS_ASSET, context ?: appContext) ?: return BrandCatalog()
        return parseBrandsJson(raw).also { cachedBrands = it }
    }

    fun models(context: Context? = null): ModelCatalog {
        cachedModels?.let { return it }
        val raw = readText(MODELS_ASSET, context ?: appContext) ?: return ModelCatalog()
        return parseModelsJson(raw).also { cachedModels = it }
    }

    fun voiceModels(context: Context? = null): VoiceModelCatalog {
        cachedVoiceModels?.let { return it }
        val raw = readText(VOICE_MODELS_ASSET, context ?: appContext) ?: return VoiceModelCatalog()
        return parseVoiceModelsJson(raw).also { cachedVoiceModels = it }
    }

    fun parseVehiclesJson(json: String): VehicleCatalog {
        val root = JSONObject(json)
        val version = root.optInt("version", 0)
        val carObj = root.optJSONObject("car")
        val common = carObj?.optJSONArray("common")?.stringList().orEmpty()
        val makes = carObj?.optJSONArray("makes")?.jsonObjects().orEmpty().mapNotNull { m ->
            val name = m.nonBlankString("name") ?: return@mapNotNull null
            val models = m.optJSONArray("models")?.jsonObjects().orEmpty().mapNotNull { mod ->
                val modName = mod.nonBlankString("name") ?: return@mapNotNull null
                val body = mod.nonBlankString("body") ?: "other"
                val yearsArr = mod.optJSONArray("years")
                val runs = buildList {
                    if (yearsArr != null) {
                        for (i in 0 until yearsArr.length()) {
                            val pair = yearsArr.optJSONArray(i) ?: continue
                            if (pair.length() >= 2) {
                                val start = pair.optInt(0)
                                val end = pair.optInt(1)
                                if (start > 0 && end >= start) add(start..end)
                            }
                        }
                    }
                }
                VehicleModelSpec(name = modName, body = body, years = runs)
            }
            VehicleMakeSpec(name = name, models = models)
        }
        val motoObj = root.optJSONObject("motorcycle")
        val motoMakes = motoObj?.optJSONArray("makes")?.stringList().orEmpty()
        val motoStyles = motoObj?.optJSONArray("styles")?.stringList().orEmpty()
        val bikeMakes = root.optJSONObject("bicycle")?.optJSONArray("makes")?.stringList().orEmpty()
        val vinMakes = root.optJSONObject("vin_makes")?.stringMap().orEmpty()
        return VehicleCatalog(
            version = version,
            commonCarMakes = common,
            carMakes = makes,
            motorcycleMakes = motoMakes,
            motorcycleStyles = motoStyles,
            bicycleMakes = bikeMakes,
            vinMakes = vinMakes,
        )
    }

    fun parseBrandsJson(json: String): BrandCatalog {
        val root = JSONObject(json)
        val version = root.optInt("version", 0)
        val brandsObj = root.optJSONObject("brands")
        val map = LinkedHashMap<String, List<String>>()
        if (brandsObj != null) {
            val it = brandsObj.keys()
            while (it.hasNext()) {
                val key = it.next()
                val arr = brandsObj.optJSONArray(key) ?: continue
                map[key] = arr.stringList()
            }
        }
        return BrandCatalog(version = version, brands = map)
    }

    fun parseModelsJson(json: String): ModelCatalog {
        val root = JSONObject(json)
        val arr = root.optJSONArray("models")?.jsonObjects().orEmpty()
        val models = arr.mapNotNull { m ->
            val id = m.nonBlankString("id") ?: return@mapNotNull null
            val name = m.nonBlankString("name") ?: return@mapNotNull null
            val file = m.nonBlankString("file") ?: return@mapNotNull null
            val sha = m.nonBlankString("sha256") ?: return@mapNotNull null
            AskModelSpec(
                id = id,
                name = name,
                file = file,
                bytes = m.optLong("bytes", 0L),
                sha256 = sha,
                sizeWords = m.nullableString("size_words").orEmpty(),
                line = m.nullableString("line").orEmpty(),
                notice = m.nullableString("notice").orEmpty(),
                memoryNeeded = m.optLong("memory_needed", 0L),
                canThink = m.optBoolean("can_think", false),
                recommended = m.optBoolean("recommended", false),
                platforms = m.optJSONArray("platforms")?.stringList()?.takeIf { it.isNotEmpty() },
                url = m.nonBlankString("url"),
            )
        }
        return ModelCatalog(models = models)
    }

    fun parseVoiceModelsJson(json: String): VoiceModelCatalog {
        val root = JSONObject(json)
        val arr = root.optJSONArray("models")?.jsonObjects().orEmpty()
        val models = arr.mapNotNull { m -> parseVoiceModelSpec(m) }
        return VoiceModelCatalog(models = models)
    }

    internal fun parseVoiceModelSpec(m: JSONObject): VoiceModelSpec? {
        val id = m.nonBlankString("id") ?: return null
        val role = m.nonBlankString("role") ?: return null
        val name = m.nonBlankString("name") ?: return null
        val file = m.nonBlankString("file") ?: return null
        val sha = m.nonBlankString("sha256") ?: return null
        val voices = m.optJSONArray("voices")?.jsonObjects().orEmpty().mapNotNull { v ->
            val vid = v.nonBlankString("id") ?: return@mapNotNull null
            val vname = v.nonBlankString("name") ?: return@mapNotNull null
            VoicePresetSpec(
                id = vid,
                name = vname,
                line = v.nullableString("line").orEmpty(),
            )
        }
        return VoiceModelSpec(
            id = id,
            role = role,
            name = name,
            file = file,
            bytes = m.optLong("bytes", 0L),
            sha256 = sha,
            sizeWords = m.nullableString("size_words").orEmpty(),
            line = m.nullableString("line").orEmpty(),
            notice = m.nullableString("notice").orEmpty(),
            memoryNeeded = m.optLong("memory_needed", 0L),
            languages = m.optJSONArray("languages")?.stringList().orEmpty(),
            recommended = m.optBoolean("recommended", false),
            platforms = m.optJSONArray("platforms")?.stringList()?.takeIf { it.isNotEmpty() },
            url = m.nonBlankString("url"),
            voices = voices,
        )
    }

    private fun readText(assetPath: String, context: Context?): String? {
        if (context != null) {
            val fromAssets = runCatching {
                context.assets.open(assetPath).bufferedReader().use { it.readText() }
            }.getOrNull()
            if (fromAssets != null) return fromAssets
        }
        // Fallback for pure JVM unit tests (where Gradle runs with cwd apps/android/app).
        val candidates = listOf(
            File("../../../assets/$assetPath"),
            File("../../assets/$assetPath"),
            File("assets/$assetPath"),
        )
        val file = candidates.firstOrNull { it.isFile } ?: return null
        return runCatching { file.readText() }.getOrNull()
    }
}
