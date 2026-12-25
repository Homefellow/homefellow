import SwiftUI

// Photos shared with Share → Homefellow (docs/app.md, "Share handoff"): Save to Photos, "3 photos", and the
// collections they can go in; a tap saves them all in one change ("Adding 3 of 8…" while each is made a proof), and
// the note says what happened ("Added 3 photos."). With Photos off, a grown-up is asked once ("Turn on Photos to save
// these?") and one tap turns it on; a child's phone says a grown-up can. A grown-up can make a collection here too.

struct SaveToPhotosSheet: View {
    let urls: [URL]

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var collections: [PhotoCollection] = []
    @State private var loaded = false
    @State private var progress: (done: Int, total: Int)?
    @State private var making = false
    @State private var turningOn = false
    @State private var failure: String?

    private var grownUp: Bool { store.deviceApps.canManage }
    /// The collections these can go in: not full.
    private var targets: [PhotoCollection] { HubLibraryModel.targets(collections, store: store) }
    private var saving: Bool { progress != nil }

    var body: some View {
        NavigationStack {
            List {
                if !store.showsPhotos {
                    Section {
                        VStack(alignment: .leading, spacing: Space.s) {
                            Text(grownUp ? ShareWords.askPhotos(urls.count) : ShareWords.grownUpTurnsOn(PhotosWords.title))
                                .hfText(.item).foregroundStyle(Palette.ink)
                            Text(ShareWords.photos(urls.count)).hfText(.body).foregroundStyle(Palette.ink2)
                            if grownUp {
                                HStack(spacing: Space.s) {
                                    Button(turningOn ? "Turning on…" : ShareWords.turnOnPhotos) { Task { await turnOn() } }
                                        .borderedCapsule()
                                        .disabled(turningOn)
                                    Button(ShareWords.notNow) { dismiss() }.plainWords()
                                }
                            }
                        }
                        .padding(.vertical, Space.xs)
                        .listRowBackground(Palette.row)
                    }
                } else if !store.canPickPhotos {
                    Section { EmptyLine(text: ShareWords.onAScreen).listRowBackground(Palette.row) }
                } else {
                    Section {
                        Text(progress.map { ShareWords.adding($0.done, of: $0.total) } ?? ShareWords.photos(urls.count))
                            .hfText(.body).foregroundStyle(Palette.ink2)
                            .listRowBackground(Palette.row)
                    }
                    if !targets.isEmpty {
                        Section {
                            ForEach(targets) { c in
                                Button {
                                    let target = store.photoDestination(c)
                                    Task { await save(to: target) }
                                } label: { row(c) }
                                    .disabled(saving)
                                    .listRowBackground(Palette.row)
                            }
                        } header: {
                            HomeGroupHeading(text: "Choose a collection")
                        }
                    } else if loaded {
                        Section { EmptyLine(text: PhotosWords.noCollections + ".").listRowBackground(Palette.row) }
                    }
                    if store.canManagePhotos {
                        Section {
                            Button(PhotosWords.newCollection) { making = true }
                                .disabled(saving)
                                .listRowBackground(Palette.row)
                        }
                    }
                }
                if let failure {
                    Section { FailedLine(text: failure) }.listRowBackground(Color.clear)
                }
            }
            .personalForm()
            .navigationTitle(ShareWords.saveToPhotos)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }.disabled(saving)
                }
            }
            .task(id: store.revision) { await load() }
            .sheet(isPresented: $making) {
                PhotoCollectionEditorSheet(editing: nil) { id in Task { await save(to: id) } }
            }
        }
        .interactiveDismissDisabled(saving)
        .presentationDragIndicator(.visible)
        .onDisappear { IncomingShare.discard(urls) }
    }

    private func row(_ c: PhotoCollection) -> some View {
        HStack(spacing: Space.s) {
            PhotoThumbnailView(file: c.cover, side: 44)
                .frame(width: 44, height: 44)
                .clipShape(RoundedRectangle(cornerRadius: 9, style: .continuous))
            VStack(alignment: .leading, spacing: 2) {
                Text(c.title).hfText(.item).foregroundStyle(Palette.ink)
                Text(PhotosWords.line(c)).hfText(.body).foregroundStyle(Palette.ink2)
            }
            Spacer(minLength: 0)
        }
        .frame(minHeight: Space.tapTarget)
        .contentShape(Rectangle())
    }

    private func load() async {
        guard store.showsPhotos else { return }
        collections = (try? await store.read { try await $0.photoCollections() }) ?? collections
        loaded = true
    }

    /// Saves every photo into the collection in one change, saying how far it's got, then the note.
    private func save(to id: RowID) async {
        do {
            let target = try await store.newPhotoDestination(id)
            await save(to: target)
        } catch { failure = PhotosWords.saveFailed(error) }
    }

    private func save(to collection: PhotoDestination) async {
        guard !saving else { return }
        progress = (0, urls.count)
        let result = await store.addPhotoPicks(urls.map { PhotoInput.file($0) }, to: collection) { done, total in
            progress = (done, total)
        }
        progress = nil
        if result.added == 0, let refusal = result.refusal, refusal.code == .recordChanged {
            failure = PhotosWords.pickFailed(refusal)
            await load()
            return
        }
        if result.added > 0 { Haptics.success() }
        if result.added == 1, let entry = result.entries.last {
            router.show(PhotosWords.added(result), undo: { await store.undo(entry) })
        } else {
            router.show(PhotosWords.added(result))
        }
        dismiss()
    }

    private func turnOn() async {
        turningOn = true
        defer { turningOn = false }
        do {
            try await store.changeApp(.photos, enabled: true)
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving)
        } catch {}
    }
}
