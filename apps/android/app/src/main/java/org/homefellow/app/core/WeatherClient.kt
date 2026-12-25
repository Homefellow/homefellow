package org.homefellow.app.core

import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.util.Locale
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.homefellow.app.BuildConfig
import org.json.JSONObject

// Local weather via Open-Meteo (zero API key, zero tracking). Only city-level coordinates rounded to 0.01°
// are ever sent — never the household's address or any personal data. When unset, zero network requests are made.

data class WeatherConfig(
    val place: String,
    val lat: String,
    val lon: String,
    /** `"f"` or `"c"`. */
    val unit: String,
) {
    companion object {
        fun defaultUnit(locale: Locale = Locale.getDefault()): String =
            if (locale.country.uppercase(Locale.ROOT) in setOf("US", "BS", "KY", "LR", "PW", "FM", "MH")) "f" else "c"

        fun from(place: String?, lat: String?, lon: String?, unit: String?): WeatherConfig? {
            val cleanLat = lat?.trim()?.takeIf { it.isNotEmpty() } ?: return null
            val cleanLon = lon?.trim()?.takeIf { it.isNotEmpty() } ?: return null
            val resolvedUnit = when (unit?.trim()?.lowercase(Locale.ROOT)) {
                "c" -> "c"
                "f" -> "f"
                else -> defaultUnit()
            }
            return WeatherConfig(place = place?.trim().orEmpty(), lat = cleanLat, lon = cleanLon, unit = resolvedUnit)
        }
    }
}

data class WeatherPlaceResult(
    val id: String,
    val name: String,
    val region: String?,
    val country: String?,
    val latitude: Double,
    val longitude: Double,
) {
    val label: String
        get() {
            val parts = listOfNotNull(name.trim().takeIf { it.isNotEmpty() }, region?.trim()?.takeIf { it.isNotEmpty() })
            if (parts.size >= 2) return parts.joinToString(", ")
            val c = country?.trim()?.takeIf { it.isNotEmpty() && it != name }
            return if (c != null) "$name, $c" else name
        }

    val coarseLat: String get() = String.format(Locale.US, "%.2f", kotlin.math.round(latitude * 100.0) / 100.0)
    val coarseLon: String get() = String.format(Locale.US, "%.2f", kotlin.math.round(longitude * 100.0) / 100.0)
}

data class DayForecast(
    val day: LocalDate,
    val code: Int,
    val high: Int,
    val low: Int,
    val precipChance: Int?,
)

data class HourForecast(
    /** Local wall-clock stamp returned by Open-Meteo (`YYYY-MM-DDTHH:MM`). */
    val time: String,
    val day: LocalDate,
    /** Local hour (0–23). */
    val hour: Int,
    val temp: Int,
    val code: Int,
    val isDay: Boolean,
    val precipChance: Int?,
)

data class WeatherForecast(
    val place: String,
    val currentTemp: Int,
    val currentCode: Int,
    val isDay: Boolean,
    val unit: String,
    val days: List<DayForecast>,
    val fetchedAt: Instant,
    val hours: List<HourForecast> = emptyList(),
) {
    fun forecast(forDay: LocalDate): DayForecast? = days.firstOrNull { it.day == forDay }

    /** The next [limit] hourly points starting at or after ([day], [hour]) in local wall-clock time. */
    fun upcomingHours(day: LocalDate, hour: Int, limit: Int = 8): List<HourForecast> {
        if (limit <= 0) return emptyList()
        return hours.filter { it.day > day || (it.day == day && it.hour >= hour) }.take(limit)
    }
}

object WeatherClient {
    private val freshDuration = Duration.ofMinutes(30)
    private val staleDuration = Duration.ofHours(6)

    @Volatile private var cachedConfig: WeatherConfig? = null
    @Volatile private var cached: WeatherForecast? = null

    fun clearCache() {
        cachedConfig = null
        cached = null
    }

    suspend fun forecast(config: WeatherConfig, now: Instant = Instant.now()): WeatherForecast? = withContext(Dispatchers.IO) {
        val currentCached = cached
        if (cachedConfig == config && currentCached != null && Duration.between(currentCached.fetchedAt, now) < freshDuration) {
            return@withContext currentCached
        }
        val unitParam = if (config.unit == "c") "celsius" else "fahrenheit"
        val urlStr = "https://api.open-meteo.com/v1/forecast" +
            "?latitude=${URLEncoder.encode(config.lat, "UTF-8")}" +
            "&longitude=${URLEncoder.encode(config.lon, "UTF-8")}" +
            "&current=temperature_2m,weather_code,is_day" +
            "&hourly=temperature_2m,weather_code,is_day,precipitation_probability" +
            "&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max" +
            "&temperature_unit=$unitParam&timezone=auto&forecast_days=7"
        val body = httpGet(urlStr)
        val parsed = body?.let { parseForecast(it, config.place, config.unit, now) }
        if (parsed != null) {
            cachedConfig = config
            cached = parsed
            return@withContext parsed
        }
        // Offline or transient failure: keep recent cache up to 6 hours, otherwise hide quietly.
        if (cachedConfig == config && currentCached != null && Duration.between(currentCached.fetchedAt, now) < staleDuration) {
            return@withContext currentCached
        }
        null
    }

    suspend fun search(query: String): List<WeatherPlaceResult> = withContext(Dispatchers.IO) {
        val trimmed = query.trim()
        if (trimmed.length < 2) return@withContext emptyList()
        val urlStr = "https://geocoding-api.open-meteo.com/v1/search" +
            "?name=${URLEncoder.encode(trimmed, "UTF-8")}&count=6&language=en&format=json"
        val body = httpGet(urlStr) ?: return@withContext emptyList()
        parseGeocode(body)
    }

    private fun httpGet(urlStr: String): String? = runCatching {
        val conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
            requestMethod = "GET"
            instanceFollowRedirects = false
            connectTimeout = 8_000
            readTimeout = 8_000
            setRequestProperty("Accept", "application/json")
            setRequestProperty("User-Agent", "Homefellow/${BuildConfig.VERSION_NAME}")
        }
        try {
            if (conn.responseCode !in 200..299) null
            else conn.inputStream.bufferedReader().use { it.readText() }
        } finally {
            conn.disconnect()
        }
    }.getOrNull()

    // ---- Pure JSON parsers (unit-tested with zero network) ----

    fun parseGeocode(json: String): List<WeatherPlaceResult> {
        val root = runCatching { JSONObject(json) }.getOrNull() ?: return emptyList()
        val results = root.optJSONArray("results") ?: return emptyList()
        val out = mutableListOf<WeatherPlaceResult>()
        for (i in 0 until results.length()) {
            val item = results.optJSONObject(i) ?: continue
            val name = item.optString("name").trim()
            if (name.isEmpty() || !item.has("latitude") || !item.has("longitude")) continue
            val lat = item.optDouble("latitude", Double.NaN)
            val lon = item.optDouble("longitude", Double.NaN)
            if (!lat.isFinite() || !lon.isFinite()) continue
            val id = if (item.has("id")) item.optLong("id").toString() else "$i-$name"
            out += WeatherPlaceResult(
                id = id,
                name = name,
                region = item.optString("admin1").trim().takeIf { it.isNotEmpty() },
                country = item.optString("country").trim().takeIf { it.isNotEmpty() },
                latitude = lat,
                longitude = lon,
            )
        }
        return out
    }

    fun parseForecast(json: String, place: String, unit: String, fetchedAt: Instant): WeatherForecast? {
        val root = runCatching { JSONObject(json) }.getOrNull() ?: return null
        val cur = root.optJSONObject("current") ?: return null
        val temp = cur.optDouble("temperature_2m", Double.NaN)
        if (!temp.isFinite() || !cur.has("weather_code")) return null
        val code = cur.optInt("weather_code")
        val isDay = cur.optInt("is_day", 1) != 0

        val days = mutableListOf<DayForecast>()
        val daily = root.optJSONObject("daily")
        if (daily != null) {
            val times = daily.optJSONArray("time")
            val codes = daily.optJSONArray("weather_code")
            val highs = daily.optJSONArray("temperature_2m_max")
            val lows = daily.optJSONArray("temperature_2m_min")
            val precips = daily.optJSONArray("precipitation_probability_max")
            if (times != null && codes != null && highs != null && lows != null) {
                val count = minOf(times.length(), codes.length(), highs.length(), lows.length())
                for (i in 0 until count) {
                    val day = runCatching { LocalDate.parse(times.optString(i)) }.getOrNull() ?: continue
                    val hi = highs.optDouble(i, Double.NaN)
                    val lo = lows.optDouble(i, Double.NaN)
                    if (!hi.isFinite() || !lo.isFinite()) continue
                    val precip = if (precips != null && i < precips.length() && !precips.isNull(i)) {
                        precips.optInt(i)
                    } else {
                        null
                    }
                    days += DayForecast(
                        day = day,
                        code = codes.optInt(i),
                        high = hi.roundToInt(),
                        low = lo.roundToInt(),
                        precipChance = precip,
                    )
                }
            }
        }
        val hours = mutableListOf<HourForecast>()
        val hourly = root.optJSONObject("hourly")
        if (hourly != null) {
            val times = hourly.optJSONArray("time")
            val temps = hourly.optJSONArray("temperature_2m")
            val codes = hourly.optJSONArray("weather_code")
            val isDays = hourly.optJSONArray("is_day")
            val precips = hourly.optJSONArray("precipitation_probability")
            if (times != null && temps != null && codes != null) {
                val count = minOf(times.length(), temps.length(), codes.length())
                for (i in 0 until count) {
                    val stamp = times.optString(i)
                    val parts = stamp.split('T')
                    if (parts.size != 2 || parts[1].length < 2) continue
                    val day = runCatching { LocalDate.parse(parts[0]) }.getOrNull() ?: continue
                    val hour = parts[1].substring(0, 2).toIntOrNull() ?: continue
                    if (hour !in 0..23) continue
                    val t = temps.optDouble(i, Double.NaN)
                    if (!t.isFinite()) continue
                    val dayFlag = if (isDays != null && i < isDays.length() && !isDays.isNull(i)) {
                        isDays.optInt(i, 1) != 0
                    } else {
                        true
                    }
                    val precip = if (precips != null && i < precips.length() && !precips.isNull(i)) {
                        precips.optInt(i)
                    } else {
                        null
                    }
                    hours += HourForecast(
                        time = stamp,
                        day = day,
                        hour = hour,
                        temp = t.roundToInt(),
                        code = codes.optInt(i),
                        isDay = dayFlag,
                        precipChance = precip,
                    )
                }
            }
        }
        return WeatherForecast(
            place = place,
            currentTemp = temp.roundToInt(),
            currentCode = code,
            isDay = isDay,
            unit = unit,
            days = days,
            fetchedAt = fetchedAt,
            hours = hours,
        )
    }
}
