import CoreGraphics
import Foundation

// The Riveras' shared photo picks in the preview double (Core/Preview/PreviewRunner.swift): this year's holiday card
// picks (one kept in the photo library at home, with no proof here), the kitchen frame and last summer's lake trip.
// The photos are painted here (a sky, a sun and a hill in the design's pastels) and written to the temporary folder
// once, so a grid shows real thumbnails. Answers every photo picks command the way the core does, closely enough for
// previews and UI tests: collections listed, read, made, changed and removed; photos picked and taken out; likes.

final class PreviewPhotos {
    private struct StoredCollection {
        var id: RowID
        var title: String
        var kind: String
        var year: String?
        var note: String?
        var revision = UUID().uuidString
        var destination = UUID().uuidString
    }

    private struct StoredPick {
        var id: RowID
        var collection: RowID
        var refKey: String
        var file: RowID?
        var caption: String?
        var takenOn: String?
        var voters: Set<RowID>
        var addedBy: RowID?
        var addedAt: String
    }

    private var collections: [StoredCollection]
    private var picks: [StoredPick]
    /// The fixture photos' files, by file id, painted on first use.
    private var files: [RowID: URL] = [:]
    private var painted = false

    static let holidayCards: RowID = "c0110000000000000000000000000001"
    static let kitchenFrame: RowID = "c0110000000000000000000000000002"
    static let lakeTrip: RowID = "c0110000000000000000000000000003"

    private static let sam = "5a1e0000000000000000000000000001", jo = "5a1e0000000000000000000000000002"
    private static let eli = "5a1e0000000000000000000000000003", nora = "5a1e0000000000000000000000000004"

    /// The painted photos: file id, sky top, sky bottom, sun, hill.
    private static let paints: [(RowID, UInt32, UInt32, UInt32, UInt32)] = [
        ("f11e0000000000000000000000000001", 0xCADCF0, 0xF7D9BF, 0xFFD766, 0x5F8F6B),
        ("f11e0000000000000000000000000002", 0xF2D3DA, 0xEBDDC4, 0xFFF1C2, 0x8A6A4A),
        ("f11e0000000000000000000000000003", 0xDED6F0, 0xFFFDF7, 0xFFFFFF, 0x9FB6CF),
        ("f11e0000000000000000000000000004", 0xF7D9BF, 0xE07A2E, 0xFFD766, 0x6B4A2E),
        ("f11e0000000000000000000000000005", 0xD3E3C8, 0xCADCF0, 0xFFF1C2, 0x3F8A4E),
        ("f11e0000000000000000000000000006", 0x7FB3E0, 0xCADCF0, 0xFFD766, 0xE8D3A8),
        ("f11e0000000000000000000000000007", 0x1A2150, 0x3A4FA8, 0xFFF6E5, 0x14203A),
        ("f11e0000000000000000000000000008", 0xEBDDC4, 0xF2D3DA, 0xFFFFFF, 0xC99700),
        ("f11e0000000000000000000000000009", 0xCADCF0, 0xD3E3C8, 0xFFD766, 0x2E7D52),
    ]

    init() {
        let year = Day.today(in: TimeZone(identifier: "America/Chicago")!).year
        let now = String(year), last = String(year - 1)
        collections = [
            StoredCollection(id: PreviewPhotos.holidayCards, title: "\(now) holiday cards", kind: "holiday_card", year: now, note: "Pick by December 1"),
            StoredCollection(id: PreviewPhotos.kitchenFrame, title: "Kitchen frame", kind: "frame", year: nil, note: nil),
            StoredCollection(id: PreviewPhotos.lakeTrip, title: "Summer at the lake", kind: "collection", year: last, note: nil),
        ]
        var n = 0
        func pick(_ collection: RowID, _ file: Int?, _ caption: String?, taken: String? = nil, voters: [RowID] = [], by: RowID, hoursAgo: Double,
                  elsewhere: String? = nil) -> StoredPick {
            n += 1
            let id = String(format: "91c00000000000000000000000%06d", n)
            let fileID = file.map { PreviewPhotos.paints[$0].0 }
            let ref = elsewhere ?? "file:\(fileID ?? "")"
            return StoredPick(id: id, collection: collection, refKey: ref, file: fileID, caption: caption, takenOn: taken, voters: Set(voters), addedBy: by,
                        addedAt: Moment(Date().addingTimeInterval(-hoursAgo * 3600)).description)
        }
        picks = [
            pick(PreviewPhotos.holidayCards, 0, "At the lake", taken: "\(now)-07-04", voters: [PreviewPhotos.sam, PreviewPhotos.jo, PreviewPhotos.nora], by: PreviewPhotos.jo, hoursAgo: 72),
            pick(PreviewPhotos.holidayCards, 2, "First snow", taken: "\(last)-12-18", voters: [PreviewPhotos.sam, PreviewPhotos.eli], by: PreviewPhotos.sam, hoursAgo: 50),
            pick(PreviewPhotos.holidayCards, nil, "Pumpkin patch", taken: "\(now)-10", voters: [PreviewPhotos.jo], by: PreviewPhotos.jo, hoursAgo: 40, elsewhere: "immich:3f2a-91"),
            pick(PreviewPhotos.holidayCards, 3, "Biscuit in the leaves", taken: "\(now)-10-19", voters: [PreviewPhotos.nora], by: PreviewPhotos.nora, hoursAgo: 30),
            pick(PreviewPhotos.holidayCards, 5, "Beach day", taken: "\(now)-08", voters: [PreviewPhotos.sam], by: PreviewPhotos.sam, hoursAgo: 20),
            pick(PreviewPhotos.holidayCards, 1, "Nora's birthday", taken: "\(now)-06-02", by: PreviewPhotos.jo, hoursAgo: 3),
            pick(PreviewPhotos.kitchenFrame, 4, "The garden in May", by: PreviewPhotos.sam, hoursAgo: 400),
            pick(PreviewPhotos.kitchenFrame, 6, "Night at the cabin", by: PreviewPhotos.jo, hoursAgo: 380),
            pick(PreviewPhotos.kitchenFrame, 7, nil, by: PreviewPhotos.sam, hoursAgo: 360),
            pick(PreviewPhotos.lakeTrip, 8, "The dock", taken: "\(last)-07", voters: [PreviewPhotos.eli], by: PreviewPhotos.sam, hoursAgo: 3000),
            pick(PreviewPhotos.lakeTrip, 0, "Swimming", taken: "\(last)-07", by: PreviewPhotos.jo, hoursAgo: 2990),
        ]
    }

    /// Answers a photo picks command (and `file_path` for the painted photos), or nil for any other.
    func answer(_ name: String, _ f: [String: Any], _ riveras: PreviewRiveras) throws -> [String: Any]? {
        switch name {
        case "photo_collections":
            let kind = f["kind"] as? String, year = f["year"] as? String
            let kept: [StoredCollection] = collections.filter { c in
                (kind == nil || c.kind == kind) && (year == nil || c.year == year)
            }
            let list: [PhotoCollection] = kept.sorted(by: Self.listed).map { summary($0) }
            return ["collections": try riveras.encode(list)]
        case "photo_collection":
            guard let c = collections.first(where: { $0.id == f["collection"] as? String }) else { throw PreviewRefusal(code: "not_there") }
            return try riveras.encode(PhotoCollectionPage(collection: summary(c), picks: livePicks(c.id))) as? [String: Any] ?? [:]
        case "add_photo_collection":
            let new = f["collection"] as? [String: Any] ?? [:]
            guard let title = Self.given(new["title"]) else { throw PreviewRefusal(code: "blank") }
            let id = Self.newID()
            collections.append(StoredCollection(id: id, title: title, kind: Self.given(new["kind"]) ?? "collection", year: Self.given(new["year"]),
                                          note: Self.given(new["note"])))
            var reply = riveras.done(id)
            reply["collection"] = id
            return reply
        case "change_photo_collection":
            let id = f["collection"] as? String ?? ""
            guard let i = collections.firstIndex(where: { $0.id == id }) else { throw PreviewRefusal(code: "not_there") }
            let changes = f["change"] as? [String: Any] ?? [:]
            if let review = changes["review"] as? [String: Any],
               review["id"] as? String != id || review["revision"] as? String != collections[i].revision {
                throw PreviewRefusal(code: "record_changed")
            }
            collections[i].revision = UUID().uuidString
            if !Set(changes.keys).isDisjoint(with: ["year", "title", "kind", "external_source"]) {
                collections[i].destination = UUID().uuidString
            }
            for (key, value) in changes {
                let v = Self.given(value)
                switch key {
                case "title": if let v { collections[i].title = v }
                case "kind": if let v { collections[i].kind = v }
                case "year": collections[i].year = v
                case "note": collections[i].note = v
                default: break
                }
            }
            return riveras.done(id)
        case "remove_photo_collection":
            let id = f["collection"] as? String ?? ""
            if let seen = f["revision"] as? String,
               seen != collections.first(where: { $0.id == id })?.revision { throw PreviewRefusal(code: "record_changed") }
            collections.removeAll { $0.id == id }
            return riveras.done(id)
        case "add_photo_pick":
            let collection = f["collection"] as? String ?? ""
            guard let album = collections.firstIndex(where: { $0.id == collection }) else { throw PreviewRefusal(code: "not_there") }
            if let seen = f["destination"] as? String, seen != collections[album].destination {
                throw PreviewRefusal(code: "record_changed")
            }
            var fileID = Self.given(f["file"])
            if let path = Self.given(f["path"]) {
                let id = Self.newID()
                let kept = FileManager.default.temporaryDirectory.appendingPathComponent("preview-photo-\(id).jpg")
                try? FileManager.default.copyItem(at: URL(fileURLWithPath: path), to: kept)
                files[id] = kept
                fileID = id
            }
            guard let ref = Self.given(f["ref_key"]) ?? fileID.map({ "file:\($0)" }) else { throw PreviewRefusal(code: "blank") }
            if let already = picks.first(where: { $0.collection == collection && $0.refKey == ref }) {
                return ["id": already.id, "entry": NSNull(), "pick": already.id]
            }
            guard livePicks(collection).count < PhotoLimits.maxPicks else { throw PreviewRefusal(code: "too_many") }
            let id = Self.newID()
            collections[album].revision = UUID().uuidString
            picks.append(StoredPick(id: id, collection: collection, refKey: ref, file: fileID, caption: Self.given(f["caption"]), takenOn: Self.given(f["taken_on"]),
                              voters: [], addedBy: riveras.sam, addedAt: Moment(.now).description))
            var reply = riveras.done(id)
            reply["pick"] = id
            return reply
        case "remove_photo_pick":
            let id = f["pick"] as? String ?? ""
            if let c = picks.first(where: { $0.id == id })?.collection,
               let i = collections.firstIndex(where: { $0.id == c }) { collections[i].revision = UUID().uuidString }
            picks.removeAll { $0.id == id }
            return riveras.done(id)
        case "toggle_photo_vote":
            let id = f["pick"] as? String ?? ""
            guard let i = picks.firstIndex(where: { $0.id == id }) else { throw PreviewRefusal(code: "not_there") }
            let on = (f["on"] as? Bool) ?? !picks[i].voters.contains(riveras.sam)
            if on { picks[i].voters.insert(riveras.sam) } else { picks[i].voters.remove(riveras.sam) }
            var reply = riveras.done(id)
            reply["voted"] = on
            return reply
        case "file_path":
            paintOnce()
            guard let id = f["file"] as? String, let url = files[id] else { return nil }
            return ["path": url.path]
        default:
            return nil
        }
    }

    // MARK: As the core gives them

    private func livePicks(_ collection: RowID) -> [PhotoPick] {
        let these: [StoredPick] = picks.filter { $0.collection == collection }
        let shown: [PhotoPick] = these.map { p in
            let source = String(p.refKey.prefix { $0 != ":" })
            return PhotoPick(id: p.id, refKey: p.refKey, source: source, file: p.file, caption: p.caption, takenOn: p.takenOn,
                             votes: p.voters.count, voters: p.voters.sorted(), addedBy: p.addedBy, addedAt: p.addedAt)
        }
        return shown.sorted(by: Self.mostLiked)
    }

    /// The core's list order: the latest year first, then by title.
    private static func listed(_ a: StoredCollection, _ b: StoredCollection) -> Bool {
        let x = a.year ?? "", y = b.year ?? ""
        if x != y { return x > y }
        return a.title.lowercased() < b.title.lowercased()
    }

    /// The core's page order: the most liked first, then the first picked.
    private static func mostLiked(_ a: PhotoPick, _ b: PhotoPick) -> Bool {
        if a.votes != b.votes { return a.votes > b.votes }
        return (a.addedAt ?? "") < (b.addedAt ?? "")
    }

    private func summary(_ c: StoredCollection) -> PhotoCollection {
        let live = livePicks(c.id)
        return PhotoCollection(id: c.id, title: c.title, kind: c.kind, year: c.year, note: c.note, externalSource: nil, pickCount: live.count,
                               voteCount: live.reduce(0) { $0 + $1.votes }, cover: live.first(where: { $0.file != nil })?.file,
                               destination: c.destination, revision: c.revision)
    }

    private static func given(_ v: Any?) -> String? {
        guard let s = (v as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !s.isEmpty else { return nil }
        return s
    }

    private static func newID() -> String { UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased() }

    // MARK: Painting the photos

    private func paintOnce() {
        guard !painted else { return }
        painted = true
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("preview-photos", isDirectory: true)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        for (id, top, bottom, sun, hill) in Self.paints {
            let url = folder.appendingPathComponent("\(id).jpg")
            if !FileManager.default.fileExists(atPath: url.path) {
                guard let image = Self.paint(top: top, bottom: bottom, sun: sun, hill: hill),
                      let data = PhotosProof.jpeg(image, quality: 0.8) else { continue }
                try? data.write(to: url, options: .atomic)
            }
            files[id] = url
        }
    }

    /// A small landscape: a sky from `top` to `bottom`, a sun and a hill.
    static func paint(top: UInt32, bottom: UInt32, sun: UInt32, hill: UInt32) -> CGImage? {
        let w = 1200, h = 900
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let cx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                                 bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue),
              let sky = CGGradient(colorsSpace: space, colors: [colour(bottom), colour(top)] as CFArray, locations: [0, 1]) else { return nil }
        cx.drawLinearGradient(sky, start: CGPoint(x: 0, y: 0), end: CGPoint(x: 0, y: h), options: [])
        cx.setFillColor(colour(sun))
        cx.fillEllipse(in: CGRect(x: 760, y: 560, width: 200, height: 200))
        cx.setFillColor(colour(hill))
        cx.fillEllipse(in: CGRect(x: -300, y: -520, width: 1800, height: 900))
        return cx.makeImage()
    }

    private static func colour(_ hex: UInt32) -> CGColor {
        CGColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
    }
}
