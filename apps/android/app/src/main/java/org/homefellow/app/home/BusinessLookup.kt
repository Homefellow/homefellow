package org.homefellow.app.home

import java.net.URL
import java.net.URLEncoder
import org.json.JSONArray
import org.json.JSONObject

data class FoundBusiness(
    val id: String,
    val name: String,
    val address: String? = null,
    val phone: String? = null,
    val website: String? = null,
)

fun interface BusinessSearching {
    suspend fun search(query: String): List<FoundBusiness>
}

object OsmBusinessSearch : BusinessSearching {
    override suspend fun search(query: String): List<FoundBusiness> {
        val trimmed = query.trim()
        if (trimmed.isEmpty()) return emptyList()
        val encoded = URLEncoder.encode(trimmed, "UTF-8")
        val url = URL("https://nominatim.openstreetmap.org/search?format=jsonv2&addressdetails=1&extratags=1&limit=8&q=$encoded")
        return parseNominatimResults(lookupResponse(url))
    }

    internal fun parseNominatimResults(json: String): List<FoundBusiness> {
        val arr = runCatching { JSONArray(json) }.getOrNull() ?: return emptyList()
        val out = ArrayList<FoundBusiness>(8)
        val seen = mutableSetOf<String>()
        for (i in 0 until arr.length()) {
            val obj = arr.optJSONObject(i) ?: continue
            val display = obj.lookupText("display_name") ?: continue
            val name = obj.lookupText("name") ?: display.substringBefore(",").trim()
            if (name.isBlank()) continue
            val extra = obj.optJSONObject("extratags")
            val phone = extra?.lookupText("phone") ?: extra?.lookupText("contact:phone")
            val website = extra?.lookupText("website") ?: extra?.lookupText("contact:website")
            val addr = formatAddress(obj.optJSONObject("address")) ?: display.substringAfter(", ", "").takeIf { it.isNotBlank() }
            val placeId = when (val id = obj.opt("place_id")) {
                is Long, is Int -> id.toString()
                else -> obj.lookupText("place_id") ?: "$i-$name"
            }
            if (!seen.add(placeId)) continue
            out += FoundBusiness(
                id = placeId,
                name = name,
                address = addr,
                phone = phone,
                website = website,
            )
            if (out.size == 8) break
        }
        return out
    }

    private fun formatAddress(addr: JSONObject?): String? {
        if (addr == null) return null
        val house = addr.lookupText("house_number")
        val road = addr.lookupText("road")
        val street = listOfNotNull(house, road).joinToString(" ").takeIf { it.isNotBlank() }
        val city = addr.lookupText("city")
            ?: addr.lookupText("town")
            ?: addr.lookupText("village")
        val state = addr.lookupText("state")
        val postcode = addr.lookupText("postcode")
        val line = listOfNotNull(street, city, state, postcode).joinToString(", ")
        return line.takeIf { it.isNotBlank() }
    }
}
