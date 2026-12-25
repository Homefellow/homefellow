package org.homefellow.app.photos

import org.homefellow.app.core.ClientLimits
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.countField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.revisionField
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import java.io.File
import java.io.OutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import org.homefellow.app.contacts.CsvExported
import org.homefellow.app.contacts.Edit
import org.homefellow.app.core.CoreRefusal
import org.json.JSONObject

/**
 * Shared photo picks' shapes, as `crates/core/src/photos.rs` sends and takes them (docs/ffi.md, "Photo picks"):
 * collections of photos the family picks together, each photo picked into one, and who likes each. Every command
 * refuses a field it doesn't know (`unknown_field`), so each `toArgs()` sends exactly the fields the core's typed
 * input has and nothing else. A photo is picked as a small proof ([PhotosProof]) by its path; the original stays on
 * the phone that picked it.
 */

/** What a collection is for: picked together, a year's holiday card, or what a family screen shows. */
enum class PhotoCollectionKind(val wire: String) {
    Collection("collection"),
    HolidayCard("holiday_card"),
    Frame("frame"),
    ;

    companion object {
        /** The kind a word names, or null for a word from a newer app. */
        fun fromWire(word: String?): PhotoCollectionKind? = entries.firstOrNull { it.wire == word }
    }
}

/** The most photos a collection holds, and the largest proof the core keeps. */
object PhotoLimits {
    const val MAX_PICKS = ClientLimits.MAX_PICKS_PER_COLLECTION
    const val MAX_PROOF_BYTES = ClientLimits.PHOTO_PICK_MAX_BYTES

    /** The most photos the system picker hands over at once. */
    const val PICKER_AT_ONCE = 50

    /**
     * How many a picker offers: no more than there's room for under [most] with [have] already, and at most
     * [PICKER_AT_ONCE]; 0 when full (as the iPad caps its resting photos picker at min(50, room left)).
     */
    fun pickerRoom(have: Int, most: Int): Int = (most - have).coerceIn(0, PICKER_AT_ONCE)
}

/** A collection, as `photo_collections` lists it and `photo_collection` heads its page. */
data class PhotoCollection(
    val id: String,
    val title: String,
    /** `collection`, `holiday_card` or `frame` (or a word from a newer app, kept as it is). */
    val kind: String,
    val year: String? = null,
    val note: String? = null,
    val externalSource: String? = null,
    val pickCount: Int = 0,
    /** Likes on its picks, all told. */
    val voteCount: Int = 0,
    /** The proof of its most liked pick that has one. */
    val cover: String? = null,
    // A legacy reply can be displayed. New actions need a current version.
    val destination: String? = null,
    val revision: String? = null,
) {
    val kindValue: PhotoCollectionKind? get() = PhotoCollectionKind.fromWire(kind)
    val isHolidayCard: Boolean get() = kindValue == PhotoCollectionKind.HolidayCard
    val isFrame: Boolean get() = kindValue == PhotoCollectionKind.Frame

    /** Holds as many photos as it can. */
    val isFull: Boolean get() = pickCount >= PhotoLimits.MAX_PICKS

    /** How many more photos it holds. */
    val room: Int get() = (PhotoLimits.MAX_PICKS - pickCount).coerceAtLeast(0)
}

/** A photo picked into a collection. */
data class PhotoPick(
    val id: String,
    /** `file:<id>` for a proof kept as a household file, `immich:<asset>` for a photo kept elsewhere. */
    val refKey: String,
    /** The reference's source: `file`, `immich`. */
    val source: String,
    /** Its proof, a household file; null for a photo kept elsewhere with none. */
    val file: String? = null,
    val caption: String? = null,
    /** A day, a month or a year (`2026-07`). */
    val takenOn: String? = null,
    val votes: Int = 0,
    /** Who likes it, by person. */
    val voters: List<String> = emptyList(),
    val addedBy: String? = null,
    /** When it was picked (`2026-11-28T15:04:05.000Z`). */
    val addedAt: String? = null,
) {
    /** Kept elsewhere (a home hub's library), not as a household file. */
    val isElsewhere: Boolean get() = source != "file"

    /** The home library's id for it (`immich:<id>`'s id), or null for a photo that isn't kept there. */
    val libraryAsset: String? get() = refKey.takeIf { it.startsWith("immich:") }?.removePrefix("immich:")?.takeIf { it.isNotBlank() }

    fun likedBy(person: String?): Boolean = person != null && person in voters

    /** The same pick with [person] liking it ([on]) or not, as it will be once the like is saved: shown at once. */
    fun voted(person: String, on: Boolean): PhotoPick {
        val who = voters.filterNot { it == person } + if (on) listOf(person) else emptyList()
        return copy(voters = who, votes = who.size)
    }
}

/** A collection and its picks: the most liked first, then the first picked. */
data class PhotoCollectionPage(val collection: PhotoCollection, val picks: List<PhotoPick>) {
    /** With [pick] in place of the pick with its id, and the collection's likes counted again. */
    fun replacing(pick: PhotoPick): PhotoCollectionPage {
        val next = picks.map { if (it.id == pick.id) pick else it }
        return PhotoCollectionPage(collection.copy(voteCount = next.sumOf { it.votes }), next)
    }

    /** The picks that have a proof, as a card kit can use them. */
    val picksWithProof: List<PhotoPick> get() = picks.filter { it.file != null }
}

/**
 * The order a collection's photos show in: Most liked (as the core gives them), Newest (the latest picked first), or
 * Best shots (the best looking first, worked out on this phone; one not looked at yet last).
 */
enum class PhotoSort {
    MostLiked,
    Newest,
    BestShots,
    ;

    /** The picks in this order, with what looking found ([scores], by pick) for Best shots. */
    fun sorted(picks: List<PhotoPick>, scores: Map<String, PhotoCurationScore> = emptyMap()): List<PhotoPick> {
        val byId = picks.associateBy { it.id }
        val photos = picks.mapIndexed { i, p -> CuratedPhoto(p.id, i, p.addedAt, scores[p.id]) }
        return PhotoCuration.arrange(photos, PhotoCurationFilter.All, this, hideSimilar = false).mapNotNull { byId[it.id] }
    }
}

/** Which collections `photo_collections` lists. A filter left blank is no filter; only those given are sent. */
data class PhotoCollectionsFilter(val kind: PhotoCollectionKind? = null, val year: String? = null) {
    fun toArgs(): Map<String, Any?> = buildMap {
        kind?.let { put("kind", it.wire) }
        year.given()?.let { put("year", it) }
    }
}

/** A collection to make (`NewPhotoCollection`). Only the title is needed; blank text is left out. */
data class NewPhotoCollection(
    val title: String,
    val kind: PhotoCollectionKind? = null,
    val year: String? = null,
    val note: String? = null,
    val externalSource: String? = null,
) {
    /** The `collection` object of `add_photo_collection`. */
    fun toArgs(): Map<String, Any?> = buildMap {
        put("title", title.trim())
        kind?.let { put("kind", it.wire) }
        year.given()?.let { put("year", it) }
        note.given()?.let { put("note", it) }
        externalSource.given()?.let { put("external_source", it) }
    }
}

/** A change to a collection (`PhotoCollectionChange`): each member kept, emptied or set. Title and kind can't be emptied. */
data class PhotoCollectionChange(
    val title: Edit<String> = Edit.Keep,
    val kind: Edit<PhotoCollectionKind> = Edit.Keep,
    val year: Edit<String> = Edit.Keep,
    val note: Edit<String> = Edit.Keep,
    val externalSource: Edit<String> = Edit.Keep,
    val review: PhotoCollection? = null,
) {
    val isEmpty: Boolean
        get() = listOf(title, kind, year, note, externalSource).all { it == Edit.Keep }

    /** The `change` object of `change_photo_collection`: a kept member left out, an emptied one `null`. */
    fun toArgs(): Map<String, Any?> = buildMap {
        putEdit("title", title)
        when (kind) {
            Edit.Keep -> Unit
            Edit.Clear -> put("kind", null)
            is Edit.To -> put("kind", kind.value.wire)
        }
        putEdit("year", year)
        putEdit("note", note)
        putEdit("external_source", externalSource)
        if (review != null) put("review", review.review())
    }
}

private fun MutableMap<String, Any?>.putEdit(key: String, edit: Edit<String>) {
    when (edit) {
        Edit.Keep -> Unit
        Edit.Clear -> put(key, null)
        is Edit.To -> put(key, edit.value)
    }
}

/** Trimmed text, or null when nothing is left. */
internal fun String?.given(): String? = this?.trim()?.takeIf { it.isNotEmpty() }

/** A collection as the make or edit form holds it: plain text, empty for none. */
data class PhotoCollectionDraft(
    val title: String = "",
    val kind: PhotoCollectionKind = PhotoCollectionKind.Collection,
    /** Four digits, or empty for none. */
    val year: String = "",
    val note: String = "",
) {
    /** A title to save: something besides spaces. */
    val hasTitle: Boolean get() = title.isNotBlank()

    /** The collection to make. */
    fun toNew(): NewPhotoCollection = NewPhotoCollection(title = title.trim(), kind = kind, year = year.given(), note = note.given())

    /** What changed from [before]: only the fields that differ, an emptied one cleared. */
    fun change(before: PhotoCollection): PhotoCollectionChange {
        fun text(now: String, was: String?): Edit<String> {
            val n = now.given()
            return when {
                n == was -> Edit.Keep
                n == null -> Edit.Clear
                else -> Edit.To(n)
            }
        }
        val t = title.trim()
        return PhotoCollectionChange(
            title = if (t.isNotEmpty() && t != before.title) Edit.To(t) else Edit.Keep,
            kind = if (kind != (before.kindValue ?: PhotoCollectionKind.Collection)) Edit.To(kind) else Edit.Keep,
            year = text(year, before.year),
            note = text(note, before.note),
        )
    }

    companion object {
        fun from(c: PhotoCollection): PhotoCollectionDraft = PhotoCollectionDraft(
            title = c.title,
            kind = c.kindValue ?: PhotoCollectionKind.Collection,
            year = c.year.orEmpty(),
            note = c.note.orEmpty(),
        )
    }
}

/**
 * A photo to pick into a collection: its proof by [path] (a JPEG the app wrote), a household file already kept
 * ([file]), or a photo kept elsewhere ([refKey], with or without a proof). Only what's set is sent.
 */
data class NewPhotoPick(
    val path: String? = null,
    val file: String? = null,
    val refKey: String? = null,
    val caption: String? = null,
    /** A day, a month or a year: `2026-07-04`, `2026-07`, `2026`. */
    val takenOn: String? = null,
) {
    /** The fields of `add_photo_pick` for [collection]. */
    fun toArgs(collection: String): Map<String, Any?> = buildMap {
        put("collection", collection)
        path.given()?.let { put("path", it) }
        file.given()?.let { put("file", it) }
        refKey.given()?.let { put("ref_key", it) }
        caption.given()?.let { put("caption", it) }
        takenOn.given()?.let { put("taken_on", it) }
    }
}

/** What a saving command answered: the row it saved (a new collection's or pick's id), the entry to undo, and whether
 * it was a repeat. A pick picked already saves nothing: [entry] is null. */
data class PhotoSaved(val id: String?, val entry: String?, val repeated: Boolean = false)

/** What liking or unliking did: the save, and whether this phone's person likes it now. */
data class PhotoVoted(val saved: PhotoSaved, val voted: Boolean)

/** What adding several photos did. */
data class PhotoPicksAdded(
    val added: Int = 0,
    val already: Int = 0,
    /** Photos that couldn't be made a proof (not a photo, or damaged). */
    val unreadable: Int = 0,
    /** The refusal that stopped adding, if one did (a full collection). */
    val refusal: CoreRefusal? = null,
    /** The entries saved, for Undo; the last is the newest. */
    val entries: List<String> = emptyList(),
) {
    /** The entry Undo takes back: when exactly one photo went in, on anyone's phone (a child's too), as the iPhone offers it. */
    val undoEntry: String? get() = if (added == 1) entries.lastOrNull() else null

    operator fun plus(other: PhotoPicksAdded): PhotoPicksAdded = PhotoPicksAdded(
        added = added + other.added,
        already = already + other.already,
        unreadable = unreadable + other.unreadable,
        refusal = refusal ?: other.refusal,
        entries = entries + other.entries,
    )
}

/** Pure parsers for the photo picks' replies. */
object PhotosJson {
    private fun JSONObject.count(key: String): Int =
        countField(key).takeIf { it <= Int.MAX_VALUE }?.toInt() ?: unreadable(key)

    fun collection(o: JSONObject): PhotoCollection = PhotoCollection(
        id = o.textField("id"),
        title = o.textField("title"),
        kind = o.textField("kind"),
        year = o.optionalText("year"),
        note = o.optionalText("note"),
        externalSource = o.optionalText("external_source"),
        pickCount = o.count("pick_count"),
        voteCount = o.count("vote_count"),
        cover = o.optionalText("cover"),
        destination = if (o.has("destination")) o.revisionField("destination") else null,
        revision = if (o.has("revision")) o.revisionField("revision") else null,
    )

    fun pick(o: JSONObject): PhotoPick {
        val voters = o.optJSONArray("voters") ?: unreadable("voters")
        val people = List(voters.length()) { i ->
            (voters.opt(i) as? String)?.takeIf { it.isNotBlank() } ?: unreadable("voters")
        }
        val votes = o.count("votes")
        if (people.size != votes || people.distinct().size != votes) unreadable("votes")
        return PhotoPick(
            id = o.textField("id"),
            refKey = o.textField("ref_key"),
            source = o.textField("source"),
            file = o.optionalText("file"),
            caption = o.optionalText("caption"),
            takenOn = o.optionalText("taken_on"),
            votes = votes,
            voters = people,
            addedBy = o.optionalText("added_by"),
            addedAt = o.optionalText("added_at"),
        )
    }

    fun collections(reply: JSONObject): List<PhotoCollection> =
        reply.rows("collections").map(::collection)

    fun page(reply: JSONObject): PhotoCollectionPage {
        val album = collection(reply.optJSONObject("collection") ?: unreadable("collection"))
        val picks = reply.rows("picks").map(::pick)
        if (picks.size != album.pickCount || picks.distinctBy { it.id }.size != picks.size) unreadable("picks")
        if (picks.sumOf { it.votes.toLong() } != album.voteCount.toLong()) unreadable("vote_count")
        return PhotoCollectionPage(album, picks)
    }

    private fun added(reply: JSONObject, name: String) = SavedRow.decode(reply).also {
        if (reply.textField(name) != it.id) unreadable(name)
    }

    internal fun addedCollection(reply: JSONObject) = added(reply, "collection")
    internal fun addedPick(reply: JSONObject) = added(reply, "pick")

    fun saved(reply: JSONObject): PhotoSaved = when {
        reply.has("collection") -> addedCollection(reply)
        reply.has("pick") -> addedPick(reply)
        else -> SavedRow.decode(reply)
    }.photoSaved()

    fun voted(reply: JSONObject) = PhotoVoted(saved(reply), reply.flagField("voted"))
}

/**
 * A holiday card order kit (docs/app.md, "26. Photos"): the year's winning photos, numbered in the order chosen
 * (`01-at-the-lake.jpg`), the year's card list in a printing service's columns from the address book
 * (`recipients-shutterfly-2026.csv`), and the greeting (`card-notes.txt`), in a folder of their own (`card-kit-2026`).
 * Planned without touching a file, so a test can read the plan; then written as a folder (to share) or a ZIP (saved
 * where someone chose).
 */
data class CardKit(
    val folderName: String,
    /** Its files, in order: the photos, then the card list, then the greeting. */
    val items: List<Item>,
    val photoCount: Int,
    /** Households in the card list; null when it has none. */
    val households: Int?,
    /** How many of its photos are the home library's originals, fetched at print size. */
    val printCount: Int = 0,
) {
    /** What a file in the kit is made from. */
    sealed interface Content {
        /** A copy of a file this phone holds (a winning photo's proof). */
        data class Copy(val file: File) : Content

        /** Text, written as UTF-8. */
        data class Text(val text: String) : Content
    }

    data class Item(val name: String, val content: Content)

    /** The ZIP's name: `card-kit-2026.zip`. */
    val zipName: String get() = "$folderName.zip"

    /**
     * Writes the kit into a folder of its own inside [parent] (`card-kit-2026`, or `card-kit-2026 2` when that's
     * taken) and returns the folder. Nothing is left behind when a file can't be written.
     */
    fun writeFolder(parent: File): File {
        var folder = File(parent, folderName)
        var n = 2
        while (folder.exists()) {
            folder = File(parent, "$folderName $n")
            n += 1
        }
        check(folder.mkdirs()) { "can't make ${folder.name}" }
        try {
            for (item in items) {
                val to = File(folder, item.name)
                when (val c = item.content) {
                    is Content.Copy -> c.file.copyTo(to)
                    is Content.Text -> to.writeText(c.text, Charsets.UTF_8)
                }
            }
        } catch (e: Exception) {
            folder.deleteRecursively()
            throw e
        }
        return folder
    }

    /** Writes the kit as a ZIP, each file inside the kit's folder. */
    fun writeZip(out: OutputStream) {
        ZipOutputStream(out).use { zip ->
            for (item in items) {
                zip.putNextEntry(ZipEntry("$folderName/${item.name}"))
                when (val c = item.content) {
                    is Content.Copy -> c.file.inputStream().use { it.copyTo(zip) }
                    is Content.Text -> zip.write(c.text.toByteArray(Charsets.UTF_8))
                }
                zip.closeEntry()
            }
        }
    }

    companion object {
        /** The most winning photos chosen to begin with. */
        const val DEFAULT_WINNERS = 6

        /**
         * The kit for a year's card: the winning photos (each pick with its proof's file, or its print-size original,
         * in the order chosen), the card list as the address book wrote it (null: none), and the greeting (blank:
         * none). [printCount] of the photos are originals from the home library.
         */
        fun plan(year: String?, winners: List<Pair<PhotoPick, File>>, recipients: CsvExported?, greeting: String, printCount: Int = 0): CardKit {
            val items = mutableListOf<Item>()
            winners.forEachIndexed { i, (pick, file) ->
                items += Item(PhotosWords.photoFileName(i, pick.caption, PhotosWords.photoExtension(file.name)), Content.Copy(file))
            }
            if (recipients != null) {
                items += Item(PhotosWords.recipientsFileName(recipients.format, year.given() ?: "list"), Content.Text(recipients.csv))
            }
            greeting.given()?.let { items += Item(PhotosWords.NOTES_FILE_NAME, Content.Text(it + "\n")) }
            return CardKit(PhotosWords.kitFolderName(year), items, winners.size, recipients?.rows, printCount.coerceIn(0, winners.size))
        }

        /**
         * The photos chosen to begin with: the most liked that have a proof (or, with [fromLibrary], are in the home
         * library), up to [count]; or, when no one has liked any yet, the first of those.
         */
        fun defaultWinners(picks: List<PhotoPick>, count: Int = DEFAULT_WINNERS, fromLibrary: Boolean = false): List<String> {
            val withProof = picks.filter { usable(it, fromLibrary) }
            val liked = withProof.filter { it.votes > 0 }.sortedByDescending { it.votes }
            if (liked.isNotEmpty()) return liked.take(count).map { it.id }
            return withProof.take(1).map { it.id }
        }

        /** A pick a kit can use: one with a proof, or (with [fromLibrary]: the home library is reachable) one kept there. */
        fun usable(pick: PhotoPick, fromLibrary: Boolean): Boolean = pick.file != null || (fromLibrary && pick.libraryAsset != null)
    }
}

