import MapKit
import SwiftUI

// "Find a business" (docs/app.md section 16): Apple Maps' search, in its own sheet over the adding sheet. It opens
// with the kind's word in the field ("vet") and, before anything is sent, the line that the words go to Apple and
// nothing else about the home does. Nothing is searched until the person asks: the keyboard's Search key or the
// Search button. A tap on a result fills in its name, phone, address and website.

struct FindBusinessSheet: View {
    /// The kind of help, for each result's symbol.
    let does: String
    let picked: (FoundBusiness) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var model: BusinessSearchModel
    @FocusState private var focused: Bool

    init(words: String, does: String, searching: any BusinessSearching = MapsBusinessSearch(), picked: @escaping (FoundBusiness) -> Void) {
        self.does = does
        self.picked = picked
        _model = State(initialValue: BusinessSearchModel(words: words, searching: searching))
    }

    private var kind: AddKind { HelperKinds.kind(does) ?? HelperKinds.other }

    var body: some View {
        @Bindable var model = model
        NavigationStack {
            List {
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        Text("What you type goes to Apple, to search, when you tap Search. Nothing else about your home does.")
                            .hfText(.body).foregroundStyle(Palette.ink2)
                        AddCapsule(label: model.phase == .looking ? "Looking…" : "Search", symbol: "magnifyingglass") {
                            focused = false
                            Task { await model.search() }
                        }
                        .disabled(model.trimmed.isEmpty || model.phase == .looking)
                    }
                }
                .listRowBackground(Color.clear)
                .listRowInsets(EdgeInsets(top: 0, leading: Space.margin, bottom: 0, trailing: Space.margin))
                if !model.results.isEmpty {
                    Section {
                        Map(initialPosition: .automatic, interactionModes: []) {
                            ForEach(model.results) { b in
                                Marker(b.name, systemImage: kind.symbol, coordinate: CLLocationCoordinate2D(latitude: b.latitude, longitude: b.longitude))
                            }
                        }
                        .id(model.results)
                        .frame(height: 150)
                        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                        .accessibilityHidden(true)
                    }
                    .listRowBackground(Color.clear)
                    .listRowInsets(EdgeInsets(top: 0, leading: Space.margin, bottom: 0, trailing: Space.margin))
                    Section {
                        ForEach(model.results) { b in
                            Button { picked(b) } label: {
                                AddWayRow(picture: .symbol(kind.symbol, kind.fill), title: b.name, detail: b.address, chevron: false)
                            }
                        }
                    }
                    .listRowBackground(Palette.row)
                } else if model.phase == .done {
                    Section { Text("Nothing found for “\(model.searched ?? "")”.").hfText(.body).foregroundStyle(Palette.ink2) }.listRowBackground(Color.clear)
                } else if model.phase == .failed {
                    Section { FailedLine(text: "Apple Maps can't be reached. Check the connection, or type a name instead.") }
                        .listRowBackground(Color.clear)
                }
            }
            .listStyle(.insetGrouped)
            .paperList()
            .navigationTitle("Find a business")
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $model.query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Search Apple Maps")
            .textInputAutocapitalization(.never)
            .searchFocused($focused)
            .onSubmit(of: .search) { Task { await model.search() } }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { ToolbarCloseButton(fallbackTitle: "Cancel", accessibilityLabel: "Cancel") { dismiss() } }
            }
            .onAppear { focused = model.trimmed.isEmpty }
            .onDisappear { model.reset() }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
    }
}
