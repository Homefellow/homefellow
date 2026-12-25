package org.homefellow.app.photos

import org.homefellow.app.core.ClientLimits
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import org.homefellow.app.core.CoreRefusal

/**
 * The home library's state (docs/app.md, "26. Photos"), the same as the iPhone's (`apps/ios/Core/HubLibraryModel.swift`):
 * an album's photos (or every album's), newest first; with a hub that knows its people, narrowed by who's in them (all
 * of the people chosen), a year, favorites and, when the whole library can be searched, words ("snow", "beach"), a page
 * at a time with Show more; and Select, which chooses several to add at once ("Adding 3 of 8…"), read afresh once at
 * the end. Pure: no Compose, so the JVM tests drive it.
 */

/** What narrows the home library's photos: people (all of them in the photo), a year, favorites, and words. */
data class HomeLibraryFilter(
    /** The people chosen, by the library's ids, in the order they were tapped. */
    val people: List<String> = emptyList(),
    val year: Int? = null,
    val favorites: Boolean = false,
    /** The words typed, as typed. */
    val text: String = "",
) {
    val words: String get() = text.trim()

    /** Something narrows the photos (words only where the library can be searched by them). */
    fun narrows(searchable: Boolean): Boolean = people.isNotEmpty() || year != null || favorites || (searchable && words.isNotEmpty())

    fun has(person: String): Boolean = person in people

    /** [person] chosen, or let go; at most [HubPhotoSearchQuery.MAX_PEOPLE] at once. */
    fun toggled(person: String): HomeLibraryFilter = when {
        person in people -> copy(people = people - person)
        people.size < HubPhotoSearchQuery.MAX_PEOPLE -> copy(people = people + person)
        else -> this
    }

    /** The search for one page: within [albumId], with the words only where the library can be searched by them. */
    fun query(albumId: String?, page: Int, limit: Int, searchable: Boolean): HubPhotoSearchQuery = HubPhotoSearchQuery(
        people = people,
        year = year?.toString(),
        favorites = favorites,
        query = words.takeIf { searchable && it.isNotEmpty() },
        albumId = albumId,
        page = page,
        limit = limit,
    )

    companion object {
        /** The years offered: this one and the five before it, newest first. */
        fun years(thisYear: Int): List<Int> = (0..5).map { thisYear - it }
    }
}

/** The home library as shown. */
data class HomeLibraryUi(
    /** The photos shown; null until first read. */
    val photos: List<HubPhoto>? = null,
    /** The library's albums, as chips beside All photos. */
    val albums: List<HubPhotoAlbum> = emptyList(),
    /** The album chosen, by id; null is All photos. */
    val album: String? = null,
    /** The people the library knows by face and by name. */
    val people: List<HubPhotoPerson> = emptyList(),
    /** The hub answers who's in its photos and searches them (an older one doesn't: no filters show). */
    val canSearch: Boolean = false,
    /** The whole library can be searched, by words too: the search field shows. */
    val librarySearchEnabled: Boolean = false,
    val filter: HomeLibraryFilter = HomeLibraryFilter(),
    /** The search's last page shown, from 1. */
    val page: Int = 1,
    val hasMore: Boolean = false,
    val reading: Boolean = false,
    val readingMore: Boolean = false,
    /** The hub isn't answering: an ordinary wait, said plainly, never in red. */
    val unreachable: Boolean = false,
    val failure: String? = null,
    /** Select is on: a tap chooses a photo rather than opening it. */
    val selecting: Boolean = false,
    /** The photos chosen, in the order they were tapped (kept while the filters change). */
    val selected: List<HubPhoto> = emptyList(),
    /** Adding the chosen photos: the photo being added, of how many. */
    val progress: Pair<Int, Int>? = null,
) {
    /** The photos shown are a search's, narrowed by people, a year, favorites or words. */
    val isFiltered: Boolean get() = canSearch && filter.narrows(librarySearchEnabled)

    fun isSelected(photo: HubPhoto): Boolean = selected.any { it.assetId == photo.assetId }

    /** While adding: "Adding 3 of 8…". */
    val addingLine: String? get() = progress?.let { (done, of) -> PhotosWords.adding(done, of) }

    /**
     * The line in place of the grid: the hub not answering (a quiet wait), what went wrong, "Catching up…" while
     * reading, or what's empty ("No photos match. Try fewer filters.", "No albums in the home library yet.", "No
     * photos in this album yet."); null while there are photos to show. The second is whether it's said in red.
     */
    val line: Pair<String, Boolean>?
        get() = when {
            unreachable -> PhotosWords.HUB_UNREACHABLE to false
            failure != null && photos.isNullOrEmpty() -> failure to (failure != PhotosWords.HUB_UNREACHABLE && failure != PhotosWords.NOT_YET)
            photos == null || (reading && photos.isEmpty()) -> PhotosWords.CATCHING_UP_WAIT to false
            photos.isEmpty() && isFiltered -> PhotosWords.NO_MATCHES to false
            photos.isEmpty() && albums.isEmpty() && album == null -> PhotosWords.NO_ALBUMS to false
            photos.isEmpty() -> PhotosWords.NO_ALBUM_PHOTOS to false
            else -> null
        }
}

/** The state holder for one album of the home library (every album's with [albumId] null). */
class HomeLibraryBook(
    private val calls: HubPhotosCalls,
    private var albumId: String? = null,
    pageSize: Int = ClientLimits.DEFAULT_HUB_PHOTO_SEARCH_LIMIT,
    /** "phone" or "tablet", for the hub's refusal words. */
    private val device: String = "phone",
) {
    private val pageSize = pageSize.coerceIn(1, HubPhotoSearchQuery.MAX_LIMIT)
    private val _state = MutableStateFlow(HomeLibraryUi(album = albumId))
    val state: StateFlow<HomeLibraryUi> = _state

    /** Reads the library's albums, for the chips; a hub that doesn't answer leaves All photos alone. */
    suspend fun loadAlbums() {
        try {
            val albums = calls.albums()
            _state.update { it.copy(albums = albums) }
        } catch (_: CoreRefusal) {
            // The photos' own read says why.
        }
    }

    /** Switches to an album (null: All photos), keeping the filters and what's chosen. */
    suspend fun chooseAlbum(id: String?) {
        if (albumId == id && _state.value.photos != null) return
        albumId = id
        _state.update { it.copy(album = id) }
        show()
    }

    /** Moves on with each read of the photos, so an answer to an earlier one is never shown over a later one's. */
    private var generation = 0

    /** Reads the people, then the photos as chosen. */
    suspend fun load() {
        readPeople()
        show()
    }

    suspend fun togglePerson(person: String) {
        _state.update { it.copy(filter = it.filter.toggled(person)) }
        show()
    }

    suspend fun chooseYear(year: Int?) {
        if (_state.value.filter.year == year) return
        _state.update { it.copy(filter = it.filter.copy(year = year)) }
        show()
    }

    suspend fun showFavorites(on: Boolean) {
        if (_state.value.filter.favorites == on) return
        _state.update { it.copy(filter = it.filter.copy(favorites = on)) }
        show()
    }

    /** Looks for words ("snow", "beach"), once they differ from those looked for already. */
    suspend fun search(text: String) {
        val before = _state.value.filter.words
        _state.update { it.copy(filter = it.filter.copy(text = text)) }
        if (_state.value.filter.words != before) show()
    }

    suspend fun clearFilters() {
        if (_state.value.filter == HomeLibraryFilter()) return
        _state.update { it.copy(filter = HomeLibraryFilter()) }
        show()
    }

    /** The search's next page, added below. */
    suspend fun showMore() {
        val s = _state.value
        if (!s.isFiltered || !s.hasMore || s.readingMore) return
        val mine = generation
        val next = s.page + 1
        _state.update { it.copy(readingMore = true) }
        try {
            val reply = calls.search(s.filter.query(albumId, next, pageSize, s.librarySearchEnabled))
            if (mine != generation) return
            _state.update { cur ->
                val shown = cur.photos.orEmpty()
                val have = shown.map { it.assetId }.toSet()
                cur.copy(
                    photos = shown + reply.assets.filter { it.assetId !in have },
                    page = next,
                    hasMore = next < ClientLimits.MAX_HUB_PHOTO_SEARCH_PAGE && reply.hasMore && reply.assets.isNotEmpty(),
                    unreachable = false,
                    failure = null,
                )
            }
        } catch (e: CoreRefusal) {
            if (mine != generation) return
            _state.update { it.copy(unreachable = HubPhotosCalls.isUnreachable(e), failure = failureWords(e)) }
        } finally {
            _state.update { it.copy(readingMore = false) }
        }
    }

    // ---- Choosing several ----

    fun startSelecting() = _state.update { it.copy(selecting = true) }

    fun stopSelecting() = _state.update { it.copy(selecting = false, selected = emptyList()) }

    /** Chooses [photo], or lets it go; at most as many as a collection holds. */
    fun toggleSelected(photo: HubPhoto) = _state.update { s ->
        when {
            s.isSelected(photo) -> s.copy(selected = s.selected.filterNot { it.assetId == photo.assetId })
            s.selected.size < PhotoLimits.MAX_PICKS -> s.copy(selected = s.selected + photo)
            else -> s
        }
    }

    /**
     * Adds every chosen photo to [collection] one at a time through [photos]' batch ([PhotosCalls.addEach]), saying how
     * far it has come ("Adding 3 of 8…"), the household read afresh once at the end. [pickOf] fetches the photo and
     * makes its proof (null: it couldn't be read; it throws when the hub doesn't answer, which stops the rest);
     * [release] removes it after. Select turns off once any went in. Returns what happened and the note's words.
     */
    suspend fun addSelected(
        collection: PhotoCollection,
        photos: PhotosCalls,
        release: suspend (Int) -> Unit = {},
        pickOf: suspend (Int, HubPhoto) -> NewPhotoPick?,
    ): Pair<PhotoPicksAdded, String> {
        val chosen = _state.value.selected
        if (chosen.isEmpty() || _state.value.progress != null) {
            return PhotoPicksAdded() to PhotosWords.addedManyTo(PhotoPicksAdded(), collection.title)
        }
        _state.update { it.copy(progress = 1 to chosen.size) }
        try {
            val r = photos.addEach(
                collection,
                chosen.size,
                onProgress = { done, of -> _state.update { it.copy(progress = done to of) } },
                release = release,
            ) { i -> pickOf(i, chosen[i]) }
            if (r.added > 0 || r.already > 0) stopSelecting()
            return r to PhotosWords.addedManyTo(r, collection.title)
        } finally {
            _state.update { it.copy(progress = null) }
        }
    }

    // ---- Reading ----

    /**
     * The people the library knows and whether it can be searched. A hub that doesn't answer this (older, or away)
     * shows its photos without filters.
     */
    private suspend fun readPeople() {
        try {
            val reply = calls.people()
            val named = reply.people.filter { it.name.isNotBlank() }
            val known = named.map { it.id }.toSet()
            _state.update { s ->
                s.copy(
                    people = named,
                    canSearch = true,
                    librarySearchEnabled = reply.librarySearchEnabled,
                    filter = s.filter.copy(
                        people = s.filter.people.filter { it in known },
                        text = if (reply.librarySearchEnabled) s.filter.text else "",
                    ),
                )
            }
        } catch (_: CoreRefusal) {
            _state.update { it.copy(people = emptyList(), canSearch = false, librarySearchEnabled = false) }
        }
    }

    /** Reads the photos as chosen: the album's feed, or a search's first page when something narrows them. */
    private suspend fun show() {
        val mine = ++generation
        _state.update { it.copy(reading = true) }
        val s = _state.value
        try {
            val (shown, more) = if (s.isFiltered) {
                val reply = calls.search(s.filter.query(albumId, 1, pageSize, s.librarySearchEnabled))
                reply.assets to (reply.hasMore && reply.assets.isNotEmpty())
            } else {
                calls.feed(albumId).assets to false
            }
            if (mine != generation) return
            _state.update { it.copy(photos = shown, page = 1, hasMore = more, reading = false, unreachable = false, failure = null) }
        } catch (e: CoreRefusal) {
            if (mine != generation) return
            _state.update {
                it.copy(
                    photos = emptyList(),
                    hasMore = false,
                    reading = false,
                    unreachable = HubPhotosCalls.isUnreachable(e),
                    failure = failureWords(e),
                )
            }
        }
    }

    private fun failureWords(e: CoreRefusal): String? = if (HubPhotosCalls.isUnreachable(e)) null else PhotosWords.libraryFailed(e, device)
}
