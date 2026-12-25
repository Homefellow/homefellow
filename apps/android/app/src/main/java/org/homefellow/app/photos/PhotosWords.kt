package org.homefellow.app.photos

import java.text.Normalizer
import java.util.Locale
import org.homefellow.app.contacts.Contact
import org.homefellow.app.contacts.ExportFormat
import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.words

/**
 * Every word shared photo picks say (docs/app.md, "The words" and "26. Photos"): warm, plain, short, sentence case,
 * no exclamation marks. Kept here, never in the views, so a test can read them all. The same words as
 * `apps/ios/Core/PhotosWords.swift`, and the names of a holiday card kit's files.
 */
object PhotosWords {
    const val TITLE = "Photos"
    const val NEW_COLLECTION = "New collection"
    /** A collection's sheet: "New collection", or, editing one, its own name ("2026 holiday cards"), never "Edit". */
    fun editorTitle(existing: PhotoCollection?): String = when {
        existing == null -> NEW_COLLECTION
        existing.title.isBlank() -> EDIT
        else -> existing.title
    }
    const val ADD_PHOTOS = "Add photos"
    const val LIKE = "Like"
    const val LIKED = "Liked"
    const val UNLIKE = "Unlike"
    const val TAKE_OUT = "Take out"
    const val TAKEN_OUT = "Taken out"
    const val EXPORT_KIT = "Export card kit"
    const val OPEN_ADDRESS_BOOK = "Open address book"
    const val WINNING_PHOTOS = "Winning photos"
    const val GREETING = "Greeting"
    const val GREETING_EXAMPLE = "Warm wishes from the Riveras"
    const val ADDRESSES_FOR = "Addresses for"
    const val INCLUDE_CARD_LIST = "Add the card list"
    const val ONLY_COMPLETE = "Only complete addresses"
    const val NO_COLLECTIONS = "No collections yet"
    const val NO_FRAMES = "No frames yet"
    const val NO_PHOTOS = "No photos yet"
    const val CATCHING_UP = "Catching up"
    const val AT_HOME = "In the photo library at home"
    const val COULDNT_LOAD = "Couldn't open the photos. Try again."
    const val NOT_HERE = "That collection isn't here any more."
    const val HOLIDAY_CARD = "Holiday card"
    const val TITLE_FIELD = "Title"
    const val FOR = "For"
    const val YEAR = "Year"
    const val NO_YEAR = "None"
    const val NOTE = "Note"
    const val NOTE_EXAMPLE = "Pick by December 1"
    const val MAKE = "Make"
    const val SAVE = "Save"
    const val SAVE_ZIP = "Save"
    const val SHARE = "Share"
    const val CANCEL = "Cancel"
    const val DONE = "Done"
    const val EDIT = "Edit"
    const val REMOVE = "Remove"
    const val BACK = "Back"
    const val MORE = "More"
    const val ADDING = "Adding…"
    const val MADE = "Made"
    const val SAVED = "Saved"
    const val CHOOSE_A_PHOTO = "Choose a photo or two."
    const val NOT_HERE_YET = "Those photos haven't come to this phone yet. Try again in a moment."
    const val KIT_FAILED = "That card kit couldn't be made. Try again."

    // ---- The home library (the household's always-on Homefellow's photos; only when it's set up here) ----

    const val HOME_LIBRARY = "Home library"
    const val ALL_PHOTOS = "All photos"
    const val ADD_TO_COLLECTION = "Add to collection"
    const val ALREADY_HERE = "That photo is here already"
    const val HUB_UNREACHABLE = "Can't reach the home hub right now. Try again at home."
    const val NO_ALBUM_PHOTOS = "No photos in this album yet."
    const val NO_ALBUMS = "No albums in the home library yet."
    const val LIBRARY_LINE = "Photos from the home hub"
    const val CATCHING_UP_WAIT = "Catching up…"
    const val BAD_ADDRESS = "That address doesn't look right. It starts with http://, https:// or iroh://."
    const val PHOTOS_OFF = "Photos are off on the home hub."
    const val NOT_YET = "Still catching up with the home hub. Try again in a moment."
    const val UNLIKE_MENU = "Unlike"
    const val EDIT_MENU = "Edit…"
    const val REMOVE_MENU = "Remove…"

    /** The hub refused this phone: "The home hub doesn't know this phone yet. Try again in a moment." */
    fun notKnown(device: String): String = "The home hub doesn't know this $device yet. Try again in a moment."

    /** "Added to 2026 holiday cards." */
    fun addedTo(title: String): String = "Added to $title."

    /** An album's line: "24 photos", "1 photo". */
    fun albumLine(count: Long): String = if (count == 1L) "1 photo" else "$count photos"

    /** While several photos are added: "Adding 3 of 8…" (one alone: "Adding…"). */
    fun adding(done: Int, of: Int): String = if (of <= 1) ADDING else "Adding $done of $of…"

    // ---- The home library's people, years, favorites and words; Select ----

    const val SELECT = "Select"
    const val PEOPLE = "People"
    const val ANY_YEAR = "Any year"
    const val FAVORITES = "Favorites"
    const val CLEAR_FILTERS = "Clear filters"
    const val SEARCH_PROMPT = "Search photos (snow, beach…)"
    const val SHOW_MORE = "Show more"
    const val NO_MATCHES = "No photos match. Try fewer filters."

    /** A year's chip: "2026", or "Any year". */
    fun year(year: Int?): String = year?.toString() ?: ANY_YEAR

    /** Select's button: "Add 3 photos to…", "Add 1 photo to…", and "Add photos to…" before any are chosen. */
    fun addSelected(n: Int): String = when (n) {
        0 -> "Add photos to…"
        1 -> "Add 1 photo to…"
        else -> "Add $n photos to…"
    }

    /** How many are chosen: "3 photos chosen". */
    fun chosen(n: Int): String = if (n == 1) "1 photo chosen" else "$n photos chosen"

    /**
     * After adding several home library photos: "Added 3 photos to 2026 holiday cards.", with what else happened
     * ("1 was here already.", "Can't reach the home hub right now. Try again at home."); one photo alone says what one
     * photo says ("Added to 2026 holiday cards."). The same words as the iPhone's.
     */
    fun addedManyTo(r: PhotoPicksAdded, title: String): String {
        val counted = r.added + r.already + r.unreadable
        val stopped = r.refusal
        if (counted == 0 || (counted == 1 && stopped == null)) {
            return when {
                r.added > 0 -> addedTo(title)
                r.already > 0 -> ALREADY_HERE
                stopped != null -> libraryFailed(stopped)
                r.unreadable > 0 -> "That photo couldn't be read. Try another."
                else -> "Nothing was added."
            }
        }
        if (r.added == 0 && r.already > 0 && r.unreadable == 0 && stopped == null) {
            return if (r.already == 1) ALREADY_HERE else "Those photos are here already"
        }
        return buildList {
            if (r.added > 0) add(if (r.added == 1) "Added 1 photo to $title." else "Added ${r.added} photos to $title.")
            if (r.already > 0) add(if (r.already == 1) "1 was here already." else "${r.already} were here already.")
            stopped?.let { add(libraryFailed(it)) }
            if (r.unreadable > 0) add(if (r.unreadable == 1) "One couldn't be read." else "${r.unreadable} couldn't be read.")
        }.joinToString(" ").ifEmpty { "Nothing was added." }
    }

    /**
     * What went wrong asking the home hub from this phone, in one sentence, as the iPhone says it: a bad address,
     * photos off on the hub, still catching up, or the hub not knowing this phone yet. Not answering is an ordinary
     * wait ([HUB_UNREACHABLE]).
     */
    fun libraryFailed(e: CoreRefusal, device: String): String {
        val detail = e.detail as? org.json.JSONObject
        return when (e.refusalCode) {
            RefusalCode.NoAnswer, RefusalCode.Offline, RefusalCode.WaitUntil -> HUB_UNREACHABLE
            RefusalCode.BadAddress -> BAD_ADDRESS
            RefusalCode.MissingKey -> NOT_YET
            RefusalCode.Refused -> when {
                detail?.optString("error") == "stale" -> HUB_UNREACHABLE
                detail?.optInt("status") == 404 -> PHOTOS_OFF
                detail?.optInt("status") == 503 -> NOT_YET
                else -> notKnown(device)
            }
            else -> HUB_UNREACHABLE
        }
    }

    /** What stopped adding from the home library: the hub not answering (an ordinary wait), or the collection's own refusal. */
    private fun libraryFailed(e: CoreRefusal): String = if (HubPhotosCalls.isUnreachable(e)) HUB_UNREACHABLE else pickFailed(e)

    /** "This collection has 60 photos. Take one out to add another." */
    val FULL = "This collection has ${PhotoLimits.MAX_PICKS} photos. Take one out to add another."

    // ---- Kinds ----

    /** A kind as a badge and in the kind menu: "Collection", "Holiday cards", "Frame". */
    fun kind(kind: PhotoCollectionKind): String = when (kind) {
        PhotoCollectionKind.Collection -> "Collection"
        PhotoCollectionKind.HolidayCard -> "Holiday cards"
        PhotoCollectionKind.Frame -> "Frame"
    }

    /** A collection's kind, a word from a newer app as "Collection". */
    fun kindOf(c: PhotoCollection): String = kind(c.kindValue ?: PhotoCollectionKind.Collection)

    /** A group of collections in the list: "Holiday cards", "Collections", "Frames". */
    fun group(kind: PhotoCollectionKind): String = when (kind) {
        PhotoCollectionKind.Collection -> "Collections"
        PhotoCollectionKind.HolidayCard -> "Holiday cards"
        PhotoCollectionKind.Frame -> "Frames"
    }

    /** What each kind is for, under its name. */
    fun kindDetail(kind: PhotoCollectionKind): String = when (kind) {
        PhotoCollectionKind.Collection -> "Photos to pick from together."
        PhotoCollectionKind.HolidayCard -> "The photos for this year's card."
        PhotoCollectionKind.Frame -> "Shown on the family screen."
    }

    /** The groups in the order the list shows them. */
    val GROUP_ORDER: List<PhotoCollectionKind> =
        listOf(PhotoCollectionKind.HolidayCard, PhotoCollectionKind.Collection, PhotoCollectionKind.Frame)

    /** The collections of each kind, in the list's order; a kind from a newer app goes with the collections. */
    fun grouped(collections: List<PhotoCollection>): List<Pair<PhotoCollectionKind, List<PhotoCollection>>> =
        GROUP_ORDER.mapNotNull { k ->
            val these = collections.filter { (it.kindValue ?: PhotoCollectionKind.Collection) == k }
            if (these.isEmpty()) null else k to these
        }

    // ---- Counts ----

    /** "12 of 60". */
    fun count(c: PhotoCollection): String = "${c.pickCount} of ${PhotoLimits.MAX_PICKS}"

    /** A collection's kind, year and count in one line: "Holiday cards · 2026 · 12 of 60". */
    fun meta(c: PhotoCollection): String = listOfNotNull(kindOf(c), c.year, count(c)).joinToString(" · ")

    /** "No photos yet", "1 photo", "12 photos". */
    fun photos(n: Int): String = when (n) {
        0 -> NO_PHOTOS
        1 -> "1 photo"
        else -> "$n photos"
    }

    /** "1 like", "3 likes". */
    fun likes(n: Int): String = if (n == 1) "1 like" else "$n likes"

    /** A collection's second line: "2026 · 12 photos · 9 likes". */
    fun line(c: PhotoCollection): String = buildList {
        c.year?.let { add(it) }
        add(photos(c.pickCount))
        if (c.voteCount > 0) add(likes(c.voteCount))
    }.joinToString(" · ")

    /** Who likes a photo: "Sam likes this", "Sam and Jo like this", "Sam, Jo and Nora like this". */
    fun likedBy(names: List<String>): String = when (names.size) {
        0 -> "No likes yet"
        1 -> "${names[0]} likes this"
        else -> "${names.dropLast(1).joinToString(", ")} and ${names.last()} like this"
    }

    fun sort(s: PhotoSort): String = when (s) {
        PhotoSort.MostLiked -> "Most liked"
        PhotoSort.Newest -> "Newest"
        PhotoSort.BestShots -> "Best shots"
    }

    // ---- Choosing the best, on this phone alone ----

    const val SHOW = "Show"
    const val HIDE_SIMILAR = "Hide similar shots"

    /** Which photos show: "All photos", "Group shots", "With people", "Scenery". */
    fun filter(f: PhotoCurationFilter): String = when (f) {
        PhotoCurationFilter.All -> "All photos"
        PhotoCurationFilter.GroupShots -> "Group shots"
        PhotoCurationFilter.WithPeople -> "With people"
        PhotoCurationFilter.Scenery -> "Scenery"
    }

    /** When a filter leaves nothing: "No group shots here". */
    fun noneShown(f: PhotoCurationFilter): String = when (f) {
        PhotoCurationFilter.All -> "No photos here"
        PhotoCurationFilter.GroupShots -> "No group shots here"
        PhotoCurationFilter.WithPeople -> "No photos with people here"
        PhotoCurationFilter.Scenery -> "No scenery here"
    }

    /** While photos are looked through: "Looking through 18 of 64 photos…". */
    fun lookingThrough(done: Int, of: Int): String =
        if (of == 1) "Looking through 1 photo…" else "Looking through ${maxOf(1, done)} of $of photos…"

    /** "4 of 12 photos" when Show leaves fewer than all; null when every photo shows. */
    fun narrowed(shown: Int, of: Int): String? = if (shown >= of) null else "$shown of $of ${if (of == 1) "photo" else "photos"}"

    private val MONTHS = listOf(
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    )

    /** "Taken July 4, 2026", "Taken July 2026", "Taken 2026". */
    fun taken(text: String?): String? {
        val parts = text?.split('-')?.mapNotNull { it.toIntOrNull() } ?: return null
        return when {
            parts.size == 3 && parts[1] in 1..12 -> "Taken ${MONTHS[parts[1] - 1]} ${parts[2]}, ${parts[0]}"
            parts.size == 2 && parts[1] in 1..12 -> "Taken ${MONTHS[parts[1] - 1]} ${parts[0]}"
            parts.size == 1 -> "Taken ${parts[0]}"
            else -> null
        }
    }

    /** "Picked by Jo". */
    fun pickedBy(name: String): String = "Picked by $name"

    /** "Remove 2026 holiday cards?" */
    fun removeQuestion(title: String): String = "Remove $title?"

    /** "Removed 2026 holiday cards" */
    fun removed(title: String): String = "Removed $title"

    // ---- Adding photos ----

    /** What adding photos did: "Added 3 photos.", "That photo is here already". */
    fun added(r: PhotoPicksAdded): String {
        if (r.added == 0 && r.already > 0 && r.refusal == null && r.unreadable == 0) {
            return if (r.already == 1) "That photo is here already" else "Those photos are here already"
        }
        val rest = buildList {
            r.refusal?.let { add(pickFailed(it)) }
            if (r.unreadable > 0) add(if (r.unreadable == 1) "One couldn't be read." else "${r.unreadable} couldn't be read.")
        }
        if (r.added == 0) return rest.joinToString(" ").ifEmpty { "Nothing was added." }
        val first = if (r.added == 1) "Added 1 photo." else "Added ${r.added} photos."
        return (listOf(first) + rest).joinToString(" ")
    }

    /** The words for a photo that couldn't be picked. */
    fun pickFailed(e: CoreRefusal): String = when (e.refusalCode) {
        RefusalCode.RecordChanged -> "The collection changed. Choose where to add the photos again."
        RefusalCode.TooMany -> FULL
        RefusalCode.TooLong -> "That photo is too big. Try another."
        RefusalCode.NotThere -> NOT_HERE
        RefusalCode.Unreadable, RefusalCode.FileUnreadable, RefusalCode.FileBadKind, RefusalCode.FileDamaged ->
            "That photo couldn't be read. Try another."
        RefusalCode.ChildsDevice -> "A grown-up can do that on their phone."
        RefusalCode.NotOnAScreen -> "That needs a phone."
        else -> e.words(CoreAction.Saving) ?: "That didn't work. Try again."
    }

    /** The words for a collection that couldn't be saved. */
    fun saveFailed(e: CoreRefusal): String = when (e.refusalCode) {
        RefusalCode.RecordChanged -> "This collection changed. Check the latest details and photos before saving."
        RefusalCode.Blank -> "Give it a title."
        RefusalCode.TooLong -> "That's longer than Homefellow keeps. Shorten it and try again."
        RefusalCode.OutOfRange -> "Choose a year between 1900 and 2999."
        RefusalCode.UnknownWord -> "Choose Collection, Holiday cards or Frame."
        RefusalCode.NotThere -> NOT_HERE
        RefusalCode.ChildsDevice -> "A grown-up can do that on their phone."
        RefusalCode.NotOnAScreen -> "That needs a phone."
        else -> e.words(CoreAction.Saving) ?: "That didn't work. Try again."
    }

    /** The years offered for a collection: last year, this year and next. */
    fun years(thisYear: Int): List<String> = (thisYear - 1..thisYear + 1).map(Int::toString)

    // ---- Holiday cards ----

    /** The card year a collection is for: its own, or this year's. */
    fun cardYear(c: PhotoCollection, thisYear: Int): String = c.year ?: thisYear.toString()

    /** "18 on the 2026 card list · 2 missing an address", from that year's card list. */
    fun cardList(onList: List<Contact>, year: String): String {
        if (onList.isEmpty()) return "Nobody on the $year card list yet"
        val missing = onList.count { it.isMissingAddress }
        return buildList {
            add("${onList.size} on the $year card list")
            if (missing > 0) add("$missing missing an address")
        }.joinToString(" · ")
    }

    fun householdsWord(n: Int): String = if (n == 1) "1 household" else "$n households"

    /** What a card kit holds: "4 photos · 18 households". */
    fun kit(photos: Int, households: Int?): String = buildList {
        add(if (photos == 1) "1 photo" else "$photos photos")
        households?.let { add(householdsWord(it)) }
    }.joinToString(" · ")

    /**
     * Under a card kit's count, when some of its photos are the home library's originals, fetched at print size: "2 at
     * print size from the home library". The same words as the iPhone's.
     */
    fun printSize(n: Int): String = if (n == 1) "1 at print size from the home library" else "$n at print size from the home library"

    /** After a kit is saved: "Saved 4 photos and 18 households", "Saved 4 photos". */
    fun kitSaved(photos: Int, households: Int?): String {
        val p = if (photos == 1) "1 photo" else "$photos photos"
        return if (households == null) "Saved $p" else "Saved $p and ${householdsWord(households)}"
    }

    /** "The 2026 card list" */
    fun cardListHeading(year: String): String = "The $year card list"

    // ---- A card kit's files ----

    /** A winning photo's file: `01-at-the-lake.jpg`, or `01-photo.jpg` with no caption (an original keeps its kind). */
    fun photoFileName(index: Int, caption: String?, extension: String = "jpg"): String {
        val name = slug(caption.orEmpty()).ifEmpty { "photo" }
        return "%02d-%s.%s".format(Locale.ROOT, index + 1, name, extension)
    }

    /** The extension a photo's file keeps in a card kit: its own for a kind printers take, else `jpg` (a proof). */
    fun photoExtension(fileName: String): String = when (val ext = fileName.substringAfterLast('.', "").lowercase(Locale.ROOT)) {
        "png", "heic", "heif", "webp", "gif", "tif", "tiff", "avif" -> ext
        else -> "jpg"
    }

    /**
     * The extension for an original's kind (`image/png` → `png`), as the iPhone names it: any other kind is named
     * `jpg`, so every original the hub gives goes in the kit.
     */
    fun extensionFor(contentType: String): String = when (contentType.substringBefore(';').trim().lowercase(Locale.ROOT)) {
        "image/png" -> "png"
        "image/heic", "image/heif" -> "heic"
        "image/webp" -> "webp"
        "image/gif" -> "gif"
        "image/avif" -> "avif"
        "image/tiff" -> "tiff"
        else -> "jpg"
    }

    /** The card list's file: `recipients-shutterfly-2026.csv`. */
    fun recipientsFileName(format: ExportFormat, year: String): String = "recipients-${format.wire}-$year.csv"

    /** The greeting's file. */
    const val NOTES_FILE_NAME = "card-notes.txt"

    /** The kit's folder: `card-kit-2026`. */
    fun kitFolderName(year: String?): String = if (year.isNullOrBlank()) "card-kit" else "card-kit-$year"

    /** Words as a file name's part: lower case letters and digits joined by hyphens, at most 40 characters. */
    fun slug(text: String): String {
        val plain = Normalizer.normalize(text, Normalizer.Form.NFD)
            .replace(Regex("\\p{M}+"), "")
            .lowercase(Locale.ROOT)
        val out = StringBuilder()
        var gap = false
        for (ch in plain) {
            if (ch in 'a'..'z' || ch in '0'..'9') {
                if (gap && out.isNotEmpty()) out.append('-')
                out.append(ch)
                gap = false
            } else {
                gap = true
            }
        }
        val s = out.toString()
        return if (s.length <= 40) s else s.take(40).trimEnd('-')
    }
}
