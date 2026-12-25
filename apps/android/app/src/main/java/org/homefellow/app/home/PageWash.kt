package org.homefellow.app.home

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.homefellow.app.core.Household
import org.homefellow.app.design.Palette
import org.homefellow.app.screen.Pictures

/**
 * Soft blurred photo backdrop behind an Entity Page hero (matching iOS `PageWash.swift`).
 *
 * Downscales the entity's uploaded photo (or bundled face) to a small 48x48 bitmap and applies a
 * fast 2-pass box blur on [Dispatchers.IO] so it works identically on API 23 through API 36 with
 * zero RenderEffect / RenderScript dependencies. Falls back cleanly to a tinted colour wash.
 */
@Composable
internal fun PageWashBackdrop(
    picture: String?,
    washTint: Color,
    gone: Boolean,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val photosVersion by Household.photosVersion.collectAsState()
    var blurred by remember(picture, photosVersion) { mutableStateOf<ImageBitmap?>(null) }

    LaunchedEffect(picture, photosVersion) {
        val pic = picture?.trim().orEmpty()
        if (pic.isEmpty() || VehicleBodyStyle.fromPicture(pic) != null) {
            blurred = null
            return@LaunchedEffect
        }
        val source: ImageBitmap? = when {
            Pictures.isFileId(pic) -> Pictures.loadPhotoFile(context, pic, targetPx = 64)
            else -> Pictures.loadAsset(context, "faces/$pic.jpg", targetPx = 64)
        }
        val made = source?.let { img ->
            withContext(Dispatchers.Default) {
                PageWashBlur.blurBitmap(img.asAndroidBitmap(), radius = 4)
            }
        }
        blurred = made?.asImageBitmap()
    }

    val cream = Palette.Cream
    val washAlpha = PageWashBlur.alpha(gone = gone)
    // The wash stays behind the top: the spread picture never spills over the sections below.
    Box(modifier = modifier.clipToBounds()) {
        val bmp = blurred
        // The page's own picture, blurred and spread, in dark as in light (docs/app.md, Colour: the same at 36%).
        if (bmp != null) {
            Image(
                bitmap = bmp,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .fillMaxSize()
                    .scale(1.65f)
                    .alpha(washAlpha),
            )
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(
                        Brush.verticalGradient(
                            0f to cream.copy(alpha = if (Palette.isDark) 0f else 0.18f),
                            0.60f to cream.copy(alpha = 0.65f),
                            1f to cream,
                        ),
                    ),
            )
        } else {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(
                        Brush.verticalGradient(
                            0f to washTint.copy(alpha = if (gone) 0.14f else 0.34f),
                            0.65f to washTint.copy(alpha = 0.10f),
                            1f to cream,
                        ),
                    ),
            )
        }
    }
}

/** Fast, allocation-light 2-pass separable box blur working on all Android API levels (API 23+). */
internal object PageWashBlur {
    /**
     * How strongly the blurred picture shows: 36% in dark, as the guide's Colour table says (light keeps its own 36%
     * under the paper's lift); faint once the page is gone.
     */
    fun alpha(gone: Boolean): Float = if (gone) 0.14f else 0.36f

    fun blurBitmap(source: Bitmap, radius: Int = 4): Bitmap? = runCatching {
        val w = source.width.coerceAtMost(64)
        val h = source.height.coerceAtMost(64)
        if (w <= 1 || h <= 1) return null
        val small = if (source.width == w && source.height == h && source.config == Bitmap.Config.ARGB_8888) {
            source.copy(Bitmap.Config.ARGB_8888, true)
        } else {
            Bitmap.createScaledBitmap(source, w, h, true).copy(Bitmap.Config.ARGB_8888, true)
        }
        val pixels = IntArray(w * h)
        small.getPixels(pixels, 0, w, 0, 0, w, h)
        val out = boxBlurPixels(pixels, w, h, radius.coerceIn(1, 10))
        small.setPixels(out, 0, w, 0, 0, w, h)
        small
    }.getOrNull()

    internal fun boxBlurPixels(src: IntArray, w: Int, h: Int, radius: Int): IntArray {
        val temp = IntArray(w * h)
        val dst = IntArray(w * h)
        // Horizontal pass
        for (y in 0 until h) {
            val row = y * w
            for (x in 0 until w) {
                var r = 0
                var g = 0
                var b = 0
                var count = 0
                val x0 = maxOf(0, x - radius)
                val x1 = minOf(w - 1, x + radius)
                for (ix in x0..x1) {
                    val p = src[row + ix]
                    r += (p shr 16) and 0xFF
                    g += (p shr 8) and 0xFF
                    b += p and 0xFF
                    count++
                }
                temp[row + x] = (0xFF shl 24) or ((r / count) shl 16) or ((g / count) shl 8) or (b / count)
            }
        }
        // Vertical pass
        for (x in 0 until w) {
            for (y in 0 until h) {
                var r = 0
                var g = 0
                var b = 0
                var count = 0
                val y0 = maxOf(0, y - radius)
                val y1 = minOf(h - 1, y + radius)
                for (iy in y0..y1) {
                    val p = temp[iy * w + x]
                    r += (p shr 16) and 0xFF
                    g += (p shr 8) and 0xFF
                    b += p and 0xFF
                    count++
                }
                dst[y * w + x] = (0xFF shl 24) or ((r / count) shl 16) or ((g / count) shl 8) or (b / count)
            }
        }
        return dst
    }
}
