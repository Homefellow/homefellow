package org.homefellow.app.contacts

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.InputChip
import androidx.compose.material3.InputChipDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette

/** A labelled text field in the app's look. */
@Composable
internal fun ContactsTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    placeholder: String? = null,
    singleLine: Boolean = true,
    minLines: Int = 1,
    keyboardType: KeyboardType = KeyboardType.Text,
    capitalization: KeyboardCapitalization = KeyboardCapitalization.Words,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        label = { Text(label) },
        placeholder = placeholder?.let { { Text(it, style = Look.body.copy(color = Palette.Ink3)) } },
        singleLine = singleLine,
        minLines = minLines,
        textStyle = Look.body,
        keyboardOptions = KeyboardOptions(capitalization = capitalization, keyboardType = keyboardType),
        shape = RoundedCornerShape(12.dp),
        colors = org.homefellow.app.design.fieldColors(),
        modifier = modifier.fillMaxWidth(),
    )
}

/** A choice of one from a menu, shown as its label and what's chosen. A choice is a tap. */
@Composable
internal fun <T> ChoiceField(
    label: String,
    value: T,
    options: List<Pair<T, String>>,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    var open by remember { mutableStateOf(false) }
    val shown = options.firstOrNull { it.first == value }?.second.orEmpty()
    Box(modifier) {
        Surface(
            onClick = { open = true },
            enabled = enabled,
            shape = RoundedCornerShape(12.dp),
            color = Palette.White,
            border = BorderStroke(1.dp, Palette.Line),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 52.dp)
                    .padding(horizontal = 14.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Text(label, style = Look.small, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(shown, style = Look.body, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                if (enabled) {
                    Icon(Icons.Filled.KeyboardArrowDown, contentDescription = null, tint = Palette.Ink2)
                }
            }
        }
        DropdownMenu(
            expanded = open,
            onDismissRequest = { open = false },
            containerColor = Palette.Sheet,
        ) {
            options.forEach { (key, words) ->
                DropdownMenuItem(
                    text = { Text(words, style = Look.body) },
                    trailingIcon = if (key == value) {
                        { Icon(Icons.Filled.Check, contentDescription = null, tint = Palette.Ink) }
                    } else {
                        null
                    },
                    onClick = {
                        open = false
                        onSelect(key)
                    },
                )
            }
        }
    }
}

/** A chip that's on or off, in the app's colours. */
@Composable
internal fun ContactsChip(
    text: String,
    selected: Boolean,
    onClick: () -> Unit,
    enabled: Boolean = true,
    /** On a chosen row's wash: the chip on keeps a step darker than the wash, so on never reads as off (atab-036). */
    onWash: Boolean = false,
    /** A household row's ticks (aphone-056): smaller than the filters, in Small type, so they never outshout the name. */
    compact: Boolean = false,
) {
    val haptics = org.homefellow.app.design.rememberHaptics()
    val onFill = if (compact) Palette.SunPale else Palette.Accent
    FilterChip(
        selected = selected,
        enabled = enabled,
        onClick = { haptics.selection(); onClick() },
        label = {
            Text(
                text,
                maxLines = 1,
                style = if (compact) Look.small else Look.heading,
                color = if (selected && !compact) Palette.OnAccent else Palette.Ink,
            )
        },
        modifier = Modifier.heightIn(min = 48.dp),
        leadingIcon = if (selected) {
            { Icon(Icons.Filled.Check, contentDescription = null, modifier = Modifier.size(if (compact) 14.dp else 16.dp)) }
        } else {
            null
        },
        shape = androidx.compose.foundation.shape.RoundedCornerShape(50),
        colors = FilterChipDefaults.filterChipColors(
            containerColor = if (onWash) Palette.Cream else Palette.White,
            labelColor = Palette.Ink,
            selectedContainerColor = onFill,
            selectedLabelColor = Palette.Ink,
            selectedLeadingIconColor = if (compact) Palette.Ink else Palette.OnAccent,
            disabledSelectedContainerColor = Palette.Line,
            disabledLabelColor = Palette.Ink3,
        ),
        border = FilterChipDefaults.filterChipBorder(
            enabled = enabled,
            selected = selected,
            borderColor = Palette.Line,
            selectedBorderColor = androidx.compose.ui.graphics.Color.Transparent,
        ),
    )
}

/** A household's card for a year as three toggles, a grown-up's: On the list, Sent, Received. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun CardToggles(
    card: CardYear?,
    onToggle: (CardToggle, Boolean) -> Unit,
    modifier: Modifier = Modifier,
    onWash: Boolean = false,
) {
    FlowRow(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        CardToggle.entries.forEach { t ->
            val on = t.isOn(card)
            ContactsChip(
                text = ContactsWords.toggleName(t),
                selected = on,
                onClick = { onToggle(t, !on) },
                onWash = onWash,
                compact = true,
            )
        }
    }
}

/** A tag, with a way to take it off when [onRemove] is given. */
@Composable
internal fun TagChip(tag: String, onRemove: (() -> Unit)? = null) {
    InputChip(
        selected = false,
        onClick = { onRemove?.invoke() },
        enabled = true,
        label = { Text(ContactsWords.tagName(tag), maxLines = 1) },
        trailingIcon = onRemove?.let {
            { Icon(Icons.Filled.Close, contentDescription = ContactsWords.REMOVE_TAG, modifier = Modifier.size(16.dp)) }
        },
        colors = InputChipDefaults.inputChipColors(
            containerColor = Palette.Line,
            labelColor = Palette.Ink,
            trailingIconColor = Palette.Ink2,
        ),
        border = null,
    )
}

/** A household's card for a year as three switch rows on its page: On the list, Sent, Received (a grown-up's). */
@Composable
internal fun CardSwitches(card: CardYear?, onToggle: (CardToggle, Boolean) -> Unit) {
    org.homefellow.app.design.AppCard(contentPadding = androidx.compose.foundation.layout.PaddingValues(vertical = 4.dp)) {
        CardToggle.entries.forEachIndexed { i, t ->
            val on = t.isOn(card)
            androidx.compose.foundation.layout.Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 52.dp)
                    .toggleable(value = on, role = androidx.compose.ui.semantics.Role.Switch, onValueChange = { onToggle(t, it) })
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(ContactsWords.toggleName(t), style = Look.item, modifier = Modifier.weight(1f))
                androidx.compose.material3.Switch(
                    checked = on,
                    onCheckedChange = null,
                    colors = androidx.compose.material3.SwitchDefaults.colors(
                        checkedThumbColor = Palette.Sheet,
                        checkedTrackColor = Palette.Ink,
                        uncheckedThumbColor = Palette.Ink3,
                        uncheckedTrackColor = Palette.Line,
                        uncheckedBorderColor = Palette.Line,
                    ),
                )
            }
            if (i < CardToggle.entries.lastIndex) {
                androidx.compose.material3.HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
            }
        }
    }
}
