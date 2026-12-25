package org.homefellow.app.home

import android.content.Context
import java.time.LocalDate
import org.json.JSONArray
import org.json.JSONObject

/** Local per-device question pacing memory (skipped IDs + 3 answered per day, matching iOS `HomeQuestionMemory`). */
data class HomeQuestionMemory(
    val skipped: List<String> = emptyList(),
    val day: String = "",
    val put: Int = 0,
) {
    fun mayAsk(today: LocalDate): Boolean = day != today.toString() || put < PER_DAY

    fun withSkipped(id: String): HomeQuestionMemory =
        copy(skipped = skipped.filterNot { it == id } + id)

    fun withAnswered(id: String, today: LocalDate): HomeQuestionMemory {
        val todayStr = today.toString()
        val nextPut = if (day == todayStr) put + 1 else 1
        return HomeQuestionMemory(
            skipped = skipped.filterNot { it == id },
            day = todayStr,
            put = nextPut,
        )
    }

    companion object {
        const val PER_DAY: Int = 3
    }
}

/** SharedPreferences persistence for [HomeQuestionMemory]. */
object HomeQuestionMemoryStore {
    private const val PREFS = "homefellow_home_questions"
    private const val KEY = "memory_json"

    fun load(context: Context): HomeQuestionMemory {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, null)
            ?: return HomeQuestionMemory()
        return runCatching {
            val o = JSONObject(raw)
            val arr = o.optJSONArray("skipped")
            val skipped = if (arr != null) {
                (0 until arr.length()).mapNotNull { i -> arr.optString(i).takeIf { it.isNotBlank() } }
            } else {
                emptyList()
            }
            if (skipped.size > 100) HomeQuestionMemory()
            else HomeQuestionMemory(
                skipped = skipped,
                day = o.optString("day", ""),
                put = o.optInt("put", 0),
            )
        }.getOrDefault(HomeQuestionMemory())
    }

    fun save(context: Context, memory: HomeQuestionMemory) {
        val o = JSONObject().apply {
            put("skipped", JSONArray(memory.skipped))
            put("day", memory.day)
            put("put", memory.put)
        }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY, o.toString())
            .apply()
    }
}
