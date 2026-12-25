package org.homefellow.app.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import org.homefellow.app.HomeModel
import org.homefellow.app.design.Space
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.QuietOutlineButton

/** One field of Edit, with its own control: taps for a word, the wheels or calendar for a date, a stepper, or an explicit answer. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun EditField(
    model: HomeModel,
    d: HomeDetail,
    type: HomeEntityType,
    page: HomeEntityPageData,
    values: EntityEditDraft,
    today: LocalDate,
    childsDevice: Boolean,
    date: HouseholdDate?,
    roughAge: HomeDetail?,
    exactInstalled: Boolean,
    onExactInstalled: () -> Unit,
    accountOpen: Boolean,
    onOpenAccount: () -> Unit,
    kindNow: String?,
    onPick: (String) -> Unit,
) {
    val label = HomeFormatter.detailLabel(d, page)
    val energy = EnergyField.fromId(d.id)
    var datePicking by remember(d.id) { mutableStateOf(false) }
    when {
        !HomeChildRules.mayChange(d.id, type, childsDevice) -> {
            // Who someone is, shown, not a control: a child's device doesn't manage who belongs.
            val v = values[d.id]
            val shown = when {
                v == null -> "Not said"
                d.id == "role" -> HomeWords.roleWord(v)
                else -> v
            }
            Row(Modifier.fillMaxWidth().heightIn(min = Space.tapTarget), verticalAlignment = Alignment.CenterVertically) {
                Text(label, style = Look.item, modifier = Modifier.weight(1f))
                Text(shown, style = Look.item.copy(color = Palette.Ink2))
            }
        }
        energy != null && energy != EnergyField.Inverter -> {
            EnergyInput(energy, values[d.id].orEmpty()) { values[d.id] = it }
        }
        d.id == "installed" && roughAge != null && !exactInstalled && values["installed"] == null ->
            RoughAgeField(roughAge, values, today, onExactInstalled)
        d.id == "registration_expires" -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(label, style = Look.small)
            RegistrationPicker(model, today, values[d.id], open = true) { values[d.id] = it }
        }
        type == HomeEntityType.Vehicle && (d.id == "make" || d.id == "model") && kindNow in setOf("car", "motorcycle", "bicycle") -> {
            // Make and Model open the same lists as adding.
            Row(
                modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget).clip(RoundedCornerShape(10.dp)).clickable { onPick(d.id) },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(label, style = Look.item, modifier = Modifier.weight(1f))
                Text(values[d.id] ?: "Add", style = Look.item.copy(color = if (values[d.id] == null) Palette.Ink3 else Palette.Ink))
                Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(18.dp))
            }
        }
        d.id == "account" && !accountOpen && values["account"] != null -> {
            Surface(
                onClick = onOpenAccount,
                shape = RoundedCornerShape(12.dp),
                color = Palette.White,
                border = BorderStroke(1.dp, Palette.Line),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(Modifier.padding(horizontal = 16.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(label, style = Look.item, modifier = Modifier.weight(1f))
                    Text(HomeFormatter.maskSensitive(values["account"].orEmpty()), style = Look.item)
                }
            }
        }
        d.id == "role" || d.valueKind == "choice" || (d.id == "kind" || d.id == "does") -> {
            val taps = when {
                d.id == "role" -> HomeWords.kindTaps(HomeEntityType.Person) +
                    listOfNotNull(("other" to "Someone else").takeIf { page.detailText("role") == "other" })
                HomeDetailRules.isColumn(d.id, type) -> HomeWords.kindTaps(type)
                else -> d.choices.map { it.id to HomeWords.word(it.id, it.label) }
            }
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(label, style = Look.small)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    taps.forEach { (id, word) ->
                        val active = values[d.id] == id
                        // Tapped again: back to Not said.
                        QuestionChoiceCapsule(label = word, chosen = active, onClick = { values[d.id] = if (active) null else id })
                    }
                }
            }
        }
        d.valueKind == "yes_no" -> HouseholdAnswer(label, values.flag(d.id), allowClear = true) { values.answer(d.id, it) }
        d.valueKind == "length" -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(label, style = Look.small)
            val v = values[d.id]
            if (v.isNullOrBlank()) {
                QuietOutlineButton(text = "Add", onClick = { values[d.id] = HowOften.start(null).toCoreText() })
            } else {
                HowOftenControl(value = v, onChange = { values[d.id] = it })
            }
        }
        d.valueKind == "day" -> {
            DatePickerRowField(
                label = label,
                isoValue = values[d.id],
                onClick = { datePicking = true },
                onClear = if (values[d.id] != null) ({ values[d.id] = null }) else null,
            )
            if (datePicking) {
                HomeDatePickerDialog(
                    initialIso = values[d.id] ?: today.toString(),
                    onSelectIso = { values[d.id] = it },
                    onDismiss = { datePicking = false },
                )
            }
        }
        date != null -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(label, style = Look.small)
            HouseholdDateField(d.id, date, today) { values[d.id] = it }
        }
        d.id == "year" -> YearField(label, values[d.id]?.toIntOrNull(), today) { values[d.id] = it?.toString() }
        else -> {
            val kb = when (d.id) {
                in HomeContact.phoneFields -> KeyboardType.Phone
                "email" -> KeyboardType.Email
                "website" -> KeyboardType.Uri
                else -> if (d.valueKind == "number") KeyboardType.Number else KeyboardType.Text
            }
            val v = values[d.id]
            OutlinedTextField(
                value = v.orEmpty(),
                onValueChange = { values[d.id] = it },
                isError = values.invalid(d.id),
                label = { Text(label) },
                singleLine = d.id != "address",
                keyboardOptions = KeyboardOptions(
                    keyboardType = kb,
                    capitalization = if (d.id == "location") KeyboardCapitalization.Sentences else if (kb == KeyboardType.Text && d.id !in setOf("vin", "serial", "account")) KeyboardCapitalization.Words else KeyboardCapitalization.None,
                ),
                colors = homeTextFieldColors(),
                shape = RoundedCornerShape(12.dp),
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

/** Its rough age picked as when adding, with "A date…" for an exact one that then stands in for it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RoughAgeField(
    d: HomeDetail,
    values: EntityEditDraft,
    today: LocalDate,
    onExact: () -> Unit,
) {
    val ranges = RoughAge.ranges(today.year)
    val current = values[d.id]
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text("Installed", style = Look.small)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            if (current != null && ranges.none { it.second == current }) {
                QuestionChoiceCapsule(label = HomeFormatter.roughAgeWords(current) ?: current, chosen = true, onClick = { values[d.id] = null })
            }
            ranges.forEach { (words, range) ->
                val active = current == range
                QuestionChoiceCapsule(label = words, chosen = active, onClick = { values[d.id] = if (active) null else range })
            }
            QuestionChoiceCapsule(label = "A date…", onClick = onExact)
        }
    }
}

/** A year, picked from a list (the newest first), or Not said. */
@Composable
internal fun YearField(
    label: String,
    current: Int?,
    today: LocalDate,
    onChange: (Int?) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Box {
        Row(
            modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget).clip(RoundedCornerShape(10.dp)).clickable { open = true },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(label, style = Look.item, modifier = Modifier.weight(1f))
            Text(current?.toString() ?: "Not said", style = Look.item.copy(color = if (current == null) Palette.Ink3 else Palette.Ink))
        }
        androidx.compose.material3.DropdownMenu(expanded = open, onDismissRequest = { open = false }, containerColor = Palette.Sheet) {
            androidx.compose.material3.DropdownMenuItem(text = { Text("Not said", style = Look.body) }, onClick = {
                onChange(null)
                open = false
            })
            ((today.year + 1) downTo 1950).forEach { y ->
                androidx.compose.material3.DropdownMenuItem(text = { Text(y.toString(), style = Look.body) }, onClick = {
                    onChange(y)
                    open = false
                })
            }
        }
    }
}

/** Make or Model from the same lists as adding: a search, the list, and a way to type one. */
@Composable
internal fun VehiclePickSheet(
    title: String,
    choices: List<String>,
    current: String?,
    onPick: (String?) -> Unit,
    onDismiss: () -> Unit,
) {
    var query by remember { mutableStateOf("") }
    val shown = remember(choices, query) { choices.filter { query.isBlank() || it.contains(query.trim(), ignoreCase = true) } }
    ModalSheetOverlay(onDismiss = onDismiss) {
        AppSheetContainer(title = title, onDismiss = onDismiss) {
            Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = { Text("Search or type one") },
                    singleLine = true,
                    colors = homeTextFieldColors(),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                )
                val typed = query.trim()
                if (typed.isNotEmpty() && shown.none { it.equals(typed, ignoreCase = true) }) {
                    QuietOutlineButton(text = "Use “$typed”", onClick = { onPick(typed) }, modifier = Modifier.fillMaxWidth())
                }
                shown.forEach { c ->
                    Row(
                        modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget).clip(RoundedCornerShape(10.dp)).clickable { onPick(c) }.padding(horizontal = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(c, style = Look.item, modifier = Modifier.weight(1f))
                        if (c == current) Text("✓", style = Look.item)
                    }
                }
                if (current != null) {
                    TextButton(onClick = { onPick(null) }, modifier = Modifier.fillMaxWidth()) {
                        Text("Not said", style = Look.item.copy(color = Palette.Ink2))
                    }
                }
            }
        }
    }
}
