import Foundation
import Observation

// The home library inside Photos (docs/app.md, "26. Photos"), shared by the iPhone, iPad and Mac: the home hub's
// albums ("All photos" first), the chosen album's photos newest first, and adding one to a collection. With a hub
// that knows its people, the photos narrow by who's in them (all of the people chosen), a year, favorites and, when
// the hub lets its whole library be searched, words ("snow", "beach"), a page at a time with Show more. Select
// chooses several to add at once ("Adding 3 of 8…"), saved in one change. Shown only when the household has a home
// hub and this device knows where it answers; a phones-only household never sees it.

/// What narrows the home library's photos: people (all of them in the photo), a year, favorites, and words.
struct HubPhotoFilter: Hashable, Sendable {
    /// The people chosen, by the library's ids, in the order they were tapped.
    private(set) var people: [String] = []
    /// The year chosen; nil for any year.
    var year: Int?
    var favorites = false
    /// The words typed ("snow"), as typed.
    var text = ""

    /// The words, trimmed.
    var words: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// Something narrows the photos (words only count where the library can be searched by them).
    func narrows(words searchable: Bool) -> Bool {
        !people.isEmpty || year != nil || favorites || (searchable && !words.isEmpty)
    }

    /// Whether `person` is chosen.
    func has(_ person: String) -> Bool { people.contains(person) }

    /// Chooses someone, or stops choosing them; at most `HubPhotoSearchQuery.maxPeople` at once.
    mutating func toggle(_ person: String) {
        if let i = people.firstIndex(of: person) {
            people.remove(at: i)
        } else if people.count < HubPhotoSearchQuery.maxPeople {
            people.append(person)
        }
    }

    /// Lets go of anyone who isn't among `known` any more.
    mutating func keep(only known: Set<String>) {
        people.removeAll { !known.contains($0) }
    }

    /// The search for one page: within `album`, with the words only where the library can be searched by them.
    func query(album: String?, page: Int, limit: Int, words searchable: Bool) -> HubPhotoSearchQuery {
        HubPhotoSearchQuery(people: people, year: year.map(String.init), favorites: favorites, query: searchable && !words.isEmpty ? words : nil,
                            albumId: album, page: page, limit: limit)
    }

    /// The years offered: this one and the five before it, newest first.
    static func years(thisYear: Int) -> [Int] { (0...5).map { thisYear - $0 } }
}

/// How far adding several photos has come: "Adding 3 of 8…".
struct HubBatchProgress: Hashable, Sendable {
    let done: Int
    let total: Int
}

@MainActor
@Observable
final class HubLibraryModel {
    /// The home library's albums.
    private(set) var albums: [HubPhotoAlbum] = []
    /// The album shown; nil for all photos.
    private(set) var album: String?
    /// Its photos, newest first.
    private(set) var photos: [HubPhoto] = []
    /// Read at least once.
    private(set) var loaded = false
    /// Reading now.
    private(set) var reading = false
    /// What went wrong reading, in one sentence; nil when nothing did.
    private(set) var failure: String?
    /// The failure is an ordinary wait (the hub not answering away from home): said quietly, never in red.
    private(set) var failureIsWait = true
    /// Photos being added now, by asset.
    private(set) var adding: Set<String> = []

    // MARK: People, years, favorites and words

    /// The people the home library knows by face and by name, in the hub's order.
    private(set) var people: [HubPhotoPerson] = []
    /// The hub answers who's in its photos and searches them. An older hub doesn't: no filters show.
    private(set) var canSearch = false
    /// The hub lets its whole library be searched, by words too: the search field shows.
    private(set) var librarySearchEnabled = false
    /// What narrows the photos now.
    private(set) var filter = HubPhotoFilter()
    /// The search's last page shown, from 1.
    private(set) var page = 1
    /// The search has more photos than are shown: Show more.
    private(set) var hasMore = false
    /// Reading the next page now.
    private(set) var readingMore = false
    /// How many photos a page of a search holds.
    let pageSize: Int

    // MARK: Choosing several

    /// Select is on: a tap chooses a photo rather than opening it.
    private(set) var selecting = false
    /// The photos chosen, in the order they were tapped (kept while the filters change).
    private(set) var selected: [HubPhoto] = []
    /// Adding the chosen photos now, and how far it has come.
    private(set) var batch: HubBatchProgress?

    /// Moves on with each read of the photos, so an answer to an earlier one is never shown over a later one's.
    private var generation = 0

    init(album: String? = nil, pageSize: Int = ClientLimits.defaultHubPhotoSearchLimit) {
        self.album = album
        self.pageSize = min(HubPhotoSearchQuery.maxLimit, max(1, pageSize))
    }

    /// The album's name, or "All photos".
    var albumTitle: String { albums.first { $0.id == album }?.name ?? HubWords.allPhotos }

    /// The photos shown are a search's, narrowed by people, a year, favorites or words.
    var isFiltered: Bool { canSearch && filter.narrows(words: librarySearchEnabled) }

    /// The years offered, this one first.
    func years(_ store: HomeStore) -> [Int] { HubPhotoFilter.years(thisYear: store.today.year) }

    /// Reads the albums, the people, and the photos as chosen.
    func load(_ store: HomeStore) async {
        guard store.hubReady else { return }
        defer { loaded = true }
        do {
            let list = try await store.hubAlbums()
            albums = list
            if let a = album, !list.contains(where: { $0.id == a }) { album = nil }
        } catch {
            note(error)
            return
        }
        await readPeople(store)
        await show(store)
    }

    /// Shows another album (nil: all photos), narrowed as it is.
    func choose(_ album: String?, store: HomeStore) async {
        guard album != self.album || photos.isEmpty else { return }
        self.album = album
        await show(store)
    }

    /// Chooses someone (photos with everyone chosen in them), or stops choosing them.
    func toggle(person: String, store: HomeStore) async {
        filter.toggle(person)
        await show(store)
    }

    /// Shows one year's photos (nil: any year).
    func choose(year: Int?, store: HomeStore) async {
        guard filter.year != year else { return }
        filter.year = year
        await show(store)
    }

    /// Shows only the starred photos, or every one.
    func showFavorites(_ on: Bool, store: HomeStore) async {
        guard filter.favorites != on else { return }
        filter.favorites = on
        await show(store)
    }

    /// Looks for words ("snow", "beach"), once they differ from those looked for already.
    func search(_ text: String, store: HomeStore) async {
        let before = filter.words
        filter.text = text
        guard filter.words != before else { return }
        await show(store)
    }

    /// Lets go of every filter: the album's photos again.
    func clearFilters(store: HomeStore) async {
        guard filter != HubPhotoFilter() else { return }
        filter = HubPhotoFilter()
        await show(store)
    }

    /// The search's next page, added below.
    func showMore(_ store: HomeStore) async {
        guard isFiltered, hasMore, !readingMore else { return }
        readingMore = true
        defer { readingMore = false }
        let mine = generation
        let next = page + 1
        do {
            let reply = try await store.hubSearch(filter.query(album: album, page: next, limit: pageSize, words: librarySearchEnabled))
            guard mine == generation else { return }
            let shown = Set(photos.map(\.assetId))
            photos += reply.assets.filter { !shown.contains($0.assetId) }
            page = next
            hasMore = page < ClientLimits.maxHubPhotoSearchPage && reply.hasMore && !reply.assets.isEmpty
            failure = nil
        } catch {
            guard mine == generation else { return }
            note(error)
        }
    }

    // MARK: Adding

    /// Adds a home library photo to a collection and says what happened, in the note's words.
    func add(_ photo: HubPhoto, to collection: PhotoCollection, store: HomeStore) async -> (words: String, entry: EntryID?) {
        adding.insert(photo.assetId)
        defer { adding.remove(photo.assetId) }
        let r = await store.addHubPhoto(photo, to: collection)
        return (HubWords.addedNote(r, to: collection.title, device: PlatformDevice.modelName), r.added == 1 ? r.entries.last : nil)
    }

    /// Turns Select on: a tap chooses a photo.
    func startSelecting() { selecting = true }

    /// Turns Select off, letting go of the photos chosen.
    func stopSelecting() {
        selecting = false
        selected = []
    }

    /// Whether a photo is chosen.
    func isSelected(_ photo: HubPhoto) -> Bool { selected.contains { $0.assetId == photo.assetId } }

    /// Chooses a photo, or lets it go; at most as many as a collection holds.
    func toggleSelected(_ photo: HubPhoto) {
        if let i = selected.firstIndex(where: { $0.assetId == photo.assetId }) {
            selected.remove(at: i)
        } else if selected.count < PhotoLimits.maxPicks {
            selected.append(photo)
        }
    }

    /// Adds every chosen photo to a collection in one change ("Adding 3 of 8…" as each is made a proof), then turns
    /// Select off once any went in. Says what happened, in the note's words, with the entry to undo for one photo.
    func addSelected(to collection: PhotoCollection, store: HomeStore) async -> (words: String, entry: EntryID?) {
        let chosen = selected
        guard !chosen.isEmpty, batch == nil else { return (HubWords.addedManyNote(PhotoPicksAdded(), to: collection.title, device: PlatformDevice.modelName), nil) }
        batch = HubBatchProgress(done: 0, total: chosen.count)
        defer { batch = nil }
        let r = await store.addHubPhotos(chosen, to: collection) { [weak self] done, total in
            self?.batch = HubBatchProgress(done: done, total: total)
        }
        if r.added > 0 || r.already > 0 { stopSelecting() }
        return (HubWords.addedManyNote(r, to: collection.title, device: PlatformDevice.modelName), r.added == 1 ? r.entries.last : nil)
    }

    /// The collections a home library photo can be added to here: not full, and (on a family screen or a shared
    /// device, where nothing changes) none.
    static func targets(_ collections: [PhotoCollection], store: HomeStore) -> [PhotoCollection] {
        guard store.canPickPhotos else { return [] }
        return collections.filter { !$0.isFull }
    }

    // MARK: Reading

    /// The people the library knows, and whether it can be searched. A hub that doesn't answer this yet (older,
    /// or not reachable) shows its photos without filters.
    private func readPeople(_ store: HomeStore) async {
        do {
            let reply = try await store.hubPeople()
            people = reply.people.filter { !$0.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
            librarySearchEnabled = reply.librarySearchEnabled
            canSearch = true
        } catch {
            people = []
            librarySearchEnabled = false
            canSearch = false
        }
        filter.keep(only: Set(people.map(\.id)))
        if !librarySearchEnabled { filter.text = "" }
    }

    /// Reads the photos as chosen: the album's feed, or a search's first page when something narrows them.
    private func show(_ store: HomeStore) async {
        generation += 1
        let mine = generation
        reading = true
        defer { if mine == generation { reading = false } }
        do {
            if isFiltered {
                let reply = try await store.hubSearch(filter.query(album: album, page: 1, limit: pageSize, words: librarySearchEnabled))
                guard mine == generation else { return }
                photos = reply.assets
                hasMore = reply.hasMore && !reply.assets.isEmpty
            } else {
                let feed = try await store.hubFeed(album: album)
                guard mine == generation else { return }
                photos = feed.assets
                hasMore = false
            }
            page = 1
            failure = nil
        } catch {
            guard mine == generation else { return }
            photos = []
            hasMore = false
            note(error)
        }
    }

    private func note(_ error: Error) {
        failure = HubWords.failed(error, device: PlatformDevice.modelName)
        failureIsWait = HubWords.isWait(error)
    }
}

extension HubWords {
    static let select = "Select"
    static let doneSelecting = "Done"
    static let people = "People"
    static let anyYear = "Any year"
    static let favorites = "Favorites"
    static let clearFilters = "Clear filters"
    static let searchPrompt = "Search photos (snow, beach…)"
    static let showMore = "Show more"
    static let noMatches = "No photos match. Try fewer filters."

    /// A year's chip: "2026", or "Any year".
    static func year(_ year: Int?) -> String { year.map(String.init) ?? anyYear }

    /// Select's button: "Add 3 photos to…", "Add 1 photo to…", and "Add photos to…" before any are chosen.
    static func addSelected(_ n: Int) -> String {
        switch n {
        case 0: "Add photos to…"
        case 1: "Add 1 photo to…"
        default: "Add \(n) photos to…"
        }
    }

    /// How many are chosen: "3 photos chosen".
    static func chosen(_ n: Int) -> String { PhotosWords.chosen(n) }

    /// While several are added: "Adding 3 of 8…" (one alone: "Adding…").
    static func adding(_ p: HubBatchProgress) -> String { p.total <= 1 ? "Adding…" : ShareWords.adding(max(1, p.done), of: p.total) }

    /// The codes a home hub's answer can carry, as against a photo pick's own.
    static func isHubTrouble(_ code: RefusalCode) -> Bool {
        [.noAnswer, .offline, .waitUntil, .badAddress, .refused, .missingKey, .protocol].contains(code)
    }

    /// After adding a home library photo from this iPhone, iPad or Mac (`device`): "Added to 2026 holiday cards.",
    /// "That photo is here already", or what stopped it.
    static func addedNote(_ r: PhotoPicksAdded, to title: String, device: String) -> String {
        if r.added > 0 { return added(to: title) }
        if r.already > 0 { return alreadyHere }
        if let refusal = r.refusal {
            return isHubTrouble(refusal.code) ? failed(refusal, device: device) : PhotosWords.pickFailed(refusal)
        }
        if r.unreadable > 0 { return "That photo couldn't be read. Try another." }
        return "Nothing was added."
    }

    /// After adding several home library photos: "Added 3 photos to 2026 holiday cards.", with what else happened
    /// ("1 was here already.", "Can't reach the home hub right now. Try again at home."); one photo alone says what
    /// `addedNote` says.
    static func addedManyNote(_ r: PhotoPicksAdded, to title: String, device: String) -> String {
        let counted = r.added + r.already + r.unreadable
        // One photo alone, or none (stopped before any): the one photo's words.
        if counted == 0 || (counted == 1 && r.refusal == nil) { return addedNote(r, to: title, device: device) }
        if r.added == 0 && r.already > 0 && r.unreadable == 0 && r.refusal == nil {
            return r.already == 1 ? alreadyHere : "Those photos are here already"
        }
        var parts: [String] = []
        if r.added > 0 { parts.append(r.added == 1 ? "Added 1 photo to \(title)." : "Added \(r.added) photos to \(title).") }
        if r.already > 0 { parts.append(r.already == 1 ? "1 was here already." : "\(r.already) were here already.") }
        if let refusal = r.refusal {
            parts.append(isHubTrouble(refusal.code) ? failed(refusal, device: device) : PhotosWords.pickFailed(refusal))
        }
        if r.unreadable > 0 { parts.append(r.unreadable == 1 ? "One couldn't be read." : "\(r.unreadable) couldn't be read.") }
        return parts.isEmpty ? "Nothing was added." : parts.joined(separator: " ")
    }
}
