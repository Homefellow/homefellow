package org.homefellow.app.family

import java.time.Instant
import java.time.LocalDate
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.countField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.revisionField
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

/** The device's own reading, also used for Today, the Family Screen and reward notices. */
internal object ChoreChart {
    fun on(day: LocalDate) = CoreRead(CoreOperation.Chores, mapOf("on" to day.toString())) { reply ->
        val chart = ChoresJson.parseChoresDay(reply)
        if (chart.on != day) unreadable("on")
        val definitions = chart.chores.associateBy { it.id }
        for (job in chart.chores) job.target()
        for (child in chart.children) {
            child.goal?.revision()
            for (row in child.chores) {
                val job = definitions[row.chore] ?: unreadable("chore")
                if (row.target() != job.target() || child.child !in job.forWhom) unreadable("chore")
            }
        }
        chart.family?.revision()
        chart
    }
}

/** Older readings can be displayed. Only a complete current chart can create a change. */
internal data class ChoreTarget(val id: String, val revision: String)

internal fun ChoreToday.target() = ChoreTarget(chore, editRevision ?: unreadable("edit_revision"))
internal fun ChoreDefinition.target() = ChoreTarget(id, editRevision ?: unreadable("edit_revision"))
internal fun ChoreGoal.revision() = editRevision ?: unreadable("edit_revision")

object ChoresJson {
    private fun JSONObject.number(key: String, range: IntRange = 0..Int.MAX_VALUE): Int =
        countField(key).takeIf { it in range }?.toInt() ?: unreadable(key)

    private fun JSONObject.version() = if (has("edit_revision")) revisionField("edit_revision") else null

    private fun <T> JSONObject.record(key: String, decode: (JSONObject) -> T): T? = when {
        isNull(key) -> null
        else -> decode(optJSONObject(key) ?: unreadable(key))
    }

    private fun <T> JSONObject.records(key: String, id: String, decode: (JSONObject) -> T): List<T> {
        val seen = mutableSetOf<String>()
        return rows(key).map { row ->
            if (!seen.add(row.textField(id))) unreadable(id)
            decode(row)
        }
    }

    fun parseChoresDay(reply: JSONObject): ChoresDay {
        val chart = reply.optJSONObject("chores") ?: unreadable("chores")
        val date = runCatching { LocalDate.parse(chart.textField("on")) }.getOrNull() ?: unreadable("on")
        return ChoresDay(
            on = date,
            children = chart.records("children", "child", ::child),
            family = chart.record("family") { goal(it, null) },
            chores = chart.records("chores", "id", ::definition),
        )
    }

    private fun child(row: JSONObject): ChildChores {
        val id = row.textField("child")
        val stars = row.number("stars")
        val chores = row.records("chores", "chore", ::daily)
        val left = row.number("left")
        val goal = row.record("goal") { goal(it, id) }
        if (left != chores.count { it.done == null }) unreadable("left")
        if (goal != null && goal.have != stars) unreadable("have")
        return ChildChores(
            id, row.optionalText("name").orEmpty(), row.optionalText("picture"), row.optionalText("colour"),
            stars, chores, left, goal,
        )
    }

    private fun daily(row: JSONObject) = ChoreToday(
        chore = row.textField("chore"),
        title = row.textField("title"),
        icon = row.optionalText("icon") ?: "star",
        stars = row.number("stars", 1..3),
        days = row.number("days", 1..ChoreSchedule.EVERY_DAY),
        done = row.record("done") { tick ->
            ChoreTick(
                id = tick.textField("id"),
                entry = tick.textField("entry"),
                at = runCatching { Instant.parse(tick.textField("at")) }.getOrNull() ?: unreadable("at"),
                by = tick.optionalText("by"),
                screen = tick.optionalText("screen"),
                device = tick.optionalText("device"),
                stars = tick.number("stars", 1..3),
            )
        },
        editRevision = row.version(),
    )

    private fun goal(row: JSONObject, child: String?): ChoreGoal {
        if (!row.has("child") || row.optionalText("child") != child) unreadable("child")
        return ChoreGoal(
            reward = row.textField("reward"),
            title = row.textField("title"),
            icon = row.optionalText("icon"),
            stars = row.number("stars", 1..ChoresActions.MAX_REWARD_STARS),
            have = row.number("have"),
            reached = row.flagField("reached"),
            child = child,
            editRevision = row.version(),
        )
    }

    private fun definition(row: JSONObject): ChoreDefinition {
        val kids = row.optJSONArray("for_whom") ?: unreadable("for_whom")
        return ChoreDefinition(
            id = row.textField("id"),
            title = row.textField("title"),
            icon = row.optionalText("icon") ?: "star",
            days = row.number("days", 1..ChoreSchedule.EVERY_DAY),
            stars = row.number("stars", 1..3),
            forWhom = List(kids.length()) {
                (kids.opt(it) as? String)?.takeIf(String::isNotBlank) ?: unreadable("for_whom")
            },
            editRevision = row.version(),
        )
    }
}
