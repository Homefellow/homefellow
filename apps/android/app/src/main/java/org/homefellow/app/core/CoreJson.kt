package org.homefellow.app.core

import org.json.JSONArray
import org.json.JSONObject

/** JSON helpers shared across the app's feature modules. */
fun JSONArray.jsonObjects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }

fun JSONArray.stringList(): List<String> = (0 until length()).mapNotNull { i ->
    if (isNull(i)) null else optString(i)
}

fun JSONObject.nullableString(key: String): String? =
    if (!has(key) || isNull(key)) null else optString(key)

fun JSONObject.nonBlankString(key: String): String? =
    nullableString(key)?.trim()?.takeIf { it.isNotEmpty() }

fun JSONObject.optIntOrNull(key: String): Int? =
    if (!has(key) || isNull(key)) null else runCatching { getInt(key) }.getOrNull()

fun JSONObject.optLongOrNull(key: String): Long? =
    if (!has(key) || isNull(key)) null else runCatching { getLong(key) }.getOrNull()

fun JSONObject.optBoolOrNull(key: String): Boolean? =
    if (!has(key) || isNull(key)) null else runCatching { getBoolean(key) }.getOrNull()

fun JSONObject.stringMap(): Map<String, String> {
    val out = LinkedHashMap<String, String>()
    val it = keys()
    while (it.hasNext()) {
        val k = it.next()
        val v = nullableString(k)
        if (v != null) out[k] = v
    }
    return out
}


/** Use strict reads for command results. Android's optString/Long/Boolean coerce other JSON types. */
internal fun unreadable(field: String): Nothing =
    throw CoreRefusal(RefusalCode.Unreadable.wire, "Invalid reply field $field", null)

internal fun JSONObject.textField(key: String): String =
    (opt(key) as? String)?.takeIf { it.isNotBlank() } ?: unreadable(key)

internal fun JSONObject.revisionField(key: String): String = textField(key).also {
    if (it.length != 64 || it.any { ch -> ch !in '0'..'9' && ch !in 'a'..'f' }) unreadable(key)
}

internal fun JSONObject.flagField(key: String): Boolean =
    opt(key) as? Boolean ?: unreadable(key)

internal fun JSONObject.countField(key: String): Long {
    val count = when (val value = opt(key) ?: unreadable(key)) {
        is Int -> value.toLong()
        is Long -> value
        else -> unreadable(key)
    }
    return count.takeIf { it >= 0 } ?: unreadable(key)
}

internal fun JSONObject.optionalText(key: String): String? {
    if (isNull(key)) return null
    return (opt(key) as? String ?: unreadable(key)).takeIf { it.isNotBlank() }
}

internal fun JSONObject.rows(key: String): List<JSONObject> {
    val rows = optJSONArray(key) ?: unreadable(key)
    return List(rows.length()) { index -> rows.optJSONObject(index) ?: unreadable(key) }
}
