package org.homefellow.app.home

/** Pan is a fraction of the circle diameter, independent of screen density
 * and orientation. Preview and JPEG read the same square of source pixels. */
internal data class PhotoFrame(
    val zoom: Float = 1f,
    val x: Float = 0f,
    val y: Float = 0f,
) {
    data class Square(val left: Int, val top: Int, val side: Int)

    fun adjust(
        width: Int,
        height: Int,
        limit: Float,
        size: Float = zoom,
        dx: Float = 0f,
        dy: Float = 0f,
    ): PhotoFrame {
        val scale = size.coerceIn(1f, limit)
        val side = minOf(width, height) / scale
        fun clamp(pan: Float, pixels: Int): Float {
            val room = ((pixels / side - 1f) / 2f).coerceAtLeast(0f)
            return if (room == 0f) 0f else pan.coerceIn(-room, room)
        }
        return PhotoFrame(scale, clamp(x + dx, width), clamp(y + dy, height))
    }

    fun square(width: Int, height: Int): Square {
        require(width > 0 && height > 0)
        val side = minOf(width, height) / zoom.coerceAtLeast(1f)
        val pixels = side.toInt().coerceAtLeast(1)
        fun start(pan: Float, length: Int): Int =
            ((length - side) / 2f - pan * side).toInt().coerceIn(0, length - pixels)
        return Square(start(x, width), start(y, height), pixels)
    }
}
