package org.homefellow.app.home

import androidx.compose.runtime.mutableStateMapOf
import org.homefellow.app.core.ClientLimits

/** The protocol stores exact integers. An empty input is a deliberate clear, an incomplete number stays editable. */
internal fun detailNumber(text: String): Long? = text.trim().toLongOrNull()
    ?.takeIf { it in -ClientLimits.MAX_SAFE_INTEGER..ClientLimits.MAX_SAFE_INTEGER }

/** Keep the page's original answers and choice of controls together until the user saves. */
internal class EntityEditDraft(details: List<HomeDetail>) {
    private sealed interface Answer {
        data class Text(val text: String) : Answer
        data class Count(val number: Long) : Answer
        data class YesNo(val flag: Boolean) : Answer
        data class Incomplete(val text: String) : Answer
    }

    private val kinds = details.associate { it.id to it.valueKind }
    private val original = details.associate { detail ->
        detail.id to when (val value = detail.rawValue) {
            is String -> value.trim().takeIf { it.isNotBlank() }?.let { Answer.Text(it) }
            is Boolean -> Answer.YesNo(value)
            is Int -> Answer.Count(value.toLong())
            is Long -> Answer.Count(value)
            else -> null
        }
    }
    private val answers = mutableStateMapOf<String, Answer?>().apply { putAll(original) }

    val changed get() = original.any { (id, before) -> answers[id] != before }
    val incomplete get() = answers.values.any { it is Answer.Incomplete }
    fun invalid(id: String) = answers[id] is Answer.Incomplete

    operator fun get(id: String): String? = when (val value = answers[id]) {
        is Answer.Text -> value.text
        is Answer.Count -> value.number.toString()
        is Answer.Incomplete -> value.text
        is Answer.YesNo -> if (value.flag) "Yes" else "No"
        null -> null
    }

    fun flag(id: String) = (answers[id] as? Answer.YesNo)?.flag

    fun answer(id: String, flag: Boolean?) {
        require(kinds[id] == "yes_no")
        answers[id] = flag?.let { Answer.YesNo(it) }
    }

    operator fun set(id: String, input: String?) {
        val kind = kinds[id] ?: return
        require(kind != "yes_no")
        answers[id] = when {
            input.isNullOrBlank() -> null
            id == "panel_count" && EnergyField.invalidCount(input) -> Answer.Incomplete(input)
            kind == "number" -> detailNumber(input)?.let { Answer.Count(it) } ?: Answer.Incomplete(input)
            else -> Answer.Text(input)
        }
    }

    /** The field catalog selects the wire keys. A page with an unfinished answer has no valid save. */
    fun plan(type: HomeEntityType): EditPlan.Plan {
        fun wire(input: Map<String, Answer?>) = input.mapValues { (_, value) ->
            when (value) {
                is Answer.Text -> value.text
                is Answer.Count -> value.number
                is Answer.YesNo -> value.flag
                is Answer.Incomplete -> throw IllegalArgumentException("Please enter a whole number.")
                null -> null
            }
        }
        return EditPlan.plan(type, wire(original), wire(answers), kinds.keys.toList())
    }
}
