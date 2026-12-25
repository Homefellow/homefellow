package org.homefellow.app.design

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Horizontal row of selectable icons (for lists, chores, rewards). */
@Composable
fun IconPickerRow(
    options: List<Pair<String, ImageVector>>,
    selected: String?,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val haptics = rememberHaptics()
    val activeBg = Palette.Accent
    val activeTint = if (Palette.isDark) Palette.Night else Palette.SkyCream
    Row(
        modifier = modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        options.forEach { (key, icon) ->
            val active = key == selected
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .background(if (active) activeBg else Palette.White)
                    .border(1.5.dp, if (active) activeBg else Palette.Line, CircleShape)
                    .clickable { haptics.selection(); onSelect(key) },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = key,
                    tint = if (active) activeTint else Palette.Ink,
                    modifier = Modifier.size(22.dp),
                )
            }
        }
    }
}

/** Horizontal row of selectable person/animal colours from the core's colour choices. */
@Composable
fun ColourPickerRow(
    choices: List<String>,
    selected: String?,
    onSelect: (String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val haptics = rememberHaptics()
    Row(
        modifier = modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).selectableGroup(),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        // Null is a real choice. The displayed automatic swatch can have
        // the same colour as one of these named, explicitly saved choices.
        for (word in listOf(null) + choices) {
            val active = selected == word
            val fill = if (word != null) Palette.personColor(word) else if (active) Palette.Line else Palette.White
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(CircleShape)
                    .background(fill)
                    .border(if (active) 3.dp else 1.dp, if (active) Palette.Ink else Palette.Line, CircleShape)
                    .semantics { contentDescription = word ?: "Automatic colour" }
                    .selectable(selected = active, role = Role.RadioButton) {
                        haptics.selection()
                        onSelect(word)
                    },
                contentAlignment = Alignment.Center,
            ) {
                if (word == null) {
                    Icon(Icons.Filled.AutoAwesome, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(18.dp))
                } else if (active) {
                    Icon(
                        imageVector = Icons.Filled.Check,
                        contentDescription = null,
                        tint = if (Palette.isDark) Palette.FixedInk else Color.White,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
        }
    }
}

/**
 * The one main button on a screen or sheet: sun, ink label, a capsule at least 54 dp tall (48 dp and the size of its
 * word when [compact], as a dialog's trailing verb): Material's filled [Button] in sun. Every other button is a text
 * button or [QuietOutlineButton], in ink. Waiting (disabled), it is the one waiting look on every platform: the
 * same sun at 40% with its words at 70%, in both looks, so it reads as waiting, never as a grey slab. A phone's
 * waiting words may say what it still needs, so they may take two lines.
 */
@Composable
fun PrimarySunButton(
    text: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    modifier: Modifier = Modifier,
    compact: Boolean = false,
) {
    val height = if (compact) 48.dp else 54.dp
    val padding = if (compact) PaddingValues(horizontal = 20.dp, vertical = 10.dp) else PaddingValues(horizontal = 22.dp, vertical = 12.dp)
    Button(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier.heightIn(min = height),
        shape = CircleShape,
        colors = sunButtonColors(),
        contentPadding = padding,
    ) {
        Text(
            text,
            style = Look.onest(16.sp, FontWeight.SemiBold, Color.Unspecified),
            textAlign = TextAlign.Center,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Material's filled button in sun: ink words, and the one waiting look (the sun at 40%, its words at 70%). */
@Composable
fun sunButtonColors() = ButtonDefaults.buttonColors(
    containerColor = Palette.Sun,
    contentColor = Palette.FixedInk,
    disabledContainerColor = Palette.Sun.copy(alpha = SUN_WAITING_ALPHA),
    disabledContentColor = Palette.FixedInk.copy(alpha = WORDS_WAITING_ALPHA),
)

/** One field look (T09): a hairline at rest, a softer ink when focused (never a glaring 2 dp cream in dark). */
@Composable
fun fieldColors() = androidx.compose.material3.OutlinedTextFieldDefaults.colors(
    // A text field is the row's colour (the guide's Row: "text fields"), the same box as a form's pickers (R2 n012).
    focusedContainerColor = Palette.White,
    unfocusedContainerColor = Palette.White,
    disabledContainerColor = Palette.White,
    focusedBorderColor = Palette.Ink.copy(alpha = 0.55f),
    unfocusedBorderColor = Palette.Line,
    cursorColor = Palette.Ink,
    focusedTextColor = Palette.Ink,
    unfocusedTextColor = Palette.Ink,
)

/**
 * A pick shown as a field (Material's exposed dropdown, T38): a read-only outlined field in the field's look, its
 * [label] when given, the value and Material's ⌄, and [items] in the menu anchored under it. TalkBack hears a
 * dropdown that is expanded or collapsed.
 */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun ExposedPickField(
    value: String,
    expanded: Boolean,
    onExpandedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    label: String? = null,
    enabled: Boolean = true,
    menuModifier: Modifier = Modifier,
    items: @Composable ColumnScope.() -> Unit,
) {
    androidx.compose.material3.ExposedDropdownMenuBox(
        expanded = expanded && enabled,
        onExpandedChange = { if (enabled) onExpandedChange(it) },
        modifier = modifier,
    ) {
        androidx.compose.material3.OutlinedTextField(
            value = value,
            onValueChange = {},
            readOnly = true,
            enabled = enabled,
            singleLine = true,
            label = label?.let { { Text(it) } },
            trailingIcon = { androidx.compose.material3.ExposedDropdownMenuDefaults.TrailingIcon(expanded = expanded) },
            textStyle = Look.item,
            colors = fieldColors(),
            modifier = Modifier
                .menuAnchor(androidx.compose.material3.ExposedDropdownMenuAnchorType.PrimaryNotEditable, enabled)
                .fillMaxWidth(),
        )
        ExposedDropdownMenu(
            expanded = expanded && enabled,
            onDismissRequest = { onExpandedChange(false) },
            modifier = menuModifier,
            containerColor = Palette.White,
            content = items,
        )
    }
}

/**
 * A form sheet's scrolling body (T05): the form scrolls inside the sheet and, while there's more below, a hairline
 * stands between it and the footer, as Material's dialogs mark content that scrolls.
 */
@Composable
fun ColumnScope.FormScroll(
    modifier: Modifier = Modifier,
    verticalArrangement: Arrangement.Vertical = Arrangement.Top,
    content: @Composable ColumnScope.() -> Unit,
) {
    val scroll = rememberScrollState()
    Box(modifier.weight(1f, fill = false)) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(scroll)
                .padding(bottom = Space.m),
            verticalArrangement = verticalArrangement,
            content = content,
        )
        if (scroll.canScrollForward) Hairline(Modifier.align(Alignment.BottomCenter))
    }
}

/**
 * The sun as a split button (T17): the verb, and a ⌄ segment beside it 2 dp apart, both sun, rounded on their outer
 * ends only (Material's split button). [fill] stretches the verb across the row (a phone's sheet); otherwise it is
 * the size of its word. [menu] is the ⌄'s menu, anchored to it.
 */
@Composable
fun SunSplitButton(
    text: String,
    onClick: () -> Unit,
    onMore: () -> Unit,
    moreDescription: String,
    modifier: Modifier = Modifier,
    fill: Boolean = false,
    onLongClick: (() -> Unit)? = null,
    menu: @Composable () -> Unit,
) {
    val outer = 50
    Row(modifier.then(if (fill) Modifier.fillMaxWidth() else Modifier), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        Box(
            modifier = Modifier
                .then(if (fill) Modifier.weight(1f) else Modifier)
                .heightIn(min = 48.dp)
                .clip(RoundedCornerShape(topStartPercent = outer, bottomStartPercent = outer, topEndPercent = 15, bottomEndPercent = 15))
                .background(Palette.Sun)
                .combinedClickable(role = Role.Button, onClick = onClick, onLongClick = onLongClick)
                .padding(horizontal = 24.dp, vertical = 12.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(text, style = Look.onest(16.sp, FontWeight.SemiBold, Palette.FixedInk), maxLines = 1)
        }
        Box {
            Box(
                modifier = Modifier
                    .size(width = 52.dp, height = 48.dp)
                    .clip(RoundedCornerShape(topStartPercent = 15, bottomStartPercent = 15, topEndPercent = outer, bottomEndPercent = outer))
                    .background(Palette.Sun)
                    .clickable(role = Role.Button, onClickLabel = moreDescription, onClick = onMore)
                    .semantics { contentDescription = moreDescription },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    Icons.Filled.KeyboardArrowDown,
                    contentDescription = null,
                    tint = Palette.FixedInk,
                    modifier = Modifier.size(22.dp),
                )
            }
            menu()
        }
    }
}

/**
 * Secondary buttons use a quiet capsule with a native touch target, ripple, focus and hover.
 */
@Composable
fun QuietOutlineButton(
    text: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    modifier: Modifier = Modifier,
) {
    OutlinedButton(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier,
        shape = CircleShape,
        border = BorderStroke(Dp.Hairline, Palette.Line),
        colors = ButtonDefaults.outlinedButtonColors(containerColor = Palette.White, contentColor = Palette.Ink, disabledContentColor = Palette.Ink3),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 8.dp),
    ) {
        Text(text, style = Look.onest(15.sp, FontWeight.Medium, Color.Unspecified), maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
