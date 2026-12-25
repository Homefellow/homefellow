package org.homefellow.app.home

import java.time.LocalDate
import java.time.format.DateTimeParseException
import java.util.Locale
import org.homefellow.app.core.countField
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

/** Existing values remain visible. A new choice uses the first year offered by the household. */
internal data class RegistrationPlan(val due: LocalDate?, val years: List<Int>, val months: List<Month>) {
    data class Month(val month: Int, val firstYear: Int) {
        fun accepts(year: Int) = year >= firstYear

        fun selection(year: Int?) =
            String.format(Locale.ROOT, "%04d-%02d", year?.takeIf(::accepts) ?: firstYear, month)
    }

    fun choice(month: Int?) = months.singleOrNull { it.month == month }

    companion object {
        fun decode(reply: JSONObject): RegistrationPlan {
            val raw = reply.optJSONArray("years") ?: unreadable("years")
            val years = List(raw.length()) { index ->
                (raw.opt(index) as? Int)?.takeIf { it in 0..9999 } ?: unreadable("years")
            }
            val months = reply.rows("months").map {
                val month = it.countField("month").takeIf { n -> n in 1L..12L } ?: unreadable("month")
                val year = it.countField("first_year").takeIf { n -> n <= 9999 } ?: unreadable("first_year")
                Month(month.toInt(), year.toInt())
            }
            if (!reply.has("due")) unreadable("due")
            val due = try {
                if (reply.isNull("due")) null else LocalDate.parse(reply.textField("due"))
            } catch (_: DateTimeParseException) {
                unreadable("due")
            }
            return RegistrationPlan(due, years, months)
        }
    }
}

/** Only choosing a month or a year changes the value passed to Save.
 * Keep a full, previously saved date intact while displaying the picker. */
internal data class RegistrationSelection(val value: String?, val yearOnly: Int? = null) {
    val month = value?.substringAfter('-', "")?.take(2)?.toIntOrNull()
    val year = value?.take(4)?.toIntOrNull() ?: yearOnly

    fun choose(option: RegistrationPlan.Month) =
        RegistrationSelection(if (option.month == month) null else option.selection(year))

    fun choose(year: Int, plan: RegistrationPlan, editing: Boolean): RegistrationSelection {
        val selected = plan.choice(month)
        if (selected == null && editing) return this
        if (selected == null || (!editing && !selected.accepts(year))) return RegistrationSelection(null, year)
        return RegistrationSelection(selected.selection(year))
    }
}
