package org.homefellow.app.design

import androidx.compose.foundation.background
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalTime
import java.time.ZoneId
import kotlinx.coroutines.delay
import org.homefellow.app.screen.Painting

/** Live current hour in [zone], auto-updating across hour boundaries so painted skies turn naturally. */
@Composable
fun rememberCurrentHour(zone: ZoneId = ZoneId.systemDefault()): Int {
    var hour by remember(zone) { mutableIntStateOf(LocalTime.now(zone).hour) }
    LaunchedEffect(zone) {
        while (true) {
            val now = LocalTime.now(zone)
            hour = now.hour
            val secondsUntilNextHour = ((60 - now.minute) * 60L - now.second).coerceAtLeast(15L)
            delay(minOf(secondsUntilNextHour, 60L) * 1_000L)
        }
    }
    return hour
}

/**
 * Time-of-day painted house header with atmospheric scrim, Gloock title, optional subtitle,
 * and optional trailing controls. Set [fadeToCream] to `false` when followed by [RoundedSheetBackdrop].
 */
@Composable
fun PaintingTopHeader(
    title: String,
    subtitle: String? = null,
    painting: Painting = Painting.forHour(rememberCurrentHour()),
    height: Dp = 196.dp,
    modifier: Modifier = Modifier,
    fadeToCream: Boolean = true,
    bottomPadding: Dp = 14.dp,
    trailing: (@Composable () -> Unit)? = null,
    /** Today's painting: the lit window, breathing once when true (null: no window drawn). */
    breathing: Boolean? = null,
    /** Changes as the hour turns: the day's words go out and come back in (Motion's hour words). */
    hourKey: Any? = null,
    /** The day's words at the leading margin rather than over a centred reading column (Today's board, medium+). */
    wordsAtMargin: Boolean = false,
    margin: Dp = 20.dp,
    /** False once a sheet over the painting has reached the status bar: its icons are ink from that moment. */
    underStatusBar: Boolean = true,
) {
    // Beside a tablet's rail the painting still runs up under the status bar (R2 n005), its roof placed below it; the
    // clock is over the rail's paper, so the icons stay dark in light, read over a soft paper veil at the painting's
    // top. On a phone the icons are cream over the painting.
    val besideRail = org.homefellow.app.app.LocalIsTabletNavRail.current
    LightStatusBarIconsEffect(enabled = !besideRail && underStatusBar)
    PaintingTopHeaderBody(
        title, subtitle, painting, height, modifier, fadeToCream, bottomPadding,
        trailing, breathing, hourKey, wordsAtMargin, margin, besideRail = besideRail,
    )
}

/** The status bar's paper veil over a painting beside the rail, light look only: dark icons read on it. */
@Composable
internal fun StatusBarVeil(modifier: Modifier = Modifier) {
    if (Palette.isDark) return
    val bar = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    // Under the icons enough to read them, then easing out over 32 dp (android-tablet-r2n009): a mist that clears,
    // never a band with an edge across the sky.
    val run = 32.dp
    val f = (bar / (bar + run)).coerceIn(0f, 1f)
    val c = Palette.Sheet
    Box(
        modifier
            .fillMaxWidth()
            .height(bar + run)
            .background(
                Brush.verticalGradient(
                    0f to c.copy(alpha = 0.86f),
                    f * 0.6f to c.copy(alpha = 0.78f),
                    f to c.copy(alpha = 0.58f),
                    f + (1f - f) * 0.3f to c.copy(alpha = 0.32f),
                    f + (1f - f) * 0.65f to c.copy(alpha = 0.1f),
                    1f to c.copy(alpha = 0f),
                ),
            ),
    )
}

@Composable
private fun PaintingTopHeaderBody(
    title: String,
    subtitle: String?,
    painting: Painting,
    height: Dp,
    modifier: Modifier,
    fadeToCream: Boolean,
    bottomPadding: Dp,
    trailing: (@Composable () -> Unit)?,
    breathing: Boolean?,
    hourKey: Any?,
    wordsAtMargin: Boolean,
    margin: Dp,
    besideRail: Boolean,
) {
    val bar = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    // Under the bars the roof starts clear of them (aphone-004, atab-014): on a phone below the toolbar's discs, beside
    // the rail just below the status bar. On a phone the painting is wide enough to take the swing past the leading
    // edge, so the day's words at the foot never run through its rope (atab-013); beside the rail the words sit high
    // on the sky, above the branch the swing hangs from.
    val clearOfBars = if (besideRail) bar + 16.dp else bar + 14.dp + 40.dp + Space.xs
    val zoom = if (besideRail) 1f else org.homefellow.app.screen.PaintingPlacement.CLEAR_OF_SWING
    val cream = Palette.Cream
    val reduceMotion = rememberReduceMotion()
    val wordsAlpha = remember { androidx.compose.animation.core.Animatable(1f) }
    var lastHourKey by remember { androidx.compose.runtime.mutableStateOf(hourKey) }
    LaunchedEffect(hourKey) {
        if (hourKey == lastHourKey) return@LaunchedEffect
        lastHourKey = hourKey
        if (reduceMotion) return@LaunchedEffect
        wordsAlpha.animateTo(0f, Motion.hourWordsOut())
        wordsAlpha.animateTo(1f, Motion.hourWordsIn())
    }
    androidx.compose.foundation.layout.BoxWithConstraints(modifier.fillMaxWidth()) {
    // Tall enough to hold the house between the bars and the sheet's edge, never shorter than asked.
    val fits = with(LocalDensity.current) {
        org.homefellow.app.screen.PaintingPlacement.houseFits(
            frameW = maxWidth.toPx(),
            clearOfBars = clearOfBars.toPx(),
            footCovered = (Space.l + Space.xs).toPx(),
            zoom = zoom,
        ).toDp()
    }
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(if (besideRail) height else maxOf(height, fits))
            .background(Palette.Night),
    ) {
        org.homefellow.app.screen.PaintingFrame(
            painting = painting,
            modifier = Modifier.fillMaxSize(),
            clearOfBars = clearOfBars,
            zoom = zoom,
        )
        if (breathing != null) {
            BreathingWindow(
                painting = painting,
                breathing = breathing,
                modifier = Modifier.fillMaxSize(),
                framedClearOfBars = clearOfBars,
                framedZoom = zoom,
            )
        }
        // Atmospheric scrim so status bar, title, and trailing buttons stay crisp over bright daytime skies.
        Box(
            Modifier
                .fillMaxSize()
                .background(
                    if (fadeToCream) {
                        Brush.verticalGradient(
                            0f to Color(0x6B141A38),
                            0.45f to Color(0x40141A38),
                            0.82f to Color(0x66141A38),
                            0.94f to cream.copy(alpha = 0.8f),
                            1f to cream,
                        )
                    } else {
                        Brush.verticalGradient(
                            0f to Color(0x6B141A38),
                            0.45f to Color(0x38141A38),
                            1f to Color(0x88141A38),
                        )
                    },
                ),
        )
        if (besideRail) StatusBarVeil(Modifier.align(Alignment.TopCenter))
        Box(
            Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .padding(start = margin, end = margin, top = 14.dp, bottom = bottomPadding),
        ) {
            if (trailing != null) {
                Box(Modifier.align(Alignment.TopEnd)) {
                    trailing()
                }
            }
            ReadableColumn(
                modifier = Modifier
                    .align(if (besideRail) Alignment.TopStart else Alignment.BottomStart)
                    .graphicsLayer { alpha = wordsAlpha.value },
                maxWidth = if (wordsAtMargin) Dp.Infinity else 720.dp,
                horizontalPadding = 0.dp,
            ) {
                Text(
                    text = title,
                    style = Look.display.copy(
                        color = Palette.SkyCream,
                        shadow = Shadow(
                            color = Palette.Night.copy(alpha = 0.65f),
                            offset = Offset(0f, 2f),
                            blurRadius = 10f,
                        ),
                    ),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (!subtitle.isNullOrBlank()) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = subtitle,
                        style = Look.onest(15.sp, FontWeight.Medium, Palette.SkyCream).copy(
                            shadow = Shadow(
                                color = Palette.Night.copy(alpha = 0.65f),
                                offset = Offset(0f, 1f),
                                blurRadius = 6f,
                            ),
                        ),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
    }
}

/**
 * The sheet where it slides up over a painting (matching iOS `SheetOverPainting`): [Space.sheetCorner] top corners
 * in [color] and the site's soft lift, four layered shadows in ink, each softer and wider than the last. The lift
 * is only above the sheet's top edge, so a sheet drawn in parts shows no line where they meet.
 */
fun Modifier.sheetOverPainting(color: Color, corner: Dp = Space.sheetCorner): Modifier = drawBehind {
    val dark = Palette.isDark
    val r = corner.toPx()
    val paint = android.graphics.Paint().apply {
        isAntiAlias = true
        this.color = color.toArgb()
    }
    // (alpha light, alpha dark, blur, rise), as apps/ios/Design/Surfaces.swift.
    val layers = listOf(
        floatArrayOf(0.04f, 0.30f, 1f, 1f),
        floatArrayOf(0.05f, 0.30f, 4f, 2f),
        floatArrayOf(0.06f, 0.25f, 12f, 6f),
        floatArrayOf(0.06f, 0.20f, 28f, 12f),
    )
    clipRect(left = 0f, top = -64.dp.toPx(), right = size.width, bottom = size.height) {
        drawIntoCanvas { canvas ->
            for (l in layers) {
                paint.setShadowLayer(
                    l[2].dp.toPx(),
                    0f,
                    -l[3].dp.toPx(),
                    Palette.FixedInk.copy(alpha = if (dark) l[1] else l[0]).toArgb(),
                )
                // Taller than the sheet's own top part, so its square foot and the shadow under it are clipped away.
                canvas.nativeCanvas.drawRoundRect(0f, 0f, size.width, size.height + 2 * r, r, r, paint)
            }
        }
    }
    // In dark the navy sheet would melt into the painting's navy foot: its rounded edge as a cream hairline (T08).
    if (corner > 0.dp) drawSheetTopEdge(corner)
}

/**
 * Rounded cream/sheet backdrop overlapping the bottom of [PaintingTopHeader] (matching iOS `SheetOverPainting`).
 * Pulls its visual top edge up by [overlap] without leaving a trailing scroll gap.
 */
@Composable
fun RoundedSheetBackdrop(
    modifier: Modifier = Modifier,
    overlap: Dp = 24.dp,
    cornerRadius: Dp = Space.sheetCorner,
    backgroundColor: Color = Palette.Sheet,
    content: @Composable ColumnScope.() -> Unit,
) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .layout { measurable, constraints ->
                val placeable = measurable.measure(constraints)
                val pull = overlap.roundToPx().coerceAtMost(placeable.height)
                layout(placeable.width, (placeable.height - pull).coerceAtLeast(0)) {
                    placeable.place(0, -pull)
                }
            }
            .sheetOverPainting(backgroundColor, cornerRadius),
    ) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            content = content,
        )
    }
}
