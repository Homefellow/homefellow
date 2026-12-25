import SwiftUI

// A CSV opened with Homefellow from Finder, or dropped on its icon (docs/app.md, "Share handoff"): the address book's
// import, its preview first. With the address book off, a grown-up is asked once ("Turn on Address book to import
// this file?") and one click turns it on; a child's Mac says a grown-up can. Importing is a grown-up's.

struct MacSharedCSVSheet: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    let url: URL

    @Environment(\.dismiss) private var dismiss
    @State private var file: MacContactsFile?
    @State private var failure: String?
    @State private var turningOn = false

    private var grownUp: Bool { store.deviceApps.canManage }

    var body: some View {
        Group {
            if store.showsContacts, grownUp, let file {
                MacContactsImportSheet(store: store, file: file, year: String(store.today.year)) { result in
                    router.section = .contacts
                    router.showToast(ContactsWords.imported(result))
                }
            } else {
                MacModalSheet(heading, subtitle: line, width: 460, escapes: !offersTurningOn, close: { dismiss() }) {
                } foot: {
                    if offersTurningOn {
                        MacSheetFoot(failure: failure, cancelTitle: ShareWords.notNow, cancel: { dismiss() }) {
                            (ShareWords.turnOnAddressBook, !turningOn, { Task { await turnOn() } })
                        }
                    } else {
                        MacSheetFoot(done: "Done", failure: failure) { dismiss() }
                    }
                }
            }
        }
        .task { await read() }
    }

    /// A grown-up's Mac with the address book off, and the file read.
    private var offersTurningOn: Bool { !store.showsContacts && grownUp && failure == nil }

    private var heading: String { offersTurningOn ? ShareWords.askAddressBook : ContactsWords.title }

    private var line: String {
        if failure != nil { return url.lastPathComponent }
        if !store.showsContacts && !grownUp { return ShareWords.grownUpTurnsOn(ContactsWords.title) }
        if store.showsContacts && !grownUp { return ShareWords.grownUpImports(device: "Mac") }
        if file == nil && store.showsContacts { return "Catching up…" }
        return url.lastPathComponent
    }

    /// Reads the file off the main thread (a family's whole list can be large, and coordinated reads can wait on
    /// iCloud), then hands its text to the import's preview.
    private func read() async {
        let url = self.url
        let result = await Task.detached(priority: .userInitiated) { () -> SharedCSVRead in
            do {
                let text = try ContactsFile.read(url)
                return text.utf8.count <= IncomingShare.maxCSVBytes ? .text(text) : .tooLarge
            } catch {
                return .unreadable
            }
        }.value
        switch result {
        case .text(let text): file = MacContactsFile(csv: text, name: url.lastPathComponent)
        case .tooLarge: failure = ShareWords.tooLarge
        case .unreadable: failure = ShareWords.unreadable
        }
    }

    private func turnOn() async {
        turningOn = true
        defer { turningOn = false }
        do {
            try await store.changeApp(.contacts, enabled: true)
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving)
        } catch {}
    }
}

/// A shared CSV file, as read off the main thread.
private enum SharedCSVRead: Sendable {
    case text(String)
    case tooLarge
    case unreadable
}
