import SwiftUI

/// A filter is a detail of an existing unit, even when entered from Home systems.
struct AirFilterSheet: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var selected: RowID?
    @State private var failure = false
    @State private var edit: HomeDetailEdit?
    @State private var revision = ""

    private var units: [EntitySummary] {
        store.lists.filterUnits
    }

    var body: some View {
        Group {
            if let edit, let selected, units.contains(where: { $0.id == selected }) {
                HomeDetailSheet(edit: edit, entity: selected, type: .appliance, revision: revision)
            } else {
                NavigationStack {
                    List {
                        if units.isEmpty {
                            Section {
                                ForEach(ApplianceKinds.systems.filter { ["furnace", "air_conditioner"].contains($0.id) }) { kind in
                                    Button { router.present(HouseholdSuggestion.appliance(kind).route) } label: {
                                        AddWayRow(picture: .symbol(kind.symbol, kind.fill), title: kind.id == "furnace" ? "Add a furnace" : "Add an air conditioner")
                                    }
                                }
                            } header: {
                                Text("Add the unit first so you’ll know which filter fits it.").textCase(nil)
                            }
                        } else {
                            Section("Which unit takes this filter?") {
                                ForEach(units) { unit in
                                    Button { selected = unit.id } label: {
                                        AddWayRow(picture: .symbol("wind", .sky), title: unit.householdName)
                                    }
                                }
                            }
                            if failure {
                                Button("Couldn’t load the filter. Try again") { failure = false }
                            }
                        }
                    }
                    .paperList()
                    .navigationTitle("Air filter")
                    .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
                }
            }
        }
        .onAppear { if units.count == 1 { selected = units.first?.id } }
        .task(id: failure ? nil : selected) {
            guard let id = selected, !failure else { return }
            let today = store.today
            do {
                let page = try await store.read { try await $0.entityPage(id, today: today) }
                guard !Task.isCancelled, selected == id else { return }
                revision = page.editRevision ?? ""
                edit = HomeDetails.airFilter(in: page)
            } catch {
                if !Task.isCancelled { failure = true }
            }
        }
    }
}
