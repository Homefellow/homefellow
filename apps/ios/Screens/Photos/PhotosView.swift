import SwiftUI

// Photos (pushed from Home when it's on in Household apps): the family's shared photo picks, by kind (Holiday cards,
// Collections, Frames), each with its cover and "2026 · 12 photos · 9 likes". A grown-up makes a collection (`+`).
// On an iPad the collection opens beside the list; on an iPhone it's pushed. On a family screen or the household's
// shared device only the frames show, and nothing changes.

struct PhotosView: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.horizontalSizeClass) private var sizeClass
    @State private var collections: [PhotoCollection] = []
    @State private var loaded = false
    /// On an iPad: the collection beside the list.
    @State private var selectedID: RowID?
    /// The make sheet, for a kind.
    @State private var making: PhotoCollectionKind?
    @State private var failure: String?
    /// On an iPad: the home library beside the list, in place of a collection.
    @State private var libraryShown = false
    /// From a collection's long-press menu.
    @State private var editingCollection: PhotoCollection?
    @State private var removingCollection: PhotoCollection?

    private var canManage: Bool { store.canManagePhotos }
    private var isTwoPane: Bool { sizeClass == .regular }
    private var shownID: RowID? { selectedID ?? collections.first?.id }
    /// The home library is offered: the household has a home hub this device knows where to find, and this isn't a
    /// family screen or the household's shared device. Never in a phones-only household.
    private var offersLibrary: Bool { store.hubReady && !store.photosOnlyFrames }

    var body: some View {
        Group {
            if isTwoPane, loaded, collections.isEmpty, !offersLibrary {
                // Nothing to list yet: the empty state alone, across the place, rather than a bare column beside it.
                EmptyPlace(symbol: "photo.on.rectangle.angled", words: emptyWords) { startButtons }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Palette.paper.ignoresSafeArea())
            } else if isTwoPane {
                PersonalSplit(title: PhotosWords.title, selection: libraryShown ? "library" : selectedID) {
                    list
                } detail: {
                    if libraryShown && offersLibrary {
                        HubLibraryView(embedded: true)
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    } else if let id = shownID {
                        PhotoCollectionView(collectionID: id, embedded: true)
                            .id(id)
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    } else {
                        // The one empty state, in the detail: the column stays quiet.
                        Group {
                            if loaded { EmptyPlace(symbol: "photo.on.rectangle.angled", words: emptyWords) { startButtons } }
                        }
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .background(Palette.paper)
                    }
                }
            } else {
                list
            }
        }
        // The page's name as the large Gloock title on every width, as a list's page has it (never a small
        // centred word over the detail).
        .navigationTitle(PhotosWords.title)
        .navigationBarTitleDisplayMode(isTwoPane ? .inline : .large)
        .toolbar {
            if canManage, !collections.isEmpty {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { making = .collection } label: { Image(systemName: "plus") }
                        .accessibilityLabel(PhotosWords.newCollection)
                        .keyboardShortcut("n", modifiers: .command)
                }
            }
        }
        .task(id: "\(store.revision)|\(store.photosVersion)") { await load() }
        .task {
            if PhotosLook.take(.new), canManage { making = .holidayCard }
        }
        .sheet(item: $editingCollection) { c in
            PhotoCollectionEditorSheet(editing: c) { _ in router.show("Saved") }
        }
        .confirmationDialog(removingCollection.map { "Remove \($0.title)?" } ?? "", isPresented: Binding(
            get: { removingCollection != nil },
            set: { if !$0 { removingCollection = nil } }
        ), titleVisibility: .visible, presenting: removingCollection) { c in
            Button("Remove", role: .destructive) { Task { await remove(c) } }
            Button("Cancel", role: .cancel) {}
        }
        .sheet(item: $making) { kind in
            PhotoCollectionEditorSheet(editing: nil, kind: kind) { id in
                if isTwoPane { libraryShown = false; selectedID = id } else { router.push(.photoCollection(PhotoCollectionRoute(id: id))) }
                router.show("Made")
            }
        }
    }

    private func remove(_ c: PhotoCollection) async {
        let id = c.id
        do {
            let done = try await store.change { try await $0.removePhotoCollection(c) }
            if selectedID == id { selectedID = nil }
            let entry = done.entry
            router.show("Removed \(c.title)", undo: { await store.undo(entry) })
        } catch {
            router.show(PhotosWords.saveFailed(error))
        }
        removingCollection = nil
    }

    /// The ways to start, under the empty state: a holiday card as the main button, a collection as a quiet one.
    @ViewBuilder private var startButtons: some View {
        if canManage {
            // The sun for the first, the other as plain ink words under it: one primary, not two buttons of
            // different widths and kinds stacked.
            VStack(spacing: Space.xs) {
                Button(PhotosWords.kind(.holidayCard)) { making = .holidayCard }.buttonStyle(.main)
                Button(PhotosWords.newCollection) { making = .collection }.plainWords()
            }
            .frame(maxWidth: 280)
        }
    }

    private var emptyWords: String { store.photosOnlyFrames ? PhotosWords.noFrames : PhotosWords.noCollections }

    // MARK: The list

    private var list: some View {
        // From medium up the system's selection (arrow keys, focus, VoiceOver's "selected"), drawn as the ink wash.
        List(selection: isTwoPane ? Binding(get: { libraryShown && offersLibrary ? PhotosPick.library : shownID.map(PhotosPick.collection) },
                                            set: { pick in
                                                switch pick {
                                                case .collection(let id): libraryShown = false; selectedID = id
                                                case .library: libraryShown = true
                                                case nil: break
                                                }
                                            }) : .constant(nil)) {
            if loaded && collections.isEmpty && !isTwoPane {
                Section {
                    EmptyPlace(symbol: "photo.on.rectangle.angled", words: emptyWords) { startButtons }
                        // Lower on the screen, nearer its middle, not in its top third over an empty lower half.
                        .frame(maxWidth: .infinity, minHeight: 460)
                        .listRowBackground(Color.clear)
                }
            }
            ForEach(PhotosWords.grouped(collections)) { group in
                Section {
                    ForEach(group.collections) { c in
                        row(c)
                            .indexRow(selected: isTwoPane && !libraryShown && shownID == c.id, split: isTwoPane)
                    }
                } header: {
                    HomeGroupHeading(text: PhotosWords.group(group.kind))
                }
            }
            if offersLibrary {
                Section {
                    libraryRow
                        .indexRow(selected: isTwoPane && libraryShown, split: isTwoPane)
                } header: {
                    HomeGroupHeading(text: HubWords.library)
                }
            }
            if let failure {
                Section { FailedLine(text: failure) }
                    .listRowBackground(Color.clear)
            }
        }
        .paperIndex()
        .refreshable {
            await store.syncNow()
            await load()
        }
    }

    /// A collection: beside the list from medium up (chosen in the list's selection), pushed on a phone.
    @ViewBuilder private func row(_ c: PhotoCollection) -> some View {
        Group {
            if isTwoPane {
                rowFace(c).tag(PhotosPick.collection(c.id))
            } else {
                NavigationLink(value: Pushed.photoCollection(PhotoCollectionRoute(id: c.id))) { rowFace(c) }
            }
        }
        .accessibilityElement(children: .combine)
        // A collection's own menu with a long press, as the Mac's right-click.
        .contextMenu {
            if canManage {
                Button("Edit…", systemImage: "pencil") { editingCollection = c }
                Button("Remove…", systemImage: "trash", role: .destructive) { removingCollection = c }
            }
        }
    }

    private func rowFace(_ c: PhotoCollection) -> some View {
            HStack(spacing: Space.s) {
                PhotoThumbnailView(file: c.cover, side: 52)
                    .frame(width: 52, height: 52)
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                VStack(alignment: .leading, spacing: 2) {
                    Text(c.title).hfText(.item).foregroundStyle(Palette.ink)
                    Text(PhotosWords.line(c)).hfText(.body).foregroundStyle(Palette.ink2)
                }
                Spacer(minLength: Space.xs)
            }
            .frame(minHeight: Space.tapTarget)
            .padding(.vertical, Space.xxs)
            .contentShape(Rectangle())
    }

    /// The home library's row: the household's photo library on its home hub.
    @ViewBuilder private var libraryRow: some View {
        if isTwoPane {
            libraryFace.tag(PhotosPick.library).accessibilityElement(children: .combine)
        } else {
            NavigationLink(value: Pushed.hubLibrary(HubLibraryRoute())) { libraryFace }.accessibilityElement(children: .combine)
        }
    }

    private var libraryFace: some View {
            HStack(spacing: Space.s) {
                Image(systemName: "house")
                    .font(.system(size: 22))
                    .foregroundStyle(Palette.ink2)
                    .frame(width: 52, height: 52)
                    .background(Palette.paper, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                VStack(alignment: .leading, spacing: 2) {
                    Text(HubWords.library).hfText(.item).foregroundStyle(Palette.ink)
                    Text(HubWords.libraryLine).hfText(.body).foregroundStyle(Palette.ink2)
                }
                Spacer(minLength: Space.xs)
            }
            .frame(minHeight: Space.tapTarget)
            .padding(.vertical, Space.xxs)
            .contentShape(Rectangle())
    }

    // MARK: Reading

    private func load() async {
        do {
            let list = try await store.read { try await $0.photoCollections() }
            guard !Task.isCancelled else { return }
            collections = list
            failure = nil
            if let sel = selectedID, !list.contains(where: { $0.id == sel }) { selectedID = nil }
        } catch {
            guard !Task.isCancelled else { return }
            failure = PhotosWords.couldntLoad
        }
        loaded = true
    }
}

/// A household photo drawn at the size it's shown, from its proof, or a quiet stand-in while it isn't here (or is
/// kept in the photo library at home).
struct PhotoThumbnailView: View {
    let file: RowID?
    /// Its side in points, for the pixels it's drawn at.
    let side: CGFloat
    /// Kept in the photo library at home, with no proof here.
    var elsewhere = false
    /// Filling its frame (a tile), or fitted inside it (the photo large).
    var fill = true

    @Environment(HomeStore.self) private var store
    @Environment(\.displayScale) private var displayScale
    @State private var image: CGImage?

    private var pixels: Int { Int((side * displayScale).rounded(.up)) }

    var body: some View {
        ZStack {
            if let image {
                if fill {
                    Image(decorative: image, scale: 1)
                        .resizable()
                        .scaledToFill()
                        .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity)
                } else {
                    Image(decorative: image, scale: 1)
                        .resizable()
                        .scaledToFit()
                }
            } else {
                Rectangle().fill(Palette.paper)
                Image(systemName: elsewhere ? "house" : "photo")
                    .font(.system(size: min(28, max(14, side * 0.3))))
                    .foregroundStyle(Palette.ink3)
            }
        }
        .clipped()
        .accessibilityHidden(true)
        .task(id: "\(file ?? "")|\(store.photosVersion)|\(pixels)") {
            guard let file else {
                image = nil
                return
            }
            let thumbnail = await store.photoThumbnail(file, pixels: pixels)
            guard !Task.isCancelled else { return }
            image = thumbnail
        }
    }
}

#Preview {
    NavigationStack { PhotosView() }
        .environment(HomeStore.preview())
        .environment(Router())
}

/// What the Photos column has chosen from medium up: a collection, or the home library.
private enum PhotosPick: Hashable {
    case collection(RowID)
    case library
}
