package org.homefellow.app.design

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified
import androidx.compose.ui.unit.sp

/** A group on paper. Controls inside it can use the row ground for their own contrasting fills. */
@Composable
fun AppCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    contentPadding: PaddingValues = PaddingValues(Space.m),
    color: Color = cardFill,
    content: @Composable ColumnScope.() -> Unit,
) {
    CompositionLocalProvider(LocalGround provides Ground.Row) {
        Column(
            modifier = modifier.fillMaxWidth().raisedCard(color)
                .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
                .padding(contentPadding),
            content = content,
        )
    }
}

/**
 * A pushed page's top bar, one for every page (T40): Material's TopAppBar with Back, the page's name in Gloock with an
 * optional second line under it, the page's actions trailing. The page's own colour at rest with no rule under it;
 * with a [scrollBehavior] (Material's pinned one) it tints a step once the page scrolls under it.
 */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun PageTopBar(
    title: String,
    onBack: (() -> Unit)?,
    background: Color,
    modifier: Modifier = Modifier,
    scrollBehavior: androidx.compose.material3.TopAppBarScrollBehavior? = null,
    subtitle: (@Composable () -> Unit)? = null,
    actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {},
) {
    androidx.compose.material3.TopAppBar(
        title = {
            // A second line stands a step clear of the Gloock title (aphone-023), not tucked under it.
            Column(verticalArrangement = Arrangement.spacedBy(Space.xxs)) {
                Text(
                    text = title,
                    style = Look.title,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.semantics { heading() },
                )
                subtitle?.invoke()
            }
        },
        modifier = modifier,
        navigationIcon = {
            if (onBack != null) {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                }
            }
        },
        actions = actions,
        colors = androidx.compose.material3.TopAppBarDefaults.topAppBarColors(
            containerColor = background,
            scrolledContainerColor = androidx.compose.ui.graphics.lerp(background, Palette.Ink, 0.05f),
            navigationIconContentColor = Palette.Ink,
            titleContentColor = Palette.Ink,
            actionIconContentColor = Palette.Ink,
        ),
        scrollBehavior = scrollBehavior,
    )
}

/** "+ Add …" at the foot of the group it adds to (T19, T47): a plain ink row, never a lone capsule. */
@Composable
fun AddRow(text: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clickable(onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        Icon(Icons.Filled.Add, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(20.dp))
        Text(text, style = Look.item)
    }
}

/** A hairline: between rows, under a group's heading. One device pixel thick, on every screen (tokens `hairlineWidth`). */
@Composable
fun Hairline(modifier: Modifier = Modifier) {
    HorizontalDivider(modifier = modifier, thickness = (1f / androidx.compose.ui.platform.LocalDensity.current.density).dp, color = Palette.Line)
}

/**
 * The rule between two rows of a group (T23): from the rows' text column to the trailing edge, so it never runs
 * under a check or an icon and never stops short. Between rows only, never after a group's last row.
 */
@Composable
fun RowSeparator(start: Dp, modifier: Modifier = Modifier, endBleed: Dp = 0.dp) {
    // [endBleed]: the card's own end padding, which the rule runs through to the card's edge (aphone-012).
    Hairline(
        modifier
            .layout { measurable, constraints ->
                val bleed = endBleed.roundToPx()
                val wide = if (constraints.hasBoundedWidth) constraints.maxWidth + bleed else constraints.maxWidth
                val p = measurable.measure(constraints.copy(minWidth = wide, maxWidth = wide))
                layout(constraints.maxWidth, p.height) { p.place(0, 0) }
            }
            .padding(start = start),
    )
}

/** Where a to-do row's words start: its 44 dp check and the 8 dp after it. */
val TODO_TEXT_INSET: Dp = 52.dp

/**
 * A group on the sheet (matching iOS `RowGroup`): a heading over a hairline with its rows beneath ("What needs
 * you", "Getting around"). No box, no shadow. Rows separate themselves with [Hairline].
 */
@Composable
fun RowGroup(
    heading: String,
    modifier: Modifier = Modifier,
    trailing: String? = null,
    action: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = Space.xs),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = heading,
                style = Look.heading,
                modifier = Modifier
                    .weight(1f)
                    .semantics { heading() },
            )
            if (!trailing.isNullOrBlank()) {
                Text(text = trailing, style = Look.small)
            }
            if (action != null) {
                action()
            }
        }
        Hairline()
        content()
    }
}

/** The empty line of a day or a list, in Lead (matching iOS `EmptyLine`): "Nothing on Thursday." */
@Composable
fun EmptyLine(text: String, modifier: Modifier = Modifier) {
    Text(text = text, style = Look.lead, modifier = modifier.fillMaxWidth())
}

/** The quiet line that stands in while something arrives: what was last shown stays, and this says so. */
@Composable
fun CatchingUpLine(modifier: Modifier = Modifier, text: String = "Catching up…") {
    Text(text = text, style = Look.small, modifier = modifier)
}

/**
 * Catching up on the board (T15): once bringing in what's new has taken more than two seconds
 * ([HomeState.catchingUp]), "Catching up…" in ink 2, hanging down into the gap at the sheet's head so it takes no
 * room: nothing is covered and no row moves.
 */
@Composable
fun CatchingUpEdge(catchingUp: Boolean, modifier: Modifier = Modifier) {
    if (!catchingUp) return
    CatchingUpLine(
        modifier
            .fillMaxWidth()
            .layout { measurable, constraints ->
                val placeable = measurable.measure(constraints.copy(minHeight = 0))
                layout(placeable.width, 0) { placeable.place(0, 0) }
            },
    )
}

/**
 * A real download's or transfer's progress: a thin ink track, never a spinner. [progress] is 0 to 1; with none,
 * the track is empty and the words beside it say what is happening.
 */
@Composable
fun InkProgress(progress: Float?, modifier: Modifier = Modifier) {
    val fraction = (progress ?: 0f).coerceIn(0f, 1f)
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(3.dp)
            .clip(RoundedCornerShape(50))
            .background(Palette.Line),
    ) {
        Box(
            Modifier
                .fillMaxWidth(fraction)
                .height(3.dp)
                .background(Palette.Ink),
        )
    }
}

/** An offer row in What needs you (matching iOS `OfferRow`): the words and their own hairline capsule button. */
@Composable
fun OfferRow(
    text: String,
    button: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    secondary: String? = null,
    onSecondary: (() -> Unit)? = null,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .padding(vertical = Space.xxs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.xs),
    ) {
        Text(text = text, style = Look.item, modifier = Modifier.weight(1f))
        if (secondary != null && onSecondary != null) {
            TextButton(onClick = onSecondary) {
                Text(secondary, style = Look.onest(15.sp, FontWeight.Medium, Palette.Ink2))
            }
        }
        QuietOutlineButton(text = button, onClick = onClick)
    }
}

/** A group's heading on the paper, over an inset group: Onest SemiBold in ink, optional trailing text or action. */
@Composable
fun SectionHeading(
    title: String,
    trailing: String? = null,
    modifier: Modifier = Modifier,
    action: (@Composable () -> Unit)? = null,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(top = 12.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = title,
            style = Look.heading,
            modifier = Modifier
                .weight(1f)
                .semantics { heading() },
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        if (!trailing.isNullOrBlank()) {
            Text(
                text = trailing,
                style = Look.small,
            )
        }
        if (action != null) {
            action()
        }
    }
}

/** Multi-person vertical colour rule beside calendar events (matching iOS `PersonRule`). */
@Composable
fun PersonRule(
    colours: List<Color>,
    height: Dp = 36.dp,
    width: Dp = 3.dp,
    modifier: Modifier = Modifier,
) {
    // With no height given, the rule is as tall as its row (the row sets `height(IntrinsicSize.Min)`).
    Column(
        modifier = modifier
            .width(width)
            .then(if (height.isSpecified) Modifier.height(height) else Modifier.fillMaxHeight())
            .clip(RoundedCornerShape(50)),
        verticalArrangement = Arrangement.spacedBy(1.dp),
    ) {
        if (colours.isEmpty()) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .background(Palette.Ink3, RoundedCornerShape(50)),
            )
        } else {
            colours.forEach { colour ->
                Box(
                    Modifier
                        .fillMaxWidth()
                        .weight(1f)
                        .background(colour, RoundedCornerShape(50)),
                )
            }
        }
    }
}

/**
 * An empty place: its one line in Lead, straight on the ground (no card), an optional second line, and an
 * optional inline action in a hairline capsule, so the screen's one sun button stays the only one.
 */
@Composable
fun EmptyState(
    title: String,
    body: String? = null,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(vertical = Space.s),
    ) {
        EmptyLine(text = title)
        if (!body.isNullOrBlank()) {
            Spacer(Modifier.height(Space.xxs))
            Text(text = body, style = Look.body.copy(color = Palette.Ink2))
        }
        if (!actionLabel.isNullOrBlank() && onAction != null) {
            Spacer(Modifier.height(Space.xs))
            QuietOutlineButton(text = actionLabel, onClick = onAction)
        }
    }
}
