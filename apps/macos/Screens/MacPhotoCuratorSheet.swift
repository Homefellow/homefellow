import AppKit
import SwiftUI
import UniformTypeIdentifiers

// Curate a folder (docs/app.md, "26. Photos"): a folder of photos on this Mac, a camera's card or a trip's (chosen,
// dropped here, or photos dropped one by one), looked through on this Mac alone with the system's Vision
// (Core/PhotoCurator.swift): the first 300 at most, "Looking through 18 of 64 photos…". All photos, Group shots, With
// people or Scenery; Hide similar shots keeps the best of each moment; Best shots or Newest first. The ones chosen
// go into the collection as small proofs, like any photo added ("Add 4 to 2026 holiday cards"), saved in one change.
// Nothing leaves this Mac but the proofs.

/// A photo file being curated: where it is, the order it was found in, and when it was taken.
struct MacCuratedFile: Identifiable, Hashable, Sendable {
    let url: URL
    let order: Int
    let date: Date?

    var id: String { url.path }
}

struct MacPhotoCuratorSheet: View {
    let store: HomeStore
    let collection: PhotoCollection
    /// After adding: what happened, for the note.
    let onAdded: (PhotoPicksAdded) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var files: [MacCuratedFile] = []
    @State private var folderName = ""
    /// The folder had more photos than are looked through at once.
    @State private var more = false
    @State private var scanning = false
    /// Moves on with each folder opened, so each is looked through.
    @State private var opened = 0
    @State private var curation = PhotoCurationModel(sort: .bestShots)
    /// The photos chosen, by path, in the order they were chosen.
    @State private var chosen: [String] = []
    @State private var dropTargeted = false
    /// Adding the chosen photos now, and how far it has come.
    @State private var adding: PhotoCurationProgress?
    @State private var note: String?
    /// The folder chosen, read through its security scope while the sheet is open.
    @State private var scoped: URL?

    /// How many more photos the collection holds.
    private var room: Int { max(0, PhotoLimits.maxPicks - collection.pickCount) }

    var body: some View {
        let shown = arranged()
        return MacModalSheet(PhotosWords.curateTitle, subtitle: line, width: 780, height: 680, close: { if adding == nil { dismiss() } }) {
            if !files.isEmpty {
                Button(PhotosWords.chooseAnother) { chooseFolder() }
                    .buttonStyle(.macPush)
                    .disabled(adding != nil)
            }
        } content: {
            if let note {
                Text(note)
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink2)
            }

            if files.isEmpty {
                dropZone
            } else {
                controls
                ScrollView {
                    if shown.isEmpty, !curation.isLooking {
                        Text(PhotosWords.noneShown(curation.filter))
                            .macText(.heading)
                            .foregroundStyle(MacPalette.ink2)
                            .frame(maxWidth: .infinity, minHeight: 160)
                    }
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 120, maximum: 170), spacing: MacSpace.s)], spacing: MacSpace.s) {
                        ForEach(shown) { f in
                            tile(f)
                        }
                    }
                    .padding(2)
                }
                .overlay {
                    if dropTargeted {
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .strokeBorder(MacPalette.ink, style: StrokeStyle(lineWidth: 2, dash: [8, 6]))
                            .allowsHitTesting(false)
                    }
                }
            }

        } foot: {
            // How many are chosen (or how far adding has got) at the leading edge; Cancel and the sun trailing.
            MacSheetFoot(leading: {
                Text(footerLine)
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink2)
            }, cancel: adding == nil ? { dismiss() } : nil, main: {
                (PhotosWords.addChosen(chosen.count, to: collection.title), !(chosen.isEmpty || adding != nil), { Task { await add(in: shown) } })
            })
        }
        .dropDestination(for: URL.self) { urls, _ in
            guard adding == nil, !urls.isEmpty else { return false }
            Task { await open(urls) }
            return true
        } isTargeted: { targeted in
            dropTargeted = targeted && adding == nil
        }
        .task(id: opened) {
            await curation.look(at: files.map { (id: $0.id, url: $0.url) })
        }
        .onDisappear(perform: release)
    }

    // MARK: Parts

    /// Under the title: what's being done, or the folder and how many photos it has.
    private var line: String {
        if scanning { return "Catching up…" }
        if let progress = curation.progress { return PhotosWords.lookingThrough(progress) }
        if !files.isEmpty { return PhotosWords.folderLine(folderName, count: files.count, more: more) }
        return collection.title
    }

    private var footerLine: String {
        if let adding { return adding.total > 1 ? ShareWords.adding(adding.done, of: adding.total) : "Adding…" }
        if chosen.isEmpty || chosen.count >= room { return PhotosWords.room(room) }
        return PhotosWords.chosen(chosen.count)
    }

    private var dropZone: some View {
        VStack(spacing: MacSpace.s) {
            Image(systemName: "folder.badge.plus")
                .font(.system(size: MacSpace.xl))
                .foregroundStyle(MacPalette.ink2)
            Text(PhotosWords.dropFolder)
                .macText(.heading)
                .foregroundStyle(MacPalette.ink2)
            Button(PhotosWords.chooseFolder) { chooseFolder() }
                .buttonStyle(.macPrimary)
                .disabled(scanning)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .strokeBorder(dropTargeted ? MacPalette.ink : MacPalette.ink.opacity(MacFieldBox.edge), style: StrokeStyle(lineWidth: 2, dash: [8, 6]))
        )
    }

    /// All photos, Group shots, With people or Scenery; Hide similar shots; Best shots or Newest.
    private var controls: some View {
        HStack(spacing: MacSpace.s) {
            MacSegmented(options: PhotoCurationFilter.allCases.map { ($0, PhotosWords.filter($0)) }, selection: $curation.filter,
                         name: PhotosWords.show)
            HStack(spacing: MacSpace.xs) {
                Toggle(PhotosWords.hideSimilar, isOn: $curation.hideSimilar).macSwitch()
                Text(PhotosWords.hideSimilar).macText(.body).foregroundStyle(MacPalette.ink)
            }
            Spacer()
            MacSegmented(options: [PhotoCurationSort.bestShots, .newest].map { ($0, PhotosWords.order($0)) }, selection: $curation.sort,
                         name: "Order")
        }
    }

    private func tile(_ f: MacCuratedFile) -> some View {
        let on = chosen.contains(f.id)
        let full = !on && chosen.count >= room
        return Button {
            if let i = chosen.firstIndex(of: f.id) {
                chosen.remove(at: i)
            } else if chosen.count < room {
                chosen.append(f.id)
            }
        } label: {
            Color.clear
                .aspectRatio(1, contentMode: .fit)
                .overlay { MacFileThumbnail(url: f.url, pixels: 280) }
                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .strokeBorder(on ? MacPalette.ink : MacPalette.hairline, lineWidth: on ? 3 : 1))
                .overlay(alignment: .topTrailing) {
                    Image(systemName: on ? "checkmark.circle.fill" : "circle")
                        .font(.mac(.lead))
                        .foregroundStyle(MacPalette.cream)
                        .shadow(radius: 2)
                        .padding(MacSpace.xxs)
                }
                .opacity(full ? 0.5 : 1)
                .contentShape(Rectangle())
        }
        .buttonStyle(.macTileHover(.rounded(8)))
        .disabled(full || adding != nil)
        .help(f.url.lastPathComponent)
        .accessibilityLabel(f.url.lastPathComponent)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    /// The files in the order chosen, less those Show leaves out.
    private func arranged() -> [MacCuratedFile] {
        let byID = Dictionary(files.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        return curation.arranged(files.map { CuratedPhoto(id: $0.id, order: $0.order, date: $0.date) }).compactMap { byID[$0.id] }
    }

    // MARK: Choosing a folder

    private func chooseFolder() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.prompt = "Choose"
        panel.begin { response in
            guard response == .OK, let url = panel.url else { return }
            Task { @MainActor in await open([url]) }
        }
    }

    /// Opens a folder (its photos, and those in the folders inside it), or the photos dropped, at most 300 at once.
    private func open(_ urls: [URL]) async {
        guard adding == nil else { return }
        release()
        scanning = true
        defer { scanning = false }
        note = nil
        let folder = urls.first { url in url.hasDirectoryPath || (try? url.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory == true }
        let found: [URL]
        let past: Bool
        let name: String
        if let folder {
            if folder.startAccessingSecurityScopedResource() { scoped = folder }
            let read = await Task.detached(priority: .userInitiated) { PhotoCurator.photos(inFolder: folder) }.value
            found = read.urls
            past = read.more
            name = folder.lastPathComponent
        } else {
            let photos = urls.filter(PhotoInput.isPhoto)
            found = Array(photos.prefix(PhotoCurator.folderLimit))
            past = photos.count > PhotoCurator.folderLimit
            name = PhotosWords.droppedPhotos
        }
        let urlsFound = found
        let dated = await Task.detached(priority: .userInitiated) { () -> [MacCuratedFile] in
            urlsFound.enumerated().map { MacCuratedFile(url: $0.element, order: $0.offset, date: PhotoCurator.takenAt($0.element)) }
        }.value
        let filter = curation.filter, hide = curation.hideSimilar, sort = curation.sort
        curation = PhotoCurationModel(sort: sort)
        curation.filter = filter
        curation.hideSimilar = hide
        chosen = []
        files = dated
        more = past
        folderName = name
        opened += 1
        if dated.isEmpty { note = PhotosWords.noPhotosInFolder }
    }

    private func release() {
        scoped?.stopAccessingSecurityScopedResource()
        scoped = nil
    }

    // MARK: Adding

    /// Adds the chosen photos, the best first as they're shown, each made a small proof ("Adding 3 of 8…"), in one
    /// change.
    private func add(in shown: [MacCuratedFile]) async {
        let picked = shown.filter { chosen.contains($0.id) } + files.filter { f in chosen.contains(f.id) && !shown.contains(f) }
        guard !picked.isEmpty else { return }
        adding = PhotoCurationProgress(done: 0, total: picked.count)
        let result = await store.addPhotoPicks(picked.map { PhotoInput.file($0.url) }, to: store.photoDestination(collection)) { done, total in
            adding = PhotoCurationProgress(done: done, total: total)
        }
        adding = nil
        if result.added > 0 || result.already > 0 {
            onAdded(result)
            dismiss()
        } else {
            note = PhotosWords.added(result)
        }
    }
}

/// The small pictures of photo files on this Mac, drawn once and kept.
private let macFileThumbnails: NSCache<NSString, PhotoThumb> = {
    let c = NSCache<NSString, PhotoThumb>()
    c.countLimit = 320
    return c
}()

/// A photo file on this Mac drawn small (off the main thread, kept), or a quiet stand-in while it's drawn.
struct MacFileThumbnail: View {
    let url: URL
    let pixels: Int

    @State private var image: CGImage?

    var body: some View {
        ZStack {
            if let image {
                Image(decorative: image, scale: 1)
                    .resizable()
                    .scaledToFill()
                    .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity)
            } else {
                Rectangle().fill(MacPalette.paper)
                Image(systemName: "photo")
                    .font(.mac(.lead))
                    .foregroundStyle(MacPalette.ink2)
            }
        }
        .clipped()
        .task(id: "\(url.path)|\(pixels)") {
            let key = "\(url.path)|\(pixels)" as NSString
            if let kept = macFileThumbnails.object(forKey: key) {
                image = kept.image
                return
            }
            let file = url, side = pixels
            let made = await Task.detached(priority: .utility) { () -> PhotoThumb? in
                PhotosProof.thumbnail(contentsOf: file, pixels: side).map { PhotoThumb($0) }
            }.value
            guard let made else { return }
            macFileThumbnails.setObject(made, forKey: key)
            image = made.image
        }
    }
}
