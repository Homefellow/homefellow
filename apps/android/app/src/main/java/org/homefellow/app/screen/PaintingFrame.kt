package org.homefellow.app.screen

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** The colour of the painting's top edge: the sky continued above it when a frame is taller (iOS `Painting.sky`). */
val Painting.sky: Color
    get() = when (this) {
        Painting.Morning -> Color(0xFF2B3172)
        Painting.LateMorning -> Color(0xFF4E9BDF)
        Painting.Afternoon -> Color(0xFF5490CB)
        Painting.Evening -> Color(0xFFF59958)
        Painting.Night -> Color(0xFF0E163B)
        Painting.NightAtRest -> Color(0xFF101444)
    }

/** The colour of the painting's foot: the ground continued below it (iOS `Painting.ground`). */
val Painting.ground: Color
    get() = when (this) {
        Painting.Morning -> Color(0xFF161B41)
        Painting.LateMorning -> Color(0xFF244B1F)
        Painting.Afternoon -> Color(0xFF35482A)
        Painting.Evening -> Color(0xFF381939)
        Painting.Night -> Color(0xFF10163A)
        Painting.NightAtRest -> Color(0xFF101443)
    }

/**
 * Where a painting sits in its frame (iOS `PaintingView.placement`), measured on the same house in all six: one
 * placement every painting and its lit window share, so the house is never under a toolbar's discs, the day's words
 * never run through the swing, and a tall frame (setup) shows the house large over its buttons.
 */
object PaintingPlacement {
    /** Where the house's middle is across each painting. */
    const val HOUSE_IN_PAINTING = 0.73f

    /** Where a frame shows the house's middle: about 62% across. */
    const val HOUSE_ON_FRAME = 0.62f

    /** The house's roof (the chimney's top) down each painting, and the bottom of its lit window. */
    const val ROOF_IN_PAINTING = 0.27f
    const val WINDOW_BOTTOM_IN_PAINTING = 0.74f

    /** The house's left edge (its porch) across each painting. */
    const val HOUSE_LEFT_IN_PAINTING = 0.54f

    /** The swing's far rope across each painting, and the branch it hangs from, down it. */
    const val SWING_RIGHT_IN_PAINTING = 0.19f
    const val SWING_TOP_IN_PAINTING = 0.45f

    /** A painting as wide as this share of the frame takes the swing past the frame's leading edge (0.19w < w − W). */
    const val CLEAR_OF_SWING = 1.25f

    data class Placed(val x: Float, val y: Float, val width: Float, val height: Float, val tall: Boolean) {
        val bottom: Float get() = y + height
    }

    /**
     * A frame [frameW] by [frameH], the painting [aspect] wide over high.
     * - A wide frame under bars ([clearOfBars] > 0): the painting [zoom] times as wide as the frame, moved down until
     *   its roof starts [clearOfBars] from the top (the sky continues above, the ground is cut at the foot).
     * - A wide frame otherwise: covered, as tall as the frame or wider.
     * - A tall frame (setup): the painting 55% of its height, standing 16% above the foot (the ground continues).
     * Across, the house's middle at [houseAt], the painting kept covering both edges.
     */
    fun place(
        frameW: Float,
        frameH: Float,
        aspect: Float = 2f,
        clearOfBars: Float = 0f,
        zoom: Float = 1f,
        houseAt: Float = HOUSE_ON_FRAME,
    ): Placed {
        // A frame under the bars is never taken for a tall one: pulled past the top it only grows from its foot,
        // the painting still the frame's whole width (aphone-m04), never a smaller one with a strip beside it.
        val tall = frameH > frameW * 0.8f && clearOfBars <= 0f
        val underBars = !tall && clearOfBars > 0f
        val height = when {
            tall -> frameH * 0.55f
            underBars -> frameW / aspect * zoom
            else -> max(frameH, frameW / aspect)
        }
        val lift = if (tall) frameH * 0.16f else 0f
        val width = height * aspect
        val foot = frameH - height - lift
        val y = if (underBars) max(foot, clearOfBars - ROOF_IN_PAINTING * height) else foot
        val ideal = frameW * houseAt - width * HOUSE_IN_PAINTING
        val x = min(0f, max(frameW - width, ideal))
        return Placed(x, y, width, height, tall)
    }

    /** The frame height that holds the house between the bars and the sheet's edge, for a frame [frameW] wide. */
    fun houseFits(frameW: Float, clearOfBars: Float, footCovered: Float, aspect: Float = 2f, zoom: Float = 1f): Float =
        clearOfBars + (WINDOW_BOTTOM_IN_PAINTING - ROOF_IN_PAINTING) * (frameW / aspect * zoom) + footCovered
}

/**
 * A painting filling its frame by [PaintingPlacement]: under a toolbar ([clearOfBars] > 0) its roof starts below the
 * bar and its sky continues above it; in a tall frame it stands over the foot, its ground continued below.
 */
@Composable
fun PaintingFrame(
    painting: Painting,
    modifier: Modifier = Modifier,
    clearOfBars: Dp = 0.dp,
    zoom: Float = 1f,
    houseAt: Float = PaintingPlacement.HOUSE_ON_FRAME,
    targetPx: Int = 2048,
) {
    val context = LocalContext.current
    val assetPath = "paintings/${painting.file}.jpg"
    val cacheKey = "asset:$assetPath:$targetPx"
    var image by remember(cacheKey) { mutableStateOf(Pictures.cached(cacheKey)) }
    LaunchedEffect(cacheKey) {
        if (image == null) image = Pictures.loadAsset(context, assetPath, targetPx = targetPx)
    }
    Canvas(modifier.clipToBounds().background(painting.sky)) {
        val img = image ?: return@Canvas
        val p = PaintingPlacement.place(
            frameW = size.width,
            frameH = size.height,
            aspect = img.width.toFloat() / img.height.coerceAtLeast(1),
            clearOfBars = clearOfBars.toPx(),
            zoom = zoom,
            houseAt = houseAt,
        )
        drawImage(
            image = img,
            srcOffset = IntOffset.Zero,
            srcSize = IntSize(img.width, img.height),
            dstOffset = IntOffset(p.x.roundToInt(), p.y.roundToInt()),
            dstSize = IntSize(p.width.roundToInt(), p.height.roundToInt()),
            filterQuality = FilterQuality.High,
        )
        if (p.bottom < size.height) {
            drawRect(painting.ground, topLeft = Offset(0f, p.bottom - 1f), size = Size(size.width, size.height - p.bottom + 1f))
            // The painting's foot melts into its ground (android-tablet-n004): no line where the picture stops.
            val melt = 32.dp.toPx().coerceAtMost(p.height * 0.1f)
            drawRect(
                androidx.compose.ui.graphics.Brush.verticalGradient(
                    listOf(painting.ground.copy(alpha = 0f), painting.ground),
                    startY = p.bottom - melt,
                    endY = p.bottom,
                ),
                topLeft = Offset(0f, p.bottom - melt),
                size = Size(size.width, melt),
            )
        }
    }
}
