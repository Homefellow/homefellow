package org.homefellow.app.photos

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import org.homefellow.app.HomeState
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.refusalCode

/** Who may do what with shared photo picks on this device (docs/ffi.md, "Photo picks", Who may). */
object PhotosAccess {
    /** Whether Photos is there at all: turned on in Household apps. */
    fun shown(s: HomeState): Boolean = s.photosEnabled || s.deviceApps.frames

    /** A family screen or the household's shared device: only the frames show, and nothing changes. */
    fun onlyFrames(s: HomeState): Boolean = s.familyScreen || s.shared || s.role == "shared"

    /** Whether this device picks photos and likes them: a person's phone, a child's included. */
    fun canPick(s: HomeState): Boolean = shown(s) && !onlyFrames(s) && !s.cannotChange

    /** Whether this device makes, changes and removes collections and takes photos out: a grown-up's. */
    fun canManage(s: HomeState): Boolean = canPick(s) && !s.isChild
}

/** Photos' state: the collections, the one open with its picks, and how its photos are shown. */
data class PhotosUiState(
    val collections: List<PhotoCollection> = emptyList(),
    val loaded: Boolean = false,
    val failure: String? = null,
    /** The collection open, by id. */
    val openId: String? = null,
    val page: PhotoCollectionPage? = null,
    val sort: PhotoSort = PhotoSort.MostLiked,
    /** Show: which photos show, by who's in them. */
    val filter: PhotoCurationFilter = PhotoCurationFilter.All,
    /** Hide similar shots: the shots of one moment show as their best. */
    val hideSimilar: Boolean = false,
    /** What looking through the proofs on this phone found, by pick. */
    val scores: Map<String, PhotoCurationScore> = emptyMap(),
    /** Looking through the proofs now: how many are done, of how many. */
    val looking: Pair<Int, Int>? = null,
    /** Photos being made into proofs and picked. */
    val adding: Boolean = false,
    /** How far adding has come: the photo being added, of how many. */
    val progress: Pair<Int, Int>? = null,
) {
    /** The line while adding: "Adding 3 of 8…". */
    val addingLine: String? get() = if (!adding) null else progress?.let { (done, of) -> PhotosWords.adding(done, of) } ?: PhotosWords.ADDING

    /** The collections of each kind, in the list's order. */
    val groups: List<Pair<PhotoCollectionKind, List<PhotoCollection>>> get() = PhotosWords.grouped(collections)

    /** Something shown asks for the proofs to be looked through: a Show filter, Best shots, or Hide similar shots. */
    val needsLooking: Boolean get() = filter != PhotoCurationFilter.All || sort == PhotoSort.BestShots || hideSimilar

    /** The filters are as they start: every photo, in the order it came. */
    val isPlain: Boolean get() = filter == PhotoCurationFilter.All && !hideSimilar

    /**
     * The open collection's photos that show, in the order chosen. While looking, every photo shows in the order
     * chosen (Best shots, until they're looked through, in the order they came), as on the iPhone.
     */
    val shownPicks: List<PhotoPick>
        get() {
            val picks = page?.picks ?: return emptyList()
            val byId = picks.associateBy { it.id }
            val photos = picks.mapIndexed { i, p -> CuratedPhoto(p.id, i, p.addedAt, scores[p.id]) }
            val arranged = if (looking != null) {
                PhotoCuration.arrange(photos, PhotoCurationFilter.All, if (sort == PhotoSort.BestShots) PhotoSort.MostLiked else sort, false)
            } else {
                PhotoCuration.arrange(photos, filter, sort, hideSimilar)
            }
            return arranged.mapNotNull { byId[it.id] }
        }

    /** While Show narrows the grid: "4 of 12 photos"; null when every photo shows. */
    val narrowedLine: String? get() = page?.let { PhotosWords.narrowed(shownPicks.size, it.picks.size) }

    /** While the proofs are looked through: "Looking through 18 of 64 photos…". */
    val lookingLine: String? get() = looking?.let { (done, of) -> PhotosWords.lookingThrough(done, of) }
}

/**
 * The state holder for Photos: loads the collections and the one open, likes a photo at once (putting it back if the
 * core refuses), and picks proofs into a collection.
 */
class PhotosBook(private val calls: PhotosCalls) {
    private val _state = MutableStateFlow(PhotosUiState())
    val state: StateFlow<PhotosUiState> = _state

    fun setSort(sort: PhotoSort) = _state.update { it.copy(sort = sort) }

    fun setFilter(filter: PhotoCurationFilter) = _state.update { it.copy(filter = filter) }

    fun setHideSimilar(on: Boolean) = _state.update { it.copy(hideSimilar = on) }

    /** What looking found, by pick; kept while the book lasts, so a photo is looked at once. */
    private val looks = HashMap<String, PhotoLook>()
    private val unreadable = HashSet<String>()

    /**
     * Looks through the proofs not looked at yet ([proofs]: pick and its proof's path, in the collection's order) with
     * [look], saying how far it has come, then finds the similar shots among all of them. Only once something shown
     * asks for it.
     */
    suspend fun lookThrough(
        proofs: List<Pair<String, String>>,
        look: suspend (List<String>, (Int, Int) -> Unit) -> List<PhotoLook?> = { paths, progress -> PhotoLooker.look(paths, progress) },
    ) {
        if (!_state.value.needsLooking) return
        val fresh = proofs.filter { (id, _) -> id !in looks && id !in unreadable }
        if (fresh.isNotEmpty()) {
            _state.update { it.copy(looking = 0 to fresh.size) }
            try {
                val found = look(fresh.map { it.second }) { done, of -> _state.update { it.copy(looking = done to of) } }
                fresh.zip(found).forEach { (p, l) -> if (l != null) looks[p.first] = l else unreadable += p.first }
            } finally {
                _state.update { it.copy(looking = null) }
            }
        }
        val ids = proofs.map { it.first }.filter { it in looks }
        val scored = compareLooks(ids.map { looks[it] })
        _state.update { s -> s.copy(scores = ids.zip(scored).mapNotNull { (id, sc) -> sc?.let { id to it } }.toMap()) }
    }

    /** Opens a collection (null: back to the list). */
    fun open(id: String?) = _state.update { it.copy(openId = id, page = if (id == it.page?.collection?.id) it.page else null) }

    /** Reads the collections afresh, and the open one, if any. A collection that's gone closes. */
    suspend fun load() {
        try {
            val list = calls.collections()
            _state.update { it.copy(collections = list, loaded = true, failure = null) }
        } catch (_: CoreRefusal) {
            _state.update { it.copy(loaded = true, failure = PhotosWords.COULDNT_LOAD) }
        }
        loadPage()
    }

    /** Reads the open collection afresh. */
    suspend fun loadPage() {
        val id = _state.value.openId ?: return
        try {
            val page = calls.collection(id)
            _state.update { if (it.openId == id) it.copy(page = page) else it }
        } catch (e: CoreRefusal) {
            if (e.refusalCode == RefusalCode.NotThere) {
                _state.update { if (it.openId == id) it.copy(openId = null, page = null) else it }
            } else {
                _state.update { it.copy(failure = PhotosWords.COULDNT_LOAD) }
            }
        }
    }

    /** Likes [pick] as [person], or stops: shown at once, then saved. Refused, it's put back and the refusal thrown. */
    suspend fun toggleVote(pick: PhotoPick, person: String): PhotoVoted {
        val before = _state.value.page ?: throw IllegalStateException("no collection open")
        val current = before.picks.firstOrNull { it.id == pick.id } ?: pick
        val on = !current.likedBy(person)
        _state.update { it.copy(page = it.page?.replacing(current.voted(person, on))) }
        return try {
            calls.toggleVote(pick.id, on)
        } catch (e: CoreRefusal) {
            _state.update { s -> s.copy(page = s.page?.replacing(current)) }
            throw e
        }
    }

    /**
     * Makes and picks [count] photos into the open collection one at a time ([PhotosCalls.addEach]), with how far
     * it has come in the state ("Adding 3 of 8…"), read afresh once at the end.
     */
    suspend fun addEach(
        collection: PhotoCollection,
        count: Int,
        release: suspend (Int) -> Unit = {},
        pickOf: suspend (Int) -> NewPhotoPick?,
    ): PhotoPicksAdded {
        val shown = _state.value
        if (shown.openId != collection.id || shown.page?.collection?.destination != collection.destination) {
            return PhotoPicksAdded(refusal = photoChanged())
        }
        _state.update { it.copy(adding = true, progress = if (count > 0) 1 to count else null) }
        return try {
            calls.addEach(
                collection,
                count,
                onProgress = { done, of -> _state.update { it.copy(progress = done to of) } },
                release = release,
                pickOf = pickOf,
            )
        } finally {
            _state.update { it.copy(adding = false, progress = null) }
        }
    }
}
