package org.homefellow.app.home

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import java.io.File
import java.io.FileOutputStream
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Loads a user-picked photo [Uri], applies EXIF orientation, downscales to at most 1200 px on the
 * longest side, and compresses to JPEG in the app's cache folder so the Rust core can ingest it
 * via `set_photo` / `add_file` well within `MAX_FILE_BYTES`.
 */
object HomePhotoPicker {
    private const val MAX_DIMENSION = 1200
    private const val JPEG_QUALITY = 85

    suspend fun prepareJpeg(context: Context, uri: Uri): File? = withContext(Dispatchers.IO) {
        val resolver = context.contentResolver
        val rawTemp = File(context.cacheDir, "photo-raw-${System.nanoTime()}.tmp")
        try {
            resolver.openInputStream(uri)?.use { input ->
                FileOutputStream(rawTemp).use { output -> input.copyTo(output) }
            } ?: return@withContext null

            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(rawTemp.absolutePath, bounds)
            if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return@withContext null

            var sample = 1
            val longest = maxOf(bounds.outWidth, bounds.outHeight)
            while (longest / (sample * 2) >= MAX_DIMENSION) {
                sample *= 2
            }

            val decodeOpts = BitmapFactory.Options().apply { inSampleSize = sample }
            val decoded = BitmapFactory.decodeFile(rawTemp.absolutePath, decodeOpts) ?: return@withContext null
            val rotated = applyExif(rawTemp.absolutePath, decoded)
            val scaled = scaleDownIfNeeded(rotated)

            val outDir = File(context.cacheDir, "photos-upload").apply { mkdirs() }
            val outFile = File(outDir, "photo-${System.nanoTime()}.jpg")
            FileOutputStream(outFile).use { fos ->
                scaled.compress(Bitmap.CompressFormat.JPEG, JPEG_QUALITY, fos)
            }
            if (scaled !== rotated) scaled.recycle()
            if (rotated !== decoded) rotated.recycle()
            decoded.recycle()
            outFile
        } catch (_: Exception) {
            null
        } finally {
            rawTemp.delete()
        }
    }

    /** Loads an EXIF-oriented preview bitmap (capped to [maxSide]) for interactive `PhotoFitSheet` cropping. */
    suspend fun loadOrientedBitmap(context: Context, uri: Uri, maxSide: Int = 2048): Bitmap? = withContext(Dispatchers.IO) {
        val resolver = context.contentResolver
        val rawTemp = File(context.cacheDir, "photo-crop-raw-${System.nanoTime()}.tmp")
        try {
            resolver.openInputStream(uri)?.use { input ->
                FileOutputStream(rawTemp).use { output -> input.copyTo(output) }
            } ?: return@withContext null

            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(rawTemp.absolutePath, bounds)
            if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return@withContext null

            var sample = 1
            val longest = maxOf(bounds.outWidth, bounds.outHeight)
            while (longest / (sample * 2) >= maxSide) {
                sample *= 2
            }

            val decoded = BitmapFactory.decodeFile(
                rawTemp.absolutePath,
                BitmapFactory.Options().apply { inSampleSize = sample },
            ) ?: return@withContext null
            val rotated = applyExif(rawTemp.absolutePath, decoded)
            if (rotated !== decoded) decoded.recycle()
            rotated
        } catch (_: Exception) {
            null
        } finally {
            rawTemp.delete()
        }
    }

    /** Crop the preview square, downscale and write a JPEG for set_photo. */
    internal suspend fun cropSquareToJpeg(
        context: Context,
        source: Bitmap,
        frame: PhotoFrame,
    ): File? {
        // A cancelled dispatcher handoff can lose the return value even
        // after writing the JPEG. Only transfer ownership on return.
        var pending: File? = null
        try {
            val ready = withContext(Dispatchers.IO) {
                val (left, top, side) = frame.square(source.width, source.height)
                val cropped = Bitmap.createBitmap(source, left, top, side, side)
                val scaled = scaleDownIfNeeded(cropped)
                val outDir = File(context.cacheDir, "photos-upload").apply { mkdirs() }
                try {
                    val file = File.createTempFile("photo-crop-", ".jpg", outDir)
                    pending = file
                    FileOutputStream(file).use { output ->
                        check(scaled.compress(Bitmap.CompressFormat.JPEG, JPEG_QUALITY, output))
                    }
                    file
                } finally {
                    if (scaled !== cropped) scaled.recycle()
                    if (cropped !== source) cropped.recycle()
                }
            }
            pending = null
            return ready
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            return null
        } finally {
            pending?.delete()
        }
    }

    private fun applyExif(path: String, bitmap: Bitmap): Bitmap {
        val orientation = runCatching {
            ExifInterface(path).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
        }.getOrDefault(ExifInterface.ORIENTATION_NORMAL)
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
        return runCatching {
            Bitmap.createBitmap(bitmap, 0, 0, bitmap.width, bitmap.height, matrix, true)
        }.getOrDefault(bitmap)
    }

    private fun scaleDownIfNeeded(bitmap: Bitmap): Bitmap {
        val longest = maxOf(bitmap.width, bitmap.height)
        if (longest <= MAX_DIMENSION) return bitmap
        val ratio = MAX_DIMENSION.toFloat() / longest.toFloat()
        val w = (bitmap.width * ratio).toInt().coerceAtLeast(1)
        val h = (bitmap.height * ratio).toInt().coerceAtLeast(1)
        return Bitmap.createScaledBitmap(bitmap, w, h, true)
    }
}
