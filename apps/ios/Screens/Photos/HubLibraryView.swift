import SwiftUI

// The home library (docs/app.md, "26. Photos"): the household's photo library kept on its always-on home hub, browsed
// right here. "All photos" and each album as chips, the photos newest first in a grid; with a hub that knows its
// people, chips for each of them (the photos with everyone chosen in them), a year, Favorites and, when the whole
// library can be searched, words ("snow", "beach"), a page at a time with Show more. A photo opens large with Add to
// collection, which keeps a small proof (so phones away from home still show it) and the photo's place in the home
// library (so a holiday card kit fetches the print-size original at home); Select chooses several and adds them
// all at once ("Adding 3 of 8…"). Shown only when the household has a home hub and this device knows where it
// answers; a phones-only household never sees any of it.

struct HubLibraryView: View {
    /// Shown beside the collections on an iPad rather than pushed.
    var embedded = false

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @State private var library = HubLibraryModel()
    @State private var collections: [PhotoCollection] = []
    @State private var showing: HubPhoto?
    /// The words in the search field, looked for once typing settles or on Search.
    @State private var text = ""
    @State private var typing = Debouncer(settle: .milliseconds(450))

    private var targets: [PhotoCollection] { HubLibraryModel.targets(collections, store: store) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.m) {
                if embedded {
                    Text(HubWords.library).hfText(.title).foregroundStyle(Palette.ink)
                }
                albumChips
                if library.canSearch { filters }
                content
                more
            }
            .padding(.horizontal, Space.margin)
            .padding(.top, Space.s)
            .padding(.bottom, Space.xxxl)
            .frame(maxWidth: 1100, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .contentMargins(.horizontal, 0, for: .scrollContent)
        .background(Palette.row.ignoresSafeArea())
        .navigationTitle(embedded ? PhotosWords.title : HubWords.library)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if library.selecting || (!targets.isEmpty && !library.photos.isEmpty) {
                ToolbarItem(placement: .topBarTrailing) {
                    Button(library.selecting ? HubWords.doneSelecting : HubWords.select) {
                        if library.selecting { library.stopSelecting() } else { library.startSelecting() }
                    }
                    .disabled(library.batch != nil)
                }
            }
        }
        .safeAreaInset(edge: .bottom) {
            if library.selecting { selectBar }
        }
        .task(id: store.hub) { await library.load(store) }
        .task(id: store.revision) { await loadCollections() }
        .refreshable { await library.load(store) }
        .onChange(of: text) { _, t in
            typing.poke { await library.search(t, store: store) }
        }
        .sheet(item: $showing) { photo in
            HubPhotoSheet(photo: photo, targets: targets, adding: library.adding.contains(photo.assetId)) { c in
                Task { await add(photo, to: c) }
            }
        }
    }

    // MARK: Parts

    private var albumChips: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: Space.xs) {
                chip(HubWords.allPhotos, line: nil, on: library.album == nil) { Task { await library.choose(nil, store: store) } }
                ForEach(library.albums) { a in
                    chip(a.name, line: HubWords.albumLine(a.assetCount), on: library.album == a.id) { Task { await library.choose(a.id, store: store) } }
                }
            }
            .padding(.vertical, Space.xxs)
        }
    }

    /// The search field (when the whole library can be searched), the people, a year, Favorites, and Clear filters.
    private var filters: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            if library.librarySearchEnabled {
                HStack(spacing: Space.xs) {
                    Image(systemName: "magnifyingglass")
                        .foregroundStyle(Palette.ink3)
                        .accessibilityHidden(true)
                    TextField(HubWords.searchPrompt, text: $text, prompt: FieldPrompt.of(HubWords.searchPrompt))
                        .font(.onest(16, follows: .body))
                        .foregroundStyle(Palette.ink)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .submitLabel(.search)
                        .onSubmit { Task { await library.search(text, store: store) } }
                    if !text.isEmpty {
                        Button {
                            text = ""
                        } label: {
                            Image(systemName: "xmark.circle.fill").foregroundStyle(Palette.ink3)
                        }
                        .buttonStyle(.padRow)
                        .frame(minWidth: Space.tapTarget, minHeight: Space.tapTarget)
                        .accessibilityLabel("Clear")
                    }
                }
                .padding(.leading, Space.s)
                .frame(minHeight: Space.tapTarget)
                .background(Capsule().fill(Palette.row))
                .overlay(Capsule().strokeBorder(Palette.hairline))
            }
            if !library.people.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: Space.xs) {
                        ForEach(library.people) { person in
                            chip(person.name, line: nil, on: library.filter.has(person.id)) {
                                Haptics.selection()
                                Task { await library.toggle(person: person.id, store: store) }
                            }
                        }
                    }
                    .padding(.vertical, Space.xxs)
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(HubWords.people)
            }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: Space.xs) {
                    Menu {
                        Button(HubWords.anyYear) { Task { await library.choose(year: nil, store: store) } }
                        ForEach(library.years(store), id: \.self) { y in
                            Button(String(y)) { Task { await library.choose(year: y, store: store) } }
                        }
                    } label: {
                        chipLabel(HubWords.year(library.filter.year), line: nil, on: library.filter.year != nil, systemImage: "calendar")
                    }
                    chip(HubWords.favorites, line: nil, on: library.filter.favorites, systemImage: library.filter.favorites ? "star.fill" : "star") {
                        Task { await library.showFavorites(!library.filter.favorites, store: store) }
                    }
                    if library.filter.narrows(words: library.librarySearchEnabled) {
                        Button(HubWords.clearFilters) {
                            text = ""
                            Task { await library.clearFilters(store: store) }
                        }
                        .plainWords()
                        .frame(minHeight: Space.tapTarget)
                    }
                }
                .padding(.vertical, Space.xxs)
            }
        }
    }

    private func chip(_ title: String, line: String?, on: Bool, systemImage: String? = nil, tap: @escaping () -> Void) -> some View {
        Button(action: tap) {
            chipLabel(title, line: line, on: on, systemImage: systemImage)
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func chipLabel(_ title: String, line: String?, on: Bool, systemImage: String?) -> some View {
        HStack(spacing: Space.xxs) {
            if let systemImage { Image(systemName: systemImage).font(.system(size: 13, weight: .semibold)) }
            VStack(alignment: .leading, spacing: 0) {
                Text(title).font(.onest(15, .semibold, follows: .subheadline))
                if let line { Text(line).font(.onest(12, follows: .caption)).opacity(0.75) }
            }
        }
        .foregroundStyle(on ? Palette.sheet : Palette.ink)
        .padding(.horizontal, Space.s)
        .frame(minHeight: Space.tapTarget)
        .background(Capsule().fill(on ? Palette.ink : Palette.row))
        .overlay(Capsule().strokeBorder(Palette.hairline, lineWidth: on ? 0 : 1))
        .contentShape(Capsule())
    }

    @ViewBuilder
    private var content: some View {
        if let failure = library.failure, library.photos.isEmpty {
            if library.failureIsWait {
                EmptyLine(text: failure)
            } else {
                FailedLine(text: failure)
            }
        } else if library.photos.isEmpty {
            EmptyLine(text: emptyWords)
        } else {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 104, maximum: 200), spacing: Space.xs)], alignment: .leading, spacing: Space.xs) {
                ForEach(library.photos) { photo in
                    tile(photo)
                }
            }
        }
    }

    private var emptyWords: String {
        guard library.loaded && !library.reading else { return "Catching up…" }
        if library.isFiltered { return HubWords.noMatches }
        return library.albums.isEmpty && library.album == nil ? HubWords.noAlbums : HubWords.noPhotos
    }

    private func tile(_ photo: HubPhoto) -> some View {
        let chosen = library.isSelected(photo)
        return Button {
            if library.selecting {
                Haptics.selection()
                library.toggleSelected(photo)
            } else {
                showing = photo
            }
        } label: {
            Color.clear
                .aspectRatio(1, contentMode: .fit)
                .overlay { HubPhotoThumbnailView(assetId: photo.assetId, side: 200) }
                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                .overlay {
                    if chosen {
                        RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Palette.ink, lineWidth: 3)
                    }
                }
                .overlay(alignment: .topTrailing) {
                    if library.selecting {
                        Image(systemName: chosen ? "checkmark.circle.fill" : "circle")
                            .font(.system(size: 22, weight: .semibold))
                            .foregroundStyle(chosen ? Palette.ink : Color.white)
                            .background(Circle().fill(chosen ? Palette.sheet : Color.black.opacity(0.18)))
                            .shadow(radius: 2)
                            .padding(6)
                    }
                }
                .overlay(alignment: .bottomLeading) {
                    if photo.isFavorite {
                        Image(systemName: "star.fill")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(Color.white)
                            .shadow(radius: 2)
                            .padding(6)
                    }
                }
                .contentShape(Rectangle())
        }
        .buttonStyle(.padCard)
        .accessibilityLabel(PhotosWords.taken(photo.takenOn) ?? "Photo")
        .accessibilityValue(photo.isFavorite ? HubWords.favorites : "")
        .accessibilityAddTraits(chosen ? .isSelected : [])
        .accessibilityHint(library.selecting ? "Chooses it" : "Opens it large")
    }

    /// Show more, under a search's page with more after it, and what stopped it, said quietly.
    @ViewBuilder
    private var more: some View {
        if let failure = library.failure, !library.photos.isEmpty {
            Text(failure).hfText(.small).foregroundStyle(library.failureIsWait ? Palette.ink2 : Palette.error)
        }
        if library.hasMore {
            Button(library.readingMore ? "Catching up…" : HubWords.showMore) {
                Task { await library.showMore(store) }
            }
            .borderedCapsule()
            .disabled(library.readingMore)
            .frame(maxWidth: .infinity)
        }
    }

    /// Select's bar: how many are chosen, and Add 3 photos to… (the collections they can go in).
    private var selectBar: some View {
        VStack(spacing: Space.xs) {
            if let line = library.batch.map(HubWords.adding) ?? (library.selected.isEmpty ? nil : HubWords.chosen(library.selected.count)) {
                Text(line)
                    .hfText(.small)
                    .foregroundStyle(Palette.ink2)
            }
            Menu {
                ForEach(targets) { c in
                    Button(c.title) { Task { await addSelected(to: c) } }
                }
            } label: {
                Label(HubWords.addSelected(library.selected.count), systemImage: "plus.rectangle.on.rectangle")
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.main)
            .disabled(library.selected.isEmpty || library.batch != nil || targets.isEmpty)
        }
        .padding(.horizontal, Space.margin)
        .padding(.vertical, Space.s)
        .frame(maxWidth: .infinity)
        .background(Palette.sheet)
        .overlay(alignment: .top) { Divider() }
    }

    // MARK: Reading and adding

    private func loadCollections() async {
        collections = (try? await store.read { try await $0.photoCollections() }) ?? collections
    }

    private func add(_ photo: HubPhoto, to collection: PhotoCollection) async {
        let (words, entry) = await library.add(photo, to: collection, store: store)
        showing = nil
        if let entry {
            Haptics.success()
            router.show(words, undo: { await store.undo(entry) })
        } else {
            router.show(words)
        }
    }

    private func addSelected(to collection: PhotoCollection) async {
        let (words, entry) = await library.addSelected(to: collection, store: store)
        if let entry {
            Haptics.success()
            router.show(words, undo: { await store.undo(entry) })
        } else {
            router.show(words)
        }
    }
}

/// A home library photo drawn at the size it's shown, or a quiet stand-in while it comes.
struct HubPhotoThumbnailView: View {
    let assetId: String
    let side: CGFloat
    var size: HubPhotoSize = .thumb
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
                Image(systemName: "house")
                    .font(.system(size: min(28, max(14, side * 0.3))))
                    .foregroundStyle(Palette.ink3)
            }
        }
        .clipped()
        .accessibilityHidden(true)
        .task(id: "\(assetId)|\(size.rawValue)|\(pixels)") {
            image = await store.hubThumbnail(assetId, size: size, pixels: pixels)
        }
    }
}

/// A home library photo large: when it was taken, and Add to collection (the collections it can go in).
struct HubPhotoSheet: View {
    let photo: HubPhoto
    let targets: [PhotoCollection]
    let adding: Bool
    let onAdd: (PhotoCollection) -> Void

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.m) {
                    HubPhotoThumbnailView(assetId: photo.assetId, side: 1024, size: .display, fill: false)
                        .frame(maxWidth: .infinity, minHeight: 240, maxHeight: 560)
                        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    VStack(alignment: .leading, spacing: Space.xxs) {
                        if let taken = PhotosWords.taken(photo.takenOn) {
                            Text(taken).hfText(.body).foregroundStyle(Palette.ink)
                        }
                        Text(HubWords.libraryLine).hfText(.small).foregroundStyle(Palette.ink2)
                    }
                    if !targets.isEmpty {
                        Menu {
                            ForEach(targets) { c in
                                Button(c.title) { onAdd(c) }
                            }
                        } label: {
                            Label(adding ? "Adding…" : HubWords.addToCollection, systemImage: "plus.rectangle.on.rectangle")
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(.main)
                        .disabled(adding)
                    }
                }
                .padding(.horizontal, Space.margin)
                .padding(.bottom, Space.xl)
            }
            .sheetBackground()
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { ToolbarCloseButton(fallbackTitle: "Done") { dismiss() } }
            }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
    }
}
