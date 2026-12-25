package org.homefellow.app.design

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Width left after navigation, insets and margins. Allow text to take space from columns. */
internal object PageLayout {
    fun columns(room: Dp, fontScale: Float, minimum: Dp = 300.dp): Int {
        val width = minimum * fontScale.coerceAtLeast(1f)
        return ((room + Space.m) / (width + Space.m)).toInt().coerceIn(1, 3)
    }

    fun split(room: Dp, fontScale: Float, index: Dp) =
        minOf(index, room - index) >= 300.dp * fontScale.coerceAtLeast(1f)
}

/** The title and one quiet line share a baseline across boards and collection indexes. */
@Composable
internal fun PageHeading(
    title: String,
    subtitle: String? = null,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    actions: @Composable RowScope.(roomy: Boolean) -> Unit = {},
) {
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val scale = LocalDensity.current.fontScale.coerceAtLeast(1f)
        val roomy = maxWidth >= 600.dp * scale
        val tight = maxWidth < 360.dp * scale
        val stacked = maxWidth < 310.dp || (maxWidth < 420.dp && scale > 1.3f)
        val words: @Composable (Modifier) -> Unit = { width ->
            Column(width.padding(end = Space.xs), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    title,
                    style = when {
                        roomy -> Look.display
                        tight -> Look.gloock(24.sp)
                        else -> Look.title
                    },
                    modifier = Modifier.semantics { heading() },
                    maxLines = 2, overflow = TextOverflow.Ellipsis,
                )
                if (!subtitle.isNullOrBlank()) {
                    Text(
                        subtitle, style = if (tight) Look.small else Look.body, color = Palette.Ink2,
                        maxLines = 2, overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        Column(Modifier.fillMaxWidth().padding(top = Space.xs, bottom = Space.xs)) {
            Row(
                Modifier.fillMaxWidth().padding(
                    start = if (onBack == null) Space.margin else Space.xxs,
                    end = Space.s,
                ).heightIn(min = if (stacked) 0.dp else 56.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (onBack != null) IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back", tint = Palette.Ink)
                }
                if (stacked) androidx.compose.foundation.layout.Spacer(Modifier.weight(1f))
                else words(Modifier.weight(1f))
                actions(roomy)
            }
            if (stacked) words(Modifier.fillMaxWidth().padding(horizontal = Space.margin))
        }
    }
}

/** A single creation control in the toolbar. Compact panes keep its full TalkBack label. */
@Composable
internal fun PageAdd(label: String, onClick: () -> Unit, roomy: Boolean = false) {
    if (roomy) {
        PrimarySunButton(text = label, onClick = onClick, compact = true)
    } else {
        IconButton(onClick = onClick) {
            Icon(Icons.Filled.Add, label, tint = Palette.Ink)
        }
    }
}

/** One physical pixel outlines a lifted row, including in the dark palette. */
internal fun Modifier.raisedCard(color: Color = Board.panel, radius: Dp = 18.dp): Modifier {
    val shape = RoundedCornerShape(radius)
    return shadow(2.dp, shape, clip = false, ambientColor = Palette.Navy, spotColor = Palette.Navy)
        .clip(shape).background(color).border(Dp.Hairline, Palette.Line, shape)
}

/** A split's chosen row stands out against paper and leads into the white detail pane. */
internal fun Modifier.indexRow(chosen: Boolean): Modifier =
    semantics { selected = chosen }.then(
        if (chosen) Modifier.raisedCard(radius = 12.dp) else Modifier.clip(RoundedCornerShape(12.dp)),
    )

@Composable
internal fun CardHeading(title: String, count: Int? = null, modifier: Modifier = Modifier) {
    Row(
        modifier.fillMaxWidth().padding(horizontal = Space.m, vertical = Space.s)
            .semantics(mergeDescendants = true) { heading() },
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.xs),
    ) {
        Text(title, style = Look.heading, modifier = Modifier.weight(1f, fill = false))
        if (count != null && count > 0) CountChip(count)
    }
}

@Composable
internal fun CountChip(count: Int, lit: Boolean = false) {
    Text(
        count.toString(), style = Look.small, color = if (lit) Palette.FixedInk else Palette.Ink2,
        modifier = Modifier.background(if (lit) Palette.Sun else Palette.Ink.copy(alpha = 0.07f), CircleShape)
            .padding(horizontal = Space.xs, vertical = 2.dp),
    )
}
