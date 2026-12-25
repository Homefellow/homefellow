package org.homefellow.app.home

import java.time.LocalDate
import java.time.format.DateTimeParseException
import org.homefellow.app.core.revisionField
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.homefellow.app.today.TodoLength
import org.json.JSONObject

/** No last answer means off. An explicit Unknown asks for a first date. */
internal data class ApplianceChoices(
    val today: LocalDate,
    val last: HowLongAgo? = null,
    val filterMonths: Int? = null,
    val monthlyTests: Boolean = false,
) {
    fun fields() = buildMap<String, Any> {
        put("today", today.toString())
        last?.let {
            put("last", when (it) {
                HowLongAgo.ThisMonth -> "this_month"
                HowLongAgo.OneToThree -> "one_to_three"
                HowLongAgo.ThreeToSix -> "three_to_six"
                HowLongAgo.ThisYear -> "this_year"
                HowLongAgo.LastYear -> "last_year"
                HowLongAgo.Longer -> "longer"
                HowLongAgo.Never -> "never"
                HowLongAgo.DontKnow -> "unknown"
            })
        }
        filterMonths?.let { put("filter_months", it) }
        put("monthly_tests", monthlyTests)
    }
}

internal enum class ApplianceTask(val wire: String) {
    AirFilter("air_filter"), WaterFilter("water_filter"), Batteries("batteries"), AlarmTest("alarm_test"), Flush("flush")
}

internal enum class CareReason(val wire: String) {
    Estimate("estimate"), Unknown("unknown"), DueSoon("due_soon"), MonthlyTest("monthly_test")
}

internal enum class CareState(val wire: String) {
    Planned("planned"), Off("off"), Unanswered("unanswered"), NoFilter("no_filter"),
    Sealed("sealed"), NoTank("no_tank"), Unsupported("unsupported")
}

internal data class PlannedReminder(
    val task: ApplianceTask,
    val firstDue: LocalDate,
    val every: TodoLength,
    val reason: CareReason,
)

internal data class AppliancePlan(
    val revision: String,
    val state: CareState,
    val tasks: List<PlannedReminder>,
) {
    companion object {
        fun decode(reply: JSONObject): AppliancePlan {
            val tasks = reply.rows("tasks").map { row ->
                val date = try {
                    LocalDate.parse(row.textField("first_due"))
                } catch (_: DateTimeParseException) {
                    unreadable("first_due")
                }
                PlannedReminder(
                    ApplianceTask.entries.singleOrNull { it.wire == row.textField("task") } ?: unreadable("task"),
                    date,
                    TodoLength.parse(row.textField("every")) ?: unreadable("every"),
                    CareReason.entries.singleOrNull { it.wire == row.textField("reason") } ?: unreadable("reason"),
                )
            }
            val state = CareState.entries.singleOrNull { it.wire == reply.textField("state") } ?: unreadable("state")
            if ((state == CareState.Planned) != tasks.isNotEmpty()) unreadable("tasks")
            return AppliancePlan(reply.revisionField("revision"), state, tasks)
        }
    }
}
