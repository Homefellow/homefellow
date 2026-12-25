package org.homefellow.app.design

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLocale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.Month
import java.time.YearMonth
import java.time.format.TextStyle
import java.util.Locale

/** Which components are optional in [DateWheels] (matching iOS `DateDraft.Mode`). */
enum class DateWheelMode {
    /** Exact date (`YYYY-MM-DD`). */
    Full,
    /** Birthday: month & day required, year optional (`YYYY-MM-DD` or `--MM-DD`). */
    YearOptional,
    /** Installed / acquired date: year required, month & day optional (`YYYY`, `YYYY-MM`, or `YYYY-MM-DD`). */
    DayOptional,
    /** Any partial or full date (`YYYY`, `YYYY-MM`, `--MM-DD`, or `YYYY-MM-DD`). */
    AnyDate;

    companion object {
        fun fromValueKind(kind: String?): DateWheelMode = when (kind) {
            "day_year_optional" -> YearOptional
            "day_optional" -> DayOptional
            "any_date" -> AnyDate
            else -> Full
        }
    }
}

/**
 * Editable partial-date draft matching core's date formats (`YYYY-MM-DD`, `--MM-DD`, `YYYY-MM`, `YYYY`)
 * and iOS `DateDraft` in `apps/ios/Design/DateWheels.swift`.
 */
data class DateDraft(
    val year: Int? = null,
    val month: Int? = null,
    val day: Int? = null,
) {
    fun clampedDay(): Int? {
        val d = day ?: return null
        val m = month ?: return null
        val max = daysInMonth(year, m)
        return d.coerceIn(1, max)
    }

    /** Formats this draft into a canonical core date string, or `null` if empty/incomplete for [mode]. */
    fun toWire(mode: DateWheelMode): String? {
        val y = year
        val m = month?.coerceIn(1, 12)
        val d = if (m != null) clampedDay() else null
        return when (mode) {
            DateWheelMode.Full -> {
                if (y != null && m != null && d != null) "%04d-%02d-%02d".format(Locale.US, y, m, d) else null
            }
            DateWheelMode.YearOptional -> {
                if (m != null && d != null) {
                    if (y != null) "%04d-%02d-%02d".format(Locale.US, y, m, d)
                    else "--%02d-%02d".format(Locale.US, m, d)
                } else {
                    null
                }
            }
            DateWheelMode.DayOptional -> {
                when {
                    y != null && m != null && d != null -> "%04d-%02d-%02d".format(Locale.US, y, m, d)
                    y != null && m != null -> "%04d-%02d".format(Locale.US, y, m)
                    y != null -> "%04d".format(Locale.US, y)
                    else -> null
                }
            }
            DateWheelMode.AnyDate -> {
                when {
                    y != null && m != null && d != null -> "%04d-%02d-%02d".format(Locale.US, y, m, d)
                    y != null && m != null -> "%04d-%02d".format(Locale.US, y, m)
                    y == null && m != null && d != null -> "--%02d-%02d".format(Locale.US, m, d)
                    y != null -> "%04d".format(Locale.US, y)
                    else -> null
                }
            }
        }
    }

    companion object {
        fun daysInMonth(year: Int?, month: Int): Int {
            // Leap year 2000 allows Feb 29 when year is omitted (e.g. --02-29 birthday).
            val safeYear = year ?: 2000
            return YearMonth.of(safeYear, month.coerceIn(1, 12)).lengthOfMonth()
        }

        fun parse(raw: String?): DateDraft {
            val t = raw?.trim().orEmpty()
            if (t.isEmpty()) return DateDraft()
            // --MM-DD
            if (t.startsWith("--") && t.length >= 7) {
                val m = t.substring(2, 4).toIntOrNull()?.takeIf { it in 1..12 }
                val d = t.substring(5, 7).toIntOrNull()?.takeIf { it in 1..31 }
                return DateDraft(year = null, month = m, day = d)
            }
            val parts = t.split('-')
            val y = parts.getOrNull(0)?.toIntOrNull()?.takeIf { it in 1850..2150 }
            val m = parts.getOrNull(1)?.toIntOrNull()?.takeIf { it in 1..12 }
            val d = parts.getOrNull(2)?.take(2)?.toIntOrNull()?.takeIf { it in 1..31 }
            return DateDraft(year = y, month = m, day = d)
        }
    }
}

/**
 * Calm 3-column Month / Day / Year selector for exact and partial dates (parity with iOS `DateWheels`),
 * allowing users to pick `"March 14"` (no year), `"June 2021"` (no day), or `"2019"` (year only) natively.
 */
@Composable
fun DateWheels(
    draft: DateDraft,
    mode: DateWheelMode,
    onDraftChange: (DateDraft) -> Unit,
    modifier: Modifier = Modifier,
    years: List<Int> = remember {
        val current = LocalDate.now().year
        ((current + 15) downTo 1900).toList()
    },
) {
    val allowNoYear = mode == DateWheelMode.YearOptional || mode == DateWheelMode.AnyDate
    val allowNoMonth = mode == DateWheelMode.DayOptional || mode == DateWheelMode.AnyDate
    val allowNoDay = mode == DateWheelMode.DayOptional || mode == DateWheelMode.AnyDate
    val locale = LocalLocale.current.platformLocale
    val maxDay = draft.month?.let { DateDraft.daysInMonth(draft.year, it) } ?: 31

    val month: @Composable (Modifier) -> Unit = { field ->
        WheelColumn(
            label = "Month",
            value = draft.month?.let { Month.of(it).getDisplayName(TextStyle.FULL, locale) } ?: if (allowNoMonth) "No month" else "Choose",
            modifier = field,
            options = buildList {
                if (allowNoMonth) add(null to "No month")
                for (m in 1..12) {
                    add(m to Month.of(m).getDisplayName(TextStyle.FULL, locale))
                }
            },
            onSelect = { m ->
                val clampedDay = if (m == null) null else draft.day?.coerceAtMost(DateDraft.daysInMonth(draft.year, m))
                onDraftChange(draft.copy(month = m, day = clampedDay))
            },
        )
    }
    val day: @Composable (Modifier) -> Unit = { field ->
        WheelColumn(
            label = "Day",
            value = draft.day?.toString() ?: if (allowNoDay) "No day" else "Choose",
            modifier = field,
            enabled = draft.month != null,
            options = buildList {
                if (allowNoDay) add(null to "No day")
                for (d in 1..maxDay) add(d to d.toString())
            },
            onSelect = { d ->
                onDraftChange(draft.copy(day = d))
            },
        )
    }
    val year: @Composable (Modifier) -> Unit = { field ->
        WheelColumn(
            label = "Year",
            value = draft.year?.toString() ?: if (allowNoYear) "No year" else "Choose",
            modifier = field,
            options = buildList {
                if (allowNoYear) add(null to "No year")
                years.forEach { y -> add(y to y.toString()) }
            },
            onSelect = { y ->
                val clampedDay = if (draft.month != null && draft.day != null) {
                    draft.day.coerceAtMost(DateDraft.daysInMonth(y, draft.month))
                } else {
                    draft.day
                }
                onDraftChange(draft.copy(year = y, day = clampedDay))
            },
        )
    }
    // Each dropdown has a fixed trailing icon. Give the month its own line
    // on phones, and the other components a full line at large text sizes.
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val scale = LocalDensity.current.fontScale.coerceAtLeast(1f)
        if (maxWidth >= 480.dp * scale) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                month(Modifier.weight(1.35f))
                day(Modifier.weight(1f))
                year(Modifier.weight(1.1f))
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                month(Modifier.fillMaxWidth())
                if (this@BoxWithConstraints.maxWidth >= 296.dp * scale) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        day(Modifier.weight(1f))
                        year(Modifier.weight(1f))
                    }
                } else {
                    day(Modifier.fillMaxWidth())
                    year(Modifier.fillMaxWidth())
                }
            }
        }
    }
}

/** One of the date's three picks: Material's exposed dropdown, labelled, its choices in a menu under it. */
@Composable
private fun <T> WheelColumn(
    label: String,
    value: String,
    options: List<Pair<T, String>>,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    var expanded by remember { mutableStateOf(false) }
    ExposedPickField(
        value = value,
        expanded = expanded,
        onExpandedChange = { expanded = it },
        modifier = modifier,
        label = label,
        enabled = enabled,
        menuModifier = Modifier.heightIn(max = 320.dp),
    ) {
        options.forEach { (opt, title) ->
            DropdownMenuItem(
                text = { Text(title, style = Look.body) },
                onClick = {
                    expanded = false
                    onSelect(opt)
                },
            )
        }
    }
}
