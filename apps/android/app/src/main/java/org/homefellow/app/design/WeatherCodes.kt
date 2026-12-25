package org.homefellow.app.design

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AcUnit
import androidx.compose.material.icons.outlined.Cloud
import androidx.compose.material.icons.outlined.Grain
import androidx.compose.material.icons.outlined.NightsStay
import androidx.compose.material.icons.outlined.Thunderstorm
import androidx.compose.material.icons.outlined.WaterDrop
import androidx.compose.material.icons.outlined.WbCloudy
import androidx.compose.material.icons.outlined.WbSunny
import androidx.compose.ui.graphics.vector.ImageVector

/** Maps Open-Meteo WMO weather interpretation codes to Material icons and warm plain words. */
object WeatherCodes {
    data class Description(val icon: ImageVector, val label: String)

    fun describe(code: Int, isDay: Boolean = true): Description = when (code) {
        0 -> Description(if (isDay) Icons.Outlined.WbSunny else Icons.Outlined.NightsStay, "Clear")
        1, 2 -> Description(if (isDay) Icons.Outlined.WbCloudy else Icons.Outlined.NightsStay, "Partly cloudy")
        3 -> Description(Icons.Outlined.Cloud, "Cloudy")
        45, 48 -> Description(Icons.Outlined.Cloud, "Fog")
        51, 53, 55, 56, 57 -> Description(Icons.Outlined.Grain, "Drizzle")
        61, 63, 65, 66, 67 -> Description(Icons.Outlined.WaterDrop, "Rain")
        71, 73, 75, 77 -> Description(Icons.Outlined.AcUnit, "Snow")
        80, 81, 82 -> Description(Icons.Outlined.WaterDrop, "Showers")
        85, 86 -> Description(Icons.Outlined.AcUnit, "Snow showers")
        95, 96, 99 -> Description(Icons.Outlined.Thunderstorm, "Storm")
        else -> Description(if (isDay) Icons.Outlined.WbCloudy else Icons.Outlined.NightsStay, "Weather")
    }
}
