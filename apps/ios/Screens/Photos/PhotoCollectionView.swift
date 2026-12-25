import PhotosUI
import SwiftUI

// A photo collection (pushed from Photos on an iPhone, beside the list on an iPad): its photos in a grid, each with
// its caption and a star to like it, Most liked or Newest, and "12 of 60". Add photos (the photo picker, several at
// once) makes each a small proof before it's picked. A photo opens large with who likes it, Like, and Take out for a
// grown-up. Best shots, and Show (All photos, Group shots, With people, Scenery, Hide similar shots), look through the
// collection's proofs on this phone alone with the system's Vision (Core/PhotoCurator.swift), no home hub needed. A
// holiday card collection shows its card list from the address book ("18 on the 2026 card list · 2 missing an
// address") and Export card kit. A child's phone picks photos and likes them; making, changing and removing
// collections and taking photos out are a grown-up's.

struct PhotoCollectionView: View {
    let collectionID: RowID
    /// Shown beside the list on an iPad rather than pushed.
    var embedded = false

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var page: PhotoCollectionPage?
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var loaded = false
    /// The order, what shows, and what looking through the proofs on this phone found.
    @State private var curation = PhotoCurationModel()
    @State private var picked: [PhotosPickerItem] = []
    @State private var picking = false
    @State private var destination: PhotoDestination?
    @State private var adding = false
    /// Which photo is being made a proof now, of how many: "Adding 3 of 8…".
    @State private var addingAt: (Int, Int)?
    @State private var showing: PhotoPick?
    @State private var editing: PhotoCollection?
    @State private var removing: PhotoCollection?
    @State private var exportingKit = false
    /// The card list, for a holiday card when the address book is on.
    @State private var cardList: [Contact]?
    @State private var failure: String?

    private var canManage: Bool { store.canManagePhotos }
    private var canPick: Bool { store.canPickPhotos }
    /// How many more photos the collection holds.
    private var room: Int { max(0, PhotoLimits.maxPicks - (page?.collection.pickCount ?? 0)) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.l) {
                if let page {
                    heading(page.collection)
                    if page.collection.isHolidayCard { cardStudio(page) }
                    photos(page)
                } else if loaded {
                    EmptyLine(text: failure ?? PhotosWords.notHereAnyMore)
                }
            }
            .padding(.horizontal, Space.margin)
            .padding(.top, Space.s)
            .padding(.bottom, Space.xxxl)
            .frame(maxWidth: 1100, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .contentMargins(.horizontal, 0, for: .scrollContent)
        .background(Palette.row.ignoresSafeArea())
        // Beside the list on an iPad the bar stays Photos'; pushed, it's the collection's.
        .navigationTitle(embedded ? PhotosWords.title : (page?.collection.title ?? PhotosWords.title))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if canPick, room > 0, page?.picks.isEmpty == false {
                ToolbarItem(placement: .topBarTrailing) {
                    Button(action: choosePhotos) {
                        Image(systemName: "photo.badge.plus")
                    }
                    .disabled(adding || page == nil)
                    .accessibilityLabel(PhotosWords.addPhotos)
                }
            }
            if canManage, page != nil {
                ToolbarItem(placement: .topBarTrailing) {
                    Menu {
                        Button("Edit", systemImage: "pencil") { editing = page?.collection }
                        Button("Remove", systemImage: "trash", role: .destructive) { removing = page?.collection }
                    } label: {
                        Image(systemName: "ellipsis")
                    }
                    .accessibilityLabel("Edit or remove")
                }
            }
        }
        .task(id: "\(collectionID)|\(store.revision)") { await load() }
        .task {
            // The pushed page takes it (on an iPad a place pushes one over the two panes).
            if !embedded, PhotosLook.take(.cardKit) { exportingKit = true }
        }
        .photosPicker(isPresented: $picking, selection: $picked, maxSelectionCount: max(1, room), selectionBehavior: .ordered, matching: .images)
        .onChange(of: picked) { _, items in
            guard !items.isEmpty, let destination else { return }
            picked = []
            self.destination = nil
            Task { await add(items, to: destination) }
        }
        .refreshable {
            await store.syncNow()
            await load()
        }
        .sheet(item: $showing) { pick in
            PhotoLightboxSheet(pick: pick, canPick: canPick, canManage: canManage,
                               onLike: { p in Task { await like(p) } },
                               onTakeOut: { p in Task { await takeOut(p) } })
        }
        .sheet(item: $editing) { c in
            PhotoCollectionEditorSheet(editing: c) { _ in router.show("Saved") }
        }
        .sheet(isPresented: $exportingKit) {
            if let page { HolidayCardKitSheet(page: page) }
        }
        .confirmationDialog(removing.map { "Remove \($0.title)?" } ?? "", isPresented: Binding(
            get: { removing != nil },
            set: { if !$0 { removing = nil } }
        ), titleVisibility: .visible, presenting: removing) { c in
            Button("Remove", role: .destructive) { Task { await remove(c) } }
            Button("Cancel", role: .cancel) {}
        }
    }

    // MARK: Parts

    private func heading(_ c: PhotoCollection) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            if embedded {
                Text(c.title).hfText(.title).foregroundStyle(Palette.ink)
            }
            // One ink 2 line: its kind, its year and how many ("Holiday cards · 2026 · 12 of 60"), as on a Mac.
            Text([PhotosWords.kind(of: c), c.year, PhotosWords.count(c)].compactMap { $0 }.joined(separator: " \u{00B7} "))
                .hfText(.body).foregroundStyle(Palette.ink2)
            if let note = c.note {
                Text(note).hfText(.body).foregroundStyle(Palette.ink2)
            }
            if c.isFull, canPick {
                Text(PhotosWords.full).hfText(.small).foregroundStyle(Palette.ink2)
            }
        }
    }

    /// The holiday card's banner: its card list from the address book, and Export card kit.
    private func cardStudio(_ page: PhotoCollectionPage) -> some View {
        let year = PhotosWords.cardYear(page.collection, today: store.today)
        return VStack(alignment: .leading, spacing: Space.s) {
            HStack(alignment: .firstTextBaseline, spacing: Space.xs) {
                Image(systemName: "envelope.open").foregroundStyle(Palette.ink)
                Text("Holiday card").hfText(.heading).foregroundStyle(Palette.ink)
            }
            if store.showsContacts {
                Text(cardList.map { PhotosWords.cardList($0, year: year) } ?? " ")
                    .hfText(.body)
                    .foregroundStyle(Palette.ink2)
            }
            HomeFlowLayout {
                Button(PhotosWords.exportKit) { exportingKit = true }
                    .borderedCapsule()
                    .disabled(page.picksWithProof.isEmpty)
                if store.showsContacts {
                    Button(PhotosWords.openAddressBook) { router.push(.contacts(ContactsRoute())) }
                        .plainWords()
                }
            }
        }
        .padding(Space.m)
        .frame(maxWidth: .infinity, alignment: .leading)
        .bentoSurface(Palette.paper)
    }

    @ViewBuilder
    private func photos(_ page: PhotoCollectionPage) -> some View {
        if page.picks.isEmpty {
            VStack(alignment: .leading, spacing: Space.s) {
                if adding {
                    Text(PhotosWords.addingCount(addingAt)).hfText(.small).foregroundStyle(Palette.ink2)
                } else {
                    EmptyLine(text: PhotosWords.noPhotos + ".")
                }
                if canPick {
                    Button(action: choosePhotos) {
                        Text(PhotosWords.addPhotos)
                    }
                    .borderedCapsule()
                    .disabled(adding || room == 0)
                }
            }
        } else {
            let shown = arranged(page)
            VStack(alignment: .leading, spacing: Space.s) {
                let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading)) : AnyLayout(HStackLayout(spacing: Space.xs))
                layout {
                    Picker("Order", selection: $curation.sort) {
                        ForEach(PhotoCurationSort.allCases) { s in
                            Text(PhotosWords.order(s)).tag(s)
                        }
                    }
                    .pickerStyle(.segmented)
                    showMenu
                }
                // How many Show leaves, only when it narrows the grid: "4 of 12 photos".
                if let count = PhotosWords.narrowed(shown: shown.count, of: page.picks.count) {
                    Text(count).hfText(.small).foregroundStyle(Palette.ink2)
                }
                if let progress = curation.progress {
                    Text(PhotosWords.lookingThrough(progress)).hfText(.small).foregroundStyle(Palette.ink2)
                }
                if adding {
                    Text(PhotosWords.addingCount(addingAt)).hfText(.small).foregroundStyle(Palette.ink2)
                }
                if shown.isEmpty {
                    EmptyLine(text: PhotosWords.noneShown(curation.filter))
                } else {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: typeSize.isAccessibilitySize ? 220 : 136, maximum: 260), spacing: Space.xs)], alignment: .leading, spacing: Space.s) {
                        ForEach(shown) { pick in
                            tile(pick)
                        }
                    }
                }
            }
            .task(id: lookKey(page)) { await lookIfAsked(page) }
        }
    }

    /// Show: All photos, Group shots, With people or Scenery, and Hide similar shots.
    private var showMenu: some View {
        Menu {
            Picker(PhotosWords.show, selection: $curation.filter) {
                ForEach(PhotoCurationFilter.allCases) { f in
                    Text(PhotosWords.filter(f)).tag(f)
                }
            }
            .pickerStyle(.inline)
            Toggle(PhotosWords.hideSimilar, isOn: $curation.hideSimilar)
        } label: {
            Image(systemName: curation.isPlain ? "line.3.horizontal.decrease.circle" : "line.3.horizontal.decrease.circle.fill")
                .font(.system(size: 22))
                .foregroundStyle(Palette.ink)
                .frame(minWidth: Space.tapTarget, minHeight: Space.tapTarget)
                .contentShape(Rectangle())
        }
        .accessibilityLabel(PhotosWords.show)
        .accessibilityValue(curation.hideSimilar ? "\(PhotosWords.filter(curation.filter)), \(PhotosWords.hideSimilar)" : PhotosWords.filter(curation.filter))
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

    /// Looks through the picks' proofs on this phone, once something shown asks for it.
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

    private func tile(_ pick: PhotoPick) -> some View {
        let liked = pick.liked(by: store.me)
        return VStack(alignment: .leading, spacing: Space.xxs) {
            Button { showing = pick } label: {
                Color.clear
                    .aspectRatio(1, contentMode: .fit)
                    .overlay { PhotoThumbnailView(file: pick.file, side: 260, elsewhere: pick.isElsewhere) }
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .contentShape(Rectangle())
            }
            .buttonStyle(.padCard)
            .accessibilityLabel(pick.caption ?? "Photo")
            .accessibilityValue(PhotosWords.likes(pick.votes))
            .accessibilityHint("Opens it large")

            HStack(alignment: .center, spacing: Space.xxs) {
                Text(pick.caption ?? (pick.file == nil || pick.isElsewhere ? (pick.isElsewhere ? PhotosWords.atHome : PhotosWords.catchingUp) : " "))
                    .hfText(.small)
                    .foregroundStyle(pick.caption == nil ? Palette.ink2 : Palette.ink)
                    .lineLimit(typeSize.isAccessibilitySize ? nil : 2)
                Spacer(minLength: 0)
                Button {
                    Haptics.selection()
                    Task { await like(pick) }
                } label: {
                    HStack(spacing: 2) {
                        Image(systemName: liked ? "star.fill" : "star")
                        if pick.votes > 0 { Text("\(pick.votes)") }
                    }
                    .font(.onest(13, .semibold, follows: .footnote))
                    .foregroundStyle(liked ? Palette.gold : Palette.ink2)
                    .frame(minWidth: Space.tapTarget, minHeight: Space.tapTarget, alignment: .trailing)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
                .disabled(!canPick)
                .accessibilityLabel(liked ? PhotosWords.liked : PhotosWords.like)
                .accessibilityValue(PhotosWords.likes(pick.votes))
            }
        }
        .contextMenu {
            if canPick {
                Button(liked ? "Unlike" : PhotosWords.like, systemImage: liked ? "star.slash" : "star") { Task { await like(pick) } }
            }
            if canManage {
                Button(PhotosWords.takeOut, systemImage: "minus.circle", role: .destructive) { Task { await takeOut(pick) } }
            }
        }
    }

    // MARK: Reading

    private func load() async {
        do {
            let id = collectionID
            let found = try await store.read { try await $0.photoCollection(id) }
            guard !Task.isCancelled else { return }
            page = found
            failure = nil
            if found.collection.isHolidayCard, store.showsContacts {
                let filter = ContactsFilter(year: PhotosWords.cardYear(found.collection, today: store.today))
                cardList = try? await store.read { try await $0.contacts(filter) }
            } else {
                cardList = nil
            }
        } catch let r as CoreRefusal where r.code == .notThere {
            guard !Task.isCancelled else { return }
            page = nil
            if !embedded { dismiss() }
        } catch {
            guard !Task.isCancelled else { return }
            failure = PhotosWords.couldntLoad
        }
        loaded = true
    }

    // MARK: Changing

    private func choosePhotos() {
        guard let c = page?.collection else { return }
        destination = store.photoDestination(c)
        picking = true
    }

    private func add(_ items: [PhotosPickerItem], to target: PhotoDestination) async {
        adding = true
        defer { adding = false; addingAt = nil }
        let total = await store.addApplePhotos(items, to: target) { n, all in addingAt = (n, all) }
        if total.added > 0 { Haptics.success() }
        if total.added == 1, let entry = total.entries.last {
            router.show(PhotosWords.added(total), undo: { await store.undo(entry) })
        } else {
            router.show(PhotosWords.added(total))
        }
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
            router.show(PhotosWords.pickFailed(error))
        }
    }

    private func takeOut(_ pick: PhotoPick) async {
        let id = pick.id
        do {
            let done = try await store.change { try await $0.removePhotoPick(id) }
            if showing?.id == id { showing = nil }
            let entry = done.entry
            router.show("Taken out", undo: { await store.undo(entry) })
        } catch {
            router.show(PhotosWords.pickFailed(error))
        }
    }

    private func remove(_ c: PhotoCollection) async {
        do {
            let done = try await store.change { try await $0.removePhotoCollection(c) }
            let entry = done.entry
            router.show("Removed \(c.title)", undo: { await store.undo(entry) })
            if !embedded { dismiss() }
        } catch {
            router.show(PhotosWords.saveFailed(error))
        }
    }
}

/// A photo large: its caption, when it was taken, who likes it and who picked it; Like, and Take out for a grown-up.
struct PhotoLightboxSheet: View {
    let pick: PhotoPick
    let canPick: Bool
    let canManage: Bool
    let onLike: (PhotoPick) -> Void
    let onTakeOut: (PhotoPick) -> Void

    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let liked = pick.liked(by: store.me)
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.m) {
                    PhotoThumbnailView(file: pick.file, side: 1024, elsewhere: pick.isElsewhere, fill: false)
                        .frame(maxWidth: .infinity, minHeight: 240, maxHeight: 560)
                        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    VStack(alignment: .leading, spacing: Space.xxs) {
                        if let caption = pick.caption {
                            Text(caption).hfText(.title).foregroundStyle(Palette.ink)
                        }
                        if let taken = PhotosWords.taken(pick.takenOn) {
                            Text(taken).hfText(.small).foregroundStyle(Palette.ink2)
                        }
                        Text(PhotosWords.likedBy(pick.voters.compactMap { store.entity($0)?.name })).hfText(.body).foregroundStyle(Palette.ink)
                        if let by = store.entity(pick.addedBy)?.name {
                            Text("Picked by \(by)").hfText(.small).foregroundStyle(Palette.ink2)
                        }
                        if pick.isElsewhere {
                            Text(PhotosWords.atHome).hfText(.small).foregroundStyle(Palette.ink2)
                        }
                    }
                    if canPick {
                        Button {
                            Haptics.selection()
                            onLike(pick)
                        } label: {
                            Label(liked ? PhotosWords.liked : PhotosWords.like, systemImage: liked ? "star.fill" : "star")
                        }
                        .buttonStyle(.main)
                    }
                    if canManage {
                        Button(PhotosWords.takeOut, role: .destructive) { onTakeOut(pick) }
                            .plainWords()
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

#Preview {
    NavigationStack { PhotoCollectionView(collectionID: PreviewPhotos.holidayCards) }
        .environment(HomeStore.preview())
        .environment(Router())
}

extension PhotosWords {
    /// "4 of 12 photos" when Show leaves fewer than all; nil when every photo shows.
    static func narrowed(shown: Int, of total: Int) -> String? {
        guard shown < total else { return nil }
        return "\(shown) of \(total) \(total == 1 ? "photo" : "photos")"
    }

    /// While photos are added: "Adding 3 of 8…" as each is made a proof, or "Adding…" for one, or before the first.
    static func addingCount(_ at: (Int, Int)?) -> String {
        guard let (n, total) = at, total > 1 else { return "Adding…" }
        return "Adding \(min(n, total)) of \(total)…"
    }
}
