package org.homefellow.app.home

import java.time.LocalDate
import org.homefellow.app.today.TodoLength
import org.homefellow.app.today.TodoTiming

/** Rough "how long ago" timing options for smart appliance maintenance reminders (matches iOS `HowLongAgo`). */
enum class HowLongAgo(val label: String) {
    ThisMonth("This month"),
    OneToThree("1 to 3 months ago"),
    ThreeToSix("3 to 6 months ago"),
    ThisYear("This year"),
    LastYear("Last year"),
    Longer("Longer ago"),
    Never("Never"),
    DontKnow("Don't know");

    companion object {
        val monthsOptions = listOf(ThisMonth, OneToThree, ThreeToSix, Longer, DontKnow)
        val yearsOptions = listOf(ThisYear, LastYear, Longer, DontKnow)

        /** "When was it last flushed?" (iOS: this year, longer ago, never, don't know). */
        val flushOptions = listOf(ThisYear, Longer, Never, DontKnow)
    }
}

/** Choices for the appliance controls. */
object ApplianceScheduleLogic {
    fun filterPlaces(detail: String?): List<String> = ApplianceCare.filterPlaces[detail.orEmpty()].orEmpty()
    val FILTER_SIZES = ApplianceCare.filterSizes
    val BATTERY_TYPES = listOf("9-volt" to "9-volt", "AA" to "AA", "sealed" to "Sealed, lasts 10 years")
    val WATER_HEATER_FUELS = listOf("gas" to "Gas", "electric" to "Electric", "propane" to "Propane", "oil" to "Oil")
}

/** Only answers from the active kind are submitted. */
data class ApplianceAnswers(
    val kind: String,
    /** The name as said ("The furnace", "Basement fridge"). */
    val name: String,
    val filterLast: HowLongAgo? = null,
    val filterSize: String = "",
    val alarmCount: String = "",
    val batteryType: String? = null,
    val batteriesLast: HowLongAgo? = null,
    val remindAboutTests: Boolean = false,
    val flushedLast: HowLongAgo? = null,
    val fridgeHasWaterFilter: Boolean? = null,
    val fridgeFilterLast: HowLongAgo? = null,
    val waterFilterModel: String = "",
    val filterInterval: Int? = null,
    val filterLocation: String = "",
) {
    internal fun choices(today: LocalDate): ApplianceChoices = when (kind) {
        "furnace", "air_conditioner" -> ApplianceChoices(today, filterLast, filterInterval)
        "fridge" -> ApplianceChoices(today, fridgeFilterLast, filterInterval)
        "smoke_alarm" -> ApplianceChoices(today, batteriesLast, monthlyTests = remindAboutTests)
        "water_heater" -> ApplianceChoices(today, flushedLast)
        else -> ApplianceChoices(today)
    }

    val filterLabel: String? get() = when (kind) {
        "fridge" -> "Water filter"
        "furnace", "air_conditioner" -> "Air filter"
        else -> null
    }

    val filterMonths: Int get() = filterInterval ?: if (kind == "fridge") ApplianceCare.waterMonths else ApplianceCare.airMonths

    val filterPart: String? get() = when (kind) {
        "furnace", "air_conditioner" -> filterSize
        "fridge" -> waterFilterModel.takeIf { fridgeHasWaterFilter == true }
        else -> null
    }?.trim()?.takeIf { it.isNotEmpty() }

    fun filterDetails(): Map<String, Any> = buildMap {
        if (kind == "fridge" && fridgeHasWaterFilter != null) put("has_water_filter", fridgeHasWaterFilter)
        filterPart?.let { put(if (kind == "fridge") "water_filter_model" else "filter_size", it) }
        if (filterLabel != null && (kind != "fridge" || fridgeHasWaterFilter == true) && filterLocation.isNotBlank()) {
            put(if (kind == "fridge") "water_filter_location" else "filter_location", filterLocation.trim())
        }
    }
}

/** The line and the save share the returned recurrence, first date and note. */
internal data class ApplianceReminder(
    val title: String,
    val note: String?,
    val step: PlannedReminder,
) {
    fun todo(): Map<String, Any?> = buildMap {
        put("title", title)
        put("timing", TodoTiming.Repeats(step.every, step.firstDue).toCoreMap())
        note?.let { put("note", it) }
    }

    val line: String get() {
        val every = step.every
        val first = HomeFormatter.formatPartialDate(step.firstDue.toString())
        val often = when {
            every.count == 1 && every.unit == TodoLength.Unit.Months -> "Once a month"
            every.count == 1 && every.unit == TodoLength.Unit.Years -> "Once a year"
            else -> HomeFormatter.lengthWords(every)
        }
        val part = note?.removePrefix("Filter: ")
        val extra = when {
            note == null -> "."
            step.task == ApplianceTask.WaterFilter -> ". Filter code $part."
            step.task == ApplianceTask.AirFilter -> ", with a $part filter to buy."
            else -> ": $note."
        }
        return "$often, first on $first$extra"
    }
}

internal fun ApplianceAnswers.reminder(step: PlannedReminder): ApplianceReminder {
    val lowerName = name.trim().let { if (it.startsWith("The ")) "the " + it.removePrefix("The ") else it }
    return when (step.task) {
        ApplianceTask.AirFilter, ApplianceTask.WaterFilter -> {
            val filter = if (step.task == ApplianceTask.WaterFilter) "water filter" else "filter"
            val owner = HomeFormatter.possessive(lowerName)
            ApplianceReminder("Change $owner $filter", filterPart?.let { "Filter: $it" }, step)
        }
        ApplianceTask.Batteries -> {
            val what = listOfNotNull(
                alarmCount.trim().takeIf { it.isNotEmpty() },
                batteryType?.takeIf { it.isNotEmpty() },
            ).joinToString(" ")
            val note = what.takeIf { it.isNotEmpty() }?.let { "$it batteries" }
            ApplianceReminder("Change the smoke alarm batteries", note, step)
        }
        ApplianceTask.AlarmTest -> ApplianceReminder("Test the smoke alarms", null, step)
        ApplianceTask.Flush -> ApplianceReminder("Flush $lowerName", null, step)
    }
}
