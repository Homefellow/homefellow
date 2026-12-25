import CoreGraphics
import Foundation

// The household's always-on home hub as this device reaches it (docs/app.md, "Devices" and "26. Photos"): which
// device it is (the `devices` entry with `node`), where it answers (an address someone typed here, kept on this
// device only: `http://` or `https://` at home, or the hub's `iroh://` address from anywhere), and its photo library
// ("Home library"), read through the core's typed calls.
// Phones are enough: a household with no hub shows no hub, no address and no home library anywhere. Shared by the
// iPhone, iPad and Mac.

// MARK: Where this device finds the hub

/// The hub's address (`http://home.local:7420` at home, or its `iroh://…` address for away from home), typed or
/// pasted by someone on this device and kept here only (UserDefaults, `hub.address.<hub device id>`), never sent to
/// the household.
enum HubAddress {
    /// The UserDefaults key for a hub's address.
    static func key(_ hubDeviceId: String) -> String { "hub.address.\(hubDeviceId)" }

    /// An address as kept: trimmed, without a slash at its end, and `http://` in front when it names no way in.
    /// Nil for nothing at all.
    static func normalize(_ text: String) -> String? {
        var t = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty else { return nil }
        if !t.contains("://") {
            t = "http://" + t
        }
        guard let range = t.range(of: "://") else { return nil }
        while t.endIndex > range.upperBound && t.hasSuffix("/") {
            t.removeLast()
        }
        guard t.endIndex > range.upperBound else { return nil }
        return t
    }

    /// The address kept on this device for a hub, if any.
    static func stored(for hubDeviceId: String, in defaults: UserDefaults = .standard) -> String? {
        defaults.string(forKey: key(hubDeviceId)).flatMap(normalize)
    }

    /// Keeps an address for a hub (blank forgets it) and returns it as kept.
    @discardableResult
    static func store(_ text: String, for hubDeviceId: String, in defaults: UserDefaults = .standard) -> String? {
        let kept = normalize(text)
        if let kept { defaults.set(kept, forKey: key(hubDeviceId)) } else { defaults.removeObject(forKey: key(hubDeviceId)) }
        return kept
    }
}

/// The household's home hub, as this device reaches it.
struct HubPlace: Hashable, Sendable {
    /// Its device id (`hub_device_id`).
    let device: String
    /// Its device name, as it joined.
    let name: String?
    /// Where it answers (at home, or its `iroh://` address), kept on this device; nil until someone here says.
    let address: String?

    /// The home library can be asked: the hub is known and this device knows where it answers.
    var isReady: Bool { address != nil }

    /// The household's hub among `devices`: one that belongs and is the hub, preferring one this device knows the
    /// address of. Nil in a household with none, which is most of them.
    static func choose(_ devices: [DeviceInfo], address: (String) -> String?) -> HubPlace? {
        let hubs = devices.filter { $0.isHub && $0.removedAt == nil }
        guard let chosen = choose(screenHubs: hubs.map(\.device), address: address) else { return nil }
        let name = hubs.first { $0.device == chosen.device }?.name
        return HubPlace(device: chosen.device, name: name, address: chosen.address)
    }

    /// Only active hub IDs reach a Family Screen. Its address is local.
    static func choose(screenHubs: [String], address: (String) -> String?) -> HubPlace? {
        guard let first = screenHubs.first else { return nil }
        let id = screenHubs.first { address($0) != nil } ?? first
        return HubPlace(device: id, name: nil, address: address(id))
    }
}

// MARK: Words

/// The home hub's words (docs/app.md, "The words"): it's "Always-on Homefellow" on a device's row and "the home
/// hub" in a sentence; its photos are the "Home library". Never a node, a server or syncing.
enum HubWords {
    static let alwaysOn = "Always-on Homefellow"
    static let whatItCanDo = "What it can do"
    static let neverRemoves = "It never removes anything."
    static let localAddress = "Home hub address"
    static let addressExample = "http://home.local:7420 or iroh://…"
    static let library = "Home library"
    static let libraryLine = "Photos from the home hub"
    static let allPhotos = "All photos"
    static let addToCollection = "Add to collection"
    static let alreadyHere = "That photo is here already"
    static let cantReach = "Can't reach the home hub right now. Try again at home."
    static let noPhotos = "No photos in this album yet."
    static let noAlbums = "No albums in the home library yet."
    static let badAddress = "That address doesn't look right. It starts with http://, https:// or iroh://."
    static let photosOff = "Photos are off on the home hub."
    static let notYet = "Still catching up with the home hub. Try again in a moment."

    /// The hub refused this iPhone, iPad or Mac: "The home hub doesn't know this iPhone yet. Try again in a moment."
    static func notKnown(device: String) -> String {
        "The home hub doesn't know this \(device) yet. Try again in a moment."
    }

    /// Under the address field: "Where this iPhone finds the home hub: its address at home, or its iroh:// address
    /// for when you're away. Kept on this iPhone only."
    static func addressFooter(device: String) -> String {
        "Where this \(device) finds the home hub: its address at home, or its iroh:// address for when you're away. Kept on this \(device) only."
    }

    /// An album's line: "24 photos", "1 photo".
    static func albumLine(_ n: Int) -> String { n == 1 ? "1 photo" : "\(n) photos" }

    /// After a photo from the home library is added: "Added to 2026 holiday cards."
    static func added(to title: String) -> String { "Added to \(title)." }

    /// A collection's name in the frame picker for a home library album: "Summer at the lake · Home library".
    static func albumSource(_ name: String) -> String { "\(name) · \(library)" }

    /// What went wrong asking the home hub from this iPhone, iPad or Mac (`device`), in one sentence. Not being
    /// reachable is an ordinary wait.
    static func failed(_ error: Error, device: String) -> String {
        guard let r = error as? CoreRefusal else { return cantReach }
        switch r.code {
        case .noAnswer, .offline, .waitUntil: return cantReach
        case .badAddress: return badAddress
        case .missingKey: return notYet
        case .refused:
            // The hub's own word (`detail.error`): this device isn't one of the household's to it yet, or photos are off.
            if r.mailboxSaid == "stale" { return cantReach }
            if r.status == 404 { return photosOff }
            if r.status == 503 { return notYet }
            return notKnown(device: device)
        default: return cantReach
        }
    }

    /// Whether a failure is the ordinary kind (not reachable, not yet): said quietly, never in error red.
    static func isWait(_ error: Error) -> Bool {
        guard let r = error as? CoreRefusal else { return true }
        return r.code.isNoConnection || r.code == .missingKey || r.code == .protocol
    }
}

// MARK: The store's hub

/// The home library's small pictures, drawn once and kept.
private let hubThumbnails: NSCache<NSString, PhotoThumb> = {
    let c = NSCache<NSString, PhotoThumb>()
    c.countLimit = 300
    return c
}()

extension HomeStore {
    /// The household has an always-on home hub. Without one, nothing about a hub shows anywhere.
    var hasHub: Bool { hub != nil }

    /// The home library can be asked from this device: there's a hub and this device knows where it answers.
    var hubReady: Bool { hub?.isReady == true }

    /// The address kept on this device for a hub device, for its field.
    func hubAddress(for device: String) -> String? { HubAddress.stored(for: device) }

    // MARK: The home library

    /// The home library's albums.
    func hubAlbums() async throws -> [HubPhotoAlbum] {
        guard let hub, let url = hub.address else { throw CoreRefusal(code: .badAddress, message: "no hub address", mailboxSaid: nil, looksLike: nil) }
        let device = hub.device
        return try await read { try await $0.hubPhotoAlbums(hubUrl: url, hubDeviceId: device) }
    }

    /// An album's photos, newest first; every album's when `album` is nil.
    func hubFeed(album: String?) async throws -> HubPhotoFeed {
        guard let hub, let url = hub.address else { throw CoreRefusal(code: .badAddress, message: "no hub address", mailboxSaid: nil, looksLike: nil) }
        let device = hub.device
        return try await read { try await $0.hubPhotoFeed(hubUrl: url, hubDeviceId: device, albumId: album) }
    }

    /// A home library photo at `size` in this device's caches (`Caches/hub-photos/<asset>-<size>`), asked of the hub
    /// the first time. The system may clear the caches; it's asked again then. The folder is kept within
    /// `HubCache.byteCap`: after each new photo, the ones used longest ago go first.
    func hubPhotoFile(_ assetId: String, size: HubPhotoSize) async throws -> URL {
        guard let hub, let url = hub.address else { throw CoreRefusal(code: .badAddress, message: "no hub address", mailboxSaid: nil, looksLike: nil) }
        let file = HubCache.file(hub: hub.device, asset: assetId, size: size)
        if FileManager.default.fileExists(atPath: file.path) {
            HubCache.touch(file)
            return file
        }
        let device = hub.device
        _ = try await read { try await $0.hubPhotoAsset(hubUrl: url, hubDeviceId: device, assetId: assetId, size: size, to: file) }
        Task.detached(priority: .utility) { _ = HubCache.prune(keeping: file) }
        return file
    }

    /// A home library photo drawn small, its long side at most `pixels`, made off the main thread and kept. Nil when
    /// the hub can't be reached.
    func hubThumbnail(_ assetId: String, size: HubPhotoSize = .thumb, pixels: Int) async -> CGImage? {
        let key = "\(hub?.device ?? "")|\(assetId)|\(size.rawValue)|\(pixels)" as NSString
        if let kept = hubThumbnails.object(forKey: key) { return kept.image }
        guard let file = try? await hubPhotoFile(assetId, size: size) else { return nil }
        let made = await Task.detached(priority: .userInitiated) { () -> PhotoThumb? in
            PhotosProof.thumbnail(contentsOf: file, pixels: pixels).map { PhotoThumb($0) }
        }.value
        guard let made else { return nil }
        hubThumbnails.setObject(made, forKey: key)
        return made.image
    }

    /// The people the home library knows by face, and whether its whole library can be searched by words.
    func hubPeople() async throws -> HubPhotoPeopleReply {
        guard let hub, let url = hub.address else { throw CoreRefusal(code: .badAddress, message: "no hub address", mailboxSaid: nil, looksLike: nil) }
        let device = hub.device
        return try await read { try await $0.hubPhotoPeople(hubUrl: url, hubDeviceId: device) }
    }

    /// A page of the home library's photos matching `query`, newest first.
    func hubSearch(_ query: HubPhotoSearchQuery) async throws -> HubPhotoSearchReply {
        guard let hub, let url = hub.address else { throw CoreRefusal(code: .badAddress, message: "no hub address", mailboxSaid: nil, looksLike: nil) }
        let device = hub.device
        return try await read { try await $0.hubPhotoSearch(hubUrl: url, hubDeviceId: device, query: query) }
    }

    /// Picks a home library photo into a collection (see `addHubPhotos`). Never throws: what happened is in the result.
    func addHubPhoto(_ photo: HubPhoto, to collection: PhotoCollection) async -> PhotoPicksAdded {
        await addHubPhotos([photo], to: collection)
    }

    /// Picks home library photos into a collection: each one's screen-size picture (or, failing that, its thumbnail)
    /// made a proof like any photo (at most 2048 pixels and 900 KiB, none of its metadata), then all picked in one
    /// change, so the household is read again once at the end. Each is picked with its reference (`immich:<asset
    /// id>`) so the print-size original can be fetched at home later, and its proof so phones away from home still
    /// show it. `progress` hears "3 of 8" as each proof is made ("Adding 3 of 8…"). The hub not answering stops the
    /// rest (those made so far are still picked); a photo picked already is counted, not added again; a full
    /// collection stops the rest. Never throws: what happened is in the result.
    func addHubPhotos(_ photos: [HubPhoto], to collection: PhotoCollection, progress: ((Int, Int) -> Void)? = nil) async -> PhotoPicksAdded {
        let target = photoDestination(collection)
        var result = PhotoPicksAdded()
        var made: [(proof: PhotosProof.Proof, photo: HubPhoto)] = []
        defer { for m in made { try? FileManager.default.removeItem(at: m.proof.url) } }
        for (i, photo) in photos.enumerated() {
            guard canAddPhotos(to: target) else { return PhotoPicksAdded(refusal: PhotoDestination.changed) }
            progress?(i + 1, photos.count)
            let source: URL
            do {
                source = try await hubPhotoFile(photo.assetId, size: .display)
            } catch {
                guard canAddPhotos(to: target) else { return PhotoPicksAdded(refusal: PhotoDestination.changed) }
                guard let thumb = try? await hubPhotoFile(photo.assetId, size: .thumb) else {
                    result.refusal = error as? CoreRefusal ?? CoreRefusal(code: .noAnswer, message: "hub", mailboxSaid: nil, looksLike: nil)
                    break
                }
                source = thumb
            }
            if let proof = await Task.detached(priority: .userInitiated, operation: { try? PhotosProof.make(contentsOf: source) }).value {
                made.append((proof, photo))
            } else {
                result.unreadable += 1
            }
        }
        guard !made.isEmpty else { return result }
        let picks = made.map { NewPhotoPick(path: $0.proof.url, refKey: $0.photo.sourceRef, takenOn: $0.proof.takenOn ?? $0.photo.takenOn) }
        return await deliverPhotos(picks, to: target, starting: result)
    }

    /// A winning pick's print-size original from the home library, for a holiday card kit: written to a temporary
    /// file the caller removes. Nil when the pick isn't from the home library, there's no hub, or it can't be reached
    /// (the kit then uses the proof).
    func hubOriginal(for pick: PhotoPick, into folder: URL) async -> URL? {
        guard let assetId = HubPhotoRef.assetId(pick.refKey), let hub, let url = hub.address else { return nil }
        let device = hub.device
        let file = folder.appendingPathComponent("original-\(UUID().uuidString)")
        guard let saved = try? await read({ try await $0.hubPhotoAsset(hubUrl: url, hubDeviceId: device, assetId: assetId, size: .original, to: file) }) else {
            try? FileManager.default.removeItem(at: file)
            return nil
        }
        let named = file.appendingPathExtension(HubPhotoRef.fileExtension(contentType: saved.contentType))
        do {
            try FileManager.default.moveItem(at: file, to: named)
            return named
        } catch {
            return file
        }
    }
}

/// Where the home library's photos are kept on this device: its caches, which the system may clear, and which are
/// kept within `byteCap` (the photos used longest ago go first).
enum HubCache {
    /// The most the home library's photos take on this device.
    static let byteCap = 128 * 1024 * 1024

    static var folder: URL {
        let base = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first ?? FileManager.default.temporaryDirectory
        return AppStorage.cacheRoot(base).appendingPathComponent("hub-photos", isDirectory: true)
    }

    /// A photo's file at a size: `hub-photos/<hub>/<asset>-display`.
    static func file(hub: String, asset: String, size: HubPhotoSize) -> URL {
        let dir = folder.appendingPathComponent(safe(hub), isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir.appendingPathComponent("\(safe(asset))-\(size.rawValue)")
    }

    /// Marks a photo as just used, so it's among the last to go.
    static func touch(_ file: URL) {
        try? FileManager.default.setAttributes([.modificationDate: Date()], ofItemAtPath: file.path)
    }

    /// Keeps `folder` (every hub's photos, in their folders) within `limit` bytes: the files used longest ago (the
    /// oldest changed) go first, never `keeping`. Returns the bytes kept.
    @discardableResult
    static func prune(_ folder: URL = HubCache.folder, limit: Int = HubCache.byteCap, keeping: URL? = nil) -> Int {
        let keys: Set<URLResourceKey> = [.isRegularFileKey, .contentModificationDateKey, .fileSizeKey]
        guard let walk = FileManager.default.enumerator(at: folder, includingPropertiesForKeys: Array(keys), options: [.skipsHiddenFiles]) else {
            return 0
        }
        var files: [(url: URL, bytes: Int, used: Date)] = []
        var total = 0
        while let next = walk.nextObject() {
            guard let url = next as? URL, let v = try? url.resourceValues(forKeys: keys), v.isRegularFile == true else { continue }
            let bytes = v.fileSize ?? 0
            files.append((url, bytes, v.contentModificationDate ?? .distantPast))
            total += bytes
        }
        guard total > limit else { return total }
        let kept = keeping?.resolvingSymlinksInPath().path
        for f in files.sorted(by: { $0.used < $1.used }) {
            guard total > limit else { break }
            if f.url.resolvingSymlinksInPath().path == kept { continue }
            if (try? FileManager.default.removeItem(at: f.url)) != nil { total -= f.bytes }
        }
        return total
    }

    /// Letters, digits, `-` and `_` only, so an id never leaves its folder.
    static func safe(_ s: String) -> String {
        var out = ""
        for scalar in s.unicodeScalars {
            let ok = CharacterSet.alphanumerics.contains(scalar) || scalar == "-" || scalar == "_"
            out.append(ok ? Character(scalar) : "_")
        }
        return out.isEmpty ? "_" : out
    }
}
