package org.homefellow.app.photos

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.media.FaceDetector
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext

/**
 * Looking at a collection's proofs on this phone alone, with the system's own tools (no download, nothing sent, no
 * home hub): Android's built-in face finder ([FaceDetector]) counts the faces, the sharpness and exposure score says
 * how good it looks (the score the iPhone falls back to where its aesthetics score can't run), and a small print of
 * each finds the similar shots of one moment. The rules are the pure [PhotoCuration].
 */
object PhotoLooker {
    /** The long side, in pixels, a photo is looked at for faces: quick, and still large enough for a group shot. */
    private const val LOOK_PIXELS = 1024

    /** The most faces counted in one photo: past three it's a group shot whatever the number. */
    private const val MAX_FACES = 12

    /** How many photos are looked at side by side. */
    private val lanes: Int get() = (Runtime.getRuntime().availableProcessors() / 2).coerceIn(2, 4)

    /** Looks at the proof at [path] (a proof is already upright), drawn small; null when it can't be read. */
    fun look(path: String): PhotoLook? = runCatching {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        val opts = BitmapFactory.Options().apply {
            inSampleSize = PhotosProof.sampleSize(bounds.outWidth, bounds.outHeight, LOOK_PIXELS)
            inPreferredConfig = Bitmap.Config.RGB_565
        }
        val upright = BitmapFactory.decodeFile(path, opts) ?: return null
        try {
            val faces = faces(upright)
            val grey = grey(upright, 256)
            val tiny = grey(upright, 32)
            PhotoLook(
                faceCount = faces,
                aestheticsScore = grey?.let { (px, w, h) -> PhotoCuration.sharpness(px, w, h) },
                print = tiny?.let { (px, w, h) -> PhotoCuration.print(px, w, h) },
            )
        } finally {
            upright.recycle()
        }
    }.getOrNull()

    /**
     * Looks at each photo, a few side by side off the main thread, saying [progress] (done, of) as each is done. The
     * looks are in the photos' order; null for one that couldn't be read.
     */
    suspend fun look(paths: List<String>, progress: (Int, Int) -> Unit = { _, _ -> }): List<PhotoLook?> = coroutineScope {
        val gate = Semaphore(lanes)
        var done = 0
        paths.map { path ->
            async(Dispatchers.Default) {
                gate.withPermit {
                    ensureActive()
                    val found = look(path)
                    withContext(Dispatchers.Main) {
                        done += 1
                        progress(done, paths.size)
                    }
                    found
                }
            }
        }.awaitAll()
    }

    /** The faces in [bitmap]: the system's face finder needs RGB 565 and an even width. */
    private fun faces(bitmap: Bitmap): Int {
        val evenWidth = bitmap.width - (bitmap.width % 2)
        if (evenWidth < 2 || bitmap.height < 2) return 0
        val ready = if (bitmap.config == Bitmap.Config.RGB_565 && evenWidth == bitmap.width) {
            bitmap
        } else {
            Bitmap.createBitmap(evenWidth, bitmap.height, Bitmap.Config.RGB_565).also { Canvas(it).drawBitmap(bitmap, 0f, 0f, null) }
        }
        return try {
            val found = arrayOfNulls<FaceDetector.Face>(MAX_FACES)
            FaceDetector(ready.width, ready.height, MAX_FACES).findFaces(ready, found)
        } catch (_: Throwable) {
            0
        } finally {
            if (ready !== bitmap) ready.recycle()
        }
    }

    /** [bitmap] in grey (0 to 255), its long side at most [longSide]: the pixels row by row, the width and height. */
    private fun grey(bitmap: Bitmap, longSide: Int): Triple<IntArray, Int, Int>? {
        val long = maxOf(bitmap.width, bitmap.height)
        if (long <= 0) return null
        val factor = minOf(1.0, longSide.toDouble() / long)
        val w = maxOf(1, (bitmap.width * factor).toInt())
        val h = maxOf(1, (bitmap.height * factor).toInt())
        val small = Bitmap.createScaledBitmap(bitmap, w, h, true)
        val argb = IntArray(w * h)
        small.getPixels(argb, 0, w, 0, 0, w, h)
        if (small !== bitmap) small.recycle()
        val out = IntArray(w * h) { i ->
            val c = argb[i]
            (((c shr 16) and 0xFF) * 299 + ((c shr 8) and 0xFF) * 587 + (c and 0xFF) * 114) / 1000
        }
        return Triple(out, w, h)
    }
}
