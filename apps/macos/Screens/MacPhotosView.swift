import AppKit
import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

// Native macOS Photos (shown when "Photos" is on in Household apps): the family's shared photo picks, a collection
// place laid out as a split, edge to edge (MacSurface.swift, ADR 006). The index column on the paper has "Photos" and
// how much it holds at its head with the one + (New collection, for a grown-up; quiet, since Add photos is the
// place's sun), then the collections by kind (Holiday cards, Collections, Frames), each with its cover and "2026 ·
// 12 photos · 9 likes". Beside it, on the white to the window's edges, the collection: its
// photos in a grid, each with its caption and a star to like it, Most liked, Newest or Best shots, Show (All photos,
// Group shots, With people, Scenery, Hide similar shots; worked out on this Mac by Vision, Core/PhotoCurator.swift),
// "12 of 60", and Add photos: From Apple Photos… (the system's photo picker, with its own people, places, favorites
// and years), From files… (an open panel), Curate a folder… (MacPhotoCuratorSheet.swift), or photos dropped on the
// grid, each made a small proof before it's picked. A holiday card
// collection has its card list from the Address book ("18 on the 2026 card list · 2 missing an address") and Export
// card kit…, which saves the winning photos, the card list for a printing service and the greeting in a folder. A
// child's Mac picks photos and likes them; a family screen shows only frames and changes nothing.

struct MacPhotosView: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    @State private var collections: [PhotoCollection] = []
    @State private var page: PhotoCollectionPage?
    @State private var loaded = false
    /// The order, what shows, and what looking through the proofs on this Mac found.
    @State private var curation = PhotoCurationModel()
    @State private var editing: MacPhotoCollectionEditing?
    @State private var removing: PhotoCollection?
    @State private var showing: PhotoPick?
    @State private var exportingKit = false
    @State private var adding = false
    /// How far adding several has come: "Adding 3 of 8…".
    @State private var addingProgress: PhotoCurationProgress?
    @State private var dropTargeted = false
    /// The system's photo picker is open, and what was chosen in it.
    @State private var applePhotosShown = false
    @State private var destination: PhotoDestination?
    @State private var applePicked: [PhotosPickerItem] = []
    /// Curate a folder is open, for the collection shown.
    @State private var curating: PhotoCollection?
    /// The collection's card list, when it's a holiday card and the address book is on.
    @State private var cardList: [Contact]?
    @State private var failure: String?
    /// The home library shown on the right, in place of a collection.
    @State private var libraryShown = false

    private var canManage: Bool { store.canManagePhotos }
    private var canPick: Bool { store.canPickPhotos }
    /// How many more photos the collection shown holds.
    private var room: Int { max(0, PhotoLimits.maxPicks - (page?.collection.pickCount ?? 0)) }
    private var groups: [PhotoCollectionGroup] { PhotosWords.grouped(collections) }
    /// The home library is offered: the household has a home hub this Mac knows where to find, and this isn't a
    /// family screen or the household's shared device. Never in a phones-only household.
    private var offersLibrary: Bool { store.hubReady && !store.photosOnlyFrames }
    /// The list's selection tag for the home library.
    private static let libraryTag = "home-library"

    var body: some View {
        GeometryReader { geo in
            let twoPane = geo.size.width >= 820
            if loaded && collections.isEmpty && !offersLibrary {
                // Nothing yet: the place's header on the paper, and one card saying what a collection is.
                VStack(alignment: .leading, spacing: MacPage.gutter) {
                    photosHeader
                    MacZeroCard { emptyList }
                }
                .macPage(sidebarShown: router.sidebarShown)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            } else if twoPane {
                // The split: the collections' index on the paper, the open collection on the white beside it.
                MacSplitView(indexWidth: Self.indexWidth) {
                    collectionsIndex
                } detail: {
                    detailPane(stacked: false)
                }
            } else {
                // A narrow window: the place's header and the collections as capsules, over the open collection.
                MacSplitStack {
                    VStack(alignment: .leading, spacing: MacSpace.s) {
                        photosHeader
                        collectionSwitcherBar
                    }
                } detail: {
                    detailPane(stacked: true)
                }
            }
        }
        .background(MacPalette.paper)
        .ignoresSafeArea(.container, edges: .top)
        .navigationTitle(PhotosWords.title)
        .modifier(MacHidesToolbarTitle(hidden: true))
        .task(id: "\(store.revision)|\(store.photosVersion)") { await load() }
        .task(id: "\(router.selectedPhotoCollectionID ?? "")|\(store.revision)") { await loadPage() }
        .sheet(item: $editing) { e in
            MacPhotoCollectionEditorSheet(store: store, editing: e.collection, kind: e.kind) { id in
                router.selectedPhotoCollectionID = id
                router.showToast(e.collection == nil ? "Made" : "Saved")
            }
        }
        .sheet(item: $showing) { pick in
            MacPhotoLightbox(store: store, pick: pick, canPick: canPick, canManage: canManage,
                             onLike: { p in Task { await like(p) } },
                             onTakeOut: { p in Task { await takeOut(p) } })
        }
        .sheet(isPresented: $exportingKit) {
            if let page {
                MacHolidayCardKitSheet(store: store, page: page) { saved in
                    router.showToast(saved)
                }
            }
        }
        .sheet(item: $curating) { c in
            MacPhotoCuratorSheet(store: store, collection: c) { result in
                router.showToast(PhotosWords.added(result), undo: result.added == 1 ? result.entries.last : nil)
            }
        }
        .photosPicker(isPresented: $applePhotosShown, selection: $applePicked, maxSelectionCount: max(1, room), selectionBehavior: .ordered,
                      matching: .images)
        .onChange(of: applePicked) { _, items in
            guard !items.isEmpty, let destination else { return }
            applePicked = []
            self.destination = nil
            Task { await add(items, to: destination) }
        }
        .confirmationDialog(removing.map { "Remove \($0.title)?" } ?? "", isPresented: Binding(
            get: { removing != nil },
            set: { if !$0 { removing = nil } }
        ), titleVisibility: .visible, presenting: removing) { c in
            Button("Remove", role: .destructive) { Task { await remove(c) } }
            Button("Cancel", role: .cancel) {}
        }
    }

    // MARK: The collections

    private var listPane: some View {
        VStack(spacing: 0) {
            if loaded && collections.isEmpty && !offersLibrary {
                emptyList
            } else {
                ScrollViewReader { proxy in
                // The chosen collection on the app's ink wash, as Ask's chats and the sidebar's place, never the
                // system's grey slab.
                List {
                    ForEach(groups) { group in
                        Section(PhotosWords.group(group.kind)) {
                            ForEach(group.collections) { c in
                                row(c)
                                    .modifier(MacChosenRow(on: !(libraryShown && offersLibrary) && router.selectedPhotoCollectionID == c.id) {
                                        libraryShown = false
                                        router.selectedPhotoCollectionID = c.id
                                    })
                                    .id(c.id)
                                    .contextMenu {
                                        if canManage {
                                            Button("Edit…") { editing = MacPhotoCollectionEditing(collection: c) }
                                            Button("Remove…", role: .destructive) { removing = c }
                                        }
                                    }
                            }
                        }
                    }
                    // The home library, one row under the collections (as the iPhone's).
                    if offersLibrary {
                        Section(HubWords.library) {
                            HStack(spacing: MacSpace.s) {
                                Image(systemName: "house")
                                    .font(.mac(.lead))
                                    .foregroundStyle(MacPalette.ink2)
                                    .frame(width: 40, height: 40)
                                    .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(MacPalette.row))
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(HubWords.library)
                                        .macText(.item)
                                        .foregroundStyle(MacPalette.ink)
                                    Text(HubWords.libraryLine)
                                        .macText(.small)
                                        .foregroundStyle(MacPalette.ink2)
                                }
                            }
                            .padding(.vertical, MacSpace.xxs)
                            .modifier(MacChosenRow(on: libraryShown && offersLibrary) { libraryShown = true })
                        }
                    }
                }
                .listStyle(.sidebar)
                .scrollContentBackground(.hidden)
                // Photos clicked again in the sidebar: back to the first collection, at the top.
                .onChange(of: router.toTop[.photos]) { _, _ in
                    libraryShown = false
                    router.selectedPhotoCollectionID = groups.first?.collections.first?.id
                    if let first = groups.first?.collections.first?.id { withAnimation { proxy.scrollTo(first, anchor: .top) } }
                }
                }
            }

            if let failure {
                Text(failure)
                    .macText(.body)
                    .foregroundStyle(MacPalette.error)
                    .padding(MacSpace.s)
            }
        }
        .background(MacPalette.paper)
    }

    private func row(_ c: PhotoCollection) -> some View {
        HStack(spacing: MacSpace.s) {
            MacPhotoThumbnail(store: store, file: c.cover, pixels: 96)
                .frame(width: 40, height: 40)
                .clipShape(RoundedRectangle(cornerRadius: 7, style: .continuous))
            VStack(alignment: .leading, spacing: 2) {
                Text(c.title)
                    .macText(.item)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                Text(PhotosWords.line(c))
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink2)
                    .lineLimit(1)
            }
        }
        .padding(.vertical, MacSpace.xxs)
    }

    /// No collections yet: what one is, by example, and for someone who can make them, the two to start with (the
    /// header's New collection is the place's sun, so these are quiet beside it).
    private var emptyList: some View {
        MacEmptyState(symbol: "photo.on.rectangle.angled", title: store.photosOnlyFrames ? PhotosWords.noFrames : PhotosWords.noCollections,
                      line: MacPhotosZero.line(onlyFrames: store.photosOnlyFrames, canManage: canManage), centred: true) {
            if canManage {
                Button { editing = MacPhotoCollectionEditing(collection: nil, kind: .holidayCard) } label: {
                    MacHeaderLabel("Holiday cards", symbol: "envelope")
                }
                .buttonStyle(.macHeaderQuiet)
                Button { editing = MacPhotoCollectionEditing(collection: nil) } label: { MacHeaderLabel(PhotosWords.newCollection) }
                    .buttonStyle(.macHeaderQuiet)
            }
        }
    }

    // MARK: A collection

    /// The open collection (or the home library), on the white: its margins the split's, its head's buttons under
    /// the window's toolbar band.
    private func detailPane(stacked: Bool) -> some View {
        VStack(spacing: 0) {
            ScrollView {
                if libraryShown && offersLibrary {
                    MacHubLibraryView(store: store, router: router, collections: collections)
                        .macSplitPane(stacked: stacked)
                } else if let page {
                    collectionPage(page)
                        .macSplitPane(stacked: stacked)
                } else {
                    VStack(spacing: MacSpace.s) {
                        Text(collections.isEmpty ? PhotosWords.title : "Choose a collection.")
                            .macText(.lead)
                            .foregroundStyle(MacPalette.ink2)
                    }
                    .frame(maxWidth: .infinity, minHeight: 300)
                    .padding(MacSpace.l)
                }
            }
            .dropDestination(for: URL.self) { urls, _ in
                let photos = urls.filter(PhotoInput.isPhoto)
                guard canPick, let c = page?.collection, !libraryShown, !photos.isEmpty else { return false }
                let target = store.photoDestination(c)
                Task { await add(photos, to: target) }
                return true
            } isTargeted: { targeted in
                dropTargeted = targeted && canPick && page != nil
            }
            .overlay {
                if dropTargeted {
                    RoundedRectangle(cornerRadius: MacCard.inner + 2, style: .continuous)
                        .strokeBorder(MacPalette.ink, style: StrokeStyle(lineWidth: 2, dash: [8, 6]))
                        .background(RoundedRectangle(cornerRadius: MacCard.inner + 2, style: .continuous).fill(MacPalette.paper.opacity(0.9)))
                        .overlay {
                            Label("Drop to add", systemImage: "photo.badge.plus")
                                .macText(.lead)
                                .foregroundStyle(MacPalette.ink)
                        }
                        .padding(MacSpace.m)
                        .allowsHitTesting(false)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    /// The index column's width.
    static let indexWidth: CGFloat = 284

    /// "3 collections · 11 photos", under the place's name.
    private var photosSummaryLine: String {
        let totalPicks = collections.reduce(0) { $0 + $1.pickCount }
        let cWord = collections.count == 1 ? "1 collection" : "\(collections.count) collections"
        let pWord = totalPicks == 1 ? "1 photo" : "\(totalPicks) photos"
        return collections.isEmpty ? "Shared picks, holiday cards & frames" : "\(cWord) \u{00B7} \(pWord)"
    }

    /// The split's index: "Photos" and how much it holds, the one + (New collection: quiet, since Add photos in the
    /// open collection is the place's sun), then holiday cards, collections and frames each under a quiet name, and
    /// the home library where there is one.
    private var collectionsIndex: some View {
        VStack(spacing: 0) {
            MacSplitIndexHeader(PhotosWords.title, subtitle: photosSummaryLine) {
                if canManage {
                    Button { editing = MacPhotoCollectionEditing(collection: nil) } label: { Label(PhotosWords.newCollection, systemImage: "plus") }
                        .buttonStyle(.macHeaderSymbol)
                        .help(PhotosWords.newCollection)
                        .accessibilityLabel(PhotosWords.newCollection)
                }
            }
            MacHairline()
            ScrollView {
                VStack(alignment: .leading, spacing: MacSpace.s) {
                    ForEach(groups) { group in
                        VStack(alignment: .leading, spacing: 2) {
                            directoryHeading(PhotosWords.group(group.kind))
                            ForEach(group.collections) { c in
                                collectionDirectoryRow(c)
                            }
                        }
                    }

                    if offersLibrary {
                        VStack(alignment: .leading, spacing: 2) {
                            directoryHeading(HubWords.library)
                            let active = libraryShown && offersLibrary
                            Button { libraryShown = true } label: {
                                HStack(spacing: MacSpace.s) {
                                    Image(systemName: "house")
                                        .font(.system(size: 16, weight: .medium))
                                        .foregroundStyle(MacPalette.ink2)
                                        .frame(width: 40, height: 40)
                                        .background(MacPalette.row, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                                        .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1))
                                        .accessibilityHidden(true)
                                    VStack(alignment: .leading, spacing: 1) {
                                        Text(HubWords.library)
                                            .font(active ? .macRowTitleChosen : .macRowTitle)
                                            .foregroundStyle(MacPalette.ink)
                                        Text(HubWords.libraryLine)
                                            .macText(.small)
                                            .foregroundStyle(MacPalette.ink2)
                                            .lineLimit(1)
                                    }
                                    Spacer(minLength: 0)
                                }
                                .padding(.leading, MacSplit.indexLeading - MacSplit.rowInset)
                                .padding(.trailing, MacSpace.xs)
                                .frame(maxWidth: .infinity, minHeight: 54, alignment: .leading)
                                .background { if active { MacSplitChosen() } }
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.macTileHover(.rounded(MacCard.inner), active: !active))
                            .accessibilityAddTraits(active ? .isSelected : [])
                        }
                    }
                }
                .padding(.horizontal, MacSplit.rowInset)
                .padding(.vertical, MacSpace.xs)
            }
            .scrollIndicators(.hidden)
        }
    }

    /// A group's name in the index ("Holiday cards", "Frames"): small ink 2, on the head's edge.
    private func directoryHeading(_ words: String) -> some View {
        Text(words)
            .macText(.small)
            .foregroundStyle(MacPalette.ink2)
            .padding(.horizontal, MacSplit.indexLeading - MacSplit.rowInset)
            .padding(.top, MacSpace.xxs)
            .padding(.bottom, 2)
            .accessibilityAddTraits(.isHeader)
    }

    private func collectionDirectoryRow(_ c: PhotoCollection) -> some View {
        let active = !(libraryShown && offersLibrary) && router.selectedPhotoCollectionID == c.id
        return HStack(spacing: MacSpace.xxs) {
            Button {
                libraryShown = false
                router.selectedPhotoCollectionID = c.id
            } label: {
                HStack(spacing: MacSpace.s) {
                    MacPhotoThumbnail(store: store, file: c.cover, pixels: 96)
                        .frame(width: 40, height: 40)
                        .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1))
                    VStack(alignment: .leading, spacing: 1) {
                        Text(c.title)
                            .font(active ? .macRowTitleChosen : .macRowTitle)
                            .foregroundStyle(MacPalette.ink)
                            .lineLimit(1)
                        Text(PhotosWords.line(c))
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink2)
                            .lineLimit(1)
                    }
                    Spacer(minLength: 2)
                }
                .padding(.leading, MacSplit.indexLeading - MacSplit.rowInset)
                .padding(.trailing, canManage ? 0 : MacSpace.xs)
                .frame(maxWidth: .infinity, minHeight: 54, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(MacPressDim())
            .accessibilityAddTraits(active ? .isSelected : [])
            .help(c.title)

            if canManage {
                Menu {
                    Button("Edit…") { editing = MacPhotoCollectionEditing(collection: c) }
                    if c.isHolidayCard {
                        Button("Export card kit…") {
                            libraryShown = false
                            router.selectedPhotoCollectionID = c.id
                            exportingKit = true
                        }
                    }
                    Divider()
                    Button("Remove…", role: .destructive) { removing = c }
                } label: {
                    Image(systemName: "ellipsis")
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(MacPalette.ink2)
                        .frame(width: 26, height: 26)
                        .contentShape(Rectangle())
                }
                .menuStyle(.button)
                .buttonStyle(.macGlyphHover)
                .menuIndicator(.hidden)
                .fixedSize()
                .padding(.trailing, MacSpace.xs)
                .help("Manage \(c.title)")
                .accessibilityLabel("Manage \(c.title)")
            }
        }
        // The open collection is a small raised card on the index's paper; the others take the hover's wash, row and
        // ••• together.
        .background { if active { MacSplitChosen() } }
        .macHover(.tile(.rounded(MacCard.inner)), chosen: active)
        .contextMenu {
            if canManage {
                Button("Edit…") { editing = MacPhotoCollectionEditing(collection: c) }
                Button("Remove…", role: .destructive) { removing = c }
            }
        }
    }

    /// The place's header on the paper, where there's no index to hold it: with nothing yet, and in a narrow window.
    private var photosHeader: some View {
        MacPageHeader(PhotosWords.title, subtitle: photosSummaryLine) {
            if canManage {
                // The sun while there's nothing yet (making the first collection is the place's one thing to do); once
                // there's a collection open, Add photos in its pane is the sun and this is quiet beside it.
                Button { editing = MacPhotoCollectionEditing(collection: nil) } label: { MacHeaderLabel(PhotosWords.newCollection) }
                    .buttonStyle(MacHeaderButtonStyle(kind: collections.isEmpty ? .sun : .quiet))
            }
        }
    }

    private var collectionSwitcherBar: some View {
        ScrollView(.horizontal) {
            HStack(spacing: MacSpace.xs) {
                ForEach(collections) { c in
                    let active = !(libraryShown && offersLibrary) && router.selectedPhotoCollectionID == c.id
                    Button {
                        libraryShown = false
                        router.selectedPhotoCollectionID = c.id
                    } label: {
                        HStack(spacing: MacSpace.xs) {
                            MacPhotoThumbnail(store: store, file: c.cover, pixels: 64)
                                .frame(width: 22, height: 22)
                                .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                                .padding(.leading, -6)
                            Text(c.title)
                            if c.pickCount > 0 {
                                MacCountChip(c.pickCount, lit: active)
                                    .padding(.trailing, -MacSpace.xxs)
                            }
                        }
                    }
                    .buttonStyle(.macHeaderQuiet(chosen: active))
                    .contextMenu {
                        if canManage {
                            Button("Edit…") { editing = MacPhotoCollectionEditing(collection: c) }
                            Button("Remove…", role: .destructive) { removing = c }
                        }
                    }
                }
                if offersLibrary {
                    let active = libraryShown && offersLibrary
                    Button { libraryShown = true } label: { MacHeaderLabel(HubWords.library, symbol: "house") }
                        .buttonStyle(.macHeaderQuiet(chosen: active))
                }
            }
            .padding(1)
        }
        .scrollIndicators(.hidden)
        .padding(-1)
    }

    @ViewBuilder
    private func collectionPage(_ page: PhotoCollectionPage) -> some View {
        let c = page.collection
        VStack(alignment: .leading, spacing: MacSpace.m) {
            // The open collection's own head: its name, what it is, ••• and the sun's Add photos.
            HStack(alignment: .center, spacing: MacSpace.s) {
                VStack(alignment: .leading, spacing: 1) {
                    Text(c.title)
                        .macText(.title)
                        .foregroundStyle(MacPalette.ink)
                        .lineLimit(1)
                        .accessibilityAddTraits(.isHeader)
                    Text([PhotosWords.kind(of: c), c.year, PhotosWords.count(c)].compactMap { $0 }.joined(separator: " \u{00B7} "))
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                }
                Spacer(minLength: MacSpace.xs)
                HStack(spacing: MacSpace.xs) {
                    if canManage {
                        Menu {
                            Button("Edit collection…") { editing = MacPhotoCollectionEditing(collection: c) }
                            if c.isHolidayCard {
                                Button("Export card kit…") { exportingKit = true }
                            }
                            Divider()
                            Button("Remove collection…", role: .destructive) { removing = c }
                        } label: {
                            Label("More", systemImage: "ellipsis")
                        }
                        .menuStyle(.button)
                        .buttonStyle(.macHeaderSymbol(onCard: true))
                        .menuIndicator(.hidden)
                        .fixedSize()
                        .help("Collection actions")
                        .accessibilityLabel("More")
                    }

                    if canPick, !c.isFull {
                        Menu {
                            Button(PhotosWords.fromApplePhotos) { chooseApplePhotos() }
                            Button(PhotosWords.fromFiles) { choosePhotos() }
                            Divider()
                            Button(PhotosWords.curateFolder) { curating = c }
                        } label: {
                            MacHeaderLabel(adding ? addLabel : PhotosWords.addPhotos)
                        }
                        .menuStyle(.button)
                        .buttonStyle(.macHeaderSun)
                        .menuIndicator(.hidden)
                        .fixedSize()
                        .disabled(adding)
                        .help(PhotosWords.addPhotos)
                    }
                }
            }

            MacHairline()

            if let note = c.note {
                Text(note)
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink2)
            }
            if c.isFull, canPick {
                Text(PhotosWords.full)
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink2)
            }

            if c.isHolidayCard {
                cardStudio(page)
            }

            if page.picks.isEmpty {
                if canPick {
                    // Nothing in it yet: the place to drop photos, drawn as one, with the three ways to bring them in
                    // (Add photos in the card's head is the sun, so these are quiet).
                    MacPhotoDropZone(targeted: dropTargeted) {
                        Button(PhotosWords.fromApplePhotos) { chooseApplePhotos() }
                        Button(PhotosWords.fromFiles) { choosePhotos() }
                        Button(PhotosWords.curateFolder) { curating = c }
                    }
                } else {
                    Text(PhotosWords.noPhotos)
                        .macText(.lead)
                        .foregroundStyle(MacPalette.ink2)
                        .frame(maxWidth: .infinity, minHeight: 176, alignment: .topLeading)
                }
            } else {
                let shown = arranged(page)
                HStack(spacing: MacSpace.xs) {
                    // The grid's order, then what it shows.
                    MacSegmented(options: PhotoCurationSort.allCases.map { (value: $0, label: PhotosWords.order($0)) },
                                 selection: $curation.sort, onCard: true, name: "Order", height: 30)

                    Picker(PhotosWords.show, selection: $curation.filter) {
                        ForEach(PhotoCurationFilter.allCases) { f in
                            Text(PhotosWords.filter(f)).tag(f)
                        }
                    }
                    .labelsHidden()
                    .fixedSize()
                    .help(PhotosWords.show)

                    Button { curation.hideSimilar.toggle() } label: {
                        HStack(spacing: 5) {
                            Image(systemName: curation.hideSimilar ? "checkmark" : "square.on.square")
                                .font(.system(size: 11, weight: .semibold))
                                .accessibilityHidden(true)
                            Text(PhotosWords.hideSimilar)
                        }
                    }
                    .buttonStyle(.macCapsule(chosen: curation.hideSimilar))

                    Spacer(minLength: 0)

                    if let line = MacPhotosCount.line(shown: shown.count, of: page.picks.count, looking: curation.progress.map(PhotosWords.lookingThrough)) {
                        Text(line)
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink2)
                            .fixedSize()
                    }
                }
                .task(id: lookKey(page)) { await lookIfAsked(page) }
                if let addingProgress {
                    Text(ShareWords.adding(addingProgress.done, of: addingProgress.total))
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                }
                if shown.isEmpty {
                    Text(PhotosWords.noneShown(curation.filter))
                        .macText(.lead)
                        .foregroundStyle(MacPalette.ink2)
                        .frame(maxWidth: .infinity, minHeight: 144, alignment: .topLeading)
                }
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 170, maximum: 260), spacing: MacSpace.m)], alignment: .leading, spacing: MacSpace.s) {
                    ForEach(shown) { pick in
                        MacPhotoTile(store: store, pick: pick, liked: pick.liked(by: store.me), canPick: canPick,
                                     onOpen: { showing = pick }, onLike: { Task { await like(pick) } })
                            .contextMenu {
                                if canPick {
                                    Button(pick.liked(by: store.me) ? "Unlike" : PhotosWords.like) { Task { await like(pick) } }
                                }
                                if canManage {
                                    Button(PhotosWords.takeOut, role: .destructive) { Task { await takeOut(pick) } }
                                }
                            }
                    }
                }
            }
        }
        .frame(maxWidth: 1100, alignment: .leading)
    }

    /// The holiday card's studio, a warm panel of its own in the collection's card: what it's for and who it goes to
    /// (the year's card list from the Address book), with the address book and Export card kit… at its trailing end.
    private func cardStudio(_ page: PhotoCollectionPage) -> some View {
        let year = PhotosWords.cardYear(page.collection, today: store.today)
        let buttons = HStack(spacing: MacSpace.xs) {
            if store.showsContacts {
                Button(PhotosWords.openAddressBook) { router.section = .contacts }
                    .buttonStyle(.macPush)
            }
            // Add photos, in the collection's head, is this screen's one sun button.
            Button("\(PhotosWords.exportKit)…") { exportingKit = true }
                .buttonStyle(.macPush)
                .disabled(page.picksWithProof.isEmpty)
        }
        let words = HStack(alignment: .center, spacing: MacSpace.s) {
            Image(systemName: "envelope.fill")
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(MacPalette.ink)
                .frame(width: 36, height: 36)
                .background(MacPalette.row, in: Circle())
                .overlay(Circle().strokeBorder(MacPalette.gold.opacity(0.4), lineWidth: 1))
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text("Holiday card").macText(.heading).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                // With the address book off, only the heading and Export card kit… (as the iPhone's).
                if store.showsContacts, let list = cardList {
                    Text(PhotosWords.cardList(list, year: year)).macText(.body).foregroundStyle(MacPalette.ink2)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        return ViewThatFits(in: .horizontal) {
            HStack(alignment: .center, spacing: MacSpace.m) {
                words
                Spacer(minLength: MacSpace.s)
                buttons
            }
            VStack(alignment: .leading, spacing: MacSpace.s) {
                words
                buttons
            }
        }
        .padding(MacSpace.s)
        .frame(maxWidth: .infinity, alignment: .leading)
        .macInset(radius: MacCard.inner + 2, tint: MacPalette.sunPale.opacity(0.6))
        .overlay(RoundedRectangle(cornerRadius: MacCard.inner + 2, style: .continuous).strokeBorder(MacPalette.gold.opacity(0.25), lineWidth: 1))
    }

    /// Add photos: From Apple Photos… (the system's picker), From files… (an open panel), or Curate a folder….
    /// The toolbar: + makes a collection; for the open collection, Add photos (its one sun), Edit, and More with
    /// Remove last.
    @ToolbarContentBuilder
    private var toolbar: some ToolbarContent {
        ToolbarItemGroup(placement: .automatic) {
            if !(libraryShown && offersLibrary), let c = page?.collection {
                if canPick {
                    // One way to add, a borderless menu in the bar (the sun stays for the empty collection's button).
                    Menu {
                        Button(PhotosWords.fromApplePhotos) { chooseApplePhotos() }
                        Button(PhotosWords.fromFiles) { choosePhotos() }
                        Divider()
                        Button(PhotosWords.curateFolder) { curating = c }
                    } label: {
                        Label(addLabel, systemImage: "photo.badge.plus")
                    }
                    .disabled(adding || c.isFull)
                    .help(c.isFull ? PhotosWords.full : PhotosWords.addPhotos)
                }
                if canManage {
                    Button { editing = MacPhotoCollectionEditing(collection: c) } label: { Image(systemName: "pencil") }
                        .help("Edit…")
                        .accessibilityLabel("Edit")
                    Menu {
                        Button("Edit…") { editing = MacPhotoCollectionEditing(collection: c) }
                        Divider()
                        Button("Remove…", role: .destructive) { removing = c }
                    } label: { Image(systemName: "ellipsis") }
                        .menuIndicator(.hidden).tint(.primary)
                        .help("More")
                        .accessibilityLabel("More")
                }
            }
            if canManage {
                Button { editing = MacPhotoCollectionEditing(collection: nil) } label: { Image(systemName: "rectangle.stack.badge.plus") }
                    .help(PhotosWords.newCollection)
                    .accessibilityLabel(PhotosWords.newCollection)
            }
        }
    }

    private func addMenu(_ c: PhotoCollection) -> some View {
        Menu {
            Button(PhotosWords.fromApplePhotos) { chooseApplePhotos() }
            Button(PhotosWords.fromFiles) { choosePhotos() }
            Divider()
            Button(PhotosWords.curateFolder) { curating = c }
        } label: {
            Text(addLabel)
        }
        .menuStyle(.button)
        .buttonStyle(.macHeaderSun)
        .menuIndicator(.hidden)
        .fixedSize()
        .disabled(adding || c.isFull)
        .help(c.isFull ? PhotosWords.full : PhotosWords.addPhotos)
    }

    /// The Add photos menu's name: "Add photos…", or how adding is going ("Adding 3 of 8…").
    private var addLabel: String {
        guard adding else { return "\(PhotosWords.addPhotos)…" }
        guard let p = addingProgress else { return "Adding…" }
        return ShareWords.adding(p.done, of: p.total)
    }


    /// The picks in the order chosen, less those Show leaves out.
    private func arranged(_ page: PhotoCollectionPage) -> [PhotoPick] {
        let byID = Dictionary(page.picks.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let photos = page.picks.enumerated().map { CuratedPhoto(id: $0.element.id, order: $0.offset, date: $0.element.addedMoment?.date) }
        return curation.arranged(photos).compactMap { byID[$0.id] }
    }

    /// Looking again when it's asked for and when the picks or their proofs change.
    private func lookKey(_ page: PhotoCollectionPage) -> String {
        "\(curation.needsLooking)|\(store.photosVersion)|\(page.picks.map { "\($0.id):\($0.file ?? "")" }.joined(separator: ","))"
    }

    /// Looks through the picks' proofs on this Mac, once something shown asks for it.
    private func lookIfAsked(_ page: PhotoCollectionPage) async {
        guard curation.needsLooking else { return }
        var files: [(id: String, url: URL)] = []
        for pick in page.picks {
            guard let file = pick.file, let url = await store.photoFileURL(file) else { continue }
            files.append((pick.id, url))
        }
        guard !Task.isCancelled else { return }
        await curation.look(at: files)
    }

    // MARK: Reading

    private func load() async {
        do {
            let list = try await store.read { try await $0.photoCollections() }
            guard !Task.isCancelled else { return }
            collections = list
            failure = nil
            if router.selectedPhotoCollectionID == nil || !list.contains(where: { $0.id == router.selectedPhotoCollectionID }) {
                router.selectedPhotoCollectionID = list.first?.id
            }
        } catch {
            guard !Task.isCancelled else { return }
            failure = PhotosWords.couldntLoad
        }
        loaded = true
    }

    private func loadPage() async {
        guard let id = router.selectedPhotoCollectionID else {
            page = nil
            return
        }
        let found = try? await store.read { try await $0.photoCollection(id) }
        guard !Task.isCancelled else { return }
        page = found
        if let c = found?.collection, c.isHolidayCard, store.showsContacts {
            let filter = ContactsFilter(year: PhotosWords.cardYear(c, today: store.today))
            cardList = try? await store.read { try await $0.contacts(filter) }
        } else {
            cardList = nil
        }
    }

    // MARK: Changing

    private func chooseApplePhotos() {
        guard let c = page?.collection else { return }
        destination = store.photoDestination(c)
        applePhotosShown = true
    }

    private func choosePhotos() {
        guard let c = page?.collection else { return }
        let target = store.photoDestination(c)
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.image]
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = false
        panel.prompt = PhotosWords.addPhotos
        panel.begin { response in
            guard response == .OK else { return }
            let urls = panel.urls
            Task { @MainActor in await add(urls, to: target) }
        }
    }

    private func add(_ urls: [URL], to target: PhotoDestination) async {
        guard !urls.isEmpty else { return }
        adding = true
        defer {
            adding = false
            addingProgress = nil
        }
        let result = await store.addPhotoPicks(urls.map { PhotoInput.file($0) }, to: target) { done, total in
            addingProgress = total > 1 ? PhotoCurationProgress(done: done, total: total) : nil
        }
        router.showToast(PhotosWords.added(result), undo: result.added == 1 ? result.entries.last : nil)
    }

    private func add(_ items: [PhotosPickerItem], to target: PhotoDestination) async {
        adding = true
        defer {
            adding = false
            addingProgress = nil
        }
        let total = await store.addApplePhotos(items, to: target) { n, count in
            addingProgress = count > 1 ? PhotoCurationProgress(done: n, total: count) : nil
        }
        router.showToast(PhotosWords.added(total), undo: total.added == 1 ? total.entries.last : nil)
    }

    private func like(_ pick: PhotoPick) async {
        guard let me = store.me, let current = page else { return }
        let fresh = current.picks.first(where: { $0.id == pick.id }) ?? pick
        let on = !fresh.liked(by: me)
        page = current.replacing(fresh.voted(by: me, on))
        if showing?.id == pick.id { showing = fresh.voted(by: me, on) }
        let id = pick.id
        do {
            _ = try await store.change { try await $0.togglePhotoVote(id, on: on) }
        } catch {
            page = current
            router.showToast(PhotosWords.pickFailed(error))
        }
    }

    private func takeOut(_ pick: PhotoPick) async {
        let id = pick.id
        do {
            let done = try await store.change { try await $0.removePhotoPick(id) }
            if showing?.id == id { showing = nil }
            router.showToast("Taken out", undo: done.entry)
        } catch {
            router.showToast(PhotosWords.pickFailed(error))
        }
    }

    private func remove(_ c: PhotoCollection) async {
        let id = c.id
        do {
            let done = try await store.change { try await $0.removePhotoCollection(c) }
            if router.selectedPhotoCollectionID == id { router.selectedPhotoCollectionID = nil }
            router.showToast("Removed \(c.title)", undo: done.entry)
        } catch {
            router.showToast(PhotosWords.saveFailed(error))
        }
        removing = nil
    }
}

/// Beside the order: "Looking through 18 of 64 photos…" while it looks, "4 of 12 photos" while Show
/// narrows the grid, and nothing otherwise.
enum MacPhotosCount {
    static func line(shown: Int, of total: Int, looking: String?) -> String? {
        if let looking { return looking }
        return shown == total ? nil : "\(shown) of \(PhotosWords.photos(total))"
    }
}

/// The make or edit sheet's collection: nil makes one, of `kind`.
struct MacPhotoCollectionEditing: Identifiable {
    let id = UUID()
    let collection: PhotoCollection?
    var kind: PhotoCollectionKind = .collection
}

/// A collection's kind, as a small capsule.
struct MacPhotoKindBadge: View {
    let text: String

    var body: some View {
        Text(text)
            .macText(.small)
            .foregroundStyle(MacPalette.ink2)
            .padding(.horizontal, MacSpace.xs)
            .padding(.vertical, 2)
            .overlay(Capsule().strokeBorder(MacPalette.hairline, lineWidth: 1))
    }
}

/// Where a tile says, on a band across its foot, where its photo is: a house and "In the photo library at home" over a
/// picture of one kept at home, "Catching up" for one still on its way. A photo at home with no picture here says it
/// once, in its empty state's middle, so no band.
enum MacPhotoBand {
    static func shows(hasPicture: Bool, atHome: Bool) -> Bool { atHome ? hasPicture : !hasPicture }
}

/// A household photo drawn small from its proof, or a quiet stand-in while it isn't here (or is kept at home).
struct MacPhotoThumbnail: View {
    let store: HomeStore
    let file: RowID?
    let pixels: Int
    /// Kept in the photo library at home, with no proof here.
    var elsewhere = false
    /// Filling its frame (a tile), or fitted inside it (the photo large).
    var fill = true

    @State private var image: CGImage?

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
                Rectangle().fill(MacPalette.paper)
                // One clear empty state: kept in the library at home, its house over its words; otherwise a photo
                // still on its way.
                VStack(spacing: MacSpace.xs) {
                    Image(systemName: elsewhere ? "house" : "photo")
                        .font(.mac(.lead))
                    if elsewhere {
                        Text(PhotosWords.atHome).macText(.small).multilineTextAlignment(.center)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                .foregroundStyle(MacPalette.ink2)
                .padding(MacSpace.s)
            }
        }
        .clipped()
        .task(id: "\(file ?? "")|\(store.photosVersion)|\(pixels)") {
            guard let file else {
                image = nil
                return
            }
            image = await store.photoThumbnail(file, pixels: pixels)
        }
    }
}

/// One photo in a collection's grid: its picture (a click opens it large), its caption, and its star.
private struct MacPhotoTile: View {
    let store: HomeStore
    let pick: PhotoPick
    let liked: Bool
    let canPick: Bool
    let onOpen: () -> Void
    let onLike: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            Button(action: onOpen) {
                Color.clear
                    .aspectRatio(1, contentMode: .fit)
                    .overlay { MacPhotoThumbnail(store: store, file: pick.file, pixels: 520, elsewhere: pick.isElsewhere) }
                    .clipShape(RoundedRectangle(cornerRadius: MacCard.inner + 2, style: .continuous))
                    .contentShape(Rectangle())
                    .overlay(RoundedRectangle(cornerRadius: MacCard.inner + 2, style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1))
                    .overlay(alignment: .bottomLeading) {
                        // Where it is, in words (docs/app.md section 26): a house and "In the photo library at home",
                        // or "Catching up", on a band across the photo's foot, where two lines sit as well as one.
                        // Not for a photo at home with no picture here: its empty state says it once, in the middle.
                        if MacPhotoBand.shows(hasPicture: pick.file != nil, atHome: pick.isElsewhere) {
                            // One line: the words where they fit whole, else the house alone with the words as its
                            // tooltip (never wrapped onto a second line inside the band).
                            let words = pick.isElsewhere ? PhotosWords.atHome : PhotosWords.catchingUp
                            ViewThatFits(in: .horizontal) {
                                HStack(alignment: .firstTextBaseline, spacing: MacSpace.xxs) {
                                    if pick.isElsewhere {
                                        Image(systemName: "house.fill").font(.system(size: 9, weight: .semibold)).accessibilityHidden(true)
                                    }
                                    Text(words).macText(.small).lineLimit(1).fixedSize()
                                }
                                Image(systemName: pick.isElsewhere ? "house.fill" : "arrow.triangle.2.circlepath")
                                    .font(.system(size: 10, weight: .semibold))
                                    .frame(minHeight: 14)
                            }
                            .help(words)
                            .accessibilityLabel(words)
                            .foregroundStyle(MacPalette.ink2)
                            .padding(.horizontal, MacSpace.s)
                            .padding(.vertical, MacSpace.xxs + 1)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(MacPalette.row.opacity(0.92))
                            .clipShape(UnevenRoundedRectangle(bottomLeadingRadius: MacCard.inner + 2, bottomTrailingRadius: MacCard.inner + 2, style: .continuous))
                            .accessibilityElement(children: .combine)
                        }
                    }
            }
            .buttonStyle(.macTileHover(.rounded(MacCard.inner + 2)))
            .help(pick.caption ?? "")
            .accessibilityLabel(pick.caption ?? "Photo")
            .accessibilityHint("Opens it large")

            HStack(alignment: .firstTextBaseline, spacing: MacSpace.xs) {
                Text(pick.caption ?? " ")
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                Spacer(minLength: MacSpace.xxs)
                Button(action: onLike) {
                    HStack(spacing: MacSpace.xxs) {
                        Image(systemName: liked ? "star.fill" : "star")
                            .foregroundStyle(liked ? MacPalette.gold : MacPalette.ink2)
                        if pick.votes > 0 {
                            Text("\(pick.votes)")
                                .macText(.small)
                                .foregroundStyle(MacPalette.ink2)
                        }
                    }
                }
                .buttonStyle(.macGlyphHover)
                .disabled(!canPick)
                .help(PhotosWords.likedBy(pick.voters.compactMap { store.entity($0)?.name }))
                .accessibilityLabel(liked ? PhotosWords.liked : PhotosWords.like)
                .accessibilityValue(PhotosWords.likes(pick.votes))
            }
        }
    }
}

/// A photo large, with its caption, when it was taken, who likes it and who picked it; Like, and Take out for a
/// grown-up.
private struct MacPhotoLightbox: View {
    let store: HomeStore
    let pick: PhotoPick
    let canPick: Bool
    let canManage: Bool
    let onLike: (PhotoPick) -> Void
    let onTakeOut: (PhotoPick) -> Void

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        // A photo to look at: Done (Return) and its × (Escape) close it; Take out is set apart, Like beside Done.
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: MacSpace.s) {
                MacPhotoThumbnail(store: store, file: pick.file, pixels: 1600, elsewhere: pick.isElsewhere, fill: false)
                    .frame(maxWidth: .infinity, minHeight: 320, maxHeight: 520)
                    .clipShape(RoundedRectangle(cornerRadius: MacModal.cardRadius, style: .continuous))

                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    if let caption = pick.caption {
                        Text(caption)
                            .macText(.title)
                            .foregroundStyle(MacPalette.ink)
                    }
                    if let taken = PhotosWords.taken(pick.takenOn) {
                        Text(taken)
                            .macText(.body)
                            .foregroundStyle(MacPalette.ink2)
                    }
                    Text(PhotosWords.likedBy(pick.voters.compactMap { store.entity($0)?.name }))
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                    if let by = store.entity(pick.addedBy)?.name {
                        Text("Picked by \(by)")
                            .macText(.body)
                            .foregroundStyle(MacPalette.ink2)
                    }
                    if pick.isElsewhere {
                        // A house and its words, as the tile's band says it.
                        Label(PhotosWords.atHome, systemImage: "house.fill")
                            .macText(.body)
                            .foregroundStyle(MacPalette.ink2)
                    }
                }
            }
            .padding(.horizontal, MacModal.margin)
            .padding(.top, MacModal.margin)
            .padding(.bottom, MacModal.bottom)

            MacSheetFoot(leading: {
                if canManage {
                    Button(PhotosWords.takeOut, role: .destructive) { onTakeOut(pick) }
                        .buttonStyle(.macDestructive)
                }
            }, beside: {
                if canPick {
                    let liked = pick.liked(by: store.me)
                    Button {
                        onLike(pick)
                    } label: {
                        Label(liked ? PhotosWords.liked : PhotosWords.like, systemImage: liked ? "star.fill" : "star")
                    }
                    .buttonStyle(.macPush)
                }
            }, cancel: nil, main: { ("Done", true, { dismiss() }) })
        }
        .overlay(alignment: .topTrailing) {
            MacModalClose(escapes: true) { dismiss() }
                .padding(MacSpace.xs)
        }
        .macModal(width: 640)
    }
}

#if DEBUG
/// For the walk-through: a collection's tiles kept in the photo library at home, one with its picture here (the house
/// and its words on the band) and one without (its empty state), beside one kept as a household file.
struct MacPhotoAtHomeTilesShot: View {
    let store: HomeStore
    let picks: [PhotoPick]

    var body: some View {
        HStack(alignment: .top, spacing: MacSpace.m) {
            ForEach(picks) { pick in
                MacPhotoTile(store: store, pick: pick, liked: false, canPick: true, onOpen: {}, onLike: {}).frame(width: 200)
            }
        }
        .padding(MacSpace.l)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(MacPalette.sheet)
    }

    /// The page's at-home pick, a pictured pick as if kept at home too, and a pictured pick as it is.
    static func picks(_ page: PhotoCollectionPage) -> [PhotoPick] {
        let pictured = page.picks.filter { $0.file != nil }
        guard let first = pictured.first else { return page.picks }
        let atHome = PhotoPick(id: first.id + "h", refKey: "immich:shot", source: "immich", file: first.file, caption: first.caption,
                               takenOn: first.takenOn, votes: first.votes, voters: first.voters, addedBy: first.addedBy, addedAt: first.addedAt)
        return [atHome] + page.picks.filter { $0.isElsewhere && $0.file == nil }.prefix(1) + pictured.dropFirst().prefix(1)
    }
}
#endif

/// What Photos says before there's a collection.
enum MacPhotosZero {
    /// Under "No collections yet" (or "No frames yet"): what a collection is, by example.
    static func line(onlyFrames: Bool, canManage: Bool) -> String {
        if onlyFrames { return "A frame shows the photos the family picks for it." }
        let what = "A collection is the photos the family picks together: this year's holiday card, a summer at the lake, the ones for a frame."
        return canManage ? "\(what) Start with the holiday cards, or make one of your own." : what
    }
}

/// A collection with no photos yet: the place to drop them, drawn as one (a dashed edge on the paper's own shade,
/// the sun's wash while photos are held over it), with the ways to bring them in under its words.
struct MacPhotoDropZone<Sources: View>: View {
    let targeted: Bool
    @ViewBuilder var sources: Sources

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
        VStack(spacing: 0) {
            Image(systemName: "photo.badge.plus")
                .font(.system(size: 22, weight: .medium))
                .foregroundStyle(MacPalette.ink2)
                .frame(width: 56, height: 56)
                .background(MacPalette.row, in: Circle())
                .padding(.bottom, MacSpace.s)
                .accessibilityHidden(true)
            Text("Drop photos here")
                .macText(.lead)
                .foregroundStyle(MacPalette.ink)
                .accessibilityAddTraits(.isHeader)
            Text("Or bring them in from where they are.")
                .macText(.body)
                .foregroundStyle(MacPalette.ink2)
                .padding(.top, 2)
            MacFlowLayout(spacing: MacSpace.xs) { sources }
                .buttonStyle(.macCapsule)
                .padding(.top, MacSpace.m)
        }
        .padding(MacSpace.l)
        .frame(maxWidth: .infinity, minHeight: 240)
        .background(targeted ? MacPalette.sunPale : MacPalette.paper.opacity(0.55), in: shape)
        .overlay(shape.strokeBorder(MacPalette.ink.opacity(targeted ? 0.4 : 0.22), style: StrokeStyle(lineWidth: 1.5, dash: [6, 5])))
    }
}
