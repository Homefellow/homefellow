import SwiftUI

// Photos handed to Homefellow from outside it on a Mac (docs/app.md, "Share handoff"): opened with Homefellow from
// Finder, or dropped on its icon in the Dock. The iPhone's Save to Photos, the Mac's way: "3 photos" and the
// collections they can go in; a click saves them all in one change ("Adding 3 of 8…" while each is made a proof), and
// the note says what happened ("Added 3 photos."). A grown-up can make a collection here too, and the photos go into
// it at once. With Photos off, a grown-up is asked once ("Turn on Photos to save these?") and one click turns it on;
// a child's Mac says a grown-up can.

/// Photos handed over together; more opened while the sheet is up join it.
struct MacSharedPhotos: Identifiable, Equatable {
    let id: UUID
    var urls: [URL]

    /// One more photo handed over: into the sheet already up, or a new one.
    static func adding(_ url: URL, to current: MacSharedPhotos?) -> MacSharedPhotos {
        guard var current else { return MacSharedPhotos(id: UUID(), urls: [url]) }
        if !current.urls.contains(url) { current.urls.append(url) }
        return current
    }
}

struct MacSaveToPhotosSheet: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    let urls: [URL]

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

    /// Nothing to choose here (Photos is off on a child's Mac, or this is a family screen): only Done.
    private var doneOnly: Bool { store.showsPhotos ? !store.canPickPhotos : !grownUp }

    /// The quiet line under its name: how many photos, or how far adding them has got.
    private var summary: String? {
        if store.showsPhotos, !store.canPickPhotos { return nil }
        return progress.map { ShareWords.adding($0.done, of: $0.total) } ?? ShareWords.photos(urls.count)
    }

    var body: some View {
        MacModalSheet(ShareWords.saveToPhotos, subtitle: summary, width: 460, escapes: doneOnly,
                      close: { if !saving { dismiss() } }) {
            if !store.showsPhotos {
                Text(grownUp ? ShareWords.askPhotos(urls.count) : ShareWords.grownUpTurnsOn(PhotosWords.title))
                    .macText(.item)
                    .foregroundStyle(MacPalette.ink)
                    .fixedSize(horizontal: false, vertical: true)
            } else if !store.canPickPhotos {
                Text(ShareWords.onAScreen)
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink2)
                    .fixedSize(horizontal: false, vertical: true)
            } else if !targets.isEmpty {
                // The collections they can go in, as one card (as tall as its rows, then it scrolls inside itself): a
                // click saves them there.
                VStack(alignment: .leading, spacing: 6) {
                    MacModalHeading("Choose a collection")
                    MacSheetScroll(fitsUpTo: 300) {
                        MacRows {
                            ForEach(targets) { c in
                                Button {
                                    let target = store.photoDestination(c)
                                    Task { await save(to: target) }
                                } label: { row(c) }
                                    .buttonStyle(.macRowHover)
                                    .disabled(saving)
                            }
                        }
                        .padding(.horizontal, MacModal.rowInset)
                        .padding(.vertical, 2)
                    }
                    .macCard(radius: MacModal.cardRadius, clips: true)
                }
            } else if loaded {
                Text(PhotosWords.noCollections + ".")
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink2)
            }
        } foot: {
            foot
        }
        .interactiveDismissDisabled(saving)
        .task(id: "\(store.revision)|\(store.showsPhotos)") { await load() }
        .sheet(isPresented: $making) {
            MacPhotoCollectionEditorSheet(store: store, editing: nil) { id in Task { await save(to: id) } }
        }
    }

    /// The modal kit's foot: New collection set apart for someone who can make one; then what this Mac can do with
    /// them (turn Photos on, or only Done, or Cancel while a collection is chosen above).
    @ViewBuilder private var foot: some View {
        if !store.showsPhotos, grownUp {
            MacSheetFoot(failure: failure, cancelTitle: ShareWords.notNow, cancel: { dismiss() }) {
                (turningOn ? "Turning on\u{2026}" : ShareWords.turnOnPhotos, !turningOn, { Task { await turnOn() } })
            }
        } else if doneOnly {
            MacSheetFoot(failure: failure, leading: { newCollection }, cancel: nil, main: { ("Done", true, { dismiss() }) })
        } else {
            MacSheetFoot(failure: failure, leading: { newCollection }, cancel: saving ? nil : { dismiss() }, main: { nil })
        }
    }

    @ViewBuilder private var newCollection: some View {
        if store.showsPhotos, store.canManagePhotos {
            Button(PhotosWords.newCollection) { making = true }
                .buttonStyle(.macPush)
                .disabled(saving)
        }
    }

    private func row(_ c: PhotoCollection) -> some View {
        HStack(spacing: MacSpace.s) {
            MacPhotoThumbnail(store: store, file: c.cover, pixels: 96)
                .frame(width: 40, height: 40)
                .clipShape(RoundedRectangle(cornerRadius: 7, style: .continuous))
            VStack(alignment: .leading, spacing: 2) {
                Text(c.title).macText(.item).foregroundStyle(MacPalette.ink).lineLimit(1)
                Text(PhotosWords.line(c)).macText(.small).foregroundStyle(MacPalette.ink2).lineLimit(1)
            }
            Spacer(minLength: 0)
        }
        .macRow(MacSpace.xs)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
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
        router.showToast(PhotosWords.added(result), undo: result.added == 1 ? result.entries.last : nil)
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
