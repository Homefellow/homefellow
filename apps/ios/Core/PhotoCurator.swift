import CoreGraphics
import Foundation
import ImageIO
import Observation
import Vision

// Choosing the best of many photos on this iPhone, iPad or Mac alone (docs/app.md, "26. Photos"), with no home hub:
// Apple's Vision, built into the system, counts the faces in each photo (none is scenery, three or more a group
// shot), scores how good it looks (the system's aesthetics score, or, where that can't run, how sharp and well exposed
// it is), and finds the similar shots of one moment (a burst) by their feature prints, the best of each marked. All
// of it is worked out here from the photo's own pixels, off the main thread: nothing is downloaded and nothing leaves.
// Shared by the iPhone, iPad and Mac: a collection's smart filter, and a Mac's Curate a folder.

// MARK: What a photo is like

/// What looking at a photo found, beside the photos around it.
struct PhotoCurationScore: Hashable, Sendable {
    /// The faces in it: 0 is scenery, 1 or 2 people, 3 or more a group shot.
    var faceCount: Int
    /// How good it looks, from about −1 to 1: the system's aesthetics score, or the sharpness score in its place. Nil
    /// when neither could be worked out.
    var aestheticsScore: Float?
    /// A screenshot, a receipt, a whiteboard: kept, but not a photo to frame.
    var isUtility: Bool
    /// Its similar shots' group, the same number for every photo of one moment; nil for a photo like no other.
    var burstGroup: Int?
    /// The best of its similar shots, the one Hide similar shots keeps.
    var isBestInBurst: Bool

    init(faceCount: Int = 0, aestheticsScore: Float? = nil, isUtility: Bool = false, burstGroup: Int? = nil, isBestInBurst: Bool = false) {
        self.faceCount = faceCount
        self.aestheticsScore = aestheticsScore
        self.isUtility = isUtility
        self.burstGroup = burstGroup
        self.isBestInBurst = isBestInBurst
    }

    /// Its place among the best shots: how good it looks, a utility shot below any photo.
    var quality: Float { (aestheticsScore ?? -1) - (isUtility ? 2 : 0) }

    /// One of a burst that isn't its best: hidden by Hide similar shots.
    var isSimilarShot: Bool { burstGroup != nil && !isBestInBurst }
}

/// Which photos show, by who's in them.
enum PhotoCurationFilter: String, CaseIterable, Identifiable, Hashable, Sendable {
    case all
    /// Three faces or more.
    case groupShots
    /// One face or more.
    case withPeople
    /// No faces.
    case scenery

    var id: String { rawValue }

    /// Whether a photo shows: every photo for `all`; for the others, only one that has been looked at.
    func includes(_ score: PhotoCurationScore?) -> Bool {
        if self == .all { return true }
        guard let faces = score?.faceCount else { return false }
        switch self {
        case .all: return true
        case .groupShots: return faces >= 3
        case .withPeople: return faces >= 1
        case .scenery: return faces == 0
        }
    }
}

/// The order photos show in.
enum PhotoCurationSort: String, CaseIterable, Identifiable, Hashable, Sendable {
    /// The order they came in (a collection's: the most liked first).
    case mostLiked
    /// The latest first.
    case newest
    /// The best looking first; a utility shot, and one not looked at yet, last.
    case bestShots

    var id: String { rawValue }
}

/// A photo being curated: its id (a pick's, or a file's path), the order it came in, and when it was taken or picked.
struct CuratedPhoto: Identifiable, Hashable, Sendable {
    let id: String
    let order: Int
    let date: Date?
    var score: PhotoCurationScore?

    init(id: String, order: Int, date: Date? = nil, score: PhotoCurationScore? = nil) {
        self.id = id
        self.order = order
        self.date = date
        self.score = score
    }
}

/// How far looking through photos has come: "Looking through 18 of 64 photos…".
struct PhotoCurationProgress: Hashable, Sendable {
    let done: Int
    let total: Int
}

// MARK: Arranging (pure, so it's tested without Vision)

enum PhotoCuration {
    /// Two photos' feature prints closer than this are similar shots of one moment.
    static let similarDistance: Float = 0.45

    /// The photos that show, in order: those `filter` lets through, less the similar shots that aren't their burst's
    /// best when `hideSimilar`, sorted by `sort` (ties in the order they came).
    static func arrange(_ photos: [CuratedPhoto], filter: PhotoCurationFilter, sort: PhotoCurationSort, hideSimilar: Bool) -> [CuratedPhoto] {
        let kept = photos.filter { p in filter.includes(p.score) && !(hideSimilar && (p.score?.isSimilarShot ?? false)) }
        switch sort {
        case .mostLiked:
            return kept.sorted { $0.order < $1.order }
        case .newest:
            return kept.sorted { a, b in
                switch (a.date, b.date) {
                case let (x?, y?) where x != y: return x > y
                case (.some, nil): return true
                case (nil, .some): return false
                default: return a.order < b.order
                }
            }
        case .bestShots:
            return kept.sorted { a, b in
                switch (a.score?.quality, b.score?.quality) {
                case let (x?, y?) where x != y: return x > y
                case (.some, nil): return true
                case (nil, .some): return false
                default: return a.order < b.order
                }
            }
        }
    }

    /// The similar shots among `count` photos: two closer than `threshold` share a group, and so does every photo
    /// close to one of a group's. Groups are numbered from 0 in the order they first appear; a photo like no other
    /// has none. `distance` is nil for two that can't be compared.
    static func bursts(count: Int, threshold: Float = similarDistance, distance: (Int, Int) -> Float?) -> [Int?] {
        guard count > 1 else { return Array(repeating: nil, count: max(0, count)) }
        var parent = Array(0..<count)
        func root(_ i: Int) -> Int {
            var i = i
            while parent[i] != i {
                parent[i] = parent[parent[i]]
                i = parent[i]
            }
            return i
        }
        for i in 0..<count {
            for j in (i + 1)..<count {
                guard let d = distance(i, j), d < threshold else { continue }
                let a = root(i), b = root(j)
                if a != b { parent[max(a, b)] = min(a, b) }
            }
        }
        var size: [Int: Int] = [:]
        for i in 0..<count { size[root(i), default: 0] += 1 }
        var number: [Int: Int] = [:]
        var groups: [Int?] = []
        for i in 0..<count {
            let r = root(i)
            guard size[r, default: 0] > 1 else {
                groups.append(nil)
                continue
            }
            if number[r] == nil { number[r] = number.count }
            groups.append(number[r])
        }
        return groups
    }

    /// The scores with their bursts marked: each group's best (the highest quality, the first on a tie) is its best
    /// in burst.
    static func marking(_ scores: [PhotoCurationScore], bursts: [Int?]) -> [PhotoCurationScore] {
        var best: [Int: Int] = [:]
        for (i, group) in bursts.enumerated() where i < scores.count {
            guard let group else { continue }
            if let b = best[group], scores[b].quality >= scores[i].quality { continue }
            best[group] = i
        }
        var out: [PhotoCurationScore] = []
        out.reserveCapacity(scores.count)
        for (i, score) in scores.enumerated() {
            var marked = score
            marked.burstGroup = i < bursts.count ? bursts[i] : nil
            marked.isBestInBurst = marked.burstGroup.map { best[$0] == i } ?? false
            out.append(marked)
        }
        return out
    }
}

// MARK: Looking, with Vision

/// A photo's feature print, kept to compare with others'. Never changed once made, so it's shared safely.
final class PhotoFeaturePrint: @unchecked Sendable {
    let observation: VNFeaturePrintObservation

    init(_ observation: VNFeaturePrintObservation) { self.observation = observation }

    /// How unlike another photo's print this is (0 is the same picture); nil when the two can't be compared.
    func distance(to other: PhotoFeaturePrint) -> Float? {
        var d: Float = 0
        do {
            try observation.computeDistance(&d, to: other.observation)
        } catch {
            return nil
        }
        return d.isFinite ? d : nil
    }
}

/// What Vision saw in one photo, before it's set beside the others.
struct PhotoLook: Sendable {
    let faceCount: Int
    let aestheticsScore: Float?
    let isUtility: Bool
    let featurePrint: PhotoFeaturePrint?

    var score: PhotoCurationScore { PhotoCurationScore(faceCount: faceCount, aestheticsScore: aestheticsScore, isUtility: isUtility) }
}

enum PhotoCurator {
    /// The long side, in pixels, a photo is looked at: quick, and still large enough for the faces in a group shot.
    static let lookPixels = 1024
    /// The most photos a folder is curated at once.
    static let folderLimit = 300
    /// The most files a folder is read for before the first `folderLimit` are chosen.
    static let folderScanLimit = 20_000
    /// How many photos are looked at side by side.
    static var lanes: Int { min(4, max(2, ProcessInfo.processInfo.activeProcessorCount / 2)) }

    /// Looks at the photo in the file at `url`, drawn small and turned the right way up; nil when it can't be read.
    static func look(contentsOf url: URL) -> PhotoLook? {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        guard let image = PhotosProof.thumbnail(contentsOf: url, pixels: lookPixels) else { return nil }
        return look(at: image)
    }

    /// Looks at a photo already drawn: its faces, how good it looks, and its feature print. Each request runs on its
    /// own, so one the system can't run here (the simulator) leaves the others' answers. Where the system's
    /// aesthetics score isn't there, the sharpness score takes its place.
    static func look(at image: CGImage) -> PhotoLook {
        let handler = VNImageRequestHandler(cgImage: image, options: [:])

        let faces = VNDetectFaceRectanglesRequest()
        var faceCount = 0
        if (try? handler.perform([faces])) != nil {
            faceCount = faces.results?.count ?? 0
        }

        let printing = VNGenerateImageFeaturePrintRequest()
        var featurePrint: PhotoFeaturePrint?
        if (try? handler.perform([printing])) != nil, let observation = (printing as VNRequest).results?.first as? VNFeaturePrintObservation {
            featurePrint = PhotoFeaturePrint(observation)
        }

        var aesthetics = systemAesthetics(handler)
        if aesthetics == nil, let sharp = sharpnessScore(of: image) {
            aesthetics = (sharp, false)
        }
        return PhotoLook(faceCount: faceCount, aestheticsScore: aesthetics?.score, isUtility: aesthetics?.utility ?? false, featurePrint: featurePrint)
    }

    /// The system's aesthetics score (−1 to 1) and whether it's a utility shot; nil when it can't run here.
    /// `VNCalculateImageAestheticsScoresRequest` is macOS 15 and iOS 18, the apps' own minimum, so it's always there
    /// to ask; asking can still fail (the simulator), and the sharpness score then stands in.
    @available(macOS 15.0, iOS 18.0, *)
    private static func systemAesthetics(_ handler: VNImageRequestHandler) -> (score: Float, utility: Bool)? {
        let scoring = VNCalculateImageAestheticsScoresRequest()
        guard (try? handler.perform([scoring])) != nil,
              let observation = (scoring as VNRequest).results?.first as? VNImageAestheticsScoresObservation,
              observation.overallScore.isFinite else { return nil }
        return (max(-1, min(1, observation.overallScore)), observation.isUtility)
    }

    // MARK: Sharpness, where the system's score isn't there

    /// How sharp and well exposed a photo is, from −1 to 1: the spread of its edges (the variance of its Laplacian on
    /// a small grey copy), less for one nearly black or nearly white. Nil when it can't be drawn.
    static func sharpnessScore(of image: CGImage) -> Float? {
        guard let grey = grey(image, longSide: 256), grey.width >= 3, grey.height >= 3 else { return nil }
        let px = grey.pixels, w = grey.width, h = grey.height
        var sum = 0.0, squares = 0.0
        for y in 1..<(h - 1) {
            for x in 1..<(w - 1) {
                let i = y * w + x
                let lap = 4 * Double(px[i]) - Double(px[i - 1]) - Double(px[i + 1]) - Double(px[i - w]) - Double(px[i + w])
                sum += lap
                squares += lap * lap
            }
        }
        let n = Double((w - 2) * (h - 2))
        let mean = sum / n
        let variance = max(0, squares / n - mean * mean)
        // 0 for a flat picture, 1 for a crisp one (a variance of about 3,000 and over).
        let sharp = min(1, log10(1 + variance) / 3.5)
        let light = Double(px.reduce(0) { $0 + Int($1) }) / Double(px.count) / 255
        let exposure = light < 0.12 ? (0.12 - light) / 0.12 : (light > 0.9 ? (light - 0.9) / 0.1 : 0)
        return Float(max(-1, min(1, sharp * 2 - 1 - exposure * 0.5)))
    }

    /// The image drawn in grey with its long side at most `longSide` pixels: its bytes, row by row.
    static func grey(_ image: CGImage, longSide: Int) -> (pixels: [UInt8], width: Int, height: Int)? {
        let long = max(image.width, image.height)
        guard long > 0 else { return nil }
        let factor = min(1, Double(longSide) / Double(long))
        let w = max(1, Int((Double(image.width) * factor).rounded()))
        let h = max(1, Int((Double(image.height) * factor).rounded()))
        var pixels = [UInt8](repeating: 0, count: w * h)
        let drawn = pixels.withUnsafeMutableBytes { buffer -> Bool in
            guard let cx = CGContext(data: buffer.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w,
                                     space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return false }
            cx.interpolationQuality = .medium
            cx.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
            return true
        }
        return drawn ? (pixels, w, h) : nil
    }

    // MARK: Many photos

    /// Looks at each photo, a few side by side off the main thread, saying `progress(done, of)` as each is done. The
    /// looks are in the photos' order; nil for one that couldn't be read, or wasn't reached before the task was
    /// cancelled.
    static func look(at urls: [URL], progress: (@MainActor @Sendable (Int, Int) -> Void)? = nil) async -> [PhotoLook?] {
        var looks = [PhotoLook?](repeating: nil, count: urls.count)
        guard !urls.isEmpty else { return looks }
        await withTaskGroup(of: (Int, PhotoLook?).self) { group in
            var next = 0
            var done = 0
            while next < min(lanes, urls.count) {
                let i = next, url = urls[i]
                next += 1
                group.addTask { (i, PhotoCurator.look(contentsOf: url)) }
            }
            while let finished = await group.next() {
                looks[finished.0] = finished.1
                done += 1
                await progress?(done, urls.count)
                guard !Task.isCancelled else {
                    group.cancelAll()
                    break
                }
                if next < urls.count {
                    let i = next, url = urls[i]
                    next += 1
                    group.addTask { (i, PhotoCurator.look(contentsOf: url)) }
                }
            }
        }
        return looks
    }

    /// The looks' scores with their similar shots found, in the looks' order (nil where there's no look). Worked out
    /// off the main thread: a few hundred photos are tens of thousands of pairs.
    static func scores(_ looks: [PhotoLook?]) async -> [PhotoCurationScore?] {
        await Task.detached(priority: .userInitiated) { PhotoCurator.compare(looks) }.value
    }

    /// The looks' scores with their similar shots found, in the looks' order (nil where there's no look).
    static func compare(_ looks: [PhotoLook?]) -> [PhotoCurationScore?] {
        let present = looks.indices.filter { looks[$0] != nil }
        let found = looks.compactMap { $0 }
        let groups = PhotoCuration.bursts(count: found.count) { a, b in
            guard let x = found[a].featurePrint, let y = found[b].featurePrint else { return nil }
            return x.distance(to: y)
        }
        let marked = PhotoCuration.marking(found.map(\.score), bursts: groups)
        var out = [PhotoCurationScore?](repeating: nil, count: looks.count)
        for (k, i) in present.enumerated() { out[i] = marked[k] }
        return out
    }

    /// Looks at the photos and finds their similar shots: `look(at:progress:)`, then `scores`.
    static func curate(_ urls: [URL], progress: (@MainActor @Sendable (Int, Int) -> Void)? = nil) async -> [PhotoCurationScore?] {
        await scores(await look(at: urls, progress: progress))
    }

    // MARK: A folder of photos

    /// The photos in a folder and the folders inside it (a camera card's `DCIM`), by name, at most `limit`; `more`
    /// says there were others past it. Hidden files and packages (a Photos library) are passed over.
    static func photos(inFolder folder: URL, limit: Int = folderLimit) -> (urls: [URL], more: Bool) {
        let keys: [URLResourceKey] = [.isRegularFileKey]
        guard let walk = FileManager.default.enumerator(at: folder, includingPropertiesForKeys: keys,
                                                        options: [.skipsHiddenFiles, .skipsPackageDescendants]) else { return ([], false) }
        var found: [URL] = []
        while let next = walk.nextObject() as? URL, found.count < folderScanLimit {
            guard PhotoInput.isPhoto(next), (try? next.resourceValues(forKeys: Set(keys)))?.isRegularFile == true else { continue }
            found.append(next)
        }
        found.sort { $0.path.localizedStandardCompare($1.path) == .orderedAscending }
        return (Array(found.prefix(max(0, limit))), found.count > limit)
    }

    /// When a photo was taken, from its own record (`DateTimeOriginal`, else `DateTimeDigitized`, read as this
    /// device's time), else when its file was made.
    static func takenAt(_ url: URL) -> Date? {
        if let source = CGImageSourceCreateWithURL(url as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary),
           let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
           let exif = properties[kCGImagePropertyExifDictionary] as? [CFString: Any],
           let text = (exif[kCGImagePropertyExifDateTimeOriginal] as? String) ?? (exif[kCGImagePropertyExifDateTimeDigitized] as? String),
           let date = exifDate(text) {
            return date
        }
        let values = try? url.resourceValues(forKeys: [.creationDateKey, .contentModificationDateKey])
        return values?.creationDate ?? values?.contentModificationDate
    }

    /// `2026:07:04 15:22:01` as a moment in this device's time zone; nil for anything else (a camera with no clock
    /// writes zeros).
    static func exifDate(_ text: String, zone: TimeZone = .current) -> Date? {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.timeZone = zone
        f.dateFormat = "yyyy:MM:dd HH:mm:ss"
        guard let date = f.date(from: String(text.prefix(19))) else { return nil }
        let year = Calendar(identifier: .gregorian).component(.year, from: date)
        return (1900...2999).contains(year) ? date : nil
    }
}

// MARK: Curating a set of photos

/// Curating a set of photos on this iPhone, iPad or Mac: which show (All photos, Group shots, With people, Scenery),
/// in what order (Most liked, Newest, Best shots), and whether the similar shots of one moment hide behind their
/// best. Photos are looked at only once something asks for it, each once while the model lasts.
@MainActor
@Observable
final class PhotoCurationModel {
    var filter: PhotoCurationFilter = .all
    var sort: PhotoCurationSort
    var hideSimilar = false
    /// What looking found, by photo, with the similar shots among the photos last given.
    private(set) var scores: [String: PhotoCurationScore] = [:]
    /// Looking now, and how far it has come ("Looking through 18 of 64 photos…").
    private(set) var progress: PhotoCurationProgress?

    @ObservationIgnored private var looks: [String: PhotoLook] = [:]
    @ObservationIgnored private var unreadable: Set<String> = []
    /// The photos compared last, by id, in order.
    @ObservationIgnored private var compared: [String] = []

    init(sort: PhotoCurationSort = .mostLiked) {
        self.sort = sort
    }

    /// Something shown asks for the photos to be looked at: a filter, Best shots, or Hide similar shots.
    var needsLooking: Bool { filter != .all || sort == .bestShots || hideSimilar }

    /// Looking through photos now.
    var isLooking: Bool { progress != nil }

    /// The filters are as they start: every photo, in the order it came.
    var isPlain: Bool { filter == .all && !hideSimilar }

    /// Looks at the photos not looked at yet (a few side by side, off the main thread), then finds the similar shots
    /// among all of `photos`. A cancelled look keeps what it found and looks again next time for the rest.
    func look(at photos: [(id: String, url: URL)]) async {
        let fresh = photos.filter { looks[$0.id] == nil && !unreadable.contains($0.id) }
        if !fresh.isEmpty {
            progress = PhotoCurationProgress(done: 0, total: fresh.count)
            let found = await PhotoCurator.look(at: fresh.map(\.url)) { [weak self] done, total in
                self?.progress = PhotoCurationProgress(done: done, total: total)
            }
            let cancelled = Task.isCancelled
            for (photo, look) in zip(fresh, found) {
                if let look {
                    looks[photo.id] = look
                } else if !cancelled {
                    unreadable.insert(photo.id)
                }
            }
            progress = nil
            if cancelled { return }
        }
        let ids = photos.map(\.id).filter { looks[$0] != nil }
        guard ids != compared || !fresh.isEmpty else { return }
        let found = await PhotoCurator.scores(ids.map { looks[$0] })
        guard !Task.isCancelled else { return }
        compared = ids
        var next: [String: PhotoCurationScore] = [:]
        for (id, score) in zip(ids, found) {
            if let score { next[id] = score }
        }
        scores = next
    }

    /// The photos that show, in order, each with what looking found. While looking, every photo shows in the order
    /// chosen (Best shots, until they're looked at, in the order they came).
    func arranged(_ photos: [CuratedPhoto]) -> [CuratedPhoto] {
        let scored = photos.map { p -> CuratedPhoto in
            var p = p
            p.score = scores[p.id] ?? p.score
            return p
        }
        if isLooking { return PhotoCuration.arrange(scored, filter: .all, sort: sort == .bestShots ? .mostLiked : sort, hideSimilar: false) }
        return PhotoCuration.arrange(scored, filter: filter, sort: sort, hideSimilar: hideSimilar)
    }
}
