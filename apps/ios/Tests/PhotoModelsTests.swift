import CoreGraphics
import ImageIO
import XCTest
@testable import Homefellow

/// Keeps every command it's given and answers each with a save's reply (and `voted`, for a like).
private final class PhotosKeepingRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    private let lock = NSLock()
    private var kept: [[String: Any]] = []
    var last: [String: Any] { lock.withLock { kept.last ?? [:] } }

    func run(_ json: Data) async -> Data {
        let command = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        lock.withLock { kept.append(command) }
        return Data(#"{"ok":true,"id":"0123456789abcdef0123456789abcdef","entry":"e1","collection":"0123456789abcdef0123456789abcdef","pick":"0123456789abcdef0123456789abcdef","voted":true,"collections":[]}"#.utf8)
    }
}

/// Shared photo picks' shapes read and written exactly as crates/ffi/src/photos.rs's round-trip test has them, the
/// proof's size limits, and a holiday card kit's files.
final class PhotoModelsTests: XCTestCase {
    private func decode<T: Decodable>(_ json: String, as: T.Type = T.self) throws -> T {
        try CoreJSON.decoder.decode(T.self, from: Data(json.utf8))
    }

    private let page = """
    {"ok": true,
     "collection": {"id": "0123456789abcdef0123456789abcd01", "title": "2026 holiday card picks", "kind": "holiday_card", "year": "2026",
                    "note": "Pick by Dec 1", "external_source": null, "pick_count": 3, "vote_count": 2,
                    "cover": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa01"},
     "picks": [
       {"id": "0123456789abcdef0123456789abcd11", "ref_key": "file:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa01", "source": "file",
        "file": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa01", "caption": "At the lake", "taken_on": "2026-07", "votes": 2,
        "voters": ["5a1e0000000000000000000000000001", "5a1e0000000000000000000000000004"],
        "added_by": "5a1e0000000000000000000000000001", "added_at": "2026-11-20T15:04:05.000Z"},
       {"id": "0123456789abcdef0123456789abcd12", "ref_key": "file:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa02", "source": "file",
        "file": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa02", "caption": null, "taken_on": null, "votes": 0, "voters": [],
        "added_by": "5a1e0000000000000000000000000004", "added_at": "2026-11-22T09:00:00.000Z"},
       {"id": "0123456789abcdef0123456789abcd13", "ref_key": "immich:3f2a-91", "source": "immich", "file": null,
        "caption": "Pumpkin patch", "taken_on": null, "votes": 0, "voters": [], "added_by": null, "added_at": "2026-11-21T09:00:00.000Z"}
     ]}
    """

    func testACollectionAndItsPicks() throws {
        let p: PhotoCollectionPage = try decode(page)
        XCTAssertEqual(p.collection.title, "2026 holiday card picks")
        XCTAssertEqual(p.collection.kindValue, .holidayCard)
        XCTAssertTrue(p.collection.isHolidayCard)
        XCTAssertEqual(p.collection.pickCount, 3)
        XCTAssertEqual(p.collection.voteCount, 2)
        XCTAssertEqual(p.collection.cover, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa01")
        XCTAssertNil(p.collection.externalSource)
        XCTAssertEqual(p.picks[0].votes, 2)
        XCTAssertEqual(p.picks[0].takenOn, "2026-07")
        XCTAssertTrue(p.picks[0].liked(by: "5a1e0000000000000000000000000004"))
        XCTAssertFalse(p.picks[0].liked(by: nil))
        XCTAssertNotNil(p.picks[0].addedMoment)
        XCTAssertTrue(p.picks[2].isElsewhere)
        XCTAssertNil(p.picks[2].file)
        XCTAssertEqual(PhotosWords.count(p.collection), "3 of 60")
        XCTAssertEqual(PhotosWords.line(p.collection), "2026 · 3 photos · 2 likes")
        // Newest: the latest picked first; Most liked keeps the core's order.
        XCTAssertEqual(PhotoSort.newest.sorted(p.picks).map(\.id).suffix(2), ["0123456789abcdef0123456789abcd13", "0123456789abcdef0123456789abcd11"])
        XCTAssertEqual(PhotoSort.newest.sorted(p.picks).first?.caption, nil)
        XCTAssertEqual(PhotoSort.mostLiked.sorted(p.picks), p.picks)
    }

    func testTheListAndAKindFromANewerApp() throws {
        let list: [PhotoCollection] = try decode("""
        [{"id": "0123456789abcdef0123456789abcd02", "title": "Kitchen frame", "kind": "frame", "year": null, "note": null,
          "external_source": null, "pick_count": 60, "vote_count": 0, "cover": null},
         {"id": "0123456789abcdef0123456789abcd03", "title": "Scrapbook", "kind": "scrapbook", "year": "2025", "note": null,
          "external_source": "immich:album-7", "pick_count": 1, "vote_count": 1, "cover": null}]
        """)
        XCTAssertTrue(list[0].isFrame)
        XCTAssertTrue(list[0].isFull)
        XCTAssertNil(list[1].kindValue)
        XCTAssertEqual(PhotosWords.kind(of: list[1]), "Collection")
        let groups = PhotosWords.grouped(list)
        XCTAssertEqual(groups.map(\.kind), [.collection, .frame])
        XCTAssertEqual(groups.map { PhotosWords.group($0.kind) }, ["Collections", "Frames"])
    }

    func testAChangeSendsOnlyWhatChanged() throws {
        let before: PhotoCollection = try decode("""
        {"id": "0123456789abcdef0123456789abcd01", "title": "2026 holiday card picks", "kind": "holiday_card", "year": "2026",
         "note": "Pick by Dec 1", "external_source": null, "pick_count": 0, "vote_count": 0, "cover": null}
        """)
        var draft = PhotoCollectionDraft(before)
        XCTAssertTrue(draft.change(from: before).isEmpty)
        draft.note = "  "
        draft.title = " 2026 holiday cards "
        draft.kind = .frame
        let change = draft.change(from: before)
        let object = try JSONSerialization.jsonObject(with: CoreJSON.encoder.encode(change)) as? [String: Any] ?? [:]
        XCTAssertEqual(Set(object.keys), ["title", "kind", "note"])
        XCTAssertEqual(object["title"] as? String, "2026 holiday cards")
        XCTAssertEqual(object["kind"] as? String, "frame")
        XCTAssertTrue(object["note"] is NSNull)

        var fresh = PhotoCollectionDraft(kind: .holidayCard, year: "2026")
        fresh.title = "  "
        XCTAssertFalse(fresh.hasTitle)
        fresh.title = "Cards"
        let made = try JSONSerialization.jsonObject(with: CoreJSON.encoder.encode(fresh.newCollection)) as? [String: Any] ?? [:]
        XCTAssertEqual(Set(made.keys), ["title", "kind", "year"])
        XCTAssertEqual(made["kind"] as? String, "holiday_card")
    }

    func testTheCommandsCarryOnlyTheirOwnFields() async throws {
        let runner = PhotosKeepingRunner()
        let core = Core(runner: runner)

        _ = try await core.photoCollections(PhotoCollectionsFilter(kind: .frame, year: " "))
        var sent = runner.last
        XCTAssertEqual(Set(sent.keys), ["do", "kind"], "a read carries no id, and a blank year isn't sent")
        XCTAssertEqual(sent["kind"] as? String, "frame")

        let proof = URL(fileURLWithPath: "/tmp/photo-proof.jpg")
        let done = try await core.addPhotoPick("0123456789abcdef0123456789abcd01", NewPhotoPick(path: proof, caption: " At the lake ", takenOn: "2026-07-04"))
        sent = runner.last
        XCTAssertEqual(done.id, "0123456789abcdef0123456789abcdef")
        XCTAssertEqual(Set(sent.keys), ["do", "id", "collection", "path", "caption", "taken_on"])
        XCTAssertEqual(sent["path"] as? String, "/tmp/photo-proof.jpg")
        XCTAssertEqual(sent["caption"] as? String, "At the lake")

        _ = try await core.addPhotoPick("0123456789abcdef0123456789abcd01", NewPhotoPick(refKey: "immich:3f2a-91"))
        XCTAssertEqual(Set(runner.last.keys), ["do", "id", "collection", "ref_key"])

        let voted = try await core.togglePhotoVote("0123456789abcdef0123456789abcd11")
        sent = runner.last
        XCTAssertTrue(voted.voted)
        XCTAssertEqual(Set(sent.keys), ["do", "id", "pick"], "left out, a like flips")
        _ = try await core.togglePhotoVote("0123456789abcdef0123456789abcd11", on: false)
        XCTAssertEqual(runner.last["on"] as? Bool, false)

        _ = try await core.addPhotoCollection(NewPhotoCollection(title: "Kitchen frame", kind: .frame))
        sent = runner.last
        let new = sent["collection"] as? [String: Any] ?? [:]
        XCTAssertEqual(Set(new.keys), ["title", "kind"])
        XCTAssertNotNil(sent["id"] as? String, "a save carries its command id")

        _ = try await core.removePhotoPick("0123456789abcdef0123456789abcd11")
        XCTAssertEqual(runner.last["do"] as? String, "remove_photo_pick")
    }

    // MARK: Proofs

    /// A photo of noise, which JPEG can't make small: `width` by `height`.
    private func noise(width: Int, height: Int) throws -> CGImage {
        let space = try XCTUnwrap(CGColorSpace(name: CGColorSpace.sRGB))
        let cx = try XCTUnwrap(CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                                         bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue))
        let data = try XCTUnwrap(cx.data).bindMemory(to: UInt8.self, capacity: cx.bytesPerRow * height)
        var state: UInt32 = 2_463_534_242
        for i in 0..<(cx.bytesPerRow * height) {
            state ^= state << 13
            state ^= state >> 17
            state ^= state << 5
            data[i] = UInt8(truncatingIfNeeded: state)
        }
        return try XCTUnwrap(cx.makeImage())
    }

    func testAProofIsNeverLargerThanTheCoreKeeps() throws {
        let big = try noise(width: 3200, height: 2400)
        let proof = try PhotosProof.make(image: big)
        defer { try? FileManager.default.removeItem(at: proof.url) }
        XCTAssertLessThanOrEqual(max(proof.width, proof.height), PhotosProof.maxLongSide)
        XCTAssertLessThanOrEqual(proof.bytes, PhotosProof.maxBytes)
        XCTAssertLessThan(proof.bytes, PhotoLimits.maxProofBytes)
        let written = try Data(contentsOf: proof.url)
        XCTAssertEqual(written.count, proof.bytes)
        XCTAssertEqual(Array(written.prefix(2)), [0xFF, 0xD8], "a JPEG")
        // The proof keeps the photo's shape.
        XCTAssertEqual(Double(proof.width) / Double(proof.height), 3200.0 / 2400.0, accuracy: 0.01)

        // From a file, as a Mac's open panel or a drop hands it over, and with no metadata kept.
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("noise-\(UUID().uuidString).jpg")
        try XCTUnwrap(PhotosProof.jpeg(big, quality: 0.95)).write(to: file)
        defer { try? FileManager.default.removeItem(at: file) }
        let fromFile = try PhotosProof.make(contentsOf: file)
        defer { try? FileManager.default.removeItem(at: fromFile.url) }
        XCTAssertLessThanOrEqual(max(fromFile.width, fromFile.height), PhotosProof.maxLongSide)
        XCTAssertLessThanOrEqual(fromFile.bytes, PhotosProof.maxBytes)
        let source = try XCTUnwrap(CGImageSourceCreateWithURL(fromFile.url as CFURL, nil))
        let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] ?? [:]
        XCTAssertNil(properties[kCGImagePropertyGPSDictionary])
    }

    func testASmallPhotoStaysItsSize() throws {
        let small = try noise(width: 300, height: 200)
        let proof = try PhotosProof.make(image: small)
        defer { try? FileManager.default.removeItem(at: proof.url) }
        XCTAssertEqual(proof.width, 300)
        XCTAssertEqual(proof.height, 200)
        XCTAssertThrowsError(try PhotosProof.make(data: Data("not a photo".utf8)))
        XCTAssertEqual(PhotosProof.smaller(2048), 1638)
        XCTAssertNil(PhotosProof.smaller(700))
    }

    func testWhenAPhotoWasTaken() {
        XCTAssertEqual(PhotosProof.day(fromExif: "2026:07:04 15:22:01"), "2026-07-04")
        XCTAssertNil(PhotosProof.day(fromExif: "0000:00:00 00:00:00"))
        XCTAssertNil(PhotosProof.day(fromExif: "2026:02:30 10:00:00"))
        XCTAssertEqual(PhotosWords.taken("2026-07-04"), "Taken July 4, 2026")
        XCTAssertEqual(PhotosWords.taken("2026-07"), "Taken July 2026")
        XCTAssertEqual(PhotosWords.taken("2026"), "Taken 2026")
    }

    // MARK: A holiday card kit

    func testAKitsFilesAndTheirNames() throws {
        let p: PhotoCollectionPage = try decode(page)
        XCTAssertEqual(PhotosWords.photoFileName(index: 0, caption: "At the lake"), "01-at-the-lake.jpg")
        XCTAssertEqual(PhotosWords.photoFileName(index: 11, caption: nil), "12-photo.jpg")
        XCTAssertEqual(PhotosWords.photoFileName(index: 1, caption: "Nora's café, July!"), "02-nora-s-cafe-july.jpg")
        XCTAssertEqual(PhotosWords.recipientsFileName(.shutterfly, year: "2026"), "recipients-shutterfly-2026.csv")
        XCTAssertEqual(PhotosWords.recipientsFileName(.generic, year: "2026"), "recipients-generic-2026.csv")
        XCTAssertEqual(PhotosWords.kitFolderName(year: "2026"), "card-kit-2026")
        XCTAssertLessThanOrEqual(PhotosWords.slug(String(repeating: "lake ", count: 30)).count, 40)

        // The most liked with a proof, up to six; with no likes, the first with a proof.
        XCTAssertEqual(HolidayCardKit.defaultWinners(p.picks), ["0123456789abcdef0123456789abcd11"])
        XCTAssertEqual(HolidayCardKit.defaultWinners(Array(p.picks.dropFirst())), ["0123456789abcdef0123456789abcd12"])

        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("kit-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let one = folder.appendingPathComponent("one.jpg"), two = folder.appendingPathComponent("two.jpg")
        try Data([0xFF, 0xD8, 1]).write(to: one)
        try Data([0xFF, 0xD8, 2]).write(to: two)
        let csv = CsvExported(csv: "Name,Address Line 1\r\nThe Miller Family,12 Oak St\r\n", format: .shutterfly, rows: 1, leftOut: 0, missingAddress: 0)
        let kit = HolidayCardKit.plan(year: "2026", winners: [(pick: p.picks[0], file: one), (pick: p.picks[1], file: two)], recipients: csv,
                                      greeting: "  Warm wishes from the Riveras  ")
        XCTAssertEqual(kit.items.map(\.name), ["01-at-the-lake.jpg", "02-photo.jpg", "recipients-shutterfly-2026.csv", "card-notes.txt"])
        XCTAssertEqual(kit.photoCount, 2)
        XCTAssertEqual(kit.households, 1)
        XCTAssertEqual(PhotosWords.kitSaved(photos: kit.photoCount, households: kit.households), "Saved 2 photos and 1 household")

        let out = folder.appendingPathComponent("out", isDirectory: true)
        try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
        let written = try kit.write(into: out)
        XCTAssertEqual(written.lastPathComponent, "card-kit-2026")
        let names = try FileManager.default.contentsOfDirectory(atPath: written.path).sorted()
        XCTAssertEqual(names, ["01-at-the-lake.jpg", "02-photo.jpg", "card-notes.txt", "recipients-shutterfly-2026.csv"])
        XCTAssertEqual(try Data(contentsOf: written.appendingPathComponent("02-photo.jpg")), Data([0xFF, 0xD8, 2]))
        XCTAssertEqual(try String(contentsOf: written.appendingPathComponent("card-notes.txt"), encoding: .utf8), "Warm wishes from the Riveras\n")
        // A second kit the same year goes beside the first.
        XCTAssertEqual(try kit.write(into: out).lastPathComponent, "card-kit-2026 2")

        // No card list and no greeting: only the photos.
        let bare = HolidayCardKit.plan(year: "2026", winners: [(pick: p.picks[1], file: two)], recipients: nil, greeting: " ")
        XCTAssertEqual(bare.items.map(\.name), ["01-photo.jpg"])
        XCTAssertNil(bare.households)
    }

    func testTheWords() {
        XCTAssertEqual(PhotosWords.kind(.holidayCard), "Holiday cards")
        XCTAssertEqual(PhotosWords.kind(.collection), "Collection")
        XCTAssertEqual(PhotosWords.kind(.frame), "Frame")
        XCTAssertEqual(PhotosWords.likedBy([]), "No likes yet")
        XCTAssertEqual(PhotosWords.likedBy(["Sam"]), "Sam likes this")
        XCTAssertEqual(PhotosWords.likedBy(["Sam", "Jo", "Nora"]), "Sam, Jo and Nora like this")
        XCTAssertEqual(PhotosWords.photos(1), "1 photo")
        XCTAssertEqual(PhotosWords.added(PhotoPicksAdded(added: 3)), "Added 3 photos.")
        XCTAssertEqual(PhotosWords.added(PhotoPicksAdded(already: 1)), "That photo is here already")
        let full = CoreRefusal(code: .tooMany, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(PhotosWords.added(PhotoPicksAdded(added: 2, refusal: full)),
                       "Added 2 photos. This collection has 60 photos. Take one out to add another.")
        XCTAssertEqual(PhotosWords.pickFailed(CoreRefusal(code: .childsDevice, message: "", mailboxSaid: nil, looksLike: nil)),
                       "A grown-up can do that on their phone.")
        XCTAssertEqual(PhotosWords.saveFailed(CoreRefusal(code: .outOfRange, message: "", mailboxSaid: nil, looksLike: nil)),
                       "Choose a year between 1900 and 2999.")
        XCTAssertEqual(PhotosWords.sort(.mostLiked), "Most liked")
        XCTAssertEqual(PhotosWords.sort(.newest), "Newest")
        let rose = try? CoreJSON.decoder.decode(Contact.self, from: Data("""
        {"id": "0123456789abcdef0123456789abcdef", "label": "Grandma Rose", "tags": [], "missing_address": ["postal_code"], "card_years": []}
        """.utf8))
        XCTAssertEqual(PhotosWords.cardList(rose.map { [$0] } ?? [], year: "2026"), "1 on the 2026 card list · 1 missing an address")
        XCTAssertEqual(PhotosWords.cardList([], year: "2026"), "Nobody on the 2026 card list yet")
        // No exclamation marks anywhere.
        for word in [PhotosWords.full, PhotosWords.atHome, PhotosWords.catchingUp, PhotosWords.kitFailed, PhotosWords.couldntLoad] {
            XCTAssertFalse(word.contains("!"))
        }
    }
}
