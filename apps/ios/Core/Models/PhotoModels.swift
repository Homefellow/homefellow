import Foundation

// Shared photo picks (docs/ffi.md, "Photo picks"): collections of photos the family picks together, each photo picked
// into one, and who likes each. Each shape is the core's JSON, read and written through `CoreJSON` (snake case on the
// wire, camel case here). A photo is picked as a small proof (Core/PhotosProof.swift) by its path; the original stays
// on the phone that picked it.

// MARK: Collections

/// What a collection is for: picked together, a year's holiday card, or what a family screen shows.
enum PhotoCollectionKind: String, CaseIterable, Codable, Hashable, Identifiable, Sendable {
    case collection
    case holidayCard = "holiday_card"
    case frame

    var id: String { rawValue }
}

/// The most photos a collection holds, and the largest proof the core keeps (docs/ffi.md, "Proofs, so phones are
/// enough"). The app makes each proof smaller still (`PhotosProof.maxBytes`).
enum PhotoLimits {
    static let maxPicks = ClientLimits.maxPicksPerCollection
    static let maxProofBytes = ClientLimits.photoPickMaxBytes
}

/// A collection, as `photo_collections` lists it and `photo_collection` heads its page.
struct PhotoCollection: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    /// "2026 holiday cards".
    let title: String
    /// `collection`, `holiday_card` or `frame` (or a word from a newer app, kept as it is).
    let kind: String
    /// The year it's for, four digits.
    let year: String?
    let note: String?
    /// Where its photos come from besides the family's phones (a home hub's album).
    let externalSource: String?
    let pickCount: Int
    /// Likes on its picks, all told.
    let voteCount: Int
    /// The proof of its most liked pick that has one.
    let cover: RowID?
    // Old snapshots can be displayed. A new action needs a current projection.
    var destination: String?
    var revision: String?

    /// Its kind, when it's one this app knows.
    var kindValue: PhotoCollectionKind? { PhotoCollectionKind(rawValue: kind) }
    var isHolidayCard: Bool { kindValue == .holidayCard }
    var isFrame: Bool { kindValue == .frame }
    /// Holds as many photos as it can.
    var isFull: Bool { pickCount >= PhotoLimits.maxPicks }
}

/// A photo picked into a collection.
struct PhotoPick: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    /// Its reference in its one form: `file:<id>` for a proof kept as a household file, `immich:<asset>` for a photo
    /// kept elsewhere.
    let refKey: String
    /// The reference's source: `file`, `immich`.
    let source: String
    /// Its proof, a household file; nil for a photo kept elsewhere with none.
    let file: RowID?
    let caption: String?
    /// When it was taken: a day, a month or a year (`2026-07`).
    let takenOn: String?
    let votes: Int
    /// Who likes it, by person.
    let voters: [RowID]
    /// Who picked it, from the record.
    let addedBy: RowID?
    /// When it was picked, from the record (`2026-11-28T15:04:05.000Z`).
    let addedAt: String?

    /// Kept elsewhere (a home hub's library), not as a household file.
    var isElsewhere: Bool { source != "file" }
    var addedMoment: Moment? { addedAt.flatMap(Moment.init) }
    /// Whether `person` likes it.
    func liked(by person: RowID?) -> Bool { person.map(voters.contains) ?? false }

    /// The same pick with `person` liking it (`on`) or not, as it will be once the like is saved: shown at once.
    func voted(by person: RowID, _ on: Bool) -> PhotoPick {
        var who = voters.filter { $0 != person }
        if on { who.append(person) }
        return PhotoPick(id: id, refKey: refKey, source: source, file: file, caption: caption, takenOn: takenOn, votes: who.count,
                         voters: who, addedBy: addedBy, addedAt: addedAt)
    }
}

/// A collection and its picks: the most liked first, then the first picked.
struct PhotoCollectionPage: Codable, Hashable, Sendable {
    let collection: PhotoCollection
    let picks: [PhotoPick]

    /// The page with `pick` in place of the pick with its id, and the collection's likes counted again.
    func replacing(_ pick: PhotoPick) -> PhotoCollectionPage {
        let next = picks.map { $0.id == pick.id ? pick : $0 }
        let c = collection
        return PhotoCollectionPage(
            collection: PhotoCollection(id: c.id, title: c.title, kind: c.kind, year: c.year, note: c.note, externalSource: c.externalSource,
                                        pickCount: c.pickCount, voteCount: next.reduce(0) { $0 + $1.votes }, cover: c.cover,
                                        destination: c.destination, revision: c.revision),
            picks: next)
    }

    /// The picks that have a proof, as a card kit can use them.
    var picksWithProof: [PhotoPick] { picks.filter { $0.file != nil } }
}

/// How a collection's photos are shown.
enum PhotoSort: String, CaseIterable, Hashable, Identifiable, Sendable {
    case mostLiked, newest

    var id: String { rawValue }

    /// The picks in this order: as the core gives them (the most liked first), or the latest picked first.
    func sorted(_ picks: [PhotoPick]) -> [PhotoPick] {
        guard self == .newest else { return picks }
        let numbered = Array(picks.enumerated())
        let ordered = numbered.sorted { (a: (offset: Int, element: PhotoPick), b: (offset: Int, element: PhotoPick)) -> Bool in
            let x = a.element.addedAt ?? "", y = b.element.addedAt ?? ""
            return x != y ? x > y : a.offset < b.offset
        }
        return ordered.map { $0.element }
    }
}

/// Which collections `photo_collections` lists. A filter left blank is no filter; only those given are sent.
struct PhotoCollectionsFilter: Hashable, Sendable {
    var kind: PhotoCollectionKind?
    /// Four digits.
    var year: String?
}

/// A collection to make. Only the title is needed; nil is left out.
struct NewPhotoCollection: Codable, Hashable, Sendable {
    var title: String
    var kind: PhotoCollectionKind?
    var year: String?
    var note: String?
    var externalSource: String?
}

/// A change to a collection: a kept field is left out, an emptied one is `null`, a set one is its value. The title
/// and kind can't be emptied.
struct PhotoCollectionChange: Encodable, Hashable, Sendable {
    var title: Field<String> = .keep
    var kind: Field<PhotoCollectionKind> = .keep
    var year: Field<String> = .keep
    var note: Field<String> = .keep
    var externalSource: Field<String> = .keep
    var review: PhotoReview?

    enum CodingKeys: String, CodingKey {
        case title, kind, year, note, externalSource, review
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(title, forKey: .title)
        try c.encode(kind, forKey: .kind)
        try c.encode(year, forKey: .year)
        try c.encode(note, forKey: .note)
        try c.encode(externalSource, forKey: .externalSource)
        try c.encodeIfPresent(review, forKey: .review)
    }

    /// Nothing changes.
    var isEmpty: Bool { title == .keep && kind == .keep && year == .keep && note == .keep && externalSource == .keep }
}

/// A collection as the make or edit sheet holds it: plain text, empty for none.
struct PhotoCollectionDraft: Hashable, Sendable {
    var title = ""
    var kind: PhotoCollectionKind = .collection
    /// Four digits, or empty for none.
    var year = ""
    var note = ""

    init(kind: PhotoCollectionKind = .collection, year: String = "") {
        self.kind = kind
        self.year = year
    }

    init(_ c: PhotoCollection) {
        title = c.title
        kind = c.kindValue ?? .collection
        year = c.year ?? ""
        note = c.note ?? ""
    }

    /// A title to save: something besides spaces.
    var hasTitle: Bool { !Self.trim(title).isEmpty }

    /// The collection to make: trimmed, blank fields left out.
    var newCollection: NewPhotoCollection {
        NewPhotoCollection(title: Self.trim(title), kind: kind, year: Self.given(year), note: Self.given(note), externalSource: nil)
    }

    /// What changed from `before`: only the fields that differ, an emptied one cleared.
    func change(from before: PhotoCollection) -> PhotoCollectionChange {
        func text(_ now: String, _ was: String?) -> Field<String> {
            let n = Self.given(now)
            guard n != was else { return .keep }
            if let n { return .set(n) }
            return .clear
        }
        var c = PhotoCollectionChange()
        let t = Self.trim(title)
        if !t.isEmpty, t != before.title { c.title = .set(t) }
        if kind != (before.kindValue ?? .collection) { c.kind = .set(kind) }
        c.year = text(year, before.year)
        c.note = text(note, before.note)
        return c
    }

    private static func trim(_ s: String) -> String { s.trimmingCharacters(in: .whitespacesAndNewlines) }

    private static func given(_ s: String) -> String? {
        let t = trim(s)
        return t.isEmpty ? nil : t
    }
}

// MARK: Picks and likes

/// A photo to pick into a collection: its proof by `path` (a JPEG the app wrote), a household file already kept
/// (`file`), or a photo kept elsewhere (`refKey`, with or without a proof). Only what's set is sent.
struct NewPhotoPick: Hashable, Sendable {
    var destination: String?
    var path: URL?
    var file: RowID?
    var refKey: String?
    var caption: String?
    /// A day, a month or a year: `2026-07-04`, `2026-07`, `2026`.
    var takenOn: String?
}

/// What liking or unliking a pick did: the save (its `id` is the pick) and whether this phone's person likes it now.
struct PhotoVoted: Codable, Hashable, Sendable {
    let id: RowID
    let entry: EntryID?
    var repeated: Bool?
    let voted: Bool
}

/// What adding several photos did: how many were picked, how many were there already, and the first refusal, if one
/// stopped the rest (a collection that's full, a photo that couldn't be read).
struct PhotoPicksAdded: Hashable, Sendable {
    var added = 0
    var already = 0
    /// Photos that couldn't be made into a proof (not a photo, or damaged).
    var unreadable = 0
    /// The refusal that stopped adding, if one did.
    var refusal: CoreRefusal?
    /// The entries saved, for Undo; the last is the newest.
    var entries: [EntryID] = []
}
