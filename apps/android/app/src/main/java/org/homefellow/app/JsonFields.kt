package org.homefellow.app

import org.json.JSONArray
import org.json.JSONObject

fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }

fun JSONObject.optNullable(key: String): String? = if (isNull(key)) null else optString(key)
