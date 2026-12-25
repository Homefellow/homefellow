import SwiftUI

// The home library on a Mac (docs/app.md, "26. Photos"): the household's photo library on its always-on home hub,
// browsed beside the collections. "All photos" and each album, the photos newest first in a grid; with a hub that
// knows its people, a chip for each of them (the photos with everyone chosen in them), a year, Favorites and, when
// the whole library can be searched, words ("snow", "beach"), a page at a time with Show more. A photo opens large
// with Add to collection, which keeps a small proof (so phones away from home still show it) and the photo's place
// in the home library (so a holiday card kit fetches the print-size original at home); Select chooses several and
// adds them all at once ("Adding 3 of 8…"). Shown only when the household has a home hub and this Mac knows where it
// answers.

struct MacHubLibraryView: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    /// The household's collections, for Add to collection.
    let collections: [PhotoCollection]

    @State private var library = HubLibraryModel()
    @State private var showing: HubPhoto?
    /// The words in the search field, looked for once typing settles or on Return.
    @State private var text = ""
    @State private var typing = Debouncer(settle: .milliseconds(450))

    private var targets: [PhotoCollection] { HubLibraryModel.targets(collections, store: store) }

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.m) {
            // All photos and each album, as chips to switch between (as the iPhone's).
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: MacSpace.xs) {
                    albumChip(HubWords.allPhotos, line: nil, on: library.album == nil) {
                        Task { await library.choose(nil, store: store) }
                    }
                    ForEach(library.albums) { a in
                        albumChip(a.name, line: HubWords.albumLine(a.assetCount), on: library.album == a.id) {
                            Task { await library.choose(a.id, store: store) }
                        }
                    }
                }
            }
            HStack(spacing: MacSpace.s) {
                Spacer()
                if !library.photos.isEmpty {
                    Text(PhotosWords.photos(library.photos.count))
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                }
                if library.selecting || (!targets.isEmpty && !library.photos.isEmpty) {
                    Button(library.selecting ? HubWords.doneSelecting : HubWords.select) {
                        if library.selecting { library.stopSelecting() } else { library.startSelecting() }
                    }
                    .buttonStyle(.macPush)
                    .disabled(library.batch != nil)
                }
                Button {
                    Task { await library.load(store) }
                } label: {
                    Image(systemName: "arrow.clockwise")
                }
                .buttonStyle(.macPush)
                .help("Look again")
                .accessibilityLabel("Look again")
            }

            if library.canSearch { filters }
            if library.selecting { selectBar }

            if let failure = library.failure, library.photos.isEmpty {
                Text(failure)
                    .macText(.body)
                    .foregroundStyle(library.failureIsWait ? MacPalette.ink2 : MacPalette.error)
                    .frame(maxWidth: .infinity, minHeight: 176, alignment: .topLeading)
            } else if library.photos.isEmpty {
                Text(emptyWords)
                    .macText(.lead)
                    .foregroundStyle(MacPalette.ink2)
                    .frame(maxWidth: .infinity, minHeight: 176, alignment: .topLeading)
            } else {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 150, maximum: 220), spacing: MacSpace.m)], alignment: .leading, spacing: MacSpace.m) {
                    ForEach(library.photos) { photo in
                        tile(photo)
                    }
                }
                if let failure = library.failure {
                    Text(failure)
                        .macText(.body)
                        .foregroundStyle(library.failureIsWait ? MacPalette.ink2 : MacPalette.error)
                }
                if library.hasMore {
                    Button(library.readingMore ? "Catching up…" : HubWords.showMore) {
                        Task { await library.showMore(store) }
                    }
                    .buttonStyle(.macPush)
                    .disabled(library.readingMore)
                    .frame(maxWidth: .infinity)
                }
            }
        }
        .frame(maxWidth: 1100, alignment: .leading)
        .task(id: store.hub) { await library.load(store) }
        .onChange(of: text) { _, t in
            typing.poke { await library.search(t, store: store) }
        }
        .sheet(item: $showing) { photo in
            // A photo to look at: Done (Return) and its × (Escape) close it; Add to a collection is set apart.
            VStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: MacSpace.s) {
                    MacHubThumbnail(store: store, assetId: photo.assetId, pixels: 1600, size: .display, fill: false)
                        .frame(maxWidth: .infinity, minHeight: 320, maxHeight: 520)
                        .clipShape(RoundedRectangle(cornerRadius: MacModal.cardRadius, style: .continuous))
                    VStack(alignment: .leading, spacing: MacSpace.xxs) {
                        if let taken = PhotosWords.taken(photo.takenOn) {
                            Text(taken).macText(.body).foregroundStyle(MacPalette.ink)
                        }
                        Text(HubWords.libraryLine).macText(.body).foregroundStyle(MacPalette.ink2)
                    }
                }
                .padding(.horizontal, MacModal.margin)
                .padding(.top, MacModal.margin)
                .padding(.bottom, MacModal.bottom)
                MacSheetFoot(leading: {
                    if !targets.isEmpty {
                        Menu(library.adding.contains(photo.assetId) ? "Adding\u{2026}" : HubWords.addToCollection) { addMenu(photo) }
                            .menuStyle(.button)
                            .buttonStyle(.macPush)
                            .fixedSize()
                            .disabled(library.adding.contains(photo.assetId))
                    }
                }, cancel: nil, main: { ("Done", true, { showing = nil }) })
            }
            .overlay(alignment: .topTrailing) {
                MacModalClose(escapes: true) { showing = nil }
                    .padding(MacSpace.xs)
            }
            .macModal(width: 640)
        }
    }

    // MARK: Parts

    private var emptyWords: String {
        guard library.loaded && !library.reading else { return "Catching up…" }
        if library.isFiltered { return HubWords.noMatches }
        return library.albums.isEmpty && library.album == nil ? HubWords.noAlbums : HubWords.noPhotos
    }

    /// The search field (when the whole library can be searched), the people, a year, Favorites, and Clear filters.
    private var filters: some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            HStack(spacing: MacSpace.s) {
                if library.librarySearchEnabled {
                    MacField(HubWords.searchPrompt, text: $text, prompt: HubWords.searchPrompt)
                        .macText(.body)
                        .frame(maxWidth: 360)
                        .onSubmit { Task { await library.search(text, store: store) } }
                }
                Picker(HubWords.anyYear, selection: Binding(get: { library.filter.year ?? 0 }, set: { y in
                    Task { await library.choose(year: y == 0 ? nil : y, store: store) }
                })) {
                    Text(HubWords.anyYear).tag(0)
                    ForEach(library.years(store), id: \.self) { y in
                        Text(String(y)).tag(y)
                    }
                }
                .labelsHidden()
                .fixedSize()
                chip(HubWords.favorites, on: library.filter.favorites, systemImage: library.filter.favorites ? "star.fill" : "star") {
                    Task { await library.showFavorites(!library.filter.favorites, store: store) }
                }
                if library.filter.narrows(words: library.librarySearchEnabled) {
                    Button(HubWords.clearFilters) {
                        text = ""
                        Task { await library.clearFilters(store: store) }
                    }
                    .buttonStyle(.macTextLink)
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink)
                    .underline()
                }
                Spacer(minLength: 0)
            }
            if !library.people.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: MacSpace.xs) {
                        ForEach(library.people) { person in
                            chip(person.name, on: library.filter.has(person.id)) {
                                Task { await library.toggle(person: person.id, store: store) }
                            }
                        }
                    }
                    .padding(.vertical, 2)
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(HubWords.people)
            }
        }
    }

    /// An album's chip: its name, and how many photos it holds under it ("24 photos").
    private func albumChip(_ title: String, line: String?, on: Bool, tap: @escaping () -> Void) -> some View {
        Button(action: tap) {
            VStack(alignment: .leading, spacing: 0) {
                Text(title).macText(.item)
                if let line { Text(line).macText(.small).opacity(0.75) }
            }
            .foregroundStyle(on ? MacPalette.sheet : MacPalette.ink)
            .padding(.horizontal, MacSpace.s)
            .padding(.vertical, MacSpace.xxs)
            .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(on ? MacPalette.ink : MacPalette.row))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: on ? 0 : 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(.macTileHover(.rounded(10)))
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func chip(_ title: String, on: Bool, systemImage: String? = nil, tap: @escaping () -> Void) -> some View {
        Button(action: tap) {
            HStack(spacing: MacSpace.xxs) {
                if let systemImage { Image(systemName: systemImage) }
                Text(title)
            }
        }
        .buttonStyle(.macCapsule(chosen: on))
    }

    /// Select's bar: how many are chosen (or how adding is going), and Add 3 photos to….
    private var selectBar: some View {
        HStack(spacing: MacSpace.s) {
            Text(library.batch.map(HubWords.adding) ?? (library.selected.isEmpty ? " " : HubWords.chosen(library.selected.count)))
                .macText(.body)
                .foregroundStyle(MacPalette.ink2)
            Spacer()
            Menu(HubWords.addSelected(library.selected.count)) {
                ForEach(targets) { c in
                    Button(c.title) { Task { await addSelected(to: c) } }
                }
            }
            .menuStyle(.button)
            .buttonStyle(.macPrimary)
            .fixedSize()
            .disabled(library.selected.isEmpty || library.batch != nil || targets.isEmpty)
        }
        .macRow()
    }

    private func tile(_ photo: HubPhoto) -> some View {
        let chosen = library.isSelected(photo)
        return Button {
            if library.selecting { library.toggleSelected(photo) } else { showing = photo }
        } label: {
            Color.clear
                .aspectRatio(1, contentMode: .fit)
                .overlay { MacHubThumbnail(store: store, assetId: photo.assetId, pixels: 440) }
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .strokeBorder(chosen ? MacPalette.ink : MacPalette.hairline, lineWidth: chosen ? 3 : 1))
                .overlay(alignment: .topTrailing) {
                    if library.selecting {
                        Image(systemName: chosen ? "checkmark.circle.fill" : "circle")
                            .font(.mac(.lead))
                            .foregroundStyle(MacPalette.cream)
                            .shadow(radius: 2)
                            .padding(MacSpace.xs)
                    }
                }
                .overlay(alignment: .bottomLeading) {
                    if photo.isFavorite {
                        Image(systemName: "star.fill")
                            .font(.mac(.small))
                            .foregroundStyle(MacPalette.cream)
                            .shadow(radius: 2)
                            .padding(MacSpace.xs)
                    }
                }
                .contentShape(Rectangle())
        }
        .buttonStyle(.macTileHover(.rounded(10)))
        .help(PhotosWords.taken(photo.takenOn) ?? "")
        .accessibilityLabel(PhotosWords.taken(photo.takenOn) ?? "Photo")
        .accessibilityAddTraits(chosen ? .isSelected : [])
        .contextMenu { addMenu(photo) }
    }

    @ViewBuilder
    private func addMenu(_ photo: HubPhoto) -> some View {
        ForEach(targets) { c in
            Button("\(HubWords.addToCollection): \(c.title)") { Task { await add(photo, to: c) } }
        }
    }

    // MARK: Adding

    private func add(_ photo: HubPhoto, to collection: PhotoCollection) async {
        let (words, entry) = await library.add(photo, to: collection, store: store)
        showing = nil
        router.showToast(words, undo: entry)
    }

    private func addSelected(to collection: PhotoCollection) async {
        let (words, entry) = await library.addSelected(to: collection, store: store)
        router.showToast(words, undo: entry)
    }
}

/// A home library photo drawn small, or a quiet stand-in while it comes.
struct MacHubThumbnail: View {
    let store: HomeStore
    let assetId: String
    let pixels: Int
    var size: HubPhotoSize = .thumb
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
                Image(systemName: "house")
                    .font(.mac(.lead))
                    .foregroundStyle(MacPalette.ink2)
            }
        }
        .clipped()
        .task(id: "\(assetId)|\(size.rawValue)|\(pixels)") {
            image = await store.hubThumbnail(assetId, size: size, pixels: pixels)
        }
    }
}
