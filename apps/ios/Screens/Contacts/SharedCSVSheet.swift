import SwiftUI

// A CSV file opened in Homefellow from Files, or shared with Share → Homefellow (docs/app.md, "Share handoff"): the
// address book's import, its preview first. With the address book off, a grown-up is asked once ("Turn on Address
// book to import this file?") and one tap turns it on; a child's phone says a grown-up can. Importing is a
// grown-up's, so a child's phone with the address book on says so too.

struct SharedCSVSheet: View {
    let url: URL

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var file: ContactsImportFile?
    @State private var failure: String?
    @State private var turningOn = false

    /// This phone can turn household apps on and import: a grown-up's.
    private var grownUp: Bool { store.deviceApps.canManage }

    var body: some View {
        Group {
            if store.showsContacts, grownUp, let file {
                ContactsImportSheet(file: file, year: String(store.today.year)) { result in
                    router.show(ContactsWords.imported(result))
                    // Then the address book, where what came in can be seen (as Android and the Mac open it).
                    router.openAddressBook()
                }
            } else {
                NavigationStack {
                    VStack(alignment: .leading, spacing: Space.m) {
                        SheetHeading(title: heading, line: line)
                        if let failure { FailedLine(text: failure) }
                        Spacer()
                    }
                    .sideMargins()
                    .padding(.top, Space.l)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .sheetBackground()
                    .mainButtonBar(ground: Palette.sheet) {
                        if offersTurningOn {
                            VStack(spacing: Space.s) {
                                Button(turningOn ? "Turning on…" : ShareWords.turnOnAddressBook) { Task { await turnOn() } }
                                    .buttonStyle(.main)
                                    .disabled(turningOn)
                                Button(ShareWords.notNow) { dismiss() }
                                    .borderedCapsule()
                            }
                        } else {
                            Button("Done") { dismiss() }.buttonStyle(.main)
                        }
                    }
                    .toolbar { ToolbarItem(placement: .cancellationAction) { ToolbarCloseButton(fallbackTitle: "Cancel") { dismiss() } } }
                }
                .presentationDetents([.medium, .large])
            }
        }
        .task { await read() }
        .onDisappear { IncomingShare.discard([url]) }
    }

    /// A grown-up's phone with the address book off, and the file read.
    private var offersTurningOn: Bool { !store.showsContacts && grownUp && failure == nil }

    private var heading: String {
        if failure != nil { return ContactsWords.title }
        if offersTurningOn { return ShareWords.askAddressBook }
        return ContactsWords.title
    }

    private var line: String? {
        if failure != nil { return url.lastPathComponent }
        if !store.showsContacts && !grownUp { return ShareWords.grownUpTurnsOn(ContactsWords.title) }
        if store.showsContacts && !grownUp { return ShareWords.grownUpImports(device: UIDevice.current.model) }
        if file == nil && store.showsContacts { return "Catching up…" }
        return url.lastPathComponent
    }

    private func read() async {
        do {
            let u = url
            let text = try await Task.detached { try ContactsFile.read(u) }.value
            guard text.utf8.count <= IncomingShare.maxCSVBytes else {
                failure = ShareWords.tooLarge
                return
            }
            file = ContactsImportFile(csv: text, name: url.lastPathComponent)
        } catch {
            failure = ShareWords.unreadable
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
