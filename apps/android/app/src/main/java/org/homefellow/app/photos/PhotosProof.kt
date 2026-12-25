package org.homefellow.app.photos

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import androidx.core.graphics.createBitmap
import androidx.core.graphics.scale
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.time.LocalDate
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * A photo picked into a collection goes to every phone in the household, so it's picked as a small proof
 * (docs/ffi.md, "Proofs, so phones are enough"): drawn at most 2048 pixels on its long side, written as a JPEG of at
 * most 900 KiB (under the core's 1 MiB, so a proof is never refused for its size), turned the right way up, and with
 * nothing of the original's metadata (no place, no camera). The original stays on this phone. The same limits as
 * `apps/ios/Core/PhotosProof.swift`; the arithmetic is pure, for the JVM tests.
 */
object PhotosProof {
    /** The longest side of a proof, in pixels. */
    const val MAX_LONG_SIDE = 2048

    /** The largest proof written, in bytes: 900 KiB. */
    const val MAX_BYTES = 900 * 1024

    /** Never drawn smaller than this on its long side while trying to fit. */
    const val MIN_LONG_SIDE = 640

    /** The JPEG qualities tried, best first, before the photo is drawn smaller. */
    val QUALITIES: List<Int> = listOf(85, 78, 70, 62, 55, 48)

    /** A proof, written where the core reads it; the caller removes it once the core has kept it. */
    data class Proof(val path: String, val bytes: Int, val width: Int, val height: Int, val takenOn: String?)

    // ---- The arithmetic ----

    /** The power-of-two step a photo is decoded at so its long side is still at least [longSide]. */
    fun sampleSize(width: Int, height: Int, longSide: Int = MAX_LONG_SIDE): Int {
        val longest = maxOf(width, height)
        if (longest <= 0 || longSide <= 0) return 1
        var sample = 1
        while (longest / (sample * 2) >= longSide) sample *= 2
        return sample
    }

    /** A photo's size with its long side at most [longSide], its shape kept; never larger than it is. */
    fun fitted(width: Int, height: Int, longSide: Int = MAX_LONG_SIDE): Pair<Int, Int> {
        val longest = maxOf(width, height)
        if (longest <= longSide || longest <= 0) return width.coerceAtLeast(1) to height.coerceAtLeast(1)
        val factor = longSide.toDouble() / longest
        return Math.round(width * factor).toInt().coerceAtLeast(1) to Math.round(height * factor).toInt().coerceAtLeast(1)
    }

    /** The next long side to try, four fifths of this one; null once it would be smaller than [MIN_LONG_SIDE]. */
    fun smaller(side: Int): Int? {
        val next = side * 4 / 5
        return if (next >= MIN_LONG_SIDE) next else null
    }

    /** `2026:07:04 15:22:01` as `2026-07-04`; null for anything else (a camera with no clock writes zeros). */
    fun dayFromExif(text: String?): String? {
        val parts = text?.take(10)?.split(':') ?: return null
        if (parts.size != 3 || parts.any { p -> p.isEmpty() || !p.all { it.isDigit() } }) return null
        val (y, m, d) = parts.map { it.toInt() }
        if (y !in 1900..2999) return null
        return runCatching { LocalDate.of(y, m, d).toString() }.getOrNull()
    }

    // ---- Making a proof ----

    /** A proof of the photo at [uri] (the photo picker's), written to the cache folder; null when it can't be read. */
    suspend fun make(context: Context, uri: Uri): Proof? = withContext(Dispatchers.IO) {
        val raw = File(context.cacheDir, "photo-pick-${System.nanoTime()}.tmp")
        try {
            context.contentResolver.openInputStream(uri)?.use { input ->
                FileOutputStream(raw).use { output -> input.copyTo(output) }
            } ?: return@withContext null
            make(raw, File(context.cacheDir, "photo-proofs"))
        } catch (_: Exception) {
            null
        } finally {
            raw.delete()
        }
    }

    /** A proof of the photo in [file], written into [folder]; null when it can't be read or made small enough. */
    fun make(file: File, folder: File): Proof? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.absolutePath, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        val decoded = BitmapFactory.decodeFile(
            file.absolutePath,
            BitmapFactory.Options().apply { inSampleSize = sampleSize(bounds.outWidth, bounds.outHeight) },
        ) ?: return null
        val exif = runCatching { ExifInterface(file.absolutePath) }.getOrNull()
        val upright = turned(decoded, exif?.getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL))
        if (upright !== decoded) decoded.recycle()
        // When it was taken: DateTimeOriginal, else DateTimeDigitized, as the iPhone reads it (never the file's
        // last-changed DateTime). The tags' constants are newer than this app's oldest Android.
        val takenOn = dayFromExif(exif?.getAttribute("DateTimeOriginal") ?: exif?.getAttribute("DateTimeDigitized"))
        try {
            var side = MAX_LONG_SIDE
            while (true) {
                val (w, h) = fitted(upright.width, upright.height, side)
                val drawn = onWhite(upright, w, h)
                val bytes = fittedJpeg(drawn)
                if (drawn !== upright) drawn.recycle()
                if (bytes != null) {
                    folder.mkdirs()
                    val out = File(folder, "proof-${System.nanoTime()}.jpg")
                    out.writeBytes(bytes)
                    return Proof(out.absolutePath, bytes.size, w, h, takenOn)
                }
                side = smaller(minOf(side, maxOf(w, h))) ?: return null
            }
        } finally {
            upright.recycle()
        }
    }

    /** The image as a JPEG at the best quality that fits in [MAX_BYTES]; null when none does. */
    private fun fittedJpeg(bitmap: Bitmap): ByteArray? {
        for (q in QUALITIES) {
            val out = ByteArrayOutputStream()
            if (!bitmap.compress(Bitmap.CompressFormat.JPEG, q, out)) return null
            if (out.size() <= MAX_BYTES) return out.toByteArray()
        }
        return null
    }

    /** The bitmap at [w] by [h], laid on white (a JPEG has no see-through parts). */
    private fun onWhite(bitmap: Bitmap, w: Int, h: Int): Bitmap {
        if (!bitmap.hasAlpha() && bitmap.width == w && bitmap.height == h) return bitmap
        val scaled = if (bitmap.width == w && bitmap.height == h) bitmap else bitmap.scale(w, h)
        if (!scaled.hasAlpha()) return scaled
        val flat = createBitmap(w, h)
        Canvas(flat).apply {
            drawColor(Color.WHITE)
            drawBitmap(scaled, 0f, 0f, null)
        }
        if (scaled !== bitmap) scaled.recycle()
        return flat
    }

    /** The bitmap turned as its EXIF orientation says. */
    private fun turned(bitmap: Bitmap, orientation: Int?): Bitmap {
        val matrix = Matrix()
        when (orientation) {
            ExifInterface.ORIENTATION_ROTATE_90 -> matrix.postRotate(90f)
            ExifInterface.ORIENTATION_ROTATE_180 -> matrix.postRotate(180f)
            ExifInterface.ORIENTATION_ROTATE_270 -> matrix.postRotate(270f)
            ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> matrix.postScale(-1f, 1f)
            ExifInterface.ORIENTATION_FLIP_VERTICAL -> matrix.postScale(1f, -1f)
            ExifInterface.ORIENTATION_TRANSPOSE -> {
                matrix.postRotate(90f)
                matrix.postScale(-1f, 1f)
            }
            ExifInterface.ORIENTATION_TRANSVERSE -> {
                matrix.postRotate(270f)
                matrix.postScale(-1f, 1f)
            }
            else -> return bitmap
        }
        return runCatching { Bitmap.createBitmap(bitmap, 0, 0, bitmap.width, bitmap.height, matrix, true) }.getOrDefault(bitmap)
    }
}
