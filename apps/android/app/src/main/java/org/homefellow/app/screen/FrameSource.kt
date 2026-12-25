package org.homefellow.app.screen

import android.content.Context
import androidx.core.content.edit
import java.io.File
import org.homefellow.app.ThisDevice
import org.homefellow.app.photos.PhotoPick

/**
 * What the family screen shows while it rests (docs/app.md, "22. The family screen", Resting): the paintings, this
 * tablet's own photos, one of the household's frames (a photo collection made for the family screen: phones are
 * enough, each photo's proof is here already), or an album in the home library when the household has an always-on
 * Homefellow this tablet can reach. Chosen on this device and kept on it. Night never shows photos.
 */
sealed interface FrameShow {
    data object Paintings : FrameShow
    data object Local : FrameShow
    data class Collection(val id: String) : FrameShow
    data class HubAlbum(val id: String) : FrameShow
}

/** One photo the resting screen can show. */
sealed interface FrameSlide {
    /** Its key, for drawing it once. */
    val key: String

    /** One of this tablet's own resting photos. */
    data class LocalFile(val file: File) : FrameSlide {
        override val key: String get() = "local:${file.absolutePath}"
    }

    /** A frame's photo: its proof, a household file this tablet holds. */
    data class HouseholdFile(val fileId: String) : FrameSlide {
        override val key: String get() = "file:$fileId"
    }

    /** A photo in the home library, fetched at display size as it comes up. */
    data class HubAsset(val assetId: String) : FrameSlide {
        override val key: String get() = "hub:$assetId"
    }
}

/** A choice in the resting screen's picker: what it's kept as, and what it says. */
data class FrameChoice(val source: String, val label: String)

/** The pure rules for what the resting screen shows (the same as `apps/ios`'s `FrameRules`). */
object FrameRules {
    const val PAINTINGS = "paintings"
    const val LOCAL = "local"
    const val COLLECTION = "collection:"
    const val HUB = "hub:"

    /** The most photos a frame or an album shows. */
    const val MAX_SLIDES = 60

    const val PAINTINGS_LABEL = "Paintings"

    /** "Photos on this tablet", with the device's own word, as the iPad says "Photos on this iPad". */
    fun localLabel(device: String): String = "Photos on this $device"

    /** This device's own photos, by its word ("phone" or "tablet"). */
    val LOCAL_LABEL: String get() = localLabel(ThisDevice.word)

    /** "Summer at the lake · Home library" */
    fun albumLabel(name: String): String = "$name · Home library"

    /** What shows when nothing (or nothing that's still there) is chosen: this tablet's photos when it has some. */
    fun default(localCount: Int): FrameShow = if (localCount > 0) FrameShow.Local else FrameShow.Paintings

    /**
     * What [source] shows: nothing but the paintings while "Show photos while resting" ([enabled]) is off; else a
     * choice that's still good wins, and one that isn't (a frame that's gone or isn't a frame any more, an album
     * with no reachable hub) falls back to this tablet's photos, or the paintings when it has none. Nothing chosen
     * is today's behaviour: this tablet's photos when on and here, else the paintings.
     */
    fun resolve(
        source: String?,
        frameCollectionIds: Set<String>,
        hubReady: Boolean,
        localCount: Int,
        enabled: Boolean,
    ): FrameShow {
        if (!enabled) return FrameShow.Paintings
        val s = source?.trim().orEmpty()
        val chosen: FrameShow? = when {
            s == PAINTINGS -> FrameShow.Paintings
            s.startsWith(COLLECTION) -> s.removePrefix(COLLECTION).takeIf { it in frameCollectionIds }?.let { FrameShow.Collection(it) }
            s.startsWith(HUB) -> s.removePrefix(HUB).takeIf { hubReady && it.isNotBlank() }?.let { FrameShow.HubAlbum(it) }
            else -> null
        }
        return chosen ?: default(localCount)
    }

    /** What [show] is kept as. */
    fun source(show: FrameShow): String = when (show) {
        FrameShow.Paintings -> PAINTINGS
        FrameShow.Local -> LOCAL
        is FrameShow.Collection -> COLLECTION + show.id
        is FrameShow.HubAlbum -> HUB + show.id
    }

    /** The choice kept, as the picker shows it chosen: nothing (or a word from a newer app) is this tablet's photos. */
    fun chosen(stored: String?): String {
        val s = stored?.trim().orEmpty()
        return when {
            s == PAINTINGS -> PAINTINGS
            s.startsWith(COLLECTION) && s.length > COLLECTION.length -> s
            s.startsWith(HUB) && s.length > HUB.length -> s
            else -> LOCAL
        }
    }

    /**
     * "Photos from": this tablet's photos, each frame by its title, and (only with a reachable hub) each home library
     * album. A choice no longer offered stays listed while it's chosen ([stored], by the name it was chosen by), so
     * the picker shows what's kept; but never a home library album once the household has no hub at all ([hasHub]):
     * a phones-only household never sees one. Shown only when there's more than this tablet's own to choose.
     */
    fun choices(
        frames: List<Pair<String, String>>,
        albums: List<Pair<String, String>>,
        hubReady: Boolean,
        stored: String? = null,
        storedName: String? = null,
        hasHub: Boolean = hubReady,
    ): List<FrameChoice> {
        val out = mutableListOf(FrameChoice(LOCAL, LOCAL_LABEL))
        frames.forEach { (id, title) -> out += FrameChoice(COLLECTION + id, title) }
        if (hubReady) albums.forEach { (id, name) -> out += FrameChoice(HUB + id, albumLabel(name)) }
        val kept = chosen(stored)
        val keepable = kept != PAINTINGS && (hasHub || !kept.startsWith(HUB))
        if (keepable && out.none { it.source == kept }) out += FrameChoice(kept, storedName?.takeIf { it.isNotBlank() } ?: LOCAL_LABEL)
        return out
    }

    /**
     * The chip shown chosen among [choices]: the choice kept ([stored]) while it's listed, else this tablet's photos,
     * which is what the screen falls back to (a home library album once the household has no hub).
     */
    fun selected(choices: List<FrameChoice>, stored: String?): String =
        chosen(stored).takeIf { kept -> choices.any { it.source == kept } } ?: LOCAL

    /**
     * The photos kept up when [show]'s couldn't be read this time: the same show's stay ([slides]); another show's
     * (this tablet's own, an album, a different frame) never do.
     */
    fun keptOnMiss(shownBefore: FrameShow, show: FrameShow, slides: List<FrameSlide>): List<FrameSlide> =
        if (shownBefore == show) slides else emptyList()

    /**
     * A frame's photos, as many as it shows: each by its proof once it's on this tablet ([held], by file); a photo
     * kept in the home library whose proof isn't here (none, or still on its way), from the library when it's
     * reachable; else left out for now, never an empty slide.
     */
    fun collectionSlides(picks: List<PhotoPick>, held: Set<String>, hubReady: Boolean): List<FrameSlide> = picks.mapNotNull { p ->
        val file = p.file
        val asset = p.libraryAsset
        when {
            file != null && file in held -> FrameSlide.HouseholdFile(file)
            hubReady && asset != null -> FrameSlide.HubAsset(asset)
            else -> null
        }
    }.take(MAX_SLIDES)
}

/** The resting picker's words. */
object FrameWords {
    const val PHOTOS_FROM = "Photos from"

    /**
     * Under "Resting screen photos" on the family screen: only the photos added here stay on this tablet; a frame
     * comes from the family's phones (and a home library album from the home hub).
     */
    const val SCREEN_LINE =
        "Show family photos while this screen rests: photos added here stay only on this tablet, or show a frame the family picks together. Night mode always stays dim and dark."

    /** Under the resting settings in Settings, on this [device] ("phone", "tablet"): the iPad's words. */
    fun settingsLine(device: String): String =
        "Photos added here stay only on this $device. A frame the family picks together comes from their phones. With none, the resting screen shows the house paintings. Night mode always stays dark."

    /** "Remove all resting photos from this tablet?", with nothing under it (the iPad's question). */
    fun removeAllQuestion(device: String): String = "Remove all resting photos from this $device?"

    /** "Photos on this tablet", or "Photos on this tablet (12)" once there are some. */
    fun localHeading(device: String, count: Int): String =
        if (count == 0) FrameRules.localLabel(device) else "${FrameRules.localLabel(device)} ($count)"

    /**
     * Whether this device's own photos are what's chosen (or the paintings): only then are Add photos, Remove all and
     * the photos themselves shown, as on the iPad; a frame's or an album's come from elsewhere.
     */
    fun showsOwnPhotos(selected: String): Boolean = selected == FrameRules.LOCAL || selected == FrameRules.PAINTINGS

    /** The line under "Resting screen photos": "Paintings", "12 photos · Every 1 min", "Kitchen frame · Every 1 min". */
    fun summary(show: FrameShow, name: String?, slides: Int, intervalSeconds: Int): String = when (show) {
        FrameShow.Paintings -> FrameRules.PAINTINGS_LABEL
        FrameShow.Local -> RestingPhotoRules.summary(true, slides, intervalSeconds)
        else -> name?.let { "$it · Every ${RestingPhotoRules.formatInterval(intervalSeconds)}" }
            ?: RestingPhotoRules.summary(true, slides, intervalSeconds)
    }
}

/** This device's choice of what it shows while resting, kept with its resting photos' settings. */
object FrameSourceStore {
    const val KEY_SOURCE = "screen.frame.source"
    const val KEY_NAME = "screen.frame.name"

    private fun prefs(context: Context) = context.getSharedPreferences(RestingPhotosStore.PREFS, Context.MODE_PRIVATE)

    /** The choice kept (`paintings`, `local`, `collection:<id>`, `hub:<album>`), or null: the default. */
    fun source(context: Context): String? = prefs(context).getString(KEY_SOURCE, null)?.takeIf { it.isNotBlank() }

    /** The name it was chosen by ("Kitchen frame"). */
    fun name(context: Context): String? = prefs(context).getString(KEY_NAME, null)?.takeIf { it.isNotBlank() }

    /** Keeps [choice] (by the name it's chosen by, for the summary), and turns photos on while resting. */
    fun choose(context: Context, choice: FrameChoice) {
        prefs(context).edit {
            putString(KEY_SOURCE, choice.source)
            putString(KEY_NAME, if (choice.source == FrameRules.LOCAL) "" else choice.label)
        }
        RestingPhotosStore.setEnabled(context, true)
    }
}
