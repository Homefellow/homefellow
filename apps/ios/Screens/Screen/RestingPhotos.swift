import PhotosUI
import SwiftUI
import UIKit

// Family photo frame for the resting screen: photos picked from this iPad's own library are downscaled
// and copied into app-local storage (zero mailbox bandwidth, zero cloud upload, works offline, and
// needs no ongoing photo-library permission). Night mode stays dark and never shows photos.

/// Pure slide-scheduling math for the resting photo frame (unit-tested without disk or UI).
enum RestingPhotoRules {
    static let intervalOptions = [30, 60, 180, 300]
    static let defaultIntervalSeconds = 60
    static let maxPhotos = 200
    static let maxLongestSide: CGFloat = 1920
    static let jpegQuality: CGFloat = 0.84

    /// Returns the 0-based index into the photo list for `now`, or `nil` when empty.
    /// In shuffle mode each full pass visits every photo once in a deterministic order derived
    /// from `(seed, cycle)` and avoids repeating the previous cycle's last photo at the boundary.
    static func photoIndex(
        count: Int,
        restingSince: Date,
        now: Date,
        intervalSeconds: Int,
        seed: UInt64,
        shuffle: Bool
    ) -> Int? {
        guard count > 0 else { return nil }
        if count == 1 { return 0 }
        let safeInterval = max(15, intervalSeconds)
        let elapsed = max(0, Int(now.timeIntervalSince(restingSince)))
        let step = elapsed / safeInterval
        if !shuffle { return step % count }
        let cycle = UInt64(step / count)
        let offset = step % count
        let order = shuffledOrder(count: count, seed: seed, cycle: cycle)
        return order[offset]
    }

    static func shuffledOrder(count: Int, seed: UInt64, cycle: UInt64) -> [Int] {
        var order = permutation(count: count, key: seed &+ cycle &* 0x9E37_79B9_7F4A_7C15)
        if cycle > 0, count > 1 {
            let prevLast = permutation(count: count, key: seed &+ (cycle &- 1) &* 0x9E37_79B9_7F4A_7C15).last
            if order.first == prevLast {
                order.swapAt(0, count - 1)
            }
        }
        return order
    }

    private static func permutation(count: Int, key: UInt64) -> [Int] {
        var arr = Array(0..<count)
        var state = key ^ 0xBF58_476D_1CE4_E5B9
        if state == 0 { state = 1 }
        for i in stride(from: count - 1, through: 1, by: -1) {
            state = state &* 6364136223846793005 &+ 1442695040888963407
            let j = Int((state >> 33) % UInt64(i + 1))
            arr.swapAt(i, j)
        }
        return arr
    }

    static func formatInterval(_ seconds: Int) -> String {
        switch seconds {
        case ..<60: "\(seconds) sec"
        case 60: "1 min"
        default: "\(seconds / 60) min"
        }
    }

    static func summary(enabled: Bool, count: Int, intervalSeconds: Int) -> String {
        if !enabled || count == 0 { return "Paintings" }
        let noun = count == 1 ? "1 photo" : "\(count) photos"
        return "\(noun) · Every \(formatInterval(intervalSeconds))"
    }
}

/// A local JPEG saved for this device's resting photo frame.
struct RestingPhotoItem: Identifiable, Equatable, Sendable {
    let id: String
    let url: URL
}

/// Manages this device's local resting-screen photo frame preferences and files.
@MainActor
@Observable
final class RestingPhotosStore {
    static let shared = RestingPhotosStore()

    private enum Keys {
        static let enabled = "screen.restingPhotos.enabled"
        static let interval = "screen.restingPhotos.intervalSeconds"
        static let shuffle = "screen.restingPhotos.shuffle"
        /// Where the photos come from (FrameSource's word), and its name to show.
        static let source = "screen.frame.source"
        static let sourceName = "screen.frame.name"
    }

    var enabled: Bool {
        didSet {
            refreshGeneration &+= 1
            UserDefaults.standard.set(enabled, forKey: Keys.enabled)
            if !enabled { showing = .paintings } else if !source.isFrame || frameSlides.isEmpty { settleWithoutFrame() }
        }
    }
    var intervalSeconds: Int {
        didSet { UserDefaults.standard.set(intervalSeconds, forKey: Keys.interval) }
    }
    var shuffle: Bool {
        didSet { UserDefaults.standard.set(shuffle, forKey: Keys.shuffle) }
    }
    /// Where the photos come from: this iPad's own, a household frame, or a home library album.
    private(set) var source: FrameSource
    /// The chosen frame's or album's name, for the summary.
    private(set) var sourceName: String
    /// What the screen shows now, from what was chosen and what's there (FrameRules.resolve).
    private(set) var showing: FrameSource = .paintings
    /// A household frame's or a home library album's photos, read when the screen rests.
    private(set) var frameSlides: [FrameSlide] = []

    private(set) var photos: [RestingPhotoItem] = []
    private(set) var importing = false
    /// Fresh per-session seed updated whenever resting begins so each rest feels varied.
    private(set) var sessionSeed: UInt64 = UInt64.random(in: 1...UInt64.max)
    /// Moved on by each `refreshFrame`, each choice and photos turned on or off, so an older read still on its way
    /// never settles what the screen shows over a newer one.
    @ObservationIgnored private var refreshGeneration = 0

    /// The photos the resting screen shows now, in order; empty for the paintings.
    var slides: [FrameSlide] {
        switch showing {
        case .paintings: []
        case .thisDevice: photos.map { FrameSlide.file(id: $0.id, url: $0.url) }
        case .collection, .hubAlbum: frameSlides
        }
    }

    /// True when the resting screen should display photos instead of paintings.
    var isActive: Bool { !slides.isEmpty }

    /// "While resting, shows": "Paintings", "12 photos · Every 1 min", "Kitchen frame · Every 1 min".
    var summary: String {
        switch (enabled, source) {
        case (true, .collection), (true, .hubAlbum):
            return sourceName.isEmpty ? RestingPhotoRules.summary(enabled: true, count: frameSlides.count, intervalSeconds: intervalSeconds)
                : "\(sourceName) · Every \(RestingPhotoRules.formatInterval(intervalSeconds))"
        case (true, .paintings), (false, _):
            return "Paintings"
        default:
            return RestingPhotoRules.summary(enabled: enabled, count: photos.count, intervalSeconds: intervalSeconds)
        }
    }

    private let folder: URL

    init(folder: URL? = nil) {
        let defaults = UserDefaults.standard
        self.enabled = defaults.bool(forKey: Keys.enabled)
        let savedInterval = defaults.integer(forKey: Keys.interval)
        self.intervalSeconds = RestingPhotoRules.intervalOptions.contains(savedInterval)
            ? savedInterval : RestingPhotoRules.defaultIntervalSeconds
        if defaults.object(forKey: Keys.shuffle) != nil {
            self.shuffle = defaults.bool(forKey: Keys.shuffle)
        } else {
            self.shuffle = true
        }
        self.source = FrameSource(stored: defaults.string(forKey: Keys.source))
        self.sourceName = defaults.string(forKey: Keys.sourceName) ?? ""
        if let folder {
            self.folder = folder
        } else {
            self.folder = AppStorage.restingPhotos
        }
        reloadList()
    }

    func accessChanged() {
        refreshGeneration &+= 1
        frameSlides.removeAll()
        showing = .paintings
    }

    func newSession() {
        sessionSeed = UInt64.random(in: 1...UInt64.max)
    }

    // MARK: Where the photos come from

    /// Chooses where the photos come from (and turns photos on): this iPad's own, a household frame, or a home
    /// library album, with the name to show for it.
    func choose(_ option: FrameOption) {
        refreshGeneration &+= 1
        source = option.source
        sourceName = option.source == .thisDevice ? "" : option.title
        UserDefaults.standard.set(source.stored, forKey: Keys.source)
        UserDefaults.standard.set(sourceName, forKey: Keys.sourceName)
        frameSlides = []
        enabled = true
        settleWithoutFrame()
    }

    /// What "Photos from" offers: this iPad's photos; each household frame (with Photos on); each home library album
    /// (only when the household has a home hub this screen can reach). A phones-only household never sees an album.
    func options(_ store: HomeStore) async -> [FrameOption] {
        let thisDevice = "Photos on this \(UIDevice.current.model)"
        var out = [FrameOption(source: .thisDevice, title: thisDevice)]
        if store.photosEnabled {
            let frames = (try? await store.read { try await $0.photoCollections(PhotoCollectionsFilter(kind: .frame)) }) ?? []
            out += frames.map { FrameOption(source: .collection($0.id), title: $0.title) }
        }
        if store.hubReady, let albums = try? await store.hubAlbums() {
            out += albums.map { FrameOption(source: .hubAlbum($0.id), title: HubWords.albumSource($0.name)) }
        }
        // A choice no longer offered stays listed while it's chosen, so the picker shows what's kept (but no home
        // library album once the household has no home hub).
        return FrameRules.options(out, keeping: source, named: sourceName, hasHub: store.hasHub, thisDevice: thisDevice)
    }

    /// Reads the chosen frame's or album's photos, and settles what the screen shows: called as the screen rests.
    /// A choice made, photos turned on or off, or a newer read begun while this one waits leaves what it read unused.
    func refreshFrame(_ store: HomeStore) async {
        refreshGeneration &+= 1
        let generation = refreshGeneration
        var frames: Set<RowID> = []
        if case .collection = source, store.photosEnabled {
            let list = (try? await store.read { try await $0.photoCollections(PhotoCollectionsFilter(kind: .frame)) }) ?? []
            frames = Set(list.map(\.id))
        }
        guard generation == refreshGeneration else { return }
        let next = FrameRules.resolve(source, enabled: enabled, frameCollections: frames, hubReady: store.hubReady, localCount: photos.count)
        var slides: [FrameSlide] = []
        switch next {
        case .collection(let id):
            if let page = try? await store.read({ try await $0.photoCollection(id) }) {
                var files: [RowID: URL] = [:]
                for pick in page.picks {
                    if let file = pick.file, let url = await store.photoFileURL(file) { files[file] = url }
                }
                slides = Array(FrameRules.slides(page.picks, files: files, hubReady: store.hubReady).prefix(RestingPhotoRules.maxPhotos))
            }
        case .hubAlbum(let album):
            let feed = try? await store.hubFeed(album: album)
            slides = (feed?.assets ?? []).prefix(FrameRules.maxHubSlides).map { FrameSlide.hub(assetId: $0.assetId) }
        default:
            break
        }
        guard generation == refreshGeneration else { return }
        frameSlides = slides
        // A frame or album with nothing to show yet leaves the calm clock on this iPad's photos or the paintings.
        if next.isFrame && slides.isEmpty {
            settleWithoutFrame()
        } else {
            showing = next
        }
    }

    /// Settles what the screen shows from this iPad's own photos alone (a frame or album waits for `refreshFrame`).
    private func settleWithoutFrame() {
        showing = FrameRules.resolve(source.isFrame ? .thisDevice : source, enabled: enabled, frameCollections: [], hubReady: false,
                                     localCount: photos.count)
    }

    func reloadList() {
        let fm = FileManager.default
        guard let urls = try? fm.contentsOfDirectory(
            at: folder,
            includingPropertiesForKeys: [.creationDateKey],
            options: [.skipsHiddenFiles]
        ) else {
            photos = []
            if !source.isFrame || frameSlides.isEmpty { settleWithoutFrame() }
            return
        }
        photos = urls
            .filter { $0.pathExtension.lowercased() == "jpg" || $0.pathExtension.lowercased() == "jpeg" }
            .sorted { $0.lastPathComponent < $1.lastPathComponent }
            .map { RestingPhotoItem(id: $0.lastPathComponent, url: $0) }
        if !source.isFrame || frameSlides.isEmpty { settleWithoutFrame() }
    }

    /// Imports selected `PhotosPickerItem`s, downscaling each off the main actor into `folder`.
    func importPickerItems(_ items: [PhotosPickerItem]) async {
        guard !items.isEmpty else { return }
        importing = true
        defer { importing = false }
        let remaining = max(0, RestingPhotoRules.maxPhotos - photos.count)
        let slice = Array(items.prefix(remaining))
        let targetFolder = folder
        var addedAny = false
        for item in slice {
            guard let raw = try? await item.loadTransferable(type: Data.self) else { continue }
            let saved = await Task.detached(priority: .utility) { () -> Bool in
                Self.saveDownscaledJpeg(data: raw, into: targetFolder)
            }.value
            if saved { addedAny = true }
        }
        reloadList()
        if addedAny && !enabled {
            enabled = true
        }
    }

    func remove(_ item: RestingPhotoItem) {
        try? FileManager.default.removeItem(at: item.url)
        reloadList()
    }

    func removeAll() {
        for p in photos {
            try? FileManager.default.removeItem(at: p.url)
        }
        reloadList()
    }

    /// Decodes `url` off the main actor for smooth resting-screen display without stalling UI.
    nonisolated static func loadImage(at url: URL) -> UIImage? {
        UIImage(contentsOfFile: url.path)
    }

    private nonisolated static func saveDownscaledJpeg(data: Data, into folder: URL) -> Bool {
        guard let image = UIImage(data: data) else { return false }
        let fm = FileManager.default
        try? fm.createDirectory(at: folder, withIntermediateDirectories: true)
        let size = image.size
        let maxSide = RestingPhotoRules.maxLongestSide
        let scale = min(1, maxSide / max(size.width, size.height, 1))
        let target = CGSize(width: max(1, (size.width * scale).rounded()), height: max(1, (size.height * scale).rounded()))
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        let rendered = UIGraphicsImageRenderer(size: target, format: format).image { _ in
            image.draw(in: CGRect(origin: .zero, size: target))
        }
        guard let jpeg = rendered.jpegData(compressionQuality: RestingPhotoRules.jpegQuality) else { return false }
        let stamp = Int64(Date().timeIntervalSince1970 * 1000)
        let name = "\(stamp)-\(UUID().uuidString.prefix(8)).jpg"
        let dest = folder.appendingPathComponent(name)
        do {
            try jpeg.write(to: dest, options: .atomic)
            return true
        } catch {
            return false
        }
    }
}

// MARK: On-screen Family Screen sheet (opened from long-press on clock -> Photo frame)

struct ScreenRestingPhotosSheet: View {
    @Environment(\.screenMetrics) private var m
    @Environment(HomeStore.self) private var store
    @State private var pickerItems: [PhotosPickerItem] = []
    @State private var confirmingClear = false
    /// "Photos from": this iPad, each household frame, each home library album.
    @State private var options: [FrameOption] = []
    /// Where this screen finds the household's home hub at home, as typed here.
    @State private var hubAddress = ""
    private var model: ScreenModel { .shared }
    private var photos: RestingPhotosStore { .shared }

    var body: some View {
        ScreenSheetFrame(title: "Resting screen photos", full: false, middle: true, width: min(m.p(980), m.size.width - m.p(60))) {
            ScrollView {
                VStack(alignment: .leading, spacing: m.p(22)) {
                    Text("Show family photos while this screen rests: photos added here stay only on this iPad, or show a frame the family picks together. Night mode always stays dim and dark.")
                        .font(.screen(22, .regular, m)).foregroundStyle(Palette.ink2)

                    Toggle(isOn: Binding(get: { photos.enabled }, set: { photos.enabled = $0 })) {
                        Text("Show photos while resting").font(.screen(25, .semibold, m)).foregroundStyle(Palette.ink)
                    }
                    .tint(Palette.ink)

                    VStack(alignment: .leading, spacing: m.p(10)) {
                        Text("Change photo every").font(.screen(21, .semibold, m)).foregroundStyle(Palette.ink2)
                        HStack(spacing: m.p(12)) {
                            ForEach(RestingPhotoRules.intervalOptions, id: \.self) { secs in
                                let active = photos.intervalSeconds == secs
                                Button {
                                    model.touched()
                                    photos.intervalSeconds = secs
                                } label: {
                                    Text(RestingPhotoRules.formatInterval(secs))
                                        .font(.screen(21, .semibold, m))
                                        .foregroundStyle(active ? Palette.sheet : Palette.ink)
                                        .padding(.horizontal, m.p(22)).frame(minHeight: m.p(52))
                                        .background(Capsule().fill(active ? Palette.ink : Palette.row))
                                        .overlay(Capsule().strokeBorder(Palette.hairline, lineWidth: active ? 0 : 1.5))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }

                    Toggle(isOn: Binding(get: { photos.shuffle }, set: { photos.shuffle = $0 })) {
                        Text("Shuffle order").font(.screen(23, .medium, m)).foregroundStyle(Palette.ink)
                    }
                    .tint(Palette.ink)

                    // Only when there's more than this iPad's own to choose from: a household frame, or a home
                    // library album when the household has a home hub.
                    if options.count > 1 {
                        VStack(alignment: .leading, spacing: m.p(10)) {
                            Text("Photos from").font(.screen(21, .semibold, m)).foregroundStyle(Palette.ink2)
                            ScrollView(.horizontal, showsIndicators: false) {
                                HStack(spacing: m.p(12)) {
                                    ForEach(options) { option in
                                        let active = photos.source == option.source
                                        Button {
                                            model.touched()
                                            photos.choose(option)
                                        } label: {
                                            Text(option.title)
                                                .font(.screen(21, .semibold, m))
                                                .foregroundStyle(active ? Palette.sheet : Palette.ink)
                                                .padding(.horizontal, m.p(22)).frame(minHeight: m.p(52))
                                                .background(Capsule().fill(active ? Palette.ink : Palette.row))
                                                .overlay(Capsule().strokeBorder(Palette.hairline, lineWidth: active ? 0 : 1.5))
                                        }
                                        .buttonStyle(.plain)
                                        .accessibilityAddTraits(active ? .isSelected : [])
                                    }
                                }
                            }
                        }
                    }

                    // The household's home hub, when it has one: where this screen finds its photo library.
                    if let hub = store.hub {
                        VStack(alignment: .leading, spacing: m.p(10)) {
                            Text(HubWords.localAddress).font(.screen(21, .semibold, m)).foregroundStyle(Palette.ink2)
                            TextField(HubWords.addressExample, text: $hubAddress)
                                .font(.screen(22, .regular, m))
                                .foregroundStyle(Palette.ink)
                                .keyboardType(.URL)
                                .textContentType(.URL)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .submitLabel(.done)
                                .padding(.horizontal, m.p(18)).frame(minHeight: m.p(56))
                                .background(RoundedRectangle(cornerRadius: m.p(14), style: .continuous).fill(Palette.row))
                                .overlay(RoundedRectangle(cornerRadius: m.p(14), style: .continuous).strokeBorder(Palette.hairline, lineWidth: 1.5))
                                .onSubmit {
                                    model.touched()
                                    hubAddress = store.setHubAddress(hubAddress, for: hub.device) ?? ""
                                    Task { options = await photos.options(store) }
                                }
                                .accessibilityLabel(HubWords.localAddress)
                            Text(HubWords.addressFooter(device: UIDevice.current.model))
                                .font(.screen(19, .regular, m)).foregroundStyle(Palette.ink2)
                        }
                    }

                    if photos.source == .thisDevice || photos.source == .paintings {
                    // Read here, not in the picker's label (a closure that isn't the main actor's).
                    let isImporting = photos.importing
                    HStack(spacing: m.p(14)) {
                        PhotosPicker(
                            selection: $pickerItems,
                            maxSelectionCount: max(1, min(50, RestingPhotoRules.maxPhotos - photos.photos.count)),
                            matching: .images
                        ) {
                            Label(isImporting ? "Adding photos…" : "Add photos", systemImage: "photo.badge.plus")
                                .font(.screen(23, .semibold, m))
                                .foregroundStyle(Palette.fixedInk)
                                .padding(.horizontal, m.p(26)).frame(minHeight: m.p(60))
                                .background(Capsule().fill(SunUse.mainButton.colour))
                        }
                        .disabled(isImporting || photos.photos.count >= RestingPhotoRules.maxPhotos)

                        if !photos.photos.isEmpty {
                            Button("Remove all") { confirmingClear = true }
                                .font(.screen(21, .semibold, m))
                                .foregroundStyle(Palette.error)
                                .padding(.horizontal, m.p(20)).frame(minHeight: m.p(60))
                                .background(Capsule().strokeBorder(Palette.error.opacity(0.45), lineWidth: 1.5))
                                .buttonStyle(.plain)
                        }
                        Spacer()
                        Text("\(photos.photos.count) \(photos.photos.count == 1 ? "photo" : "photos")")
                            .font(.screen(21, .medium, m)).foregroundStyle(Palette.ink2)
                    }

                    if !photos.photos.isEmpty {
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: m.p(110), maximum: m.p(140)), spacing: m.p(12))], spacing: m.p(12)) {
                            ForEach(photos.photos) { item in
                                RestingPhotoThumb(item: item, side: m.p(120)) {
                                    model.touched()
                                    photos.remove(item)
                                }
                            }
                        }
                        .padding(.top, m.p(4))
                    }
                    }

                    HStack {
                        Spacer()
                        Button("Done") { model.sheet = nil }.buttonStyle(.screenMain)
                    }
                    .padding(.top, m.p(8))
                }
            }
            .frame(maxHeight: m.size.height * 0.72)
        }
        .onChange(of: pickerItems) { _, newItems in
            guard !newItems.isEmpty else { return }
            let chosen = newItems
            pickerItems = []
            Task { await photos.importPickerItems(chosen) }
        }
        .task(id: store.revision) { options = await photos.options(store) }
        .onAppear { hubAddress = store.hub?.address ?? "" }
        .confirmationDialog("Remove all resting photos from this iPad?", isPresented: $confirmingClear, titleVisibility: .visible) {
            Button("Remove all", role: .destructive) { photos.removeAll() }
            Button("Cancel", role: .cancel) {}
        }
    }
}

// MARK: Settings -> Devices -> This device page

struct RestingPhotosSettingsPage: View {
    @Environment(HomeStore.self) private var store
    @State private var pickerItems: [PhotosPickerItem] = []
    @State private var confirmingClear = false
    /// "Photos from": this iPhone or iPad, each household frame, each home library album.
    @State private var options: [FrameOption] = []
    private var photos: RestingPhotosStore { .shared }
    /// "iPhone" or "iPad", for "this iPhone".
    private var here: String { UIDevice.current.model }

    var body: some View {
        List {
            Section {
                Toggle(isOn: Binding(get: { photos.enabled }, set: { photos.enabled = $0 })) {
                    Text("Show photos while resting").hfText(.item).foregroundStyle(Palette.ink)
                }
                .tint(Palette.ink)
                .listRowBackground(Palette.row)

                Picker(selection: Binding(get: { photos.intervalSeconds }, set: { photos.intervalSeconds = $0 })) {
                    ForEach(RestingPhotoRules.intervalOptions, id: \.self) { secs in
                        Text(RestingPhotoRules.formatInterval(secs)).tag(secs)
                    }
                } label: {
                    Text("Change photo every").hfText(.item).foregroundStyle(Palette.ink)
                }
                .tint(Palette.ink2)
                .listRowBackground(Palette.row)

                Toggle(isOn: Binding(get: { photos.shuffle }, set: { photos.shuffle = $0 })) {
                    Text("Shuffle order").hfText(.item).foregroundStyle(Palette.ink)
                }
                .tint(Palette.ink)
                .listRowBackground(Palette.row)

                // Only when there's more than this device's own to choose from: a household frame, or a home library
                // album when the household has a home hub.
                if options.count > 1 {
                    // A choice no longer listed (a home library album with no home hub) shows as what the screen
                    // falls back to: this iPhone's or iPad's own photos.
                    Picker(selection: Binding(get: {
                        options.contains(where: { $0.source == photos.source }) ? photos.source.stored : FrameSource.thisDevice.stored
                    }, set: { word in
                        if let option = options.first(where: { $0.source.stored == word }) { photos.choose(option) }
                    })) {
                        ForEach(options) { option in Text(option.title).tag(option.source.stored) }
                    } label: {
                        Text("Photos from").hfText(.item).foregroundStyle(Palette.ink)
                    }
                    .tint(Palette.ink2)
                    .listRowBackground(Palette.row)
                }
            } footer: {
                Text("Photos added here stay only on this \(here). A frame the family picks together comes from their phones. With none, the resting screen shows the house paintings. Night mode always stays dark.")
                    .hfText(.small).foregroundStyle(Palette.ink2)
            }

            if photos.source == .thisDevice || photos.source == .paintings {
            // Read here, not in the picker's label (a closure that isn't the main actor's).
            let isImporting = photos.importing
            Section {
                PhotosPicker(
                    selection: $pickerItems,
                    maxSelectionCount: max(1, min(50, RestingPhotoRules.maxPhotos - photos.photos.count)),
                    matching: .images
                ) {
                    Label(isImporting ? "Adding photos…" : "Add photos from library", systemImage: "photo.badge.plus")
                        .hfText(.item).foregroundStyle(Palette.ink)
                }
                .disabled(isImporting || photos.photos.count >= RestingPhotoRules.maxPhotos)
                .listRowBackground(Palette.row)

                if !photos.photos.isEmpty {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 84, maximum: 110), spacing: 10)], spacing: 10) {
                        ForEach(photos.photos) { item in
                            RestingPhotoThumb(item: item, side: 92) { photos.remove(item) }
                        }
                    }
                    .padding(.vertical, 6)
                    .listRowBackground(Palette.row)

                    Button(role: .destructive) { confirmingClear = true } label: {
                        Text("Remove all photos").frame(maxWidth: .infinity)
                    }
                    .listRowBackground(Palette.row)
                }
            } header: {
                FormHeading(photos.photos.isEmpty ? "Photos on this \(here)" : "Photos on this \(here) (\(photos.photos.count))")
            }
            }
        }
        .paperList()
        .navigationTitle("Resting photos")
        .navigationBarTitleDisplayMode(.inline)
        .onChange(of: pickerItems) { _, newItems in
            guard !newItems.isEmpty else { return }
            let chosen = newItems
            pickerItems = []
            Task { await photos.importPickerItems(chosen) }
        }
        .task(id: store.revision) { options = await photos.options(store) }
        .confirmationDialog("Remove all resting photos from this \(here)?", isPresented: $confirmingClear, titleVisibility: .visible) {
            Button("Remove all", role: .destructive) { photos.removeAll() }
            Button("Cancel", role: .cancel) {}
        }
    }
}

private struct RestingPhotoThumb: View {
    let item: RestingPhotoItem
    let side: CGFloat
    let onRemove: () -> Void
    @State private var image: UIImage?

    var body: some View {
        ZStack(alignment: .topTrailing) {
            Group {
                if let image {
                    Image(uiImage: image).resizable().scaledToFill()
                } else {
                    Rectangle().fill(Palette.hairline.opacity(0.4))
                }
            }
            .frame(width: side, height: side)
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))

            Button(action: onRemove) {
                Image(systemName: "xmark.circle.fill")
                    .font(.system(size: 22))
                    .foregroundStyle(.white, Color.black.opacity(0.65))
                    .padding(4)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Remove photo")
        }
        .task(id: item.url) {
            let url = item.url
            image = await Task.detached(priority: .utility) {
                RestingPhotosStore.loadImage(at: url)
            }.value
        }
    }
}
