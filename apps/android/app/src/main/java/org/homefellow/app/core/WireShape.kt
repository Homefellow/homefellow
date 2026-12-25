package org.homefellow.app.core

import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.MonthDay
import java.time.YearMonth
import java.time.format.DateTimeParseException
import org.json.JSONArray
import org.json.JSONObject

internal typealias WireCheck = (Any) -> Boolean

/** Generated field checks guard a typed request before the call and a typed receipt
 * before projection. Additional reply fields remain compatible with V1 readers. */
internal class WireShape(
    private val input: WireCheck,
    private val output: WireCheck,
    private val secret: String? = null,
    private val allowsError: Boolean = false,
) {
    fun requireRequest(value: JSONObject) {
        if (!input(value)) throw CoreRefusal(RefusalCode.BadArgument.wire, "Invalid command fields", null)
    }

    fun acceptsSuccess(value: JSONObject): Boolean {
        if (value.opt("ok") != true || (!allowsError && value.has("error")) ||
            value.has("repeated") && !WireAtom.readFlag(value.opt("repeated") ?: return false)
        ) return false
        if (secret != null) {
            val withheld = value.opt("secret_withheld") == true
            if (withheld == value.has(secret) || withheld && value.opt("repeated") != true) return false
        }
        return output(value)
    }
}

internal enum class Presence { Required, Nullable, Optional, Maybe, Default, Replace, Legacy }

internal class WireFields(private val fields: JSONObject) {
    fun alternatives(keys: List<String>, reset: Boolean): Boolean {
        val count = keys.count { !fields.isNull(it) }
        return count == 1 || (count == 0 && reset)
    }

    fun check(key: String, test: WireCheck, mode: Presence, many: Boolean = false): Boolean {
        val value = fields.opt(key) ?: return mode != Presence.Required && mode != Presence.Nullable
        if (value === JSONObject.NULL) return mode == Presence.Nullable || mode == Presence.Maybe || mode == Presence.Replace
        if (!many) return test(value)
        return value is JSONArray && (0 until value.length()).all { test(value.get(it)) }
    }
}

/** Wire kinds only. Semantic validation and permissions stay in Rust. No
 * JSONObject optString/optLong coercion, especially for ids and booleans. */
internal object WireAtom {
    private val token = Regex("[A-Za-z0-9_-]{1,64}")
    private val length = Regex("P[1-9][0-9]{0,3}[DWMY]")
    private fun hex(v: Any, n: Int) = v is String && v.length == n && v.all { it in '0'..'9' || it in 'a'..'f' }
    private fun number(v: Any) = when (v) {
        is Long -> v
        is Int -> v.toLong()
        else -> null
    }

    fun readFlag(v: Any) = v is Boolean
    fun readYes(v: Any) = v == true
    fun readNo(v: Any) = v == false
    fun readInteger(v: Any) = number(v) != null
    fun readNatural(v: Any) = (number(v) ?: -1) >= 0
    fun readPositive(v: Any) = (number(v) ?: -1) > 0
    fun readUint(v: Any) = (number(v) ?: -1) in 0L..0xffffffffL
    fun readHour(v: Any) = (number(v) ?: -1) in 0L..23L
    fun readMinute(v: Any) = (number(v) ?: -1) in 0L..59L
    fun readText(v: Any) = v is String
    fun readNonempty(v: Any) = v is String && v.isNotEmpty()
    fun readRowId(v: Any) = hex(v, 32)
    fun readEntryId(v: Any) = hex(v, 32)
    fun readDeliveryId(v: Any) = v is String && v.matches(token)
    fun readRevision(v: Any) = hex(v, 64)
    fun readDigest(v: Any) = hex(v, 64)
    fun readDistanceUnit(v: Any) = v == "mi" || v == "km"
    fun readLength(v: Any) = v is String && v.matches(length)
    fun readNumber(v: Any) = v is Number && v.toDouble().isFinite()
    fun readEmptyList(v: Any) = v is JSONArray && v.length() == 0
    fun readLookupResult(v: Any) = v is JSONObject || v is JSONArray
    fun only(v: Any, keys: Set<String>) = v is JSONObject && v.keys().asSequence().all { it in keys }
    fun readNullValue(v: Any) = v === JSONObject.NULL
    fun readDictionary(v: Any, test: WireCheck) = v is JSONObject && v.keys().asSequence().all { test(v.get(it)) }
    fun readArray(v: Any, test: WireCheck) = v is JSONArray && (0 until v.length()).all { test(v.get(it)) }
    fun readGap(v: Any) = v is JSONArray && v.length() == 2 && readNatural(v.get(0)) && readNatural(v.get(1))
    fun readDiagnostic(v: Any) = v !== JSONObject.NULL

    private inline fun date(v: Any, parse: (String) -> Boolean): Boolean = try {
        v is String && parse(v)
    } catch (_: DateTimeParseException) {
        false
    }

    fun readDay(v: Any) = date(v) { it.length == 10 && LocalDate.parse(it).year >= 0 }
    fun readWall(v: Any) = date(v) { it.length == 16 && LocalDateTime.parse(it).year >= 0 }
    fun readMoment(v: Any) = date(v) { it.length == 24 && it.endsWith("Z") && Instant.parse(it).nano % 1_000_000 == 0 }
    fun readPartialDate(v: Any) = date(v) {
        when (it.length) {
            4 -> it.all { ch -> ch in '0'..'9' }
            7 -> if (it.startsWith("--")) MonthDay.parse(it).dayOfMonth > 0 else YearMonth.parse(it).year >= 0
            else -> readDay(it)
        }
    }
}
