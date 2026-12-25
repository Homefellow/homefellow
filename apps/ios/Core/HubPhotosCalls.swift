import Foundation

// The household's always-on home hub's photos ("Home hub" in the app's words), typed (docs/ffi.md, "Home hub
// photos"): its albums, an album's photos, one photo at a size, the people it knows, and a search of the home library
// by people, year, favorites and words. Every request is signed and every answer sealed
// inside Rust, so no Swift holds any of the crypto; each is a read that changes nothing and never waits behind a
// change or a sync. A photo's bytes are written by the core to the file named here, never sent as JSON. Foundation
// only: this folder is compiled for macOS too.

// MARK: Shapes

/// One album the home hub shows: "Summer at the lake", 24 photos.
struct HubPhotoAlbum: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let name: String
    /// How many photos it holds (videos are left out).
    let assetCount: Int
    /// Where its feed is on the hub.
    let feedUrl: String

    init(id: String, name: String, assetCount: Int, feedUrl: String = "") {
        self.id = id
        self.name = name
        self.assetCount = assetCount
        self.feedUrl = feedUrl
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        name = try c.decode(String.self, forKey: .name)
        assetCount = try c.decodeIfPresent(Int.self, forKey: .assetCount) ?? 0
        feedUrl = try c.decodeIfPresent(String.self, forKey: .feedUrl) ?? ""
    }
}

/// One photo in the home library.
struct HubPhoto: Codable, Hashable, Identifiable, Sendable {
    let assetId: String
    /// Where it's from, as a photo pick names it: `immich:<asset id>`, a pick's `ref_key`.
    let sourceRef: String
    /// When it was taken, as the library has it (`2026-07-04T15:30:00.000Z`).
    let takenAt: String?
    let width: Int?
    let height: Int?
    /// The household's people in it, by their ids.
    let entityIds: [String]
    let albumIds: [String]
    let thumbUrl: String
    let displayUrl: String
    let originalUrl: String
    /// Starred in the home library; false when the hub doesn't say (an older hub's feed).
    let isFavorite: Bool

    var id: String { assetId }

    init(assetId: String, sourceRef: String? = nil, takenAt: String? = nil, width: Int? = nil, height: Int? = nil, entityIds: [String] = [],
         albumIds: [String] = [], thumbUrl: String = "", displayUrl: String = "", originalUrl: String = "", isFavorite: Bool = false) {
        self.assetId = assetId
        self.sourceRef = sourceRef ?? HubPhotoRef.refKey(assetId)
        self.takenAt = takenAt
        self.width = width
        self.height = height
        self.entityIds = entityIds
        self.albumIds = albumIds
        self.thumbUrl = thumbUrl
        self.displayUrl = displayUrl
        self.originalUrl = originalUrl
        self.isFavorite = isFavorite
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        assetId = try c.decode(String.self, forKey: .assetId)
        sourceRef = try c.decodeIfPresent(String.self, forKey: .sourceRef) ?? HubPhotoRef.refKey(assetId)
        takenAt = try c.decodeIfPresent(String.self, forKey: .takenAt)
        width = try c.decodeIfPresent(Int.self, forKey: .width)
        height = try c.decodeIfPresent(Int.self, forKey: .height)
        entityIds = try c.decodeIfPresent([String].self, forKey: .entityIds) ?? []
        albumIds = try c.decodeIfPresent([String].self, forKey: .albumIds) ?? []
        thumbUrl = try c.decodeIfPresent(String.self, forKey: .thumbUrl) ?? ""
        displayUrl = try c.decodeIfPresent(String.self, forKey: .displayUrl) ?? ""
        originalUrl = try c.decodeIfPresent(String.self, forKey: .originalUrl) ?? ""
        isFavorite = try c.decodeIfPresent(Bool.self, forKey: .isFavorite) ?? false
    }

    /// The day it was taken, as a pick's `taken_on` takes it (`2026-07-04`); nil when the library doesn't say.
    var takenOn: String? {
        guard let t = takenAt, t.count >= 10 else { return nil }
        let day = String(t.prefix(10))
        return Day(day) != nil ? day : nil
    }
}

/// An album's photos (or every album's), newest first.
struct HubPhotoFeed: Codable, Hashable, Sendable {
    /// The album, if one was named.
    let album: String?
    let assets: [HubPhoto]

    init(album: String?, assets: [HubPhoto]) {
        self.album = album
        self.assets = assets
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        album = try c.decodeIfPresent(String.self, forKey: .album)
        assets = try c.decodeIfPresent([HubPhoto].self, forKey: .assets) ?? []
    }
}

/// Someone the home library knows by face: "Nora". Tapping their chip finds the photos they're in.
struct HubPhotoPerson: Codable, Hashable, Identifiable, Sendable {
    /// The library's own id for them, as a search's `people` takes it.
    let id: String
    /// Their name: the household's for them when the library's person is one of the family, else the library's.
    let name: String
    /// Their page in the household (`5a1e…0004`), when the library's person is one of the family.
    let entityId: String?
    /// Starred in the home library.
    let isFavorite: Bool

    init(id: String, name: String, entityId: String? = nil, isFavorite: Bool = false) {
        self.id = id
        self.name = name
        self.entityId = entityId
        self.isFavorite = isFavorite
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        entityId = try c.decodeIfPresent(String.self, forKey: .entityId).flatMap { $0.isEmpty ? nil : $0 }
        isFavorite = try c.decodeIfPresent(Bool.self, forKey: .isFavorite) ?? false
    }
}

/// `hub_photo_people`'s answer: the people the home library knows, and whether it searches the whole library by
/// words ("snow", "beach") or only its albums.
struct HubPhotoPeopleReply: Codable, Hashable, Sendable {
    let people: [HubPhotoPerson]
    /// The hub lets the whole library be searched, words too (`[immich] allow_library_search`).
    let librarySearchEnabled: Bool

    init(people: [HubPhotoPerson], librarySearchEnabled: Bool) {
        self.people = people
        self.librarySearchEnabled = librarySearchEnabled
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        people = try c.decodeIfPresent([HubPhotoPerson].self, forKey: .people) ?? []
        librarySearchEnabled = try c.decodeIfPresent(Bool.self, forKey: .librarySearchEnabled) ?? false
    }
}

/// A search of the home library (`hub_photo_search`): the photos with all of `people` in them, from `year`, starred,
/// matching `query`, in one album. Anything left empty doesn't narrow it; only what's set is sent.
struct HubPhotoSearchQuery: Hashable, Sendable {
    /// The most people one search names.
    static let maxPeople = ClientLimits.maxHubPhotoSearchPeople
    /// The longest words a search sends, in characters.
    static let maxQuery = ClientLimits.maxHubPhotoSearchQuery
    /// The most photos one page holds.
    static let maxLimit = ClientLimits.maxHubPhotoSearchLimit

    /// The library's ids for the people (or their household ids); a photo has all of them in it.
    var people: [String] = []
    /// Four digits: `2026`.
    var year: String?
    var favorites = false
    /// Words to look for: "snow", "beach".
    var query: String?
    var albumId: String?
    /// From 1.
    var page = 1
    var limit = ClientLimits.defaultHubPhotoSearchLimit

    /// The command's fields beside the hub's own: what's set, trimmed, within the hub's limits.
    var fields: [String: Encodable & Sendable] {
        var f: [String: Encodable & Sendable] = ["page": max(1, page), "limit": min(Self.maxLimit, max(1, limit))]
        var seen = Set<String>()
        let named = people.compactMap(Self.given).filter { seen.insert($0).inserted }
        if !named.isEmpty { f["people"] = Array(named.prefix(Self.maxPeople)) }
        if let y = Self.given(year) { f["year"] = y }
        if favorites { f["favorites"] = true }
        // The core counts Unicode scalars. A displayed character may contain several.
        if let words = Self.given(query),
           let q = Self.given(String(words.unicodeScalars.prefix(Self.maxQuery))) {
            f["query"] = q
        }
        if let a = Self.given(albumId) { f["album_id"] = a }
        return f
    }

    /// Something narrows it beyond an album.
    var isFiltered: Bool { !people.isEmpty || Self.given(year) != nil || favorites || Self.given(query) != nil }

    private static func given(_ s: String?) -> String? {
        guard let t = s?.trimmingCharacters(in: .whitespacesAndNewlines), !t.isEmpty else { return nil }
        return t
    }
}

/// A page of a search's photos, newest first, and whether there are more.
struct HubPhotoSearchReply: Codable, Hashable, Sendable {
    let assets: [HubPhoto]
    let page: Int
    let hasMore: Bool
    let librarySearchEnabled: Bool

    init(assets: [HubPhoto], page: Int = 1, hasMore: Bool = false, librarySearchEnabled: Bool = false) {
        self.assets = assets
        self.page = page
        self.hasMore = hasMore
        self.librarySearchEnabled = librarySearchEnabled
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        assets = try c.decodeIfPresent([HubPhoto].self, forKey: .assets) ?? []
        page = try c.decodeIfPresent(Int.self, forKey: .page) ?? 1
        hasMore = try c.decodeIfPresent(Bool.self, forKey: .hasMore) ?? false
        librarySearchEnabled = try c.decodeIfPresent(Bool.self, forKey: .librarySearchEnabled) ?? false
    }
}

/// A photo the core wrote, whole, to the file it was asked to.
struct HubPhotoSaved: Codable, Hashable, Sendable {
    let path: String
    /// `image/webp`, `image/jpeg`, …
    let contentType: String
    let bytes: Int

    var url: URL { URL(fileURLWithPath: path) }
}

/// A photo's size, as asked of the hub.
enum HubPhotoSize: String, CaseIterable, Hashable, Sendable {
    /// Small, for a grid.
    case thumb
    /// Screen-size, for a family screen's frame and a proof.
    case display
    /// The original, for printing a holiday card.
    case original
}

/// A pick's reference to a photo in the home library: `immich:<asset id>`.
enum HubPhotoRef {
    static let prefix = "immich:"

    /// The pick reference for an asset.
    static func refKey(_ assetId: String) -> String { prefix + assetId }

    /// The asset a pick reference names; nil for a pick that isn't from the home library.
    static func assetId(_ refKey: String) -> String? {
        guard refKey.hasPrefix(prefix) else { return nil }
        let id = String(refKey.dropFirst(prefix.count))
        return id.isEmpty ? nil : id
    }

    /// A file's extension for a photo's type: `jpg`, `webp`, `heic`, `png`.
    static func fileExtension(contentType: String) -> String {
        switch contentType.lowercased().split(separator: ";").first.map({ $0.trimmingCharacters(in: .whitespaces) }) ?? "" {
        case "image/webp": "webp"
        case "image/heic", "image/heif": "heic"
        case "image/png": "png"
        case "image/gif": "gif"
        case "image/avif": "avif"
        case "image/tiff": "tiff"
        default: "jpg"
        }
    }
}

// MARK: Calls

extension Core {
    /// The albums the home hub shows.
    func hubPhotoAlbums(hubUrl: String, hubDeviceId: String) async throws -> [HubPhotoAlbum] {
        let fields: [String: Encodable & Sendable] = ["hub_url": hubUrl, "hub_device_id": hubDeviceId]
        return try await call(Command(.hubPhotoAlbums, fields), member: "albums")
    }

    /// An album's photos, newest first; every album's when `albumId` is nil or empty.
    func hubPhotoFeed(hubUrl: String, hubDeviceId: String, albumId: String? = nil) async throws -> HubPhotoFeed {
        var fields: [String: Encodable & Sendable] = ["hub_url": hubUrl, "hub_device_id": hubDeviceId]
        if let albumId, !albumId.isEmpty { fields["album_id"] = albumId }
        return try await call(Command(.hubPhotoFeed, fields))
    }

    /// The people the home library knows by face, and whether its whole library can be searched.
    func hubPhotoPeople(hubUrl: String, hubDeviceId: String) async throws -> HubPhotoPeopleReply {
        let fields: [String: Encodable & Sendable] = ["hub_url": hubUrl, "hub_device_id": hubDeviceId]
        return try await call(Command(.hubPhotoPeople, fields))
    }

    /// A page of the home library's photos that match `query`, newest first.
    func hubPhotoSearch(hubUrl: String, hubDeviceId: String, query: HubPhotoSearchQuery) async throws -> HubPhotoSearchReply {
        var fields = query.fields
        fields["hub_url"] = hubUrl
        fields["hub_device_id"] = hubDeviceId
        return try await call(Command(.hubPhotoSearch, fields))
    }

    /// One photo at `size`, written whole to `path` by the core (beside it first, then renamed over it).
    func hubPhotoAsset(hubUrl: String, hubDeviceId: String, assetId: String, size: HubPhotoSize = .thumb, to path: URL) async throws -> HubPhotoSaved {
        let fields: [String: Encodable & Sendable] = ["hub_url": hubUrl, "hub_device_id": hubDeviceId, "asset_id": assetId,
                                                      "size": size.rawValue, "path": path.path]
        return try await call(Command(.hubPhotoAsset, fields))
    }
}
