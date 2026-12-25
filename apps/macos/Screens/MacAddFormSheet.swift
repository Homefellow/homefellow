import AppKit
import SwiftUI

// Adding someone or a pet on a Mac (docs/app.md section 16): one form, as the iPhone's. The name first (with an
// example by kind: "Biscuit", "Gran"), and under it a line when someone of that name is already here; what kind as
// taps, none chosen to start (a pet's kind names it, "The dog", when nothing is typed); Lives here for someone;
// the face tray's first row; then More about Biscuit, folded: the rest of the kind's fields (born and breed, a
// birthday and a phone) and, once a kind is chosen, its typed details. Add Biscuit adds it in one change.

struct MacAddFormSheet: View {
    let adding: HomeAddition
    var kind: String?
    var initialName = ""
    let store: HomeStore
    @Bindable var router: MacRouter
    var onAdded: ((RowID, String, String?) -> Void)?

    @Environment(\.householdAddArea) private var originArea
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var chosenKind: String?
    @State private var livesHere = true
    @State private var face: String?
    @State private var photo: NSImage?
    @State private var more = false
    @State private var values: [String: HomeDetailValue] = [:]
    @State private var unfinishedDates: [String: DateDraft] = [:]
    @State private var typed: [DetailField] = []
    @State private var already: Found?
    @State private var addAnother = false
    @State private var failure: String?
    @State private var busy = false
    @State private var added: Done?
    @State private var notSaved: String?
    @State private var newID = (UUID().uuidString + UUID().uuidString).replacingOccurrences(of: "-", with: "").lowercased().prefix(32).description

    @State private var delivery = AdditionDelivery()
    @State private var original: (name: String, kind: String?)?
    @State private var askDiscard = false

    private var changed: Bool {
        guard let original, added == nil else { return false }
        return trimmed != original.name || chosenKind != original.kind || !livesHere || face != nil || photo != nil
            || !unfinishedDates.isEmpty || values.values.contains { $0 != .clear }
    }

    private func cancel() {
        guard !busy else { return }
        if changed { askDiscard = true } else { dismiss() }
    }

    private var type: EntityType { adding.entityType }
    private var trimmed: String { name.trimmed }

    var body: some View {
        MacModalSheet(HomeWords.addTitle(adding), width: 580, scroll: .fits(MacSheetMetrics.editorScroll), margins: false, close: cancel) {
            Form {
                Section {
                    HStack(spacing: MacSpace.s) {
                        Group {
                            if let photo {
                                Image(nsImage: photo).resizable().scaledToFill().frame(width: 44, height: 44).clipShape(Circle())
                            } else {
                                MacAvatarView(store: store, id: newID, name: trimmed.isEmpty ? HomeWords.namePlaceholder(adding) : trimmed, picture: face, size: 44)
                            }
                        }
                        VStack(alignment: .leading, spacing: 2) {
                            TextField("Name", text: $name, prompt: Text(HomeWords.namePlaceholder(adding)).foregroundStyle(MacPalette.ink3))
                                .labelsHidden()
                                .multilineTextAlignment(.leading)
                                .font(.custom("Onest-Medium", size: 20))
                                .foregroundStyle(MacPalette.ink)
                                .textFieldStyle(.plain)
                            // What the waiting sun still needs, under the name it waits for (docs/app.md, The layouts).
                            if trimmed.isEmpty && added == nil {
                                Text(HomeAdding.stillNeeded(adding)).macText(.small).foregroundStyle(MacPalette.ink2)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.vertical, MacSpace.xxs)
                    if let already, !addAnother, added == nil {
                        VStack(alignment: .leading, spacing: MacSpace.xs) {
                            Text("\(already.name) is already here.").macText(.body).foregroundStyle(MacPalette.ink)
                            HStack(spacing: MacSpace.l) {
                                Button("Open \(already.name)") { open(already) }.buttonStyle(.macLink)
                                Button("Add another") { addAnother = true }.buttonStyle(.macLink)
                            }
                        }
                    }
                }
                Section("What kind") {
                    MacChoiceTaps(choices: HomeWords.kindTaps(adding), chosen: $chosenKind)
                        .padding(.vertical, MacSpace.xxs)
                    if type == .person {
                        Toggle("Lives here", isOn: $livesHere)
                    }
                }
                Section("Picture") {
                    MacFaceTray(name: trimmed.isEmpty ? HomeWords.namePlaceholder(adding) : trimmed, id: newID, type: type, kind: chosenKind,
                                current: photo == nil ? face : nil, store: store, oneRow: true) { choice in
                        switch choice {
                        case .letter: face = nil; photo = nil
                        case .face(let f): face = f; photo = nil
                        case .photo(let p): photo = p
                        }
                    }
                    .padding(.vertical, MacSpace.xxs)
                }
                // More about Biscuit, folded: a row that opens the rest of the kind's fields as the card's own rows.
                Section {
                    Button { more.toggle() } label: {
                        HStack(spacing: MacSpace.xs) {
                            Text(HomeWords.moreAbout(name, person: type == .person, type: type, kind: chosenKind))
                                .macText(.item).foregroundStyle(MacPalette.ink)
                            Spacer(minLength: MacSpace.xs)
                            Image(systemName: "chevron.right").font(.system(size: 10, weight: .semibold)).foregroundStyle(MacPalette.ink2)
                                .rotationEffect(.degrees(more ? 90 : 0))
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(more ? .isSelected : [])
                    if more {
                        ForEach(HomeDetails.whenAdding(type), id: \.self) { id in
                            MacFieldEditor(id: id, label: HomeDetails.label(id), control: HomeDetails.addingControl(id), value: binding(id), unfinished: $unfinishedDates[id], today: store.today)
                        }
                        ForEach(typed) { d in
                            MacFieldEditor(id: d.id, label: d.label, control: HomeDetailControl.of(d), choices: d.choices, value: binding(d.id), unfinished: $unfinishedDates[d.id], today: store.today)
                        }
                    }
                }
                if let notSaved, let added {
                    Section {
                        MacModalFailure(notSaved)
                        HStack(spacing: MacSpace.l) {
                            Button("Try again") { Task { await saveRest(added.id) } }.buttonStyle(.macLink)
                            Button("Open \(trimmed)") { finish(added.id) }.buttonStyle(.macLink)
                        }
                    }
                }
            }
            // The sheet scrolls, not the form: it's as tall as its cards (More about… opens it further) up to a sheet's most.
            .macSheetForm(scrolls: false)
        } foot: {
            // Cancel and the sun at one size, trailing; the words under the name say what the dimmed sun waits for.
            MacSheetFoot(failure: !more && !unfinishedDates.isEmpty ? "Finish or clear the date in More about." : failure, cancel: cancel) {
                (already == nil || addAnother) && added == nil
                    ? (HomeWords.addButton(name), !(trimmed.isEmpty || busy) && unfinishedDates.isEmpty, { Task { await add() } })
                    : nil
            }
        }
        .onAppear {
            guard original == nil else { return }
            if name.isEmpty { name = initialName }
            if chosenKind == nil, let kind { chosenKind = kind; nameFrom(old: nil, new: kind) }
            original = (trimmed, chosenKind)
        }
        .alert("Discard changes?", isPresented: $askDiscard) {
            Button("Keep editing", role: .cancel) {}
            Button("Discard", role: .destructive) { dismiss() }
        }
        .onChange(of: chosenKind) { old, new in nameFrom(old: old, new: new) }
        .task(id: chosenKind) { await loadTyped() }
        .task(id: trimmed) { await lookForName() }
    }

    /// A pet's kind names it while nothing else is typed: "The dog".
    private func nameFrom(old: String?, new: String?) {
        let before = HomeAdding.nameFromKind(adding, old)
        if trimmed.isEmpty || (before != nil && name == before) {
            name = HomeAdding.nameFromKind(adding, new) ?? (name == before ? "" : name)
        }
    }

    private func binding(_ id: String) -> Binding<HomeDetailValue> {
        Binding(get: { values[id] ?? .clear }, set: { values[id] = $0 })
    }

    private func lookForName() async {
        let q = trimmed
        addAnother = false
        guard !q.isEmpty else { already = nil; return }
        try? await Task.sleep(for: .milliseconds(300))
        guard !Task.isCancelled else { return }
        let found = (try? await store.read { try await $0.find(q, limit: 5) }) ?? []
        already = HomeAdding.already(found)
    }

    private func loadTyped() async {
        let k = chosenKind
        let fields = (try? await store.read { [type] in try await $0.detailsFor(type, kind: k) }) ?? []
        guard !Task.isCancelled else { return }
        typed = k == nil ? [] : fields
    }

    private func open(_ found: Found) {
        dismiss()
        if let onAdded { onAdded(found.id, found.name, found.kind); return }
        router.openHouseholdItem(found.id)
    }

    private func add() async {
        guard !busy, added == nil, unfinishedDates.isEmpty, !trimmed.isEmpty else { return }
        busy = true
        defer { busy = false }
        failure = nil
        let new = HomeAdding.newEntity(type: type, name: trimmed, kind: chosenKind, livesHere: livesHere, face: photo == nil ? face : nil, values: values)
        do {
            let action = HouseholdAddition.form(new, id: newID, fields: typed, values: values)
            let done = try await delivery.save(action, in: store)
            added = done
            await saveRest(done.id)
        } catch {
            failure = MacWords.failure(error)
        }
    }

    /// The photo, after the one change that adds it; said plainly if it didn't save.
    private func saveRest(_ id: RowID) async {
        if let photo {
            do {
                try await store.setPhoto(photo, for: id)
            } catch {
                notSaved = HomeAdding.notSaved(name: trimmed, missed: ["photo"])
                return
            }
        }
        notSaved = nil
        finish(id)
    }

    private func finish(_ id: RowID) {
        dismiss()
        if let onAdded {
            onAdded(id, trimmed, chosenKind)
            return
        }
        router.finishHouseholdSave(id, note: "Added", entry: notSaved == nil ? added?.entry : nil,
                                   area: originArea, lists: store.lists)
    }
}
