package org.homefellow.app.home

import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.WeatherPlaceResult
import org.homefellow.app.core.unreadable
import org.json.JSONObject

/** What a yes, no or skip said about a list (docs/app.md section 3: No records none, Skip leaves it unknown). */
enum class ListAnswer(val wire: String) { Unknown("unknown"), None("none"), Complete("complete") }

/** Each edit touches only the fields the person changed. Turning off weather
 * clears its location, leaving the chosen temperature unit alone. */
internal class HouseholdChange private constructor(private val values: Map<String, String?>) {
    fun fields() = values

    companion object {
        fun name(name: String) = HouseholdChange(mapOf("name" to name.trim()))
        fun timeZone(zone: String) = HouseholdChange(mapOf("time_zone" to zone))
        fun weekStarts(day: String) = HouseholdChange(mapOf("week_starts" to day))
        fun unit(unit: String) = HouseholdChange(mapOf("weather_unit" to unit))

        fun weather(place: WeatherPlaceResult, initialUnit: String?) = HouseholdChange(buildMap {
            put("weather_place", place.label)
            put("weather_lat", place.coarseLat)
            put("weather_lon", place.coarseLon)
            initialUnit?.let { put("weather_unit", it) }
        })

        fun clearWeather() = HouseholdChange(mapOf(
            "weather_place" to null, "weather_lat" to null, "weather_lon" to null,
        ))

        fun lists(people: ListAnswer? = null, animals: ListAnswer? = null, vehicles: ListAnswer? = null) =
            HouseholdChange(buildMap {
                people?.let { put("people_list", it.wire) }
                animals?.let { put("animals_list", it.wire) }
                vehicles?.let { put("vehicles_list", it.wire) }
            })
    }
}

internal fun decodeHouseholdSave(reply: JSONObject): SavedRow =
    SavedRow.decode(reply).takeIf { it.id == "household" } ?: unreadable("id")
