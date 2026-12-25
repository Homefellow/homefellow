import SwiftUI
import UIKit

// A household in the address book: its address as it goes on an envelope, the address check to copy or send ("Hi
// Alex & Priya, we're getting our holiday cards ready. Is this still the best address for you?…"), how to reach
// them, who in Home it's for, its tags and notes, and its cards by year. A grown-up edits and removes it. Pushed on
// an iPhone; beside the list on an iPad (`embedded`), with its name and actions above it.

struct ContactDetailView: View {
    let contactID: RowID
    var embedded = false

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var contact: Contact?
    @State private var gone = false
    @State private var editing = false
    @State private var removing = false

    private var canChange: Bool { !store.cannotChange && !store.isChildsDevice }

    var body: some View {
        VStack(spacing: 0) {
            if embedded, let contact {
                HStack(spacing: Space.s) {
                    Text(contact.label)
                        .hfText(.title)
                        .foregroundStyle(Palette.ink)
                        .accessibilityAddTraits(.isHeader)
                    Spacer()
                    actionsMenu(contact)
                        .foregroundStyle(Palette.ink)
                }
                .padding(.horizontal, Space.m)
                .padding(.vertical, Space.s)
                .background(Palette.row)
                Divider()
            }
            List {
                if let contact {
                    content(contact)
                } else if gone {
                    Section { EmptyLine(text: "This household was removed.") }
                        .listRowBackground(Palette.row)
                }
            }
            .listStyle(.plain)
            .scrollContentBackground(.hidden)
            .background(Palette.row.ignoresSafeArea())
            .pane()
        }
        .navigationTitle(embedded ? "" : (typeSize.isAccessibilitySize ? "Household" : contact?.label ?? ""))
        .navigationBarTitleDisplayMode(embedded || typeSize.isAccessibilitySize ? .inline : .large)
        .toolbar {
            if !embedded, let contact {
                ToolbarItem(placement: .topBarTrailing) { actionsMenu(contact) }
            }
        }
        .task(id: store.revision) { await load() }
        .refreshable {
            await store.syncNow()
            await load()
        }
        .sheet(isPresented: $editing) {
            if let contact {
                ContactEditorSheet(editing: contact, knownTags: []) { _ in router.show("Saved") }
            }
        }
        .confirmationDialog("Remove \(contact?.label ?? "this household")?", isPresented: $removing, titleVisibility: .visible) {
            Button("Remove", role: .destructive) { Task { await remove() } }
            Button("Cancel", role: .cancel) {}
        }
    }

    @ViewBuilder
    private func content(_ c: Contact) -> some View {
        Section {
            let lines = ContactsWords.addressLines(c)
            if lines.isEmpty {
                Text("No address yet").hfText(.body).foregroundStyle(Palette.ink2)
            } else {
                Text(lines.joined(separator: "\n"))
                    .hfText(.item)
                    .foregroundStyle(Palette.ink)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let missing = ContactsWords.missing(c.missingAddress), !lines.isEmpty {
                Text(missing).hfText(.body).foregroundStyle(Palette.ink2)
            }
            if let day = c.verifiedDay {
                Text(ContactsWords.addressChecked(day)).hfText(.small).foregroundStyle(Palette.ink2)
            }
        } header: {
            if typeSize.isAccessibilitySize, !embedded {
                Text(c.label).hfText(.title).foregroundStyle(Palette.ink)
                    .textCase(nil)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.isHeader)
            }
            HomeGroupHeading(text: "Address")
        }
        .listRowBackground(Palette.row)

        Section {
            Button {
                UIPasteboard.general.string = ContactsWords.addressCheck(c)
                Haptics.success()
                router.show("Copied the address check")
            } label: {
                Label("Copy address check", systemImage: "doc.on.doc")
                    .hfText(.item)
                    .foregroundStyle(Palette.ink)
                    .frame(minHeight: Space.tapTarget)
            }
            ShareLink(item: ContactsWords.addressCheck(c)) {
                Label("Send address check", systemImage: "square.and.arrow.up")
                    .hfText(.item)
                    .foregroundStyle(Palette.ink)
                    .frame(minHeight: Space.tapTarget)
            }
        }
        .listRowBackground(Palette.row)

        Section {
            detail("Greeting", c.greeting)
            detail("Who's in it", c.members)
            // A tap calls or writes; the words can still be selected with a long press.
            link("Phone", c.phone, ContactsWords.phoneLink(c.phone))
            link("Email", c.email, ContactsWords.emailLink(c.email))
            if let person = store.entity(c.person) {
                NavigationLink(value: Pushed.page(person.id)) {
                    LabeledContent {
                        Text(person.name).foregroundStyle(Palette.ink)
                    } label: {
                        Text("In Home").foregroundStyle(Palette.ink2)
                    }
                    .font(.hf(.item))
                }
            }
            if !c.tags.isEmpty {
                detail("Tags", c.tags.map(ContactsWords.tag).joined(separator: ", "))
            }
            if let notes = c.notes, !notes.isEmpty {
                VStack(alignment: .leading, spacing: Space.xxs) {
                    Text("Notes").hfText(.small).foregroundStyle(Palette.ink2)
                    Text(notes).hfText(.body).foregroundStyle(Palette.ink).textSelection(.enabled)
                }
                .padding(.vertical, Space.xxs)
            }
        } header: {
            HomeGroupHeading(text: "About them")
        }
        .listRowBackground(Palette.row)

        // This year's card, switched on the page itself, as in the list.
        if canChange {
            let year = String(store.today.year)
            let card = c.cardYears.first { $0.year == year }
            Section {
                FlowLayout(spacing: Space.xs) {
                    ContactChip(title: "On the list", on: card?.include == true) {
                        Task { await setCard(c, year: year, CardYearChange.toggle(.onList, on: card?.include != true, card: card, today: store.today)) }
                    }
                    ContactChip(title: "Sent", on: card?.sentOn != nil) {
                        Task { await setCard(c, year: year, CardYearChange.toggle(.sent, on: card?.sentOn == nil, card: card, today: store.today)) }
                    }
                    ContactChip(title: "Received", on: card?.receivedOn != nil) {
                        Task { await setCard(c, year: year, CardYearChange.toggle(.received, on: card?.receivedOn == nil, card: card, today: store.today)) }
                    }
                }
                .padding(.vertical, Space.xxs)
            } header: {
                HomeGroupHeading(text: ContactsWords.thisYearsCard(year))
            }
            .listRowBackground(Palette.row)
        }

        if !c.cardYears.isEmpty {
            Section {
                ForEach(c.cardYears, id: \.year) { y in
                    LabeledContent {
                        Text(ContactsWords.cardLine(y)).foregroundStyle(Palette.ink).multilineTextAlignment(.trailing)
                    } label: {
                        Text(y.year).foregroundStyle(Palette.ink2)
                    }
                    .font(.hf(.body))
                }
            } header: {
                HomeGroupHeading(text: "Holiday cards")
            }
            .listRowBackground(Palette.row)
        }

        if canChange {
            Section {
                Button("Remove \(c.label)", role: .destructive) { removing = true }
                    .plainWords()
            }
            .listRowBackground(Color.clear)
        }
    }

    /// A phone number or email that opens the phone or mail when tapped, when it has one.
    @ViewBuilder
    private func link(_ label: String, _ value: String?, _ url: URL?) -> some View {
        if let value, !value.isEmpty {
            if let url {
                LabeledContent {
                    Link(value, destination: url).foregroundStyle(Palette.ink).multilineTextAlignment(.trailing)
                        .contextMenu {
                            Button("Copy", systemImage: "doc.on.doc") { UIPasteboard.general.string = value }
                        }
                } label: {
                    Text(label).foregroundStyle(Palette.ink2)
                }
                .font(.hf(.item))
            } else {
                detail(label, value)
            }
        }
    }

    private func setCard(_ c: Contact, year: String, _ change: CardYearChange) async {
        let id = c.id
        do {
            _ = try await store.change { try await $0.setCardYear(id, year: year, change) }
            await load()
        } catch {
            router.show(ContactsWords.saveFailed(error))
        }
    }

    /// A field and its value, when it has one.
    @ViewBuilder
    private func detail(_ label: String, _ value: String?) -> some View {
        if let value, !value.isEmpty {
            LabeledContent {
                Text(value).foregroundStyle(Palette.ink).multilineTextAlignment(.trailing).textSelection(.enabled)
            } label: {
                Text(label).foregroundStyle(Palette.ink2)
            }
            .font(.hf(.item))
        }
    }

    private func actionsMenu(_ c: Contact) -> some View {
        Menu {
            Button("Copy address check", systemImage: "doc.on.doc") {
                UIPasteboard.general.string = ContactsWords.addressCheck(c)
                router.show("Copied the address check")
            }
            if let line = ContactsWords.addressLine(c) {
                Button("Copy address", systemImage: "envelope") {
                    UIPasteboard.general.string = line
                    router.show("Copied the address")
                }
            }
            if canChange {
                Button("Edit", systemImage: "pencil") { editing = true }
                Button("Remove", systemImage: "trash", role: .destructive) { removing = true }
            }
        } label: {
            Image(systemName: "ellipsis")
        }
        .accessibilityLabel("More")
    }

    private func load() async {
        let id = contactID
        do {
            contact = try await store.read { try await $0.contact(id) }
            gone = false
        } catch let r as CoreRefusal where r.code == .notThere {
            contact = nil
            gone = true
        } catch {}
    }

    private func remove() async {
        guard let c = contact else { return }
        let id = c.id
        do {
            let done = try await store.change { try await $0.removeContact(id) }
            let entry = done.entry
            router.show("Removed \(c.label)", undo: { await store.undo(entry) })
            if !embedded { dismiss() }
        } catch {
            router.show(ContactsWords.saveFailed(error))
        }
    }
}
