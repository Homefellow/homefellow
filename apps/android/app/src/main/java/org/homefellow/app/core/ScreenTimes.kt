package org.homefellow.app.core

import org.json.JSONObject

/** A screen's own times, set on a phone: how long untouched before it rests, and its night (minutes after midnight). */
data class ScreenTimes(val restsAfterMinutes: Int = 5, val nightFrom: Int? = 21 * 60, val nightTo: Int? = 6 * 60 + 30) {
    fun isNight(minute: Int): Boolean {
        val from = nightFrom ?: return false
        val to = nightTo ?: return false
        if (from == to) return false
        return if (from < to) minute in from until to else minute >= from || minute < to
    }

    companion object {
        /** Explicit null disables night mode. An omitted setting keeps the V1 schedule. */
        fun decode(settings: JSONObject): ScreenTimes {
            fun minutes(key: String, default: Int): Int? {
                if (!settings.has(key)) return default
                if (settings.isNull(key)) return null
                return settings.countField(key).takeIf { it < 1440 }?.toInt() ?: unreadable(key)
            }
            val defaults = ScreenTimes()
            val rest = if (!settings.has("rests_after")) defaults.restsAfterMinutes else {
                settings.countField("rests_after").takeIf { it in 1..120 }?.toInt() ?: unreadable("rests_after")
            }
            return ScreenTimes(rest, minutes("night_from", 21 * 60), minutes("night_to", 6 * 60 + 30))
        }
    }
}
