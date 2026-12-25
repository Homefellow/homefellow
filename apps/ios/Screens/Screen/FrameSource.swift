import Foundation

// Where the resting family screen's photos come from (docs/app.md, "Family Screen frames"): this iPad's own photos
// (kept on it only), a household Frame collection (photos the family picked, from their phones: no home hub needed),
// or an album in the home library when the household has a home hub this screen can reach. Whatever's chosen, a
// choice that's no longer there (a collection removed, Photos turned off, no hub) falls back to this iPad's photos or
// the paintings, so the calm clock always has something behind it. Pure, and kept as text (`screen.frame.source`,
// the same words Android keeps), so it's tested without a screen.

/// What the resting screen's photos come from.
enum FrameSource: Hashable, Sendable {
    /// This iPad's own photos (`local`; nothing chosen is this too).
    case thisDevice
    /// The paintings of the house, no photos (`paintings`).
    case paintings
    /// A household photo collection made for family screens (`collection:<id>`).
    case collection(RowID)
    /// An album in the home library (`hub:<album id>`).
    case hubAlbum(String)

    /// The source a kept word names; anything else is this iPad's photos.
    init(stored: String?) {
        let s = (stored ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if s == "paintings" {
            self = .paintings
        } else if s.hasPrefix("collection:"), s.count > "collection:".count {
            self = .collection(String(s.dropFirst("collection:".count)))
        } else if s.hasPrefix("hub:"), s.count > "hub:".count {
            self = .hubAlbum(String(s.dropFirst("hub:".count)))
        } else {
            self = .thisDevice
        }
    }

    /// A household frame or a home library album: its photos are read as the screen rests.
    var isFrame: Bool {
        switch self {
        case .collection, .hubAlbum: true
        case .thisDevice, .paintings: false
        }
    }

    /// The word it's kept as.
    var stored: String {
        switch self {
        case .thisDevice: "local"
        case .paintings: "paintings"
        case .collection(let id): "collection:\(id)"
        case .hubAlbum(let id): "hub:\(id)"
        }
    }
}

enum FrameRules {
    /// The most photos a home library album shows on the screen.
    static let maxHubSlides = 60

    /// What the resting screen shows, given what was chosen and what's there now: nothing while photos are off; a
    /// collection only while it's one of the household's frames; a home library album only while the hub can be
    /// reached; otherwise this iPad's own photos, or the paintings when it has none.
    static func resolve(_ chosen: FrameSource, enabled: Bool, frameCollections: Set<RowID>, hubReady: Bool, localCount: Int) -> FrameSource {
        guard enabled else { return .paintings }
        switch chosen {
        case .paintings: return .paintings
        case .collection(let id) where frameCollections.contains(id): return chosen
        case .hubAlbum where hubReady: return chosen
        default: return localCount > 0 ? .thisDevice : .paintings
        }
    }

    /// "Photos from": what's offered, then the choice kept, while it's chosen and no longer offered, by the name it
    /// was chosen by (`thisDevice` with none), so the picker shows what's kept. Never the paintings, and never a home
    /// library album in a household with no home hub: a phones-only household never sees an album.
    static func options(_ offered: [FrameOption], keeping chosen: FrameSource, named name: String, hasHub: Bool,
                        thisDevice: String) -> [FrameOption] {
        guard chosen != .paintings, !offered.contains(where: { $0.source == chosen }) else { return offered }
        if case .hubAlbum = chosen, !hasHub { return offered }
        return offered + [FrameOption(source: chosen, title: name.isEmpty ? thisDevice : name)]
    }

    /// The slides a frame collection's photos make: each proof here, and a photo kept only in the home library when
    /// the hub can be reached. A photo still on its way from another phone waits for the next rest.
    static func slides(_ picks: [PhotoPick], files: [RowID: URL], hubReady: Bool) -> [FrameSlide] {
        picks.compactMap { (pick: PhotoPick) -> FrameSlide? in
            if let file = pick.file, let url = files[file] { return .file(id: pick.id, url: url) }
            if hubReady, let asset = HubPhotoRef.assetId(pick.refKey) { return .hub(assetId: asset) }
            return nil
        }
    }
}

/// One photo the resting screen shows.
enum FrameSlide: Identifiable, Hashable, Sendable {
    /// A photo in a file here: this iPad's own, or a collection's proof.
    case file(id: String, url: URL)
    /// A photo in the home library, fetched at screen size when it comes up.
    case hub(assetId: String)

    var id: String {
        switch self {
        case .file(let id, _): "file-\(id)"
        case .hub(let asset): "hub-\(asset)"
        }
    }
}

/// One choice in "Photos from".
struct FrameOption: Identifiable, Hashable, Sendable {
    let source: FrameSource
    /// "Photos on this iPad", "Kitchen frame", "Summer at the lake · Home library".
    let title: String
    var id: String { source.stored }
}
