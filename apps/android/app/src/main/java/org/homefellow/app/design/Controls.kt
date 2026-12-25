package org.homefellow.app.design

import androidx.compose.foundation.border
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** A question to confirm: Material's AlertDialog in Homefellow's palette, over the system's dim. */
@Composable
fun ConfirmAlertDialog(
    title: String,
    message: String,
    confirmLabel: String,
    dismissLabel: String = "Cancel",
    destructive: Boolean = false,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        titleContentColor = Palette.Ink,
        textContentColor = Palette.Ink2,
        title = { Text(title, style = Look.lead) },
        // An empty message is no message: the question alone.
        text = if (message.isBlank()) null else { { Text(message, style = Look.body.copy(color = Palette.Ink2)) } },
        confirmButton = {
            TextButton(onClick = onConfirm) {
                Text(
                    text = confirmLabel,
                    style = Look.heading.copy(color = if (destructive) Palette.Error else Palette.Accent),
                )
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(dismissLabel, style = Look.heading.copy(color = Palette.Ink2))
            }
        },
    )
}

/**
 * A quiet word beside a row ("This phone", "Shared", "Past"): ink 2 in a hairline capsule. Never yellow: the sun
 * is not a badge (docs/app.md, "Colour").
 */
@Composable
fun StatusPill(
    text: String,
    contentColor: Color = Palette.Ink2,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(50))
            .border(1.dp, Palette.Line, RoundedCornerShape(50))
            .padding(horizontal = Space.xs, vertical = Space.xxs),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = Look.onest(12.sp, FontWeight.SemiBold, contentColor),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * A sideways row of chips (docs/app.md, Address book): one line that scrolls, and fades at an edge only where more of
 * it lies beyond that edge. Chips that all fit show whole at full strength; a row scrolled to its end fades only at
 * its start (iOS `OverflowFade`). The fade is a mask, so it reads the same on any ground.
 */
@Composable
fun SidewaysChips(
    modifier: Modifier = Modifier,
    spacing: Dp = 8.dp,
    endPadding: Dp = 16.dp,
    content: @Composable RowScope.() -> Unit,
) {
    val scroll = rememberScrollState()
    Row(
        modifier = modifier
            .fillMaxWidth()
            .overflowFade(scroll)
            .horizontalScroll(scroll),
        horizontalArrangement = Arrangement.spacedBy(spacing),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        content()
        if (endPadding > 0.dp) Spacer(Modifier.width(endPadding - spacing))
    }
}

/** Where a sideways row fades: a share of its width at each edge with more beyond, else none (pure, for tests). */
object OverflowFadeRule {
    const val LEADING = 0.06f
    const val TRAILING = 0.12f

    /** The mask's colour stops (position to opacity) for a row with more [before] and/or [after] its edges. */
    fun stops(before: Boolean, after: Boolean): List<Pair<Float, Float>> = buildList {
        add(0f to if (before) 0f else 1f)
        if (before) add(LEADING to 1f)
        if (after) add(1f - TRAILING to 1f)
        add(1f to if (after) 0f else 1f)
    }
}

/** Fades what's drawn at an edge of [scroll]'s row only where more lies beyond it ([OverflowFadeRule]). */
fun Modifier.overflowFade(scroll: androidx.compose.foundation.ScrollState): Modifier = this
    .graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }
    .drawWithContent {
        drawContent()
        val before = scroll.canScrollBackward
        val after = scroll.canScrollForward
        if (before || after) {
            val stops = OverflowFadeRule.stops(before, after)
                .map { (at, a) -> at to Color.Black.copy(alpha = a) }.toTypedArray()
            drawRect(
                brush = Brush.horizontalGradient(*stops),
                blendMode = androidx.compose.ui.graphics.BlendMode.DstIn,
            )
        }
    }
