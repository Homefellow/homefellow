import Foundation
import UniformTypeIdentifiers

// Files handed to Homefellow from outside (docs/app.md, "Share handoff"): a CSV opened from Files or Finder, or
// photos and CSV files shared with Share → Homefellow. A CSV goes to the address book's import (its preview first,
// so nothing is saved before the person says so); photos go to Save to Photos, a collection chosen. Shared by the
// iPhone, iPad and Mac. On an iPhone or iPad the share extension (apps/ios/ShareExtension) copies what was shared
// into the app group's inbox and says to open Homefellow; the app takes the inbox each time it comes to the front.

/// What a file handed over is to Homefellow.
enum IncomingKind: Equatable, Sendable {
    case csv, image, other
}

/// Where what was handed over goes.
enum IncomingRoute: Equatable, Sendable {
    /// The address book's import, with this file (the first CSV, if several came).
    case csv(URL)
    /// Save to Photos, with these photos.
    case photos([URL])
    /// Nothing Homefellow takes.
    case nothing
}

enum IncomingShare {
    /// The app group the app and its share extension share (Config/Homefellow.entitlements): `group.` and the app's
    /// bundle identifier, so a device test build (`org.homefellow.app.dev`) uses its own group.
    static let appGroup = "group." + AppStorage.namespace
    /// The inbox folder in the app group's container: one folder per share, each holding its files.
    static let inboxFolder = "ShareInbox"
    /// A link that has the app take the inbox now: homefellow://share-inbox (the extension itself never opens it).
    static let inboxHost = "share-inbox"
    /// The largest CSV the address book reads (the core refuses more than 1 MB).
    static let maxCSVBytes = ClientLimits.maxCsvBytes

    /// A file's kind, by its name (and, when known, the type it was shared as).
    static func kind(of url: URL, typeIdentifier: String? = nil) -> IncomingKind {
        let ext = url.pathExtension.lowercased()
        if ext == "csv" || ext == "tsv" { return .csv }
        let types = [typeIdentifier.flatMap { UTType($0) }, UTType(filenameExtension: ext)].compactMap { $0 }
        if types.contains(where: { $0.conforms(to: .commaSeparatedText) || $0.conforms(to: .tabSeparatedText) }) { return .csv }
        if types.contains(where: { $0.conforms(to: .image) }) { return .image }
        return .other
    }

    /// Where a set of files goes: a CSV to the address book (the first, if several), else photos to Save to Photos.
    static func route(_ urls: [URL]) -> IncomingRoute {
        if let csv = urls.first(where: { kind(of: $0) == .csv }) { return .csv(csv) }
        let images = urls.filter { kind(of: $0) == .image }
        return images.isEmpty ? .nothing : .photos(images)
    }

    /// Whether a link is the inbox link: homefellow://share-inbox.
    static func isInboxLink(_ url: URL) -> Bool {
        url.scheme?.lowercased() == AppleChannel.current.scheme && url.host?.lowercased() == inboxHost
    }

    /// The temporary folders the app keeps what it took from the inbox in.
    private static let takenPrefix = "shared-"

    /// Removes files the app took from the inbox once they're saved or set aside. A file opened where it is (Files,
    /// Finder) is never touched.
    static func discard(_ urls: [URL]) {
        let temp = FileManager.default.temporaryDirectory.standardizedFileURL.path
        for folder in Set(urls.map { $0.deletingLastPathComponent().standardizedFileURL }) {
            guard folder.path.hasPrefix(temp), folder.lastPathComponent.hasPrefix(takenPrefix) else { continue }
            try? FileManager.default.removeItem(at: folder)
        }
    }

    #if os(iOS)
    /// The inbox in the app group's container; nil when the app group isn't there (a build signed without it).
    static var inbox: URL? {
        guard !AppleChannel.current.isolated else { return nil }
        return FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: appGroup)?
            .appendingPathComponent(inboxFolder, isDirectory: true)
    }

    /// Takes what the share extension left, oldest share first: its files moved into a temporary folder of the app's
    /// own, and the inbox emptied. Empty when nothing is waiting.
    static func take() -> [URL] {
        let fm = FileManager.default
        guard let inbox, let shares = try? fm.contentsOfDirectory(at: inbox, includingPropertiesForKeys: nil, options: [.skipsHiddenFiles]),
              !shares.isEmpty else { return [] }
        let taken = fm.temporaryDirectory.appendingPathComponent(takenPrefix + UUID().uuidString, isDirectory: true)
        try? fm.createDirectory(at: taken, withIntermediateDirectories: true)
        var out: [URL] = []
        for share in shares.sorted(by: { $0.lastPathComponent < $1.lastPathComponent }) {
            let files = (try? fm.contentsOfDirectory(at: share, includingPropertiesForKeys: nil, options: [.skipsHiddenFiles])) ?? []
            for file in files.sorted(by: { $0.lastPathComponent < $1.lastPathComponent }) {
                let to = taken.appendingPathComponent("\(out.count)-\(file.lastPathComponent)")
                if (try? fm.moveItem(at: file, to: to)) != nil { out.append(to) }
            }
            try? fm.removeItem(at: share)
        }
        if out.isEmpty { try? fm.removeItem(at: taken) }
        return out
    }
    #endif
}

/// The words for what was handed over (docs/app.md, "The words").
enum ShareWords {
    static let notNow = "Not now"
    static let turnOnAddressBook = "Turn on Address book"
    static let turnOnPhotos = "Turn on Photos"
    static let askAddressBook = "Turn on Address book to import this file?"
    static let saveToPhotos = "Save to Photos"
    static let tooLarge = "This file is too large to import."
    static let unreadable = "That file couldn't be read. Save it as CSV and try again."
    static let onAScreen = "Open this on a grown-up's phone."

    /// "Turn on Photos to save these?", "…to save this?"
    static func askPhotos(_ n: Int) -> String { n == 1 ? "Turn on Photos to save this?" : "Turn on Photos to save these?" }

    /// On a child's phone, with the app off: "A grown-up can turn on Photos in Settings."
    static func grownUpTurnsOn(_ app: String) -> String { "A grown-up can turn on \(app) in Settings." }

    /// On a child's device, for a CSV: "A grown-up's phone can import this file."
    static func grownUpImports(device: String) -> String { "A grown-up's \(device) can import this file." }

    /// "3 photos", "1 photo".
    static func photos(_ n: Int) -> String { n == 1 ? "1 photo" : "\(n) photos" }

    /// While saving: "Adding 3 of 8…"
    static func adding(_ done: Int, of total: Int) -> String { "Adding \(done) of \(total)…" }
}
