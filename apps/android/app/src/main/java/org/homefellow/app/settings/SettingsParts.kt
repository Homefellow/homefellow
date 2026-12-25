@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)

package org.homefellow.app.settings

import org.homefellow.app.design.PageHeading
import org.homefellow.app.design.CardHeading
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchColors
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.Space

/** A scrolling page on warm paper. The title and actions travel with the content on short screens. */
@Composable
internal fun SettingsPage(
    title: String,
    onBack: () -> Unit,
    background: Color = Palette.Cream,
    action: (@Composable RowScope.() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val scroll = rememberScrollState()
    val besideList = LocalSettingsPaneTop.current
    Column(
        Modifier.fillMaxSize().background(background).statusBarsPadding().verticalScroll(scroll),
    ) {
        ReadableColumn(horizontalPadding = 0.dp) {
            PageHeading(title, onBack = if (besideList) null else onBack) {
                action?.invoke(this)
            }
        }
        ReadableColumn(
            modifier = Modifier.padding(vertical = Space.xs),
            verticalArrangement = Arrangement.spacedBy(Space.m),
            content = content,
        )
        org.homefellow.app.design.ScrollFoot()
    }
}

/** A group of rows: its heading, the rows on a rounded card, and a line under it (the iPhone's section footer). */
@Composable
internal fun SettingsGroup(
    heading: String? = null,
    footer: String? = null,
    footerColor: Color = Palette.Ink2,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column {
        AppCard(contentPadding = PaddingValues(0.dp)) {
            if (heading != null) {
                CardHeading(heading)
                org.homefellow.app.design.Hairline()
            }
            content()
        }
        if (!footer.isNullOrBlank()) {
            // Two lines break at a phrase's edge, never leaving one word alone (android-phone-r2n005).
            org.homefellow.app.design.PhraseText(
                footer,
                style = Look.small.copy(color = footerColor),
                modifier = Modifier.padding(horizontal = Space.m, vertical = Space.xs),
            )
        }
    }
}

@Composable
internal fun RowDivider(afterIcon: Boolean = false) {
    // From the rows' text edge to the card's own edge (T23), never stopping short of it: past a leading icon's column
    // where the rows have one (aphone-012).
    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = if (afterIcon) ICON_TEXT_INSET else Space.m))
}

/** Where a row's words start after its leading icon: the row's 16 dp, the 24 dp icon and the 12 dp after it. */
internal val ICON_TEXT_INSET = Space.m + 24.dp + Space.s

/**
 * A row that opens a page or a choice: Material's ListItem in the group's card, its name, what it's set to in ink 2 at
 * the trailing edge, and a chevron when it opens something. With no [onClick] it's shown with no way in.
 */
@Composable
internal fun SettingsRow(
    title: String,
    value: String? = null,
    detail: String? = null,
    onClick: (() -> Unit)? = null,
    chevron: Boolean = onClick != null,
    titleColor: Color = Palette.Ink,
    modifier: Modifier = Modifier,
    /** The row whose page shows beside the list (medium and wider): ink on a hairline wash, never sun. */
    selected: Boolean = false,
    /** A pick that opens a menu in place: a ⌄ where a page's row has its chevron (T52). */
    picker: Boolean = false,
    /** A leading symbol in the rows' one icon column (Devices' devices beside its add rows, T53). */
    icon: androidx.compose.ui.graphics.vector.ImageVector? = null,
) {
    androidx.compose.foundation.layout.BoxWithConstraints(modifier.fillMaxWidth()) {
        // The name keeps its line and only the value yields (T52): beside the name when both fit, else on a second
        // line under it, never a wrapped name beside a value cut short.
        val measurer = androidx.compose.ui.text.rememberTextMeasurer()
        val density = androidx.compose.ui.platform.LocalDensity.current
        val fits = value.isNullOrBlank() || !detail.isNullOrBlank() || with(density) {
            val room = maxWidth - SettingsRowLayout.chrome(icon != null, picker || chevron)
            SettingsRowLayout.fits(
                available = room.roundToPx(),
                title = measurer.measure(title, Look.item).size.width,
                value = measurer.measure(value, Look.item).size.width,
                gap = SettingsRowLayout.GAP.roundToPx(),
            )
        }
        val below = detail?.takeIf { it.isNotBlank() } ?: value.takeIf { !fits }
        ListItem(
            headlineContent = { Text(title, style = Look.item.copy(color = titleColor), maxLines = Int.MAX_VALUE) },
            supportingContent = below?.let {
                // A detail's lines come out even, never one word alone on the last ("them.", r3n002).
                { Text(it, style = Look.body.copy(color = Palette.Ink2, lineBreak = org.homefellow.app.design.BalancedLines)) }
            },
            leadingContent = icon?.let { { Icon(it, contentDescription = null, tint = Palette.Ink) } },
            trailingContent = if (fits && !value.isNullOrBlank() || picker || chevron) {
                {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.xxs)) {
                        if (fits && !value.isNullOrBlank()) {
                            Text(
                                value,
                                style = Look.item.copy(color = Palette.Ink2, textAlign = TextAlign.End),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = if (detail.isNullOrBlank()) Modifier else Modifier.widthIn(max = 200.dp),
                            )
                        }
                        when {
                            picker -> Icon(Icons.Filled.ArrowDropDown, contentDescription = null, tint = Palette.Ink2)
                            chevron -> Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null, tint = Palette.Ink3)
                        }
                    }
                }
            } else {
                null
            },
            colors = ListItemDefaults.colors(containerColor = if (selected) Palette.Selection else Color.Transparent),
            modifier = Modifier.semantics { if (selected) this.selected = true }
                .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier),
        )
    }
}

/** Whether a Settings row's name and value sit side by side (T52): both whole, with the gap between them. */
internal object SettingsRowLayout {
    /** Material's ListItem: 16 dp at each side and between its slots, a leading or trailing symbol 24 dp. */
    val GAP = 16.dp

    fun fits(available: Int, title: Int, value: Int, gap: Int): Boolean = title + gap + value <= available

    /** What a row's ListItem takes beside its words: its two sides, and a symbol and its gap at either end. */
    fun chrome(leadingIcon: Boolean, trailingIcon: Boolean): androidx.compose.ui.unit.Dp =
        GAP * 2 + (if (leadingIcon) 24.dp + GAP else 0.dp) + (if (trailingIcon) 24.dp + Space.xxs else 0.dp)
}

/** A switch row: Material's ListItem, its name, an optional line under it, and Material's switch in ink. */
@Composable
internal fun SettingsSwitchRow(
    title: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
    detail: String? = null,
    enabled: Boolean = true,
    modifier: Modifier = Modifier,
) {
    // The whole row is the switch, as the iPhone's Toggle.
    ListItem(
        headlineContent = { Text(title, style = Look.item.copy(color = if (enabled) Palette.Ink else Palette.Ink3)) },
        supportingContent = detail?.takeIf { it.isNotBlank() }?.let { { Text(it, style = Look.body.copy(color = Palette.Ink2)) } },
        trailingContent = { Switch(checked = checked, onCheckedChange = null, enabled = enabled, colors = inkSwitchColors()) },
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        modifier = modifier
            .fillMaxWidth()
            .toggleable(value = checked, enabled = enabled, role = Role.Switch, onValueChange = onChange),
    )
}

/** A line in a list of what a device can or never does: a mark, then the words (and a quieter line under). */
@Composable
internal fun SettingsMarkRow(mark: String, title: String, detail: String? = null) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 44.dp)
            .padding(horizontal = Space.m, vertical = Space.xs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        Text(mark, style = Look.item.copy(color = Palette.Ink2), modifier = Modifier.semantics { })
        Column(Modifier.weight(1f)) {
            Text(title, style = Look.item)
            if (detail != null) Text(detail, style = Look.body.copy(color = Palette.Ink2))
        }
    }
}

@Composable
internal fun inkSwitchColors(): SwitchColors = SwitchDefaults.colors(
    checkedThumbColor = Palette.Sheet,
    checkedTrackColor = Palette.Ink,
    uncheckedThumbColor = Palette.Ink3,
    uncheckedTrackColor = Palette.Line,
    uncheckedBorderColor = Palette.Line,
)

/** A failure said on the page itself, which stays open (docs/app.md section 20). */
@Composable
internal fun FailedLine(text: String?) {
    if (text.isNullOrBlank()) return
    Text(text, style = Look.body.copy(color = Palette.Error), modifier = Modifier.padding(horizontal = Space.m, vertical = Space.xxs))
}

@Composable
internal fun SettingsSpacer() = Spacer(Modifier.padding(top = Space.xs))

/**
 * The household's people as rows (Settings, People and devices): each one's face, name and role, so you see who's
 * here before you invite someone or move someone out. Rows only to read; no way in.
 */
@Composable
internal fun HouseholdRosterRows(people: List<org.homefellow.app.PersonSummary>) {
    SettingsRules.roster(people).forEachIndexed { i, p ->
        if (i > 0) RowDivider()
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 52.dp)
                .semantics(mergeDescendants = true) {}
                .padding(horizontal = Space.m, vertical = Space.s),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.s),
        ) {
            org.homefellow.app.design.PersonAvatar(person = p, size = 32.dp)
            Column(Modifier.weight(1f)) {
                Text(p.name, style = Look.item, maxLines = 1, overflow = TextOverflow.Ellipsis)
                p.kind?.let { Text(org.homefellow.app.home.HomeWords.roleWord(it), style = Look.body.copy(color = Palette.Ink2)) }
            }
        }
    }
}
