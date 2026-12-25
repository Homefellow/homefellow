package org.homefellow.app.settings

import android.content.Context
import org.homefellow.app.ThisDevice

/** Who made the code and when, as far as this phone knows (iOS `RecoveryMade`). */
internal object RecoveryMade {
    private const val PREFS = "homefellow_recovery_made"

    fun reset(context: Context) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().clear().apply()
    }

    fun madeHere(context: Context, now: Long = System.currentTimeMillis()) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean("here", true).putLong("at", now).apply()
    }

    /** A round said the code changed: another phone's, unless it's this phone's own of a moment ago. */
    fun changed(context: Context, now: Long = System.currentTimeMillis()) {
        val p = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val saved = p.all
        val at = saved["at"] as? Long
        if (saved["here"] == true && at != null && now - at in 0 until 10 * 60_000L) return
        p.edit().putBoolean("here", false).putLong("at", now).apply()
    }

    /**
     * What the core says (`recovery_made`): "Sam made it on November 23.", or, before the device's
     * person is known, "It was made on Sam's phone on November 23."; null when the core can't say.
     */
    fun coreLine(made: RecoveryOrigin?): String? {
        if (made == null) return null
        val day = org.homefellow.app.today.TodayWords.monthDay(made.on)
        val by = made.person?.trim()
        if (!by.isNullOrEmpty()) return "$by made it on $day."
        val phone = made.device?.trim()
        if (!phone.isNullOrEmpty()) return "It was made on $phone on $day."
        return "It was made on $day."
    }

    fun line(context: Context, otherGrownUpPhones: List<String>): String {
        val saved = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).all
        return line(saved["here"] as? Boolean, saved["at"] as? Long, otherGrownUpPhones)
    }

    /** "It was made on this phone on November 23.", "It was made on Nell's phone on November 23.", … */
    fun line(here: Boolean?, at: Long?, otherGrownUpPhones: List<String>): String {
        if (here == null || at == null) return "It was made before this ${ThisDevice.word} joined."
        val day = java.time.Instant.ofEpochMilli(at).atZone(java.time.ZoneId.systemDefault()).toLocalDate()
        val words = org.homefellow.app.today.TodayWords.monthDay(day)
        if (here) return "It was made on this ${ThisDevice.word} on $words."
        if (otherGrownUpPhones.size == 1) return "It was made on ${otherGrownUpPhones[0]} on $words."
        return "It was made on another grown-up's phone on $words."
    }
}
