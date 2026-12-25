package org.homefellow.app.home

import java.io.IOException
import java.net.URL
import java.net.URLEncoder
import java.time.Year
import org.json.JSONObject

private const val DIRECTORY = "https://vpic.nhtsa.dot.gov/api/vehicles"

private fun JSONObject.vehicleText(key: String) =
    lookupText(key)?.takeUnless { it.equals("Not Applicable", ignoreCase = true) }

data class NhtsaVinResult(
    val make: String?,
    val model: String?,
    val year: Int?,
    val bodyClass: String? = null,
)

object NhtsaVinLookup {
    suspend fun decode(vin: String): NhtsaVinResult? {
        val norm = VinDecoder.normalize(vin)?.takeIf(VinDecoder::checkDigitValid) ?: return null
        return try {
            parseResponse(lookupResponse(URL("$DIRECTORY/DecodeVinValues/$norm?format=json")))
        } catch (_: IOException) {
            null
        }
    }

    internal fun parseResponse(json: String): NhtsaVinResult? {
        val root = runCatching { JSONObject(json) }.getOrNull() ?: return null
        val first = root.optJSONArray("Results")?.optJSONObject(0) ?: return null
        val rawMake = first.vehicleText("Make")
        val make = rawMake?.lowercase()?.split(" ")?.joinToString(" ") { w ->
            w.replaceFirstChar { it.uppercase() }
        }
        val model = first.vehicleText("Model")
        val year = first.vehicleText("ModelYear")?.toIntOrNull()?.takeIf { it in 1980..Year.now().value + 1 }
        val bodyClass = first.vehicleText("BodyClass")
        if (make == null && model == null && year == null) return null
        return NhtsaVinResult(make = make, model = model, year = year, bodyClass = bodyClass)
    }

    /** Maps NHTSA BodyClass wording to a Homefellow `VehicleBodyStyle`, if clear. */
    internal fun bodyStyleFromNhtsa(bodyClass: String?): VehicleBodyStyle? {
        val lower = bodyClass?.lowercase() ?: return null
        return when {
            "pickup" in lower || "truck" in lower -> VehicleBodyStyle.Pickup
            "minivan" in lower || "van" in lower -> VehicleBodyStyle.Minivan
            "wagon" in lower -> VehicleBodyStyle.Wagon
            "hatchback" in lower -> VehicleBodyStyle.Hatchback
            "convertible" in lower -> VehicleBodyStyle.Convertible
            "coupe" in lower -> VehicleBodyStyle.Coupe
            "suv" in lower || "sport utility" in lower || "crossover" in lower -> VehicleBodyStyle.Suv
            "sedan" in lower -> VehicleBodyStyle.Sedan
            "motorcycle" in lower -> VehicleBodyStyle.Motorcycle
            "scooter" in lower -> VehicleBodyStyle.Scooter
            else -> null
        }
    }
}

/** NHTSA's public list of a make's models (vPIC GetModelsForMake): asked only when the person says so. */
object NhtsaModels {
    suspend fun models(make: String): List<String>? {
        val name = make.trim().takeUnless { it.isEmpty() || it == "." || it == ".." } ?: return null
        val path = URLEncoder.encode(name, "UTF-8").replace("+", "%20")
        return try {
            parse(lookupResponse(URL("$DIRECTORY/GetModelsForMake/$path?format=json")))
        } catch (_: IOException) {
            null
        }
    }

    /** A missing list means the service failed. A valid empty list means there are no further choices. */
    internal fun parse(json: String): List<String>? {
        val arr = runCatching { JSONObject(json).optJSONArray("Results") }.getOrNull() ?: return null
        return (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.vehicleText("Model_Name") }
            .distinctBy { it.lowercase() }.sorted()
    }
}
