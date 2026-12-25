import SwiftUI

// Making or editing a photo collection: its title (the one thing needed), what it's for (Collection, Holiday cards
// or Frame, each with its line), the year it's for (picked, never typed) and a note. ✕ cancels; ✓ saves only what
// changed. A grown-up's.

struct PhotoCollectionEditorSheet: View {
    /// The note's example, as a placeholder (docs/app.md: a note, for example "Pick by December 1").
    static let noteExample = "Pick by December 1"
    /// The collection to edit; nil makes one.
    let editing: PhotoCollection?
    /// What a new one is for, to begin with.
    var kind: PhotoCollectionKind = .collection
    let onSaved: (RowID) -> Void

    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var draft = PhotoCollectionDraft()
    @State private var delivery: PhotoDelivery?
    @State private var saving = false
    @State private var failure: String?
    @FocusState private var titleFocused: Bool

    init(editing: PhotoCollection?, kind: PhotoCollectionKind = .collection, onSaved: @escaping (RowID) -> Void) {
        self.editing = editing
        self.kind = kind
        self.onSaved = onSaved
    }

    /// The years offered: none, last year, this year and next, and the collection's own.
    private var years: [String] {
        var ys = PhotosWords.years(around: store.today)
        if let y = editing?.year, !ys.contains(y) { ys.insert(y, at: 0) }
        return ys
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("\(String(store.today.year)) holiday cards", text: $draft.title, prompt: FieldPrompt.of("\(String(store.today.year)) holiday cards"))
                        .font(.onest(22, follows: .title2))
                        .textInputAutocapitalization(.sentences)
                        .focused($titleFocused)
                }
                .listRowBackground(Palette.row)

                Section {
                    ForEach(PhotoCollectionKind.allCases) { k in
                        Button {
                            Haptics.selection()
                            draft.kind = k
                            if k == .holidayCard, draft.year.isEmpty { draft.year = String(store.today.year) }
                        } label: {
                            HStack(spacing: Space.s) {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(PhotosWords.kind(k)).hfText(.item).foregroundStyle(Palette.ink)
                                    Text(PhotosWords.kindDetail(k)).hfText(.small).foregroundStyle(Palette.ink2)
                                }
                                Spacer()
                                if draft.kind == k {
                                    Image(systemName: "checkmark").font(.body.weight(.semibold)).foregroundStyle(Palette.ink)
                                }
                            }
                            .frame(minHeight: Space.tapTarget)
                            .contentShape(Rectangle())
                        }
                        .accessibilityAddTraits(draft.kind == k ? .isSelected : [])
                    }
                } header: {
                    HomeGroupHeading(text: "For")
                }
                .listRowBackground(Palette.row)

                Section {
                    Picker(selection: $draft.year) {
                        Text("None").tag("")
                        ForEach(years, id: \.self) { y in
                            Text(y).tag(y)
                        }
                    } label: {
                        Text("Year").foregroundStyle(Palette.ink)
                    }
                    .font(.hf(.item))
                    TextField("Note", text: $draft.note, prompt: Text(PhotoCollectionEditorSheet.noteExample), axis: .vertical)
                        .lineLimit(2...5)
                        .font(.hf(.body))
                }
                .listRowBackground(Palette.row)

                if let failure {
                    Section { FailedLine(text: failure) }
                        .listRowBackground(Color.clear)
                }
            }
            .personalForm()
            // Editing one, titled with its name ("2026 holiday cards"), never "Edit".
            .navigationTitle(editing.map(\.title) ?? PhotosWords.newCollection)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { ToolbarCancelButton { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    ToolbarConfirmButton(fallbackTitle: editing == nil ? "Make" : "Save", accessibilityLabel: editing == nil ? "Make collection" : "Save") {
                        Task { await save() }
                    }
                    .disabled(saving || !draft.hasTitle)
                }
            }
            .onAppear(perform: fill)
        }
        .presentationDragIndicator(.visible)
    }

    private func fill() {
        guard delivery == nil else { return }
        delivery = PhotoDelivery(editing, access: store.accessGeneration)
        if let editing {
            draft = PhotoCollectionDraft(editing)
        } else {
            draft = PhotoCollectionDraft(kind: kind, year: kind == .holidayCard ? String(store.today.year) : "")
            titleFocused = true
        }
    }

    private func save() async {
        guard !saving else { return }
        saving = true
        defer { saving = false }
        do {
            guard let request = try delivery?.request(draft, access: store.accessGeneration) else { return }
            let id = try await request.save(in: store)
            Haptics.success()
            onSaved(id)
            dismiss()
        } catch {
            failure = PhotosWords.saveFailed(error)
        }
    }
}
