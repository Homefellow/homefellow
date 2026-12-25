package org.homefellow.app.design

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import kotlin.math.max
import org.homefellow.app.screen.Painting
import org.homefellow.app.screen.Pictures

/**
 * Where the house's lit window is on a painting drawn as `PaintingImage` draws it (cropped to cover, aligned 0.53
 * across and 0.3 down), as iOS `Painting.litWindow` and `PaintingView.placement` measure it.
 */
object LitWindow {
    /** The middle of the big lit ground-floor window, as a share of the painting's width and height (iOS). */
    fun centre(painting: Painting): Pair<Float, Float> = when (painting) {
        Painting.Morning -> 0.767f to 0.652f
        Painting.LateMorning -> 0.771f to 0.646f
        Painting.Afternoon -> 0.767f to 0.643f
        Painting.Evening -> 0.771f to 0.643f
        Painting.Night -> 0.769f to 0.643f
        Painting.NightAtRest -> 0.771f to 0.643f
    }

    /** The window's size, as a share of the painting's width and height. */
    const val WIDTH = 0.14f
    const val HEIGHT = 0.13f

    /** The window's centre and size in a frame of [frameW] × [frameH] showing an image of [imageW] × [imageH]. */
    fun place(painting: Painting, frameW: Float, frameH: Float, imageW: Float, imageH: Float): Pair<Offset, Size> {
        val scale = max(frameW / imageW, frameH / imageH)
        val w = imageW * scale
        val h = imageH * scale
        // BiasAlignment(0.53, 0.3): a bias b puts the image's spare room (frame − image) at (1 + b) / 2.
        val x = (frameW - w) * (1 + 0.53f) / 2
        val y = (frameH - h) * (1 + 0.3f) / 2
        val (cx, cy) = centre(painting)
        return Offset(x + w * cx, y + h * cy) to Size(w * WIDTH, h * HEIGHT)
    }
}

/**
 * With nothing needing you, the lit window breathes once: its glow from 0.18 to 0.40 and back to rest at 0.30, over
 * 2.8 s ([Motion.windowBreathes]); with Reduce Motion it fades straight to rest (iOS `BreathingWindow`).
 */
@Composable
fun BreathingWindow(
    painting: Painting,
    breathing: Boolean,
    modifier: Modifier = Modifier,
    /** Drawn over a [org.homefellow.app.screen.PaintingFrame] under bars: its placement, not the old crop. */
    framedClearOfBars: androidx.compose.ui.unit.Dp? = null,
    framedZoom: Float = 1f,
) {
    val reduce = rememberReduceMotion()
    val glow = remember { Animatable(0.18f) }
    LaunchedEffect(breathing) {
        if (!breathing) {
            glow.snapTo(0.18f)
            return@LaunchedEffect
        }
        if (reduce) {
            glow.animateTo(0.30f, Motion.reduced())
        } else {
            glow.animateTo(0.40f, Motion.windowBreathes())
            glow.animateTo(0.30f, Motion.windowBreathes())
        }
    }
    val image = Pictures.cached("asset:paintings/${painting.file}.jpg:1024")
        ?: Pictures.cached("asset:paintings/${painting.file}.jpg:2048")
    Canvas(modifier) {
        val iw = image?.width?.toFloat() ?: 2f * size.height
        val ih = image?.height?.toFloat() ?: size.height
        val (centre, window) = if (framedClearOfBars != null) {
            val p = org.homefellow.app.screen.PaintingPlacement.place(
                size.width, size.height, iw / ih, framedClearOfBars.toPx(), framedZoom,
            )
            val (cx, cy) = LitWindow.centre(painting)
            Offset(p.x + p.width * cx, p.y + p.height * cy) to Size(p.width * LitWindow.WIDTH, p.height * LitWindow.HEIGHT)
        } else {
            LitWindow.place(painting, size.width, size.height, iw, ih)
        }
        val w = window.width * 1.3f
        val h = window.height * 1.3f
        val light = Color(0xFFFFD766)
        drawOval(
            brush = Brush.radialGradient(
                colors = listOf(light.copy(alpha = glow.value), light.copy(alpha = glow.value * 0.4f), Color.Transparent),
                center = centre,
                radius = max(window.width, window.height) * 0.6f,
            ),
            topLeft = Offset(centre.x - w / 2, centre.y - h / 2),
            size = Size(w, h),
            blendMode = BlendMode.Plus,
        )
    }
}
