import Foundation

// A holiday card order kit (docs/app.md, "26. Photos"): the year's winning photos, numbered in the order chosen
// (`01-at-the-lake.jpg`), the year's card list in a printing service's columns from the address book
// (`recipients-shutterfly-2026.csv`, from `contacts_export_csv`), and the greeting (`card-notes.txt`), in one folder
// of their own (`card-kit-2026`). Planned here without touching a file, so a test can read the plan; then written
// into a folder someone chose (the Mac) or a temporary one to share (an iPhone or iPad).

struct HolidayCardKit: Sendable, Equatable {
    /// What a file in the kit is made from.
    enum Content: Sendable, Equatable {
        /// A copy of a file this phone holds (a winning photo's proof).
        case copy(URL)
        /// Text, written as UTF-8.
        case text(String)
    }

    /// One file in the kit.
    struct Item: Sendable, Equatable {
        let name: String
        let content: Content
    }

    /// The kit's folder: `card-kit-2026`.
    let folderName: String
    /// Its files, in order: the photos, then the card list, then the greeting.
    let items: [Item]
    let photoCount: Int
    /// Households in the card list; nil when it has none.
    let households: Int?

    /// The most winning photos chosen for a kit unless someone chooses more.
    static let defaultWinnerCount = 6

    /// The kit for a year's card: the winning photos (each pick with the file of its proof, or of its print-size
    /// original from the home library, in the order chosen), the card list as the address book wrote it (nil: none),
    /// and the greeting (blank: none). Each photo keeps its file's kind (`01-at-the-lake.heic` for an original kept as
    /// HEIC); a proof is a JPEG.
    static func plan(year: String?, winners: [(pick: PhotoPick, file: URL)], recipients: CsvExported?, greeting: String) -> HolidayCardKit {
        var items: [Item] = []
        for (i, w) in winners.enumerated() {
            items.append(Item(name: PhotosWords.photoFileName(index: i, caption: w.pick.caption, ext: photoExtension(w.file)),
                              content: .copy(w.file)))
        }
        let cardYear = year ?? ""
        if let recipients {
            items.append(Item(name: PhotosWords.recipientsFileName(recipients.format, year: cardYear.isEmpty ? "list" : cardYear),
                              content: .text(recipients.csv)))
        }
        let words = greeting.trimmingCharacters(in: .whitespacesAndNewlines)
        if !words.isEmpty {
            items.append(Item(name: PhotosWords.notesFileName, content: .text(words + "\n")))
        }
        return HolidayCardKit(folderName: PhotosWords.kitFolderName(year: year), items: items, photoCount: winners.count,
                              households: recipients?.rows)
    }

    /// The extension a winning photo's file in the kit takes: the file's own when it names a photo's kind, else `jpg`
    /// (a proof, kept by the core under its id).
    static func photoExtension(_ file: URL) -> String {
        let ext = file.pathExtension.lowercased()
        switch ext {
        case "jpg", "jpeg": return "jpg"
        case "png", "heic", "heif", "webp", "gif", "tiff", "avif": return ext
        default: return "jpg"
        }
    }

    /// The photos chosen to begin with: the most liked that have a proof, up to `defaultWinnerCount`; or, when no one
    /// has liked any yet, the first with a proof.
    static func defaultWinners(_ picks: [PhotoPick], count: Int = defaultWinnerCount) -> [RowID] {
        let withProof = picks.filter { $0.file != nil }
        let liked = withProof.filter { $0.votes > 0 }.sorted { $0.votes > $1.votes }
        if !liked.isEmpty { return Array(liked.prefix(count)).map(\.id) }
        return withProof.first.map { [$0.id] } ?? []
    }

    // MARK: Writing

    /// Writes the kit into a folder of its own inside `parent` (`card-kit-2026`, or `card-kit-2026 2` when that's
    /// taken) and returns the folder. Nothing is left behind when a file can't be written.
    @discardableResult
    func write(into parent: URL) throws -> URL {
        let scoped = parent.startAccessingSecurityScopedResource()
        defer { if scoped { parent.stopAccessingSecurityScopedResource() } }
        let fm = FileManager.default
        var folder = parent.appendingPathComponent(folderName, isDirectory: true)
        var n = 2
        while fm.fileExists(atPath: folder.path) {
            folder = parent.appendingPathComponent("\(folderName) \(n)", isDirectory: true)
            n += 1
        }
        try fm.createDirectory(at: folder, withIntermediateDirectories: false)
        do {
            for item in items {
                let to = folder.appendingPathComponent(item.name)
                switch item.content {
                case .copy(let from): try fm.copyItem(at: from, to: to)
                case .text(let text): try Data(text.utf8).write(to: to, options: .atomic)
                }
            }
        } catch {
            try? fm.removeItem(at: folder)
            throw error
        }
        return folder
    }

    /// Writes the kit into a fresh temporary folder, for sharing, and returns its files in order. The caller removes
    /// the folder (the files' parent) when done.
    func writeTemporary() throws -> [URL] {
        let base = FileManager.default.temporaryDirectory.appendingPathComponent("card-kit-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
        let folder = try write(into: base)
        return items.map { folder.appendingPathComponent($0.name) }
    }
}

// MARK: Print-size photos from the home library

/// A holiday card kit's photos, as this device can give them: a pick from the home library (`immich:<asset id>`)
/// comes as its print-size original when the home hub answers here, and as its proof when it doesn't (away from
/// home, or no hub). Each original is asked for once while the kit is being made, into a temporary folder of its
/// own that `clear()` removes.
@MainActor
final class CardKitPrints {
    let folder: URL
    private var originals: [RowID: URL] = [:]
    private var tried: Set<RowID> = []
    /// How many of the last winners came as print-size originals.
    private(set) var printCount = 0

    nonisolated init() {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("card-kit-prints-\(UUID().uuidString)", isDirectory: true)
    }

    /// The chosen picks' files, in order: an original where there is one, else the proof; a pick with neither here is
    /// left out.
    func winners(_ picks: [PhotoPick], store: HomeStore) async -> [(pick: PhotoPick, file: URL)] {
        var out: [(pick: PhotoPick, file: URL)] = []
        var prints = 0
        for pick in picks {
            if let original = await original(pick, store: store) {
                out.append((pick: pick, file: original))
                prints += 1
                continue
            }
            guard let file = pick.file, let url = await store.photoFileURL(file) else { continue }
            out.append((pick: pick, file: url))
        }
        printCount = prints
        return out
    }

    /// Removes the originals fetched for this kit.
    func clear() {
        try? FileManager.default.removeItem(at: folder)
        originals = [:]
        tried = []
        printCount = 0
    }

    private func original(_ pick: PhotoPick, store: HomeStore) async -> URL? {
        guard store.hubReady, HubPhotoRef.assetId(pick.refKey) != nil else { return nil }
        if let kept = originals[pick.id], FileManager.default.fileExists(atPath: kept.path) { return kept }
        guard !tried.contains(pick.id) else { return nil }
        tried.insert(pick.id)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        guard let got = await store.hubOriginal(for: pick, into: folder) else { return nil }
        originals[pick.id] = got
        return got
    }
}
