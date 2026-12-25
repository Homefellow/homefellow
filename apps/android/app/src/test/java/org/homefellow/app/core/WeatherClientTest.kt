package org.homefellow.app.core

import java.time.Instant
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Test

class WeatherClientTest {
    @Test
    fun parseForecastReadsDailyAndHourly() {
        val json = """
            {
              "current": {"temperature_2m": 63.7, "weather_code": 2, "is_day": 1},
              "hourly": {
                "time": ["2026-11-26T14:00", "2026-11-26T15:00", "2026-11-26T16:00", "2026-11-26T19:00"],
                "temperature_2m": [65.2, 64.1, 62.8, 56.0],
                "weather_code": [2, 2, 61, 0],
                "is_day": [1, 1, 1, 0],
                "precipitation_probability": [10, 15, 45, 0]
              },
              "daily": {
                "time": ["2026-11-26", "2026-11-27"],
                "weather_code": [2, 61],
                "temperature_2m_max": [68.2, 55.4],
                "temperature_2m_min": [48.1, 41.9],
                "precipitation_probability_max": [10, 80]
              }
            }
        """.trimIndent()

        val forecast = WeatherClient.parseForecast(json, "Chicago, Illinois", "f", Instant.EPOCH)
        assertNotNull(forecast)
        forecast!!
        assertEquals(64, forecast.currentTemp)
        assertEquals(2, forecast.days.size)
        assertEquals(68, forecast.days[0].high)
        assertEquals(80, forecast.days[1].precipChance)
        assertEquals(4, forecast.hours.size)

        val upcoming = forecast.upcomingHours(LocalDate.parse("2026-11-26"), 15, limit = 2)
        assertEquals(listOf(15, 16), upcoming.map { it.hour })
        assertEquals(45, upcoming.last().precipChance)
        assertFalse(forecast.hours.last().isDay)
    }
}
