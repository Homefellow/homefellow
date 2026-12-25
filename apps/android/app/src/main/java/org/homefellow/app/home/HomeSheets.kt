package org.homefellow.app.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CalendarMonth
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import org.homefellow.app.design.Space
import org.homefellow.app.design.DateDraft
import org.homefellow.app.design.DateWheelMode
import org.homefellow.app.design.DateWheels
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.sheetTopEdge

@Composable
internal fun homeTextFieldColors() = org.homefellow.app.design.fieldColors()

/**
 * A sheet over the screen: on a phone it rises from the foot; on a tablet it's a card in the middle, no wider than
 * a readable column (as the iPad draws its sheets).
 */
@Composable
internal fun ModalSheetOverlay(
    onDismiss: () -> Unit,
    content: @Composable () -> Unit,
) {
    val window = androidx.compose.ui.platform.LocalConfiguration.current
    val wide = window.screenWidthDp >= 600 && window.screenHeightDp >= 480
    // Changing system text size recreates Dialog's composition. Keep the
    // sheet's saveable fields with this instance, outside the dialog window.
    val draft = rememberSaveableStateHolder()
    // A window of its own (T10): the scrim covers everything, the nav bar or the rail included, and nothing behind
    // it can be tapped. The system's back closes the sheet, never the screen under it.
    androidx.compose.ui.window.Dialog(
        onDismissRequest = onDismiss,
        properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        org.homefellow.app.design.SheetScrim.UseOwnDim()
        org.homefellow.app.design.SheetWindowStatusBar()
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(org.homefellow.app.design.SheetScrim.color())
                .clickable(
                    interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
                    indication = null,
                    onClick = onDismiss,
                )
                .statusBarsPadding(),
            contentAlignment = if (wide) Alignment.Center else Alignment.BottomCenter,
        ) {
            val corner = if (wide) 24.dp else org.homefellow.app.design.Space.sheetCorner
            Box(
                modifier = Modifier
                    .then(if (wide) Modifier.widthIn(max = 600.dp).padding(vertical = 40.dp).clip(RoundedCornerShape(24.dp)) else Modifier)
                    .fillMaxWidth()
                    .clickable(enabled = false, onClick = {})
                    .imePadding()
                    // On a phone the sheet's paper runs on under the gesture bar.
                    .then(if (wide) Modifier else Modifier.background(Palette.Cream, RoundedCornerShape(topStart = corner, topEnd = corner)))
                    // A centred dialog keeps its rounded foot: the gesture bar's room inside the clip would leave
                    // the content's square corners showing above a transparent band (R2 n003).
                    .then(if (wide) Modifier else Modifier.navigationBarsPadding())
                    .sheetTopEdge(corner),
            ) {
                // Keep the draft at one composition site when a fold or window resize changes the sheet shape.
                Column(Modifier.fillMaxWidth()) {
                    if (!wide) {
                        Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                            org.homefellow.app.design.SheetHandle()
                        }
                    }
                    draft.SaveableStateProvider("sheet") { content() }
                }
            }
        }
    }
}

/** A month is a valid intermediate selection, even when the store still needs a day or year. */
internal class HouseholdDate(val mode: DateWheelMode, initial: String? = null) {
    var draft by mutableStateOf(DateDraft.parse(initial))
    val wire get() = draft.toWire(mode)
    val incomplete get() = draft != DateDraft() && wire == null

    fun years(id: String, today: LocalDate): List<Int> {
        val range = if (id == "policy_renews") (today.year - 20)..(today.year + 10) else today.year downTo 1900
        val selected = draft.year
        return if (selected != null && selected !in range) listOf(selected) + range else range.toList()
    }
}

@Composable
internal fun HouseholdDateField(
    id: String,
    date: HouseholdDate,
    today: LocalDate,
    allowClear: Boolean = true,
    onChange: (String?) -> Unit,
) {
    fun pick(next: DateDraft) {
        date.draft = next
        if (!date.incomplete) onChange(date.wire)
    }
    DateWheels(date.draft, date.mode, ::pick, years = date.years(id, today))
    if (date.incomplete) {
        Text(if (date.mode == DateWheelMode.YearOptional) "Choose a month and day." else "Choose a year.", style = Look.small)
    }
    if (allowClear && date.draft != DateDraft()) {
        TextButton(onClick = { pick(DateDraft()) }) { Text("Clear date") }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun HouseholdAnswer(label: String, answer: Boolean?, allowClear: Boolean, onChange: (Boolean?) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(label, style = Look.item)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            QuestionChoiceCapsule(label = "Yes", chosen = answer == true, onClick = { onChange(true) })
            QuestionChoiceCapsule(label = "No", chosen = answer == false, onClick = { onChange(false) })
            if (allowClear) QuestionChoiceCapsule(label = "Not said", chosen = answer == null, onClick = { onChange(null) })
        }
    }
}

@Composable
internal fun DatePickerRowField(
    label: String,
    isoValue: String?,
    onClick: () -> Unit,
    onClear: (() -> Unit)?,
) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(12.dp),
        color = Palette.White,
        border = BorderStroke(1.dp, Palette.Line),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Icon(Icons.Filled.CalendarMonth, contentDescription = null, tint = Palette.Accent)
            Column(Modifier.weight(1f)) {
                Text(label, style = Look.small)
                Text(
                    text = isoValue?.takeIf { it.isNotBlank() }?.let { HomeFormatter.formatPartialDate(it) }
                        ?: "Tap to pick a date",
                    style = Look.item.copy(color = if (!isoValue.isNullOrBlank()) Palette.Ink else Palette.Ink3),
                )
            }
            if (onClear != null) {
                TextButton(onClick = onClear) {
                    Text("Clear", style = Look.small.copy(color = Palette.Ink2))
                }
            }
        }
    }
}

/**
 * How often, as the iPhone's detail sheet asks it (`DetailSheet.swift`, `.length`): a count from 1 to 9,999 with − and +,
 * then Days, Weeks, Months or Years. [value] and what [onChange] gets are the core's own form (`P3M`), so what's saved is
 * always a length the core reads. Callers start a blank one at [HowOften.start] so what's shown is what's saved.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun HowOftenControl(
    value: String,
    onChange: (String) -> Unit,
) {
    val length = HowOften.start(value)
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(HomeFormatter.lengthWords(length), style = Look.item, modifier = Modifier.weight(1f))
            TextButton(
                onClick = { onChange(HowOften.step(length, -1).toCoreText()) },
                enabled = length.count > 1,
            ) { Text("−", style = Look.heading.copy(color = Palette.Ink)) }
            TextButton(
                onClick = { onChange(HowOften.step(length, 1).toCoreText()) },
                enabled = length.count < HowOften.MAX,
            ) { Text("+", style = Look.heading.copy(color = Palette.Ink)) }
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            HowOften.UNITS.forEach { (unit, label) ->
                QuestionChoiceCapsule(
                    label = label,
                    chosen = length.unit == unit,
                    onClick = { onChange(org.homefellow.app.today.TodoLength(length.count, unit).toCoreText()) },
                )
            }
        }
    }
}
