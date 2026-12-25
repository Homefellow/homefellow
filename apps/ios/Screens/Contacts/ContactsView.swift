import SwiftUI
import UIKit
import UniformTypeIdentifiers

// The address book (pushed from Home when it's on in Household apps, never on a family screen): the households the
// family sends holiday cards to. Search, tag chips, Missing an address and On the list; the card year with its
// summary ("14 on the list · 2 missing an address · 9 sent"); each household with its On the list, Sent and
// Received switches. A grown-up adds (`+`), imports a CSV file and ticks cards; anyone exports. On an iPad the
// household opens beside the list; on an iPhone it's pushed.

struct ContactsView: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.horizontalSizeClass) private var sizeClass
    /// The households shown, as the search and chips ask, each with the year's card.
    @State private var contacts: [Contact] = []
    /// Every household, with the year's card: for the tag chips and the summary.
    @State private var everyone: [Contact] = []
    @State private var loaded = false
    @State private var query = ""
    @State private var tag: String?
    @State private var missingOnly = false
    @State private var onListOnly = false
    @State private var year = ""
    /// On an iPad: the household beside the list.
    @State private var selectedID: RowID?
    @State private var adding = false
    @State private var editing: Contact?
    @State private var removing: Contact?
    @State private var choosingFile = false
    @State private var importing: ContactsImportFile?
    @State private var exporting = false
    @State private var failure: String?

    /// A grown-up's phone: adds, edits, removes, imports and ticks cards. A child's reads and exports.
    private var canChange: Bool { !store.cannotChange && !store.isChildsDevice }
    private var isTwoPane: Bool { sizeClass == .regular }
    private var shownYear: String { year.isEmpty ? String(store.today.year) : year }
    private var loadKey: String { "\(store.revision)|\(query)|\(tag ?? "")|\(missingOnly)|\(onListOnly)|\(shownYear)" }

    var body: some View {
        Group {
            if isTwoPane {
                PersonalSplit(title: ContactsWords.title, selection: selectedID) {
                    list
                } detail: {
                    if let id = selectedID ?? contacts.first?.id {
                        ContactDetailView(contactID: id, embedded: true)
                            .id(id)
                            .pane()
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    } else {
                        // The one empty state, in the detail: the column stays quiet.
                        Group {
                            if loaded {
                                EmptyPlace(symbol: "book.closed", words: ContactsWords.emptyList(anyAtAll: !everyone.isEmpty)) {
                                    if everyone.isEmpty && canChange {
                                        Button("Add a household") { adding = true }.buttonStyle(.main).frame(maxWidth: 280)
                                    }
                                }
                            }
                        }
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .background(Palette.paper)
                    }
                }
            } else {
                list
            }
        }
        // From medium up the title is the households column's own (above); the window's bar has none.
        .navigationTitle(isTwoPane ? "" : ContactsWords.title)
        .navigationBarTitleDisplayMode(isTwoPane || typeSize.isAccessibilitySize ? .inline : .large)
        // The system's search: on a phone in the bar's drawer; from medium up the toolbar's field for the place, as
        // every place has it there (docs/app.md, The shell), saying "Search". It filters the households column.
        .modifier(ContactsSearch(phone: !isTwoPane, text: $query))
        .toolbar {
            if canChange, !isTwoPane {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { adding = true } label: { Image(systemName: "plus") }
                        .accessibilityLabel("Add a household")
                }
            }
            if !isTwoPane {
                ToolbarItem(placement: .topBarTrailing) {
                    Menu {
                        if canChange {
                            Button("Import CSV", systemImage: "square.and.arrow.down") { choosingFile = true }
                        }
                        Button("Export CSV", systemImage: "square.and.arrow.up") { exporting = true }
                    } label: {
                        Image(systemName: "ellipsis")
                    }
                    .accessibilityLabel("Import and export")
                }
            }
        }
        .task(id: loadKey) { await load() }
        .task {
            if ContactsLook.take(.add), canChange { adding = true }
            if ContactsLook.take(.export) { exporting = true }
        }
        .fileImporter(isPresented: $choosingFile, allowedContentTypes: [.commaSeparatedText, .tabSeparatedText, .plainText]) { result in
            guard case .success(let url) = result else { return }
            Task { await read(url) }
        }
        .sheet(isPresented: $adding) {
            ContactEditorSheet(editing: nil, knownTags: ContactsWords.allTags(everyone)) { id in
                if isTwoPane { selectedID = id }
                router.show("Added")
            }
        }
        .sheet(item: $editing) { c in
            ContactEditorSheet(editing: c, knownTags: ContactsWords.allTags(everyone)) { _ in
                router.show("Saved")
            }
        }
        .sheet(item: $importing) { file in
            ContactsImportSheet(file: file, year: shownYear) { result in
                router.show(ContactsWords.imported(result))
            }
        }
        .sheet(isPresented: $exporting) {
            ContactsExportSheet(tags: ContactsWords.allTags(everyone), years: ContactsWords.years(around: store.today))
        }
        .confirmationDialog(removing.map { "Remove \($0.label)?" } ?? "", isPresented: Binding(
            get: { removing != nil },
            set: { if !$0 { removing = nil } }
        ), titleVisibility: .visible, presenting: removing) { c in
            Button("Remove", role: .destructive) { Task { await remove(c) } }
            Button("Cancel", role: .cancel) {}
        }
    }

    // MARK: The list

    private var list: some View {
        // With no households at all the filters and the card year are controls for nothing: only the empty state.
        let any = !loaded || !everyone.isEmpty
        return List {
            if isTwoPane {
                // The households column carries the title and its actions (docs/app.md, The Address book): one
                // `+` and one overflow here, none in the window's toolbar over the household.
                HStack(spacing: Space.s) {
                    Text(ContactsWords.title).hfText(.title).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                        .accessibilityAddTraits(.isHeader)
                    Spacer(minLength: 0)
                    if canChange {
                        // + is a menu (docs/app.md 25): a household, or a CSV file of them.
                        Menu {
                            Button("Add a household", systemImage: "plus") { adding = true }
                            Button("Import CSV", systemImage: "square.and.arrow.down") { choosingFile = true }
                        } label: {
                            Image(systemName: "plus").font(.system(size: 17, weight: .semibold)).frame(width: Space.tapTarget, height: Space.tapTarget)
                        }
                        .accessibilityLabel("Add")
                    }
                    // Import CSV is said once, in `+` (round four's audit); the overflow keeps Export CSV.
                    Menu {
                        Button("Export CSV", systemImage: "square.and.arrow.up") { exporting = true }
                    } label: {
                        Image(systemName: "ellipsis").font(.system(size: 17, weight: .semibold)).frame(width: Space.tapTarget, height: Space.tapTarget)
                    }
                    .accessibilityLabel("More")
                }
                .foregroundStyle(Palette.ink)
                .buttonStyle(.plain)
                .listRowInsets(EdgeInsets(top: Space.xs, leading: Space.m, bottom: 0, trailing: Space.xs))
                .listRowBackground(Color.clear)
                .listRowSeparator(.hidden)
            }
            if any {
            Section {
                // The chips start on the cards' own edge, the same as the search above and the groups below.
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: Space.xs) {
                        ContactChip(title: typeSize.isAccessibilitySize ? "No address" : "Missing an address", on: missingOnly) { missingOnly.toggle() }
                            .accessibilityLabel("Missing an address")
                        ContactChip(title: "On the list", on: onListOnly) { onListOnly.toggle() }
                        ForEach(ContactsWords.allTags(everyone), id: \.self) { t in
                            ContactChip(title: ContactsWords.tag(t), on: tag == t) { tag = tag == t ? nil : t }
                        }
                    }
                }
                // The chip cut by the edge fades out before it, rather than showing as a flat-cut sliver.
                .overflowFade()
                .listRowInsets(EdgeInsets(top: Space.xs, leading: Space.m, bottom: Space.xs, trailing: Space.m))
                .listRowBackground(Color.clear)
            }
            .listSectionSpacing(Space.xs)

            Section {
                Picker("Year", selection: Binding(get: { shownYear }, set: { year = $0 })) {
                    ForEach(ContactsWords.years(around: store.today), id: \.self) { y in
                        Text(y).tag(y)
                    }
                }
                .pickerStyle(.segmented)
                // Broken only between its facts, never leaving a dot at a line's end.
                FactsLine(parts: ContactsWords.summary(everyone).components(separatedBy: " · "))
            } header: {
                HomeGroupHeading(text: "Holiday cards")
            }
            .listRowBackground(Color.clear)
            }

            Section {
                // The phone's empty state, composed on the paper (Import CSV is in the ••• menu); from medium up it's
                // the detail's, said once.
                if loaded && contacts.isEmpty && !isTwoPane {
                    EmptyPlace(symbol: "book.closed", words: ContactsWords.emptyList(anyAtAll: !everyone.isEmpty)) {
                        if everyone.isEmpty && canChange {
                            Button("Add a household") { adding = true }.buttonStyle(.main)
                        }
                    }
                    .listRowBackground(Color.clear)
                }
                ForEach(contacts) { c in
                    row(c)
                        .indexRow(selected: isTwoPane && (selectedID ?? contacts.first?.id) == c.id, split: isTwoPane)
                        .contextMenu {
                            Button("Copy address check", systemImage: "doc.on.doc") {
                                UIPasteboard.general.string = ContactsWords.addressCheck(c)
                                router.show("Copied the address check")
                            }
                            if canChange {
                                Button("Edit", systemImage: "pencil") { editing = c }
                                Button("Remove", systemImage: "trash", role: .destructive) { removing = c }
                            }
                        }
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

    private func row(_ c: Contact) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            Button { open(c) } label: {
                HStack(spacing: Space.s) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(c.label).hfText(.item).foregroundStyle(Palette.ink)
                        if let line = ContactsWords.missing(c.missingAddress) ?? ContactsWords.place(c) {
                            Text(line).hfText(.body).foregroundStyle(Palette.ink2)
                        }
                    }
                    Spacer(minLength: Space.xs)
                    if !isTwoPane {
                        Image(systemName: "chevron.right")
                            .font(.footnote.weight(.semibold))
                            .foregroundStyle(Palette.ink3)
                            .accessibilityHidden(true)
                    }
                }
                .frame(minHeight: Space.tapTarget)
                .contentShape(Rectangle())
            }
            .buttonStyle(.borderless)
            .accessibilityElement(children: .combine)

            if canChange {
                HomeFlowLayout(spacing: Space.xxs) {
                    ContactChip(title: "On the list", on: c.onCardList, small: true) { Task { await setCard(c, .onList, on: !c.onCardList) } }
                    ContactChip(title: "Sent", on: c.cardYear?.sentOn != nil, small: true) {
                        Task { await setCard(c, .sent, on: c.cardYear?.sentOn == nil) }
                    }
                    ContactChip(title: "Received", on: c.cardYear?.receivedOn != nil, small: true) {
                        Task { await setCard(c, .received, on: c.cardYear?.receivedOn == nil) }
                    }
                }
                .padding(.bottom, Space.xxs)
            } else if let card = c.cardYear {
                Text(ContactsWords.cardLine(card)).hfText(.small).foregroundStyle(Palette.ink2)
            }
        }
    }

    private func open(_ c: Contact) {
        if isTwoPane {
            selectedID = c.id
        } else {
            router.push(.contact(ContactRoute(id: c.id)))
        }
    }

    // MARK: Reading

    private func load() async {
        // Typing in the search waits a moment, so each letter doesn't read the list again.
        if !query.isEmpty, loaded {
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled else { return }
        }
        let y = shownYear
        var filter = ContactsFilter(query: query, tag: tag, missingAddressOnly: missingOnly)
        if onListOnly { filter.year = y } else { filter.includeCardYear = y }
        let asked = filter
        do {
            let shown = try await store.read { try await $0.contacts(asked) }
            let all = try await store.read { try await $0.contacts(ContactsFilter(includeCardYear: y)) }
            guard !Task.isCancelled else { return }
            contacts = shown
            everyone = all
            failure = nil
            if let t = tag, !ContactsWords.allTags(all).contains(t) { tag = nil }
            if let sel = selectedID, !shown.contains(where: { $0.id == sel }) { selectedID = nil }
        } catch {
            guard !Task.isCancelled else { return }
            failure = (error as? CoreRefusal)?.words(for: .other)
        }
        loaded = true
    }

    private func read(_ url: URL) async {
        do {
            let text = try await Task.detached { try ContactsFile.read(url) }.value
            importing = ContactsImportFile(csv: text, name: url.lastPathComponent)
        } catch {
            router.show("That file couldn't be read. Save it as CSV and try again.")
        }
    }

    // MARK: Changing

    private func setCard(_ c: Contact, _ what: CardToggle, on: Bool) async {
        let change = CardYearChange.toggle(what, on: on, card: c.cardYear, today: store.today)
        let id = c.id, y = shownYear
        do {
            _ = try await store.change { try await $0.setCardYear(id, year: y, change) }
        } catch {
            router.show(ContactsWords.saveFailed(error))
        }
    }

    private func remove(_ c: Contact) async {
        let id = c.id
        do {
            let done = try await store.change { try await $0.removeContact(id) }
            if selectedID == id { selectedID = nil }
            let entry = done.entry
            router.show("Removed \(c.label)", undo: { await store.undo(entry) })
        } catch {
            router.show(ContactsWords.saveFailed(error))
        }
        removing = nil
    }
}

/// A chip that's filled in ink while on: a filter, a tag, or a card's switch.
struct ContactChip: View {
    let title: String
    let on: Bool
    var small = false
    let action: () -> Void

    var body: some View {
        Button {
            Haptics.selection()
            action()
        } label: {
            HStack(spacing: small ? 2 : Space.xxs) {
                if on && small { Image(systemName: "checkmark").font(.caption2.weight(.bold)) }
                // A chip's words are never broken (a narrow column once showed "Receive / d").
                Text(title).lineLimit(1).fixedSize(horizontal: true, vertical: false)
            }
            .font(.onest(small ? 13 : 15, .medium, follows: small ? .footnote : .subheadline))
            .foregroundStyle(on ? Palette.sheet : Palette.ink)
            .padding(.horizontal, small ? Space.xs : Space.s)
            .padding(.vertical, small ? Space.xxs + 1 : Space.xs - 2)
            .background(on ? Palette.ink : Palette.row, in: Capsule())
            .overlay(Capsule().strokeBorder(on ? Color.clear : Palette.hairline))
            .frame(minHeight: Space.tapTarget)
            .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// A CSV file chosen in Files, to preview.
struct ContactsImportFile: Identifiable {
    let id = UUID()
    let csv: String
    let name: String
}

#Preview {
    NavigationStack { ContactsView() }
        .environment(HomeStore.preview())
        .environment(Router())
}

/// The address book's search: the system's, in the bar's drawer on a phone and in the toolbar from medium up.
private struct ContactsSearch: ViewModifier {
    let phone: Bool
    @Binding var text: String

    func body(content: Content) -> some View {
        if phone {
            content.searchable(text: $text, placement: .navigationBarDrawer(displayMode: .always), prompt: "Search")
        } else {
            content.searchable(text: $text, prompt: "Search")
        }
    }
}
