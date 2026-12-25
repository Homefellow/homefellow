package org.homefellow.app.home

import android.content.Context
import java.time.Year
import org.homefellow.app.core.AssetLists

/** Decoded information from a valid 17-character North American VIN (offline, zero network). */
data class DecodedVin(
    val vin: String,
    val make: String?,
    val year: Int?,
) {
    /** Plain-words summary, e.g. `"2019 Honda"`, `"Honda"`, `"A 2019 car"`, `"A car"`. */
    fun summary(): String = when {
        year != null && make != null -> "$year $make"
        make != null -> make
        year != null -> "A $year car"
        else -> "A car"
    }
}

/**
 * Offline 17-character VIN normalizer, North American check-digit validator, WMI make decoder,
 * and model-year decoder (ported from `ios/Homefellow/Screens/Home/Add/VIN.swift`).
 *
 * WMI make lookups read directly from the single-source-of-truth `assets/lists/vehicles.json`
 * via [AssetLists.vehicles].
 */
object VinDecoder {
    private const val ALLOWED_CHARS = "0123456789ABCDEFGHJKLMNPRSTUVWXYZ"
    private const val YEAR_CODES = "ABCDEFGHJKLMNPRSTVWXY123456789"
    private val WEIGHTS = intArrayOf(8, 7, 6, 5, 4, 3, 2, 10, 0, 9, 8, 7, 6, 5, 4, 3, 2)

    private val TRANSLITERATION: Map<Char, Int> = mapOf(
        'A' to 1, 'B' to 2, 'C' to 3, 'D' to 4, 'E' to 5, 'F' to 6, 'G' to 7, 'H' to 8,
        'J' to 1, 'K' to 2, 'L' to 3, 'M' to 4, 'N' to 5, 'P' to 7, 'R' to 9,
        'S' to 2, 'T' to 3, 'U' to 4, 'V' to 5, 'W' to 6, 'X' to 7, 'Y' to 8, 'Z' to 9,
    )

    /** World Manufacturer Identifier (first 3 characters) to make name, loaded from `lists/vehicles.json`. */
    val WMI_MAKES: Map<String, String>
        get() = AssetLists.vehicles().vinMakes

    /**
     * Strips non-alphanumeric separators, uppercases, and returns the 17-character VIN,
     * or `null` if the length isn't 17 or it contains disallowed letters (`I`, `O`, `Q`).
     */
    fun normalize(raw: String): String? {
        val clean = buildString(17) {
            for (c in raw.uppercase()) {
                if (c.isLetterOrDigit()) append(c)
            }
        }
        if (clean.length != 17) return null
        if (!clean.all { it in ALLOWED_CHARS }) return null
        return clean
    }

    /**
     * Validates the 9th-position North American VIN check digit using the standard weighted modulo-11 formula.
     */
    fun checkDigitValid(vin: String): Boolean {
        val norm = normalize(vin) ?: return false
        var sum = 0
        for (i in 0 until 17) {
            val ch = norm[i]
            val value = if (ch in '0'..'9') {
                ch - '0'
            } else {
                TRANSLITERATION[ch] ?: return false
            }
            sum += value * WEIGHTS[i]
        }
        val remainder = sum % 11
        val expected = if (remainder == 10) 'X' else ('0' + remainder)
        return norm[8] == expected
    }

    /**
     * Decodes the model year from the 10th character (30-year cycle).
     * A letter in the 7th position indicates the 2010+ cycle; never returns a year past `thisYear + 1`.
     */
    fun decodeYear(vin: String, thisYear: Int = Year.now().value): Int? {
        val norm = normalize(vin) ?: return null
        val index = YEAR_CODES.indexOf(norm[9])
        if (index < 0) return null
        var year = 1980 + index
        if (norm[6].isLetter()) year += 30
        if (year > thisYear + 1) year -= 30
        return year
    }

    /** Looks up the manufacturer make from the VIN's 3-character World Manufacturer Identifier (WMI). */
    fun decodeMake(vin: String, context: Context? = null): String? {
        val norm = normalize(vin) ?: return null
        val table = AssetLists.vehicles(context).vinMakes
        return table[norm.substring(0, 3)]
    }

    /** Normalizes, validates check digit, and decodes make & year; returns `null` if invalid. */
    fun decode(raw: String, thisYear: Int = Year.now().value, context: Context? = null): DecodedVin? {
        val norm = normalize(raw) ?: return null
        if (!checkDigitValid(norm)) return null
        return DecodedVin(
            vin = norm,
            make = decodeMake(norm, context),
            year = decodeYear(norm, thisYear),
        )
    }

    /** Extracts valid 17-character VINs from arbitrary text (handles spaces or prefixes like `"VIN 5FN..."`). */
    fun findInText(text: String): List<String> {
        val words = text.uppercase().split(Regex("[^A-Z0-9]+")).filter { it.isNotEmpty() }
        val out = LinkedHashSet<String>()
        for (i in words.indices) {
            val sb = StringBuilder()
            val end = minOf(words.size, i + 4)
            for (j in i until end) {
                sb.append(words[j])
                if (sb.length > 17) break
                if (sb.length == 17) {
                    val v = normalize(sb.toString())
                    if (v != null && checkDigitValid(v)) out.add(v)
                }
            }
            val w = words[i]
            if (w.length > 17) {
                for (start in 0..(w.length - 17)) {
                    val v = normalize(w.substring(start, start + 17))
                    if (v != null && checkDigitValid(v)) out.add(v)
                }
            }
        }
        return out.toList()
    }
}
