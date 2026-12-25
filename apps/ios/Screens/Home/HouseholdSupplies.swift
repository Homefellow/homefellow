import SwiftUI

extension HouseholdSupply {
    func lastChange(in history: ServiceHistory?) -> String? {
        guard let work, let record = history?.records.first(where: { $0.work == work }) else { return nil }
        guard let on = record.on else { return "Change recorded · Date unknown" }
        return "Last changed · " + HomeWords.partialDate(on)
    }
}

/// Each action is bound to one part on this particular item, including on a car
/// with two filters. The picker keeps the original choice until it is dismissed.
struct HouseholdSupplyRows: View {
    let supply: HouseholdSupply
    let page: EntityPage
    let store: HomeStore
    let edit: (ShownDetail) -> Void
    let log: (String) -> Void
    let saved: (String, EntryID?) -> Void
    @State private var shopping: HouseholdSupply?
    #if os(macOS)
    @State private var attribution: (field: ShownDetail, line: String)?
    #endif

    private var secondaryInk: Color {
        #if os(macOS)
        MacPalette.ink2
        #else
        Palette.ink2
        #endif
    }

    var body: some View {
        let details = page.typed + page.typedUnfilled
        if let part = details.first(where: { $0.id == supply.detail }) {
            VStack(alignment: .leading, spacing: 4) {
                Button { edit(part) } label: {
                    HStack {
                        Text(part.value.text ?? (part.id == "filter_size" ? "Add filter size" : "Add filter code"))
                            .font(.headline).multilineTextAlignment(.leading)
                        Spacer(minLength: 8)
                        Image(systemName: supply.item == nil ? "plus" : "pencil").foregroundStyle(secondaryInk)
                    }
                    .frame(minHeight: 44).contentShape(Rectangle())
                }.buttonStyle(.plain)
                .contextMenu { fieldActions(part) }
                .accessibilityHint("Edit \(supply.label.lowercased())")
                .accessibilityIdentifier("household.part." + supply.id)
                if let location = details.first(where: { $0.id == supply.locationDetail }) {
                    Button { edit(location) } label: {
                        Label {
                            VStack(alignment: .leading, spacing: 2) {
                                if let place = location.value.text {
                                    Text("Filter location").font(.caption).foregroundStyle(secondaryInk)
                                    Text(place)
                                } else { Text("Add filter location") }
                            }.multilineTextAlignment(.leading)
                        } icon: {
                            Image(systemName: "mappin.and.ellipse").foregroundStyle(secondaryInk)
                        }
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                    }.buttonStyle(.plain)
                    .contextMenu { fieldActions(location) }
                    .accessibilityLabel(location.value.text.map { "Filter location, " + $0 } ?? "Add filter location")
                    .accessibilityIdentifier("household.part.location")
                }
                #if os(macOS)
                if let attribution, details.contains(attribution.field) {
                    Text(attribution.line).font(.caption).foregroundStyle(secondaryInk)
                }
                #endif
                if let last = supply.lastChange(in: page.service) {
                    Text(last).font(.subheadline).foregroundStyle(secondaryInk).fixedSize(horizontal: false, vertical: true)
                }
                if (supply.item != nil && store.listsEnabled) || supply.work != nil {
                    Divider()
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 20) { actions }.fixedSize(horizontal: true, vertical: false)
                        VStack(alignment: .leading, spacing: 4) { actions }
                    }
                    .buttonStyle(.borderless)
                }
            }
            .sheet(item: $shopping) { choice in
                if let item = choice.item {
                    SupplyPicker(entity: page.id, detail: choice.detail, item: item, store: store) { message, entry in
                        shopping = nil
                        saved(message, entry)
                    }
                }
            }
        }
    }

    /// Keep the same edit and attribution paths when a fact moves out of Details.
    @ViewBuilder private func fieldActions(_ field: ShownDetail) -> some View {
        if let value = field.value.text {
            Button("Change") { edit(field) }
            #if os(macOS)
            Button("Copy") { MacContactActions.copy(value) }
            Button("Who set this?") {
                Task {
                    guard let source = HomeSaving.whoSetLine(.detail(field.id), type: page.entityType) else { return }
                    let author = try? await store.read { [id = page.id] in
                        try await $0.whoSet(table: source.table, row: id, column: source.column)
                    }
                    attribution = (field, author.flatMap { HomeWords.setBy($0, today: store.today) } ?? "Nobody has said who set this.")
                }
            }
            #else
            Button("Copy", systemImage: "doc.on.doc") { UIPasteboard.general.string = value }
            #endif
        }
    }

    @ViewBuilder private var actions: some View {
        if supply.item != nil && store.listsEnabled {
            Button { shopping = supply } label: {
                Label("Add to list", systemImage: "basket").frame(minHeight: 44)
            }
            .accessibilityLabel("Add \(supply.label.lowercased()) to a list")
            .accessibilityIdentifier("household.restock." + supply.id)
        }
        if let work = supply.work {
            Button { log(work) } label: {
                Label("Log change", systemImage: "checkmark.circle").frame(minHeight: 44)
            }
            .accessibilityLabel("Log \(supply.label.lowercased()) change")
            .accessibilityIdentifier("household.log." + supply.id)
        }
    }
}

/// No destination is preselected, even if there is only one list.
private struct SupplyPicker: View {
    let entity: RowID
    let detail: String
    let item: String
    let store: HomeStore
    let saved: (String, EntryID?) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var lists: [ListSummary]?
    @State private var newName = ""
    @State private var busy = false
    @State private var failure: String?

    private var trimmed: String { newName.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    if let lists {
                        if lists.isEmpty { Text("Create a list below, then choose it here.") }
                        ForEach(lists) { list in
                            Button {
                                Task { await add(item, to: list) }
                            } label: {
                                HStack {
                                    Text(list.name)
                                    Spacer()
                                    if list.isPrivateList {
                                        Label("Private", systemImage: "lock").foregroundStyle(.secondary)
                                    }
                                }.contentShape(Rectangle())
                            }.buttonStyle(.plain)
                            .accessibilityIdentifier("household.list." + list.id)
                        }
                    } else if failure == nil {
                        ProgressView()
                    } else {
                        Button("Try again") { Task { await load() } }
                    }
                } header: { Text(item).textCase(nil).fixedSize(horizontal: false, vertical: true) }
                if lists != nil {
                    Section("New shared list") {
                        TextField("List name", text: $newName)
                        Button("Create list") { Task { await create() } }.disabled(trimmed.isEmpty)
                    }
                }
                if let failure { Text(failure).foregroundStyle(.red) }
            }
            .disabled(busy)
            .navigationTitle("Add to a list")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() }.disabled(busy) }
            }
        }
        #if os(macOS)
        .frame(minWidth: 390, minHeight: 420)
        #endif
        .interactiveDismissDisabled(busy)
        .task { await load() }
    }

    private func load() async {
        failure = nil
        do { lists = try await store.read { try await $0.familyLists() } }
        catch { failure = "Couldn’t open Lists. Try again." }
    }

    private func create() async {
        let name = trimmed
        guard !busy, !name.isEmpty else { return }
        busy = true
        defer { busy = false }
        do {
            _ = try await store.change { try await $0.addList(name: name, icon: nil) }
            newName = ""
            lists = nil
            await load()
        } catch { failure = "Couldn’t create this list. Check the name and try again." }
    }

    private func add(_ text: String, to list: ListSummary) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        do {
            let action = MaintenanceAction.restock(entity, detail: detail, item: text, list: list.id)
            let done = try await store.change { try await $0.maintenance(action) }
            saved((done.entry == nil ? "Already on " : "Added to ") + list.name, done.entry)
        } catch let error as CoreRefusal where error.code == .outOfRange {
            failure = "This supply or Lists has changed. Close this sheet and check the item again."
        } catch {
            await load()
            failure = "Couldn’t add the item. Choose a list and try again."
        }
    }
}
