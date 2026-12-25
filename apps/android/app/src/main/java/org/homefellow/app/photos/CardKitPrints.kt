package org.homefellow.app.photos

import java.io.File

/**
 * A card kit's print-size originals from the home library, fetched as the choices change while the kit sheet is open,
 * each tried once (as the iPhone's `CardKitPrints`), so "2 at print size from the home library" counts what really came
 * from the hub, not just which picks it keeps. [fetch] gets a pick's original (null when the hub doesn't give it: away
 * from home, or no hub); [proof] finds a pick's proof on this phone.
 */
class CardKitPrints(
    private val fetch: suspend (assetId: String) -> File?,
    private val proof: suspend (PhotoPick) -> File?,
) {
    private val originals = HashMap<String, File>()
    private val tried = HashSet<String>()

    /** How many of the last winners came as print-size originals. */
    var printCount: Int = 0
        private set

    /** The chosen picks' files, in order: an original where the hub gave one, else the proof; one with neither is left out. */
    suspend fun winners(picks: List<PhotoPick>): List<Pair<PhotoPick, File>> {
        val out = mutableListOf<Pair<PhotoPick, File>>()
        var prints = 0
        for (pick in picks) {
            val original = original(pick)
            if (original != null) {
                out += pick to original
                prints += 1
                continue
            }
            proof(pick)?.let { out += pick to it }
        }
        printCount = prints
        return out
    }

    /** Forgets the originals fetched (the caller removes their folder). */
    fun clear() {
        originals.clear()
        tried.clear()
        printCount = 0
    }

    private suspend fun original(pick: PhotoPick): File? {
        val asset = pick.libraryAsset ?: return null
        originals[pick.id]?.takeIf { it.isFile }?.let { return it }
        if (!tried.add(pick.id)) return null
        return fetch(asset)?.also { originals[pick.id] = it }
    }
}
