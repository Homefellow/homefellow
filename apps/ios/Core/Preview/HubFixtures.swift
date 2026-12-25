import CoreGraphics
import Foundation

// The Riveras' always-on home hub in the preview double (Core/Preview/PreviewRunner.swift), off unless asked for
// (`PreviewRunner(hub: true)`, or `-HFPreviewHub YES` in a debug build): the household's devices with the hub among
// them, its settings and what it may write, its photo library's albums, photos and pictures (painted here, as
// the photo picks' are), the people it knows by face (Sam, Jo, Eli and Nora) with a search of its photos by people,
// year, favorites and words, a page at a time, and Ask on the hub: a question left with it is answered on the second time it's asked after
// (`answersAfter`), with the lookups it ran. Off, it answers nothing, so the preview household is phones only, as most
// are.

final class PreviewHub {
    /// The hub's device id.
    static let device = "40b00000000000000000000000000001"
    /// Where the preview's hub answers.
    static let address = "http://home.local:7420"
    /// This phone's device id, as `status` says it.
    static let thisDevice = "de000000000000000000000000000001"

    /// Whether the Riveras have a hub at all.
    var on = false
    /// What a grown-up has let it write.
    var writes = NodeWrites(lists: true, calendars: true)
    /// How many times a question is asked after before it's answered.
    var answersAfter = 2
    /// The questions left with it: each one's words, earlier turns and how often it was asked after.
    private var asked: [String: (question: String, turns: Int, polls: Int)] = [:]
    /// The latest question's earlier turns, as sent (for tests).
    private(set) var lastHistory: [[String: Any]] = []

    /// Whether the hub lets its whole library be searched, words too (`[immich] allow_library_search`).
    var librarySearchEnabled = true

    private struct Album {
        let id: String
        let name: String
    }

    /// One photo in the library: when it was taken, its albums (none: only a whole-library search finds it), who's
    /// in it by the household's ids, starred, and the words a search finds it by.
    private struct Asset {
        let id: String
        let takenAt: String
        let albums: [String]
        let people: [String]
        let favorite: Bool
        let words: [String]
    }

    private static let sam = "5a1e0000000000000000000000000001", jo = "5a1e0000000000000000000000000002"
    private static let eli = "5a1e0000000000000000000000000003", nora = "5a1e0000000000000000000000000004"

    /// The people the library knows by face: its own ids, and the household's for each.
    static let people: [HubPhotoPerson] = [
        HubPhotoPerson(id: "9e0e0000-0000-4000-8000-000000000001", name: "Sam", entityId: sam),
        HubPhotoPerson(id: "9e0e0000-0000-4000-8000-000000000002", name: "Jo", entityId: jo),
        HubPhotoPerson(id: "9e0e0000-0000-4000-8000-000000000003", name: "Eli", entityId: eli),
        HubPhotoPerson(id: "9e0e0000-0000-4000-8000-000000000004", name: "Nora", entityId: nora, isFavorite: true),
    ]

    private let albums: [Album] = [
        Album(id: "a1b2c3d4-0001", name: "Summer at the lake"),
        Album(id: "a1b2c3d4-0002", name: "Nora's birthday"),
        Album(id: "a1b2c3d4-0003", name: "Winter at Gran's"),
    ]

    private static let assets: [Asset] = [
        Asset(id: "7f3a0001", takenAt: "2026-07-04T15:30:00.000Z", albums: ["a1b2c3d4-0001"], people: [sam, nora], favorite: true, words: ["lake", "beach", "summer"]),
        Asset(id: "7f3a0002", takenAt: "2026-07-05T10:12:00.000Z", albums: ["a1b2c3d4-0001"], people: [jo, eli, nora], favorite: false, words: ["lake", "canoe", "summer"]),
        Asset(id: "7f3a0003", takenAt: "2026-07-06T19:48:00.000Z", albums: ["a1b2c3d4-0001"], people: [sam, jo, eli, nora], favorite: true, words: ["lake", "sunset", "family"]),
        Asset(id: "7f3a0004", takenAt: "2026-07-07T22:05:00.000Z", albums: ["a1b2c3d4-0001"], people: [], favorite: false, words: ["lake", "night", "stars"]),
        Asset(id: "7f3a0005", takenAt: "2025-06-02T16:00:00.000Z", albums: ["a1b2c3d4-0002"], people: [nora, eli], favorite: true, words: ["birthday", "cake"]),
        Asset(id: "7f3a0006", takenAt: "2025-06-02T16:20:00.000Z", albums: ["a1b2c3d4-0002"], people: [nora, sam, jo], favorite: false, words: ["birthday", "party"]),
        Asset(id: "7f3a0007", takenAt: "2025-06-02T17:05:00.000Z", albums: ["a1b2c3d4-0002"], people: [nora], favorite: false, words: ["birthday", "garden"]),
        Asset(id: "7f3a0008", takenAt: "2024-12-18T14:10:00.000Z", albums: ["a1b2c3d4-0003"], people: [eli, nora], favorite: true, words: ["snow", "sledding", "winter"]),
        Asset(id: "7f3a0009", takenAt: "2024-12-24T18:30:00.000Z", albums: ["a1b2c3d4-0003"], people: [sam, jo, eli, nora], favorite: false, words: ["snow", "tree", "family", "winter"]),
        Asset(id: "7f3a000a", takenAt: "2023-01-02T11:00:00.000Z", albums: ["a1b2c3d4-0003"], people: [jo], favorite: false, words: ["snow", "walk", "winter"]),
        Asset(id: "7f3a000b", takenAt: "2022-08-12T13:40:00.000Z", albums: [], people: [sam, eli], favorite: false, words: ["beach", "sandcastle", "summer"]),
        Asset(id: "7f3a000c", takenAt: "2021-10-30T15:15:00.000Z", albums: [], people: [nora], favorite: true, words: ["pumpkin", "autumn"]),
    ]

    /// The pictures' colours, by asset: sky top, sky bottom, sun, hill.
    private static let paints: [String: (UInt32, UInt32, UInt32, UInt32)] = [
        "7f3a0001": (0x7FB3E0, 0xCADCF0, 0xFFD766, 0x3F8A4E),
        "7f3a0002": (0xCADCF0, 0xF7D9BF, 0xFFF1C2, 0x5F8F6B),
        "7f3a0003": (0xF7D9BF, 0xE07A2E, 0xFFD766, 0x6B4A2E),
        "7f3a0004": (0x1A2150, 0x3A4FA8, 0xFFF6E5, 0x14203A),
        "7f3a0005": (0xF2D3DA, 0xEBDDC4, 0xFFFFFF, 0xC99700),
        "7f3a0006": (0xDED6F0, 0xFFFDF7, 0xFFD766, 0x9FB6CF),
        "7f3a0007": (0xD3E3C8, 0xCADCF0, 0xFFF1C2, 0x2E7D52),
        "7f3a0008": (0xE6EEF7, 0xFFFFFF, 0xFFF6E5, 0xC9D6E3),
        "7f3a0009": (0x14203A, 0x3A4FA8, 0xFFD766, 0xF4F7FB),
        "7f3a000a": (0xCADCF0, 0xF4F7FB, 0xFFFFFF, 0xDDE5EE),
        "7f3a000b": (0x7FB3E0, 0xE8D3A8, 0xFFD766, 0xE8D3A8),
        "7f3a000c": (0xF7D9BF, 0xE07A2E, 0xFFF1C2, 0x8A6A4A),
    ]

    /// An asset as the hub gives it: the library's people ids are the household's own here.
    private func photo(_ a: Asset) -> HubPhoto {
        HubPhoto(assetId: a.id, takenAt: a.takenAt, width: 1200, height: 900, entityIds: a.people, albumIds: a.albums,
                 thumbUrl: "/api/v1/photos/asset/\(a.id)?size=thumb", displayUrl: "/api/v1/photos/asset/\(a.id)?size=display",
                 originalUrl: "/api/v1/photos/asset/\(a.id)?size=original", isFavorite: a.favorite)
    }

    /// The photos a search finds, newest first: everyone named in them (by the library's ids or the household's), from
    /// the year, starred, with the words (the album's name or the day without whole-library search), in the album;
    /// only those in an album unless the whole library can be searched. Refuses what the hub would.
    private func search(_ f: [String: Any]) throws -> (photos: [HubPhoto], page: Int, more: Bool) {
        let named = f["people"] as? [String] ?? []
        let page = f["page"] as? Int ?? 1, limit = f["limit"] as? Int ?? 60
        let year = f["year"] as? String, query = (f["query"] as? String)?.lowercased(), album = f["album_id"] as? String
        guard named.count <= HubPhotoSearchQuery.maxPeople, page >= 1, (1...HubPhotoSearchQuery.maxLimit).contains(limit),
              (query?.count ?? 0) <= HubPhotoSearchQuery.maxQuery else { throw PreviewRefusal(code: "bad_argument") }
        if let year { guard year.count == 4, let y = Int(year), (1900...2999).contains(y) else { throw PreviewRefusal(code: "bad_argument") } }
        let byLibrary = Dictionary(uniqueKeysWithValues: Self.people.compactMap { p in p.entityId.map { (p.id, $0) } })
        let wanted = named.map { byLibrary[$0] ?? $0 }
        let found = Self.assets.filter { a in
            guard librarySearchEnabled || !a.albums.isEmpty else { return false }
            if let album, !album.isEmpty, !a.albums.contains(album) { return false }
            if !wanted.allSatisfy(a.people.contains) { return false }
            if let year, !a.takenAt.hasPrefix(year) { return false }
            if f["favorites"] as? Bool == true, !a.favorite { return false }
            if let query, !query.isEmpty {
                let names = a.albums.compactMap { id in albums.first { $0.id == id }?.name.lowercased() }
                let hits = librarySearchEnabled ? a.words.contains { $0.hasPrefix(query) } : (names.contains { $0.contains(query) } || a.takenAt.hasPrefix(query))
                if !hits { return false }
            }
            return true
        }.sorted { $0.takenAt > $1.takenAt }
        let start = (page - 1) * limit
        let shown = start < found.count ? Array(found[start..<min(found.count, start + limit)]) : []
        return (shown.map(photo), page, start + limit < found.count)
    }

    func answer(_ name: String, _ f: [String: Any], _ riveras: PreviewRiveras) throws -> [String: Any]? {
        guard on else { return nil }
        switch name {
        case "devices":
            let phone = DeviceInfo(device: Self.thisDevice, thisDevice: true, name: "Sam's iPhone", person: riveras.sam, adult: true,
                                   joinedAt: 1, removedAt: nil, lastEntryAt: Moment(.now).description)
            var hub = DeviceInfo(device: Self.device, thisDevice: false, name: "Home hub", person: nil, adult: false,
                                 joinedAt: 2, removedAt: nil, lastEntryAt: Moment(.now).description)
            hub.shared = false
            hub.node = true
            hub.nodeWrites = writes
            return ["devices": try riveras.encode([phone, hub])]
        case "device_settings" where (f["device"] as? String) == Self.device:
            let s = DeviceSettings(device: Self.device, shared: false, name: "Home hub", familyScreen: false, chores: false, lists: false, todos: false,
                                   restsAfter: 5, nightFrom: 21 * 60, nightTo: 6 * 60 + 30, codeSet: false, node: true, nodeWrites: writes, calendars: [])
            return ["settings": try riveras.encode(s)]
        case "set_node_settings":
            guard (f["device"] as? String) == Self.device else { throw PreviewRefusal(code: "not_a") }
            let change = f["change"] as? [String: Any] ?? [:]
            if let v = change["write_lists"] as? Bool { writes.lists = v }
            if let v = change["write_calendars"] as? Bool { writes.calendars = v }
            if let v = change["write_todos"] as? Bool { writes.todos = v }
            if let v = change["write_home"] as? Bool { writes.home = v }
            return riveras.done(Self.device)
        case "hub_photo_albums":
            try check(f)
            let list = albums.map { a in
                HubPhotoAlbum(id: a.id, name: a.name, assetCount: Self.assets.filter { $0.albums.contains(a.id) }.count, feedUrl: "/photos/albums/\(a.id)")
            }
            return ["albums": try riveras.encode(list)]
        case "hub_photo_feed":
            try check(f)
            let album = (f["album_id"] as? String).flatMap { a in albums.first { $0.id == a } }
            let photos = Self.assets.filter { a in album.map { a.albums.contains($0.id) } ?? !a.albums.isEmpty }
                .sorted { $0.takenAt > $1.takenAt }
                .map(photo)
            var reply: [String: Any] = ["assets": try riveras.encode(photos)]
            if let id = album?.id { reply["album"] = id } else { reply["album"] = NSNull() }
            return reply
        case "hub_photo_people":
            try check(f)
            return ["people": try riveras.encode(Self.people), "library_search_enabled": librarySearchEnabled]
        case "hub_photo_search":
            try check(f)
            let (photos, page, more) = try search(f)
            return ["assets": try riveras.encode(photos), "page": page, "has_more": more, "library_search_enabled": librarySearchEnabled]
        case "hub_ask_start":
            try check(f)
            let q = (f["question"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            guard !q.isEmpty, q.unicodeScalars.count <= ClientLimits.maxQuestion else { throw PreviewRefusal(code: "bad_argument") }
            let history = f["history"] as? [[String: Any]] ?? []
            // As the core reads them: two fields each and no others, neither too long.
            for turn in history {
                guard Set(turn.keys) == ["question", "answer"],
                      let tq = turn["question"] as? String, let ta = turn["answer"] as? String,
                      tq.unicodeScalars.count <= HubAskTurn.maxCharacters, ta.unicodeScalars.count <= HubAskTurn.maxCharacters
                else { throw PreviewRefusal(code: "bad_argument") }
            }
            lastHistory = history
            let id = "a5c0" + String(UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased().prefix(28))
            asked[id] = (q, history.count, 0)
            return job(id, status: "running")
        case "hub_ask_poll":
            try check(f)
            guard let id = f["job_id"] as? String, var question = asked[id] else { throw PreviewRefusal(code: "refused") }
            question.polls += 1
            asked[id] = question
            guard question.polls >= answersAfter else { return job(id, status: "running") }
            let (answer, tools) = Self.cannedAnswer(question.question)
            return job(id, status: "done", answer: answer, tools: tools)
        case "hub_photo_asset":
            try check(f)
            let asset = f["asset_id"] as? String ?? ""
            guard let path = f["path"] as? String, !path.isEmpty else { throw PreviewRefusal(code: "bad_argument") }
            let quality: CGFloat = (f["size"] as? String) == "thumb" ? 0.6 : 0.85
            guard let p = Self.paints[asset], let image = PreviewPhotos.paint(top: p.0, bottom: p.1, sun: p.2, hill: p.3),
                  let data = PhotosProof.jpeg(image, quality: quality) else {
                throw PreviewRefusal(code: "refused")
            }
            do {
                try data.write(to: URL(fileURLWithPath: path), options: .atomic)
            } catch {
                throw PreviewRefusal(code: "file_folder")
            }
            return ["path": path, "content_type": "image/jpeg", "bytes": data.count]
        default:
            return nil
        }
    }

    /// A question as the hub holds it, the core's way.
    private func job(_ id: String, status: String, answer: String? = nil, tools: [String] = []) -> [String: Any] {
        var reply: [String: Any] = ["job_id": id, "status": status, "tools_used": tools, "error_code": NSNull(), "error": NSNull(),
                                    "created_at": "2026-11-29T15:30:00Z", "answer": NSNull(), "finished_at": NSNull()]
        if let answer { reply["answer"] = answer }
        if status != "running" { reply["finished_at"] = "2026-11-29T15:30:04Z" }
        return reply
    }

    /// The Riveras' hub's answers, and the lookups each ran.
    private static func cannedAnswer(_ question: String) -> (String, [String]) {
        let q = question.lowercased()
        if q.contains("vet") {
            return ("Biscuit's vet is Paws & Claws, on Main Street. Their number is in the address book.", ["entity_page", "address_book"])
        }
        if q.contains("weekend") || q.contains("tomorrow") {
            return ("Saturday has Nora's soccer at Riverside field, and Sunday is dinner with Gran.", ["whats_on"])
        }
        if q.contains("groom") {
            return ("Biscuit was last groomed on November 8.", ["last_done", "entity_page"])
        }
        return ("I couldn't find that in your home.", ["search"])
    }

    /// The core's checks before asking a hub: an address that's `http://`, `https://` or `iroh://`, and the hub's own
    /// id.
    private func check(_ f: [String: Any]) throws {
        let url = f["hub_url"] as? String ?? ""
        guard url.hasPrefix("http://") || url.hasPrefix("https://") || url.hasPrefix("iroh://") else { throw PreviewRefusal(code: "bad_address") }
        guard (f["hub_device_id"] as? String) == Self.device else { throw PreviewRefusal(code: "refused") }
    }
}
