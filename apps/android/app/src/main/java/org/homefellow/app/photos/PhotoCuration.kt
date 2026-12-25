package org.homefellow.app.photos

/**
 * Choosing the best of a collection's photos on this phone alone (docs/app.md, "26. Photos"), with no home hub, the
 * same rules as the iPhone's (`apps/ios/Core/PhotoCurator.swift`): the faces in each photo (none is scenery, three or
 * more a group shot), how good it looks (how sharp and well exposed it is, the score the iPhone falls back to), and
 * which are similar shots of one moment, the best of each marked. This file is the pure part, so the JVM tests drive
 * it; the looking itself is `PhotoLooker.kt`.
 */

/** What looking at a photo found, beside the photos around it. */
data class PhotoCurationScore(
    /** The faces in it: 0 is scenery, 1 or 2 people, 3 or more a group shot. */
    val faceCount: Int = 0,
    /** How good it looks, from about -1 to 1; null when it couldn't be worked out. */
    val aestheticsScore: Float? = null,
    /** A screenshot, a receipt: kept, but not a photo to frame. */
    val isUtility: Boolean = false,
    /** Its similar shots' group, the same number for every photo of one moment; null for a photo like no other. */
    val burstGroup: Int? = null,
    /** The best of its similar shots, the one Hide similar shots keeps. */
    val isBestInBurst: Boolean = false,
) {
    /** Its place among the best shots: how good it looks, a utility shot below any photo. */
    val quality: Float get() = (aestheticsScore ?: -1f) - (if (isUtility) 2f else 0f)

    /** One of a burst that isn't its best: hidden by Hide similar shots. */
    val isSimilarShot: Boolean get() = burstGroup != null && !isBestInBurst
}

/** Which photos show, by who's in them: All photos, Group shots, With people, Scenery. */
enum class PhotoCurationFilter {
    All,

    /** Three faces or more. */
    GroupShots,

    /** One face or more. */
    WithPeople,

    /** No faces. */
    Scenery,
    ;

    /** Whether a photo shows: every photo for [All]; for the others, only one that has been looked at. */
    fun includes(score: PhotoCurationScore?): Boolean {
        if (this == All) return true
        val faces = score?.faceCount ?: return false
        return when (this) {
            All -> true
            GroupShots -> faces >= 3
            WithPeople -> faces >= 1
            Scenery -> faces == 0
        }
    }
}

/** A photo being curated: its id, the order it came in (a collection's: the most liked first), and when it was picked. */
data class CuratedPhoto(val id: String, val order: Int, val date: String? = null, val score: PhotoCurationScore? = null)

object PhotoCuration {
    /** Two photos' prints closer than this (the share of their 64 bits that differ) are similar shots of one moment. */
    const val SIMILAR_DISTANCE: Float = 0.16f

    /**
     * The photos that show, in order: those [filter] lets through, less the similar shots that aren't their burst's
     * best when [hideSimilar], sorted by [sort] (ties in the order they came).
     */
    fun arrange(photos: List<CuratedPhoto>, filter: PhotoCurationFilter, sort: PhotoSort, hideSimilar: Boolean): List<CuratedPhoto> {
        val kept = photos.filter { p -> filter.includes(p.score) && !(hideSimilar && p.score?.isSimilarShot == true) }
        return when (sort) {
            PhotoSort.MostLiked -> kept.sortedBy { it.order }
            PhotoSort.Newest -> kept.sortedWith(
                compareBy<CuratedPhoto> { if (it.date == null) 1 else 0 }
                    .thenByDescending { it.date.orEmpty() }
                    .thenBy { it.order },
            )
            PhotoSort.BestShots -> kept.sortedWith(
                compareBy<CuratedPhoto> { if (it.score == null) 1 else 0 }
                    .thenByDescending { it.score?.quality ?: 0f }
                    .thenBy { it.order },
            )
        }
    }

    /**
     * The similar shots among [count] photos: two closer than [threshold] share a group, and so does every photo close
     * to one of a group's. Groups are numbered from 0 in the order they first appear; a photo like no other has none.
     * [distance] is null for two that can't be compared.
     */
    fun bursts(count: Int, threshold: Float = SIMILAR_DISTANCE, distance: (Int, Int) -> Float?): List<Int?> {
        if (count <= 1) return List(maxOf(0, count)) { null }
        val parent = IntArray(count) { it }
        fun root(start: Int): Int {
            var i = start
            while (parent[i] != i) {
                parent[i] = parent[parent[i]]
                i = parent[i]
            }
            return i
        }
        for (i in 0 until count) {
            for (j in i + 1 until count) {
                val d = distance(i, j) ?: continue
                if (d >= threshold) continue
                val a = root(i)
                val b = root(j)
                if (a != b) parent[maxOf(a, b)] = minOf(a, b)
            }
        }
        val size = HashMap<Int, Int>()
        for (i in 0 until count) size[root(i)] = (size[root(i)] ?: 0) + 1
        val number = HashMap<Int, Int>()
        return (0 until count).map { i ->
            val r = root(i)
            if ((size[r] ?: 0) <= 1) {
                null
            } else {
                number.getOrPut(r) { number.size }
            }
        }
    }

    /** The scores with their bursts marked: each group's best (the highest quality, the first on a tie) is its best in burst. */
    fun marking(scores: List<PhotoCurationScore>, bursts: List<Int?>): List<PhotoCurationScore> {
        val best = HashMap<Int, Int>()
        bursts.forEachIndexed { i, group ->
            if (group == null || i >= scores.size) return@forEachIndexed
            val b = best[group]
            if (b != null && scores[b].quality >= scores[i].quality) return@forEachIndexed
            best[group] = i
        }
        return scores.mapIndexed { i, score ->
            val group = bursts.getOrNull(i)
            score.copy(burstGroup = group, isBestInBurst = group != null && best[group] == i)
        }
    }

    /** How unlike two 64-bit prints are: the share of their bits that differ (0 is the same picture). */
    fun printDistance(a: Long, b: Long): Float = java.lang.Long.bitCount(a xor b) / 64f

    /**
     * A photo's print (a difference hash): a 9 by 8 grey copy, each bit whether a pixel is lighter than the one to its
     * right. Similar shots of one moment have prints a few bits apart. [grey] is row by row, [width] by [height].
     */
    fun print(grey: IntArray, width: Int, height: Int): Long {
        if (width <= 0 || height <= 0 || grey.size < width * height) return 0L
        fun at(x: Int, y: Int): Int {
            // The mean of the source pixels under one cell of the 9 by 8 grid.
            val x0 = x * width / 9
            val x1 = maxOf(x0 + 1, (x + 1) * width / 9)
            val y0 = y * height / 8
            val y1 = maxOf(y0 + 1, (y + 1) * height / 8)
            var sum = 0L
            var n = 0
            for (yy in y0 until minOf(y1, height)) for (xx in x0 until minOf(x1, width)) {
                sum += grey[yy * width + xx]
                n++
            }
            return if (n == 0) 0 else (sum / n).toInt()
        }
        var bits = 0L
        var k = 0
        for (y in 0 until 8) {
            for (x in 0 until 8) {
                if (at(x, y) > at(x + 1, y)) bits = bits or (1L shl k)
                k++
            }
        }
        return bits
    }

    /**
     * How sharp and well exposed a photo is, from -1 to 1, the score the iPhone stands in with: the spread of its edges
     * (the variance of its Laplacian on a small grey copy), less for one nearly black or nearly white. Null for a
     * picture too small to tell.
     */
    fun sharpness(grey: IntArray, width: Int, height: Int): Float? {
        if (width < 3 || height < 3 || grey.size < width * height) return null
        var sum = 0.0
        var squares = 0.0
        for (y in 1 until height - 1) {
            for (x in 1 until width - 1) {
                val i = y * width + x
                val lap = 4.0 * grey[i] - grey[i - 1] - grey[i + 1] - grey[i - width] - grey[i + width]
                sum += lap
                squares += lap * lap
            }
        }
        val n = ((width - 2) * (height - 2)).toDouble()
        val mean = sum / n
        val variance = maxOf(0.0, squares / n - mean * mean)
        val sharp = minOf(1.0, kotlin.math.log10(1 + variance) / 3.5)
        val light = grey.take(width * height).sumOf { it.toLong() }.toDouble() / (width * height) / 255.0
        val exposure = when {
            light < 0.12 -> (0.12 - light) / 0.12
            light > 0.9 -> (light - 0.9) / 0.1
            else -> 0.0
        }
        return (sharp * 2 - 1 - exposure * 0.5).coerceIn(-1.0, 1.0).toFloat()
    }
}

/** What looking at one photo found, before it's set beside the others. */
data class PhotoLook(val faceCount: Int, val aestheticsScore: Float?, val print: Long?) {
    val score: PhotoCurationScore get() = PhotoCurationScore(faceCount = faceCount, aestheticsScore = aestheticsScore)
}

/** The looks' scores with their similar shots found, in the looks' order (null where there's no look). */
fun compareLooks(looks: List<PhotoLook?>): List<PhotoCurationScore?> {
    val present = looks.indices.filter { looks[it] != null }
    val found = present.map { looks[it]!! }
    val groups = PhotoCuration.bursts(found.size) { a, b ->
        val x = found[a].print
        val y = found[b].print
        if (x == null || y == null) null else PhotoCuration.printDistance(x, y)
    }
    val marked = PhotoCuration.marking(found.map { it.score }, groups)
    val out = MutableList<PhotoCurationScore?>(looks.size) { null }
    present.forEachIndexed { k, i -> out[i] = marked[k] }
    return out
}
