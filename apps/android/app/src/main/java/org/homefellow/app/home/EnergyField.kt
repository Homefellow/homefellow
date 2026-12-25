package org.homefellow.app.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun EnergyInput(field: EnergyField, value: String, titled: Boolean = false, onChange: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (!titled) Text(field.label, style = Look.heading.copy(color = Palette.Ink2))
        if (field.choices.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                field.choices.forEach { (id, label) ->
                    QuestionChoiceCapsule(label = label, chosen = value == id) {
                        onChange(if (value == id) "" else id)
                    }
                }
            }
        }
        if (field != EnergyField.Inverter) {
            val invalid = field == EnergyField.Panels && EnergyField.invalidCount(value)
            val keyboard = when (field) {
                EnergyField.Panels -> KeyboardType.Number
                EnergyField.Power, EnergyField.Storage -> KeyboardType.Decimal
                else -> KeyboardType.Text
            }
            OutlinedTextField(
                value = value,
                onValueChange = onChange,
                placeholder = { Text(if (field == EnergyField.App) "App name" else "Or enter your own") },
                isError = invalid,
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = keyboard),
                colors = wizardFieldColors(),
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth().semantics { contentDescription = field.label },
            )
            if (invalid) Text("Enter a whole number of panels greater than zero.", style = Look.small.copy(color = Palette.Error))
        }
    }
}
