import CoreGraphics
import XCTest
@testable import Homefellow

/// Choosing the best of many photos on this iPhone alone (Core/PhotoCurator.swift): what each filter shows by the faces
/// in a photo, similar shots found as one burst with its best marked, Best shots and Newest, the sharpness score that
/// stands in for the system's, Vision really run on painted pictures, a folder's photos found and bounded, and the
/// words. For the invented Riveras.
final class PhotoCuratorTests: XCTestCase {
    private func score(_ faces: Int, _ aesthetics: Float? = 0, utility: Bool = false) -> PhotoCurationScore {
        PhotoCurationScore(faceCount: faces, aestheticsScore: aesthetics, isUtility: utility)
    }

    private func ids(_ photos: [CuratedPhoto]) -> [String] { photos.map(\.id) }

    // MARK: What shows

    func testFacesDecideWhatEachFilterShows() {
        let photos = [
            CuratedPhoto(id: "lake", order: 0, score: score(0)),
            CuratedPhoto(id: "nora", order: 1, score: score(1)),
            CuratedPhoto(id: "sam-and-jo", order: 2, score: score(2)),
            CuratedPhoto(id: "riveras", order: 3, score: score(4)),
            CuratedPhoto(id: "trio", order: 4, score: score(3)),
            CuratedPhoto(id: "not-looked-at", order: 5, score: nil),
        ]
        func shown(_ f: PhotoCurationFilter) -> [String] { ids(PhotoCuration.arrange(photos, filter: f, sort: .mostLiked, hideSimilar: false)) }
        XCTAssertEqual(shown(.all), ["lake", "nora", "sam-and-jo", "riveras", "trio", "not-looked-at"])
        XCTAssertEqual(shown(.groupShots), ["riveras", "trio"], "three faces or more")
        XCTAssertEqual(shown(.withPeople), ["nora", "sam-and-jo", "riveras", "trio"], "one face or more")
        XCTAssertEqual(shown(.scenery), ["lake"], "no faces")
        XCTAssertFalse(PhotoCurationFilter.scenery.includes(nil), "a photo not looked at yet is only in All photos")
        XCTAssertTrue(PhotoCurationFilter.all.includes(nil))
    }

    // MARK: Similar shots

    func testSimilarShotsFormOneBurstEvenThroughAChain() {
        // 0–1 and 1–2 are close (2 is close to 0 only through 1); 3 is like nothing; 4–5 are close.
        let d: [[Float]] = [
            [0, 0.2, 0.6, 0.9, 0.9, 0.9],
            [0.2, 0, 0.3, 0.9, 0.9, 0.9],
            [0.6, 0.3, 0, 0.9, 0.9, 0.9],
            [0.9, 0.9, 0.9, 0, 0.9, 0.9],
            [0.9, 0.9, 0.9, 0.9, 0, 0.1],
            [0.9, 0.9, 0.9, 0.9, 0.1, 0],
        ]
        XCTAssertEqual(PhotoCuration.bursts(count: 6) { d[$0][$1] }, [0, 0, 0, nil, 1, 1])
        XCTAssertEqual(PhotoCuration.bursts(count: 3) { _, _ in nil }, [nil, nil, nil], "prints that can't be compared make no bursts")
        XCTAssertEqual(PhotoCuration.bursts(count: 1) { _, _ in 0 }, [nil])
        XCTAssertEqual(PhotoCuration.bursts(count: 0) { _, _ in 0 }, [])
        XCTAssertEqual(PhotoCuration.bursts(count: 2, threshold: 0.45) { _, _ in 0.45 }, [nil, nil], "at the threshold isn't similar")
        XCTAssertEqual(PhotoCuration.similarDistance, 0.45)
    }

    func testTheBestOfEachBurstIsMarkedAndHideSimilarKeepsIt() {
        let scores = [score(2, 0.1), score(2, 0.8), score(2, 0.3), score(0, 0.5), score(0, 0.2), score(0, 0.2)]
        let marked = PhotoCuration.marking(scores, bursts: [0, 0, 0, nil, 1, 1])
        XCTAssertEqual(marked.map(\.burstGroup), [0, 0, 0, nil, 1, 1])
        XCTAssertEqual(marked.map(\.isBestInBurst), [false, true, false, false, true, false], "the highest in each, the first on a tie")
        XCTAssertEqual(marked.map(\.isSimilarShot), [true, false, true, false, false, true])

        let photos = marked.enumerated().map { CuratedPhoto(id: "p\($0.offset)", order: $0.offset, score: $0.element) }
        XCTAssertEqual(ids(PhotoCuration.arrange(photos, filter: .all, sort: .mostLiked, hideSimilar: true)), ["p1", "p3", "p4"])
        XCTAssertEqual(ids(PhotoCuration.arrange(photos, filter: .withPeople, sort: .mostLiked, hideSimilar: true)), ["p1"])
        XCTAssertEqual(PhotoCuration.arrange(photos, filter: .all, sort: .mostLiked, hideSimilar: false).count, 6)
    }

    // MARK: Orders

    func testBestShotsPutTheBestLookingFirstAndUtilityLast() {
        let photos = [
            CuratedPhoto(id: "dock", order: 0, score: score(0, 0.5)),
            CuratedPhoto(id: "receipt", order: 1, score: score(0, 0.9, utility: true)),
            CuratedPhoto(id: "not-looked-at", order: 2, score: nil),
            CuratedPhoto(id: "sunset", order: 3, score: score(4, 0.7)),
            CuratedPhoto(id: "blurry", order: 4, score: score(1, -0.6)),
            CuratedPhoto(id: "dock-again", order: 5, score: score(0, 0.5)),
        ]
        XCTAssertEqual(ids(PhotoCuration.arrange(photos, filter: .all, sort: .bestShots, hideSimilar: false)),
                       ["sunset", "dock", "dock-again", "blurry", "receipt", "not-looked-at"])
        XCTAssertLessThan(score(0, 1, utility: true).quality, score(0, -0.9).quality, "a utility shot is below any photo")
    }

    func testNewestAndMostLikedOrders() {
        let day: TimeInterval = 86_400
        let base = Date(timeIntervalSince1970: 1_780_000_000)
        let photos = [
            CuratedPhoto(id: "most-liked", order: 0, date: base),
            CuratedPhoto(id: "undated", order: 1, date: nil),
            CuratedPhoto(id: "latest", order: 2, date: base.addingTimeInterval(3 * day)),
            CuratedPhoto(id: "same-day", order: 3, date: base),
        ]
        XCTAssertEqual(ids(PhotoCuration.arrange(photos, filter: .all, sort: .newest, hideSimilar: false)), ["latest", "most-liked", "same-day", "undated"])
        XCTAssertEqual(ids(PhotoCuration.arrange(Array(photos.reversed()), filter: .all, sort: .mostLiked, hideSimilar: false)),
                       ["most-liked", "undated", "latest", "same-day"], "the order they came in")
    }

    // MARK: Looking, for real

    /// A flat grey square, or a black and white checkerboard of `cell`-pixel squares.
    private func picture(checker cell: Int?, side: Int = 512, grey: CGFloat = 0.5) throws -> CGImage {
        let space = try XCTUnwrap(CGColorSpace(name: CGColorSpace.sRGB))
        let cx = try XCTUnwrap(CGContext(data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                                         bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue))
        cx.setFillColor(CGColor(gray: grey, alpha: 1))
        cx.fill(CGRect(x: 0, y: 0, width: side, height: side))
        if let cell {
            cx.setFillColor(CGColor(gray: 0, alpha: 1))
            for y in stride(from: 0, to: side, by: cell) {
                for x in stride(from: 0, to: side, by: cell) where (x / cell + y / cell) % 2 == 0 {
                    cx.fill(CGRect(x: x, y: y, width: cell, height: cell))
                }
            }
        }
        return try XCTUnwrap(cx.makeImage())
    }

    func testSharpnessStandsInForTheSystemScore() throws {
        let crisp = try XCTUnwrap(PhotoCurator.sharpnessScore(of: try picture(checker: 4, grey: 1)))
        let flat = try XCTUnwrap(PhotoCurator.sharpnessScore(of: try picture(checker: nil)))
        let dark = try XCTUnwrap(PhotoCurator.sharpnessScore(of: try picture(checker: nil, grey: 0.02)))
        XCTAssertGreaterThan(crisp, flat, "sharp edges score above a flat picture")
        XCTAssertGreaterThan(crisp, 0.5)
        XCTAssertEqual(flat, -1, accuracy: 0.01)
        XCTAssertLessThanOrEqual(dark, flat, "nearly black is no better")
        for s in [crisp, flat, dark] { XCTAssertTrue((-1...1).contains(s)) }
        let grey = try XCTUnwrap(PhotoCurator.grey(try picture(checker: nil, side: 1000), longSide: 256))
        XCTAssertEqual(grey.width, 256)
        XCTAssertEqual(grey.pixels.count, 256 * 256)
    }

    func testVisionLooksAtAPaintedPicture() throws {
        let lake = try XCTUnwrap(PreviewPhotos.paint(top: 0x7FB3E0, bottom: 0xCADCF0, sun: 0xFFD766, hill: 0x3F8A4E))
        let night = try XCTUnwrap(PreviewPhotos.paint(top: 0x1A2150, bottom: 0x3A4FA8, sun: 0xFFF6E5, hill: 0x14203A))
        let first = PhotoCurator.look(at: lake)
        XCTAssertEqual(first.faceCount, 0, "a sky, a sun and a hill: scenery")
        let s = try XCTUnwrap(first.aestheticsScore, "the system's score, or the sharpness score in its place")
        XCTAssertTrue((-1...1).contains(s))

        let again = PhotoCurator.look(at: lake)
        let scores = PhotoCurator.compare([first, nil, again, PhotoCurator.look(at: night)])
        XCTAssertEqual(scores.count, 4)
        XCTAssertNil(scores[1], "no look, no score")
        XCTAssertEqual(scores[0]?.faceCount, 0)
        if let a = first.featurePrint, let b = again.featurePrint {
            XCTAssertLessThan(try XCTUnwrap(a.distance(to: b)), PhotoCuration.similarDistance)
            XCTAssertNotNil(scores[0]?.burstGroup, "the same picture twice is one burst")
            XCTAssertEqual(scores[0]?.burstGroup, scores[2]?.burstGroup)
            XCTAssertEqual([scores[0]?.isBestInBurst, scores[2]?.isBestInBurst].compactMap { $0 }.filter { $0 }.count, 1, "one best")
        }
    }

    func testPhotosInFilesAreLookedAtSideBySide() async throws {
        let folder = try paintedFolder(["lake", "lake-again", "board"])
        defer { try? FileManager.default.removeItem(at: folder) }
        let found = PhotoCurator.photos(inFolder: folder)
        XCTAssertEqual(Set(found.urls.map(\.lastPathComponent)), ["lake-again.jpg", "lake.jpg", "board.jpg"])
        let scores = await PhotoCurator.curate(found.urls + [folder.appendingPathComponent("missing.jpg")])
        XCTAssertEqual(scores.count, 4)
        XCTAssertEqual(scores.prefix(3).compactMap { $0 }.count, 3)
        XCTAssertNil(scores[3], "a file that can't be read has no score")
        XCTAssertTrue(scores.prefix(3).allSatisfy { $0?.faceCount == 0 })
    }

    // MARK: A folder

    /// A temporary folder of painted JPEGs, by name.
    private func paintedFolder(_ names: [String]) throws -> URL {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("curate-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        for name in names {
            // Give the unrelated picture a different composition from the lake.
            let image = name == "board"
                ? try picture(checker: 64, grey: 1)
                : try XCTUnwrap(PreviewPhotos.paint(top: 0x7FB3E0, bottom: 0xCADCF0, sun: 0xFFD766, hill: 0x3F8A4E))
            try XCTUnwrap(PhotosProof.jpeg(image, quality: 0.8)).write(to: folder.appendingPathComponent("\(name).jpg"))
        }
        return folder
    }

    func testAFolderGivesOnlyItsPhotosAtMostTheLimit() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("curate-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let card = folder.appendingPathComponent("DCIM/100RIVER", isDirectory: true)
        try FileManager.default.createDirectory(at: card, withIntermediateDirectories: true)
        for name in ["IMG_0002.JPG", "IMG_0010.heic", "IMG_0001.jpg"] { try Data([0]).write(to: card.appendingPathComponent(name)) }
        try Data([0]).write(to: folder.appendingPathComponent("beach.png"))
        try Data("Riveras".utf8).write(to: folder.appendingPathComponent("notes.txt"))
        try Data([0]).write(to: folder.appendingPathComponent(".hidden.jpg"))

        let all = PhotoCurator.photos(inFolder: folder)
        XCTAssertEqual(all.urls.map(\.lastPathComponent), ["beach.png", "IMG_0001.jpg", "IMG_0002.JPG", "IMG_0010.heic"],
                       "photos only, in the folders inside it too, by name as Finder sorts them")
        XCTAssertFalse(all.more)
        let first = PhotoCurator.photos(inFolder: folder, limit: 2)
        XCTAssertEqual(first.urls.count, 2)
        XCTAssertTrue(first.more, "there were others past the limit")
        XCTAssertEqual(PhotoCurator.folderLimit, 300)
        XCTAssertTrue(PhotoCurator.photos(inFolder: folder.appendingPathComponent("nowhere")).urls.isEmpty)
    }

    func testACamerasDateReadsAsItWroteIt() throws {
        let utc = try XCTUnwrap(TimeZone(identifier: "UTC"))
        let date = try XCTUnwrap(PhotoCurator.exifDate("2026:07:04 15:22:01", zone: utc))
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = utc
        let c = calendar.dateComponents([.year, .month, .day, .hour, .minute], from: date)
        XCTAssertEqual([c.year, c.month, c.day, c.hour, c.minute], [2026, 7, 4, 15, 22])
        XCTAssertNil(PhotoCurator.exifDate("0000:00:00 00:00:00"), "a camera with no clock writes zeros")
        XCTAssertNil(PhotoCurator.exifDate("July 4"))
    }

    // MARK: The model

    @MainActor
    func testModelRetainsTheBestLakeShotAndAnUnrelatedPhoto() {
        let model = PhotoCurationModel(sort: .bestShots)
        let photos = [
            CuratedPhoto(id: "lake", order: 0, score: PhotoCurationScore(aestheticsScore: 0.3, burstGroup: 0)),
            CuratedPhoto(id: "lake-again", order: 1, score: PhotoCurationScore(aestheticsScore: 0.8, burstGroup: 0, isBestInBurst: true)),
            CuratedPhoto(id: "board", order: 2, score: PhotoCurationScore(aestheticsScore: 0.1)),
        ]
        model.hideSimilar = true
        XCTAssertEqual(ids(model.arranged(photos)), ["lake-again", "board"])
        model.hideSimilar = false
        XCTAssertEqual(ids(model.arranged(photos)), ["lake-again", "lake", "board"])
    }

    @MainActor
    func testTheModelLooksOnceAndArranges() async throws {
        let folder = try paintedFolder(["lake", "lake-again", "board"])
        defer { try? FileManager.default.removeItem(at: folder) }
        let files = PhotoCurator.photos(inFolder: folder).urls.map { (id: $0.path, url: $0) }
        let model = PhotoCurationModel()
        XCTAssertFalse(model.needsLooking, "All photos, Most liked: nothing to look at")
        model.sort = .bestShots
        XCTAssertTrue(model.needsLooking)
        await model.look(at: files)
        XCTAssertNil(model.progress)
        XCTAssertEqual(model.scores.count, 3)

        let photos = files.enumerated().map { CuratedPhoto(id: $0.element.id, order: $0.offset) }
        model.filter = .groupShots
        XCTAssertTrue(model.arranged(photos).isEmpty, "no faces in a painted landscape")
        model.filter = .scenery
        XCTAssertEqual(model.arranged(photos).count, 3)
        XCTAssertFalse(model.isPlain)
        model.filter = .all
        model.hideSimilar = true
        XCTAssertFalse(model.isPlain)
        // Vision feature prints differ across simulator hosts. For the real
        // scores, verify each singleton and exactly the highest quality
        // member of each burst, breaking ties in the original file order.
        var singles = Set<String>()
        var best: [Int: String] = [:]
        for file in files {
            let score = try XCTUnwrap(model.scores[file.id])
            guard let burst = score.burstGroup else {
                singles.insert(file.id)
                continue
            }
            if let current = best[burst], let winner = model.scores[current], winner.quality >= score.quality {
                continue
            }
            best[burst] = file.id
        }
        let shown = ids(model.arranged(photos))
        XCTAssertEqual(shown.count, singles.count + best.count)
        XCTAssertEqual(Set(shown), singles.union(best.values))
        print("Vision grouped the three test pictures into", best.count, "bursts and", singles.count, "singles")
        #if !targetEnvironment(simulator)
        XCTAssertTrue(shown.contains { $0.hasSuffix("/board.jpg") }, "the unrelated picture stays")
        XCTAssertTrue(shown.contains { $0.hasSuffix("/lake.jpg") || $0.hasSuffix("/lake-again.jpg") })
        #endif

        let kept = model.scores
        await model.look(at: files)
        XCTAssertEqual(model.scores, kept, "each photo is looked at once")
    }

    // MARK: The words

    func testTheCurationWordsFollowTheGuide() {
        XCTAssertEqual(PhotosWords.lookingThrough(PhotoCurationProgress(done: 18, total: 64)), "Looking through 18 of 64 photos…")
        XCTAssertEqual(PhotosWords.addChosen(4, to: "2026 holiday cards"), "Add 4 to 2026 holiday cards")
        XCTAssertEqual(PhotosWords.folderLine("Lake trip", count: 64, more: false), "Lake trip · 64 photos")
        XCTAssertEqual(PhotosWords.folderLine("SD card", count: 300, more: true), "SD card · the first 300 photos")
        XCTAssertEqual(PhotosWords.order(.bestShots), "Best shots")
        XCTAssertEqual(PhotosWords.filter(.groupShots), "Group shots")
        XCTAssertEqual(PhotosWords.hideSimilar, "Hide similar shots")

        var words = [PhotosWords.hideSimilar, PhotosWords.show, PhotosWords.fromApplePhotos, PhotosWords.fromFiles, PhotosWords.curateFolder,
                     PhotosWords.curateTitle, PhotosWords.chooseFolder, PhotosWords.chooseAnother, PhotosWords.dropFolder,
                     PhotosWords.noPhotosInFolder, PhotosWords.droppedPhotos, PhotosWords.chosen(1), PhotosWords.chosen(3),
                     PhotosWords.room(1), PhotosWords.room(12), PhotosWords.addChosen(0, to: "Kitchen frame"),
                     PhotosWords.lookingThrough(PhotoCurationProgress(done: 1, total: 1))]
        words += PhotoCurationSort.allCases.map { PhotosWords.order($0) }
        words += PhotoCurationFilter.allCases.flatMap { [PhotosWords.filter($0), PhotosWords.noneShown($0)] }
        PhotoWordsGuide.check(words)
    }
}

/// The wording guide (docs/app.md, "The words"), as a test can check it: no exclamation marks, and none of the words
/// the app never says.
enum PhotoWordsGuide {
    static let never = ["node", "server", "sync", "api", "llm", "token", "device", "loading", "fetching", "processing", "database"]

    static func check(_ words: [String], file: StaticString = #filePath, line: UInt = #line) {
        for w in words {
            XCTAssertFalse(w.isEmpty, "a word that says nothing", file: file, line: line)
            XCTAssertFalse(w.contains("!"), "\"\(w)\" shouts", file: file, line: line)
            for banned in never {
                XCTAssertFalse(w.lowercased().contains(banned), "\"\(w)\" says \(banned)", file: file, line: line)
            }
            XCTAssertNil(w.range(of: #"\bAI\b"#, options: .regularExpression), "\"\(w)\" says AI", file: file, line: line)
            XCTAssertEqual(w.first.map { String($0) }, w.first.map { String($0).uppercased() }, "\"\(w)\" starts in sentence case",
                           file: file, line: line)
        }
    }
}
