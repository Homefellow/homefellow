import SwiftUI

// Bringing a CSV file into the address book (a grown-up's): what it would do first ("12 new · 3 to update · 1
// can't be added"), each column with the field it's read as (a menu to change it or leave it out), a tag for
// everyone, putting everyone on this year's card list, bringing back households someone removed, and each row with
// what it would be and why it can't be added. Import runs it, and the note says what it did ("Added 12, updated 3").

struct ContactsImportSheet: View {
    let onImported: (CsvImported) -> Void

    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var model: ContactsImporting

    init(file: ContactsImportFile, year: String, onImported: @escaping (CsvImported) -> Void) {
        self.onImported = onImported
        _model = State(initialValue: ContactsImporting(csv: file.csv, fileName: file.name, year: year))
    }

    var body: some View {
        NavigationStack {
            List {
                if let preview = model.preview {
                    Section {
                        Text(ContactsWords.counts(preview.counts)).hfText(.body).foregroundStyle(Palette.ink)
                    } header: {
                        HomeGroupHeading(text: model.fileName)
                    }
                    .listRowBackground(Palette.row)

                    Section {
                        ForEach(preview.columns) { column in
                            Picker(selection: Binding(get: { model.field(of: column) }, set: { model.choose($0, for: column) })) {
                                Text(ContactsWords.field(nil)).tag(String?.none)
                                ForEach(CsvField.words, id: \.self) { word in
                                    Text(ContactsWords.field(word)).tag(String?.some(word))
                                }
                            } label: {
                                Text(column.header.isEmpty ? "Column \(column.column + 1)" : column.header).foregroundStyle(Palette.ink)
                            }
                            .font(.hf(.item))
                        }
                    } header: {
                        HomeGroupHeading(text: "Columns")
                    } footer: {
                        if !preview.hasLabel {
                            Text("Choose the column with the name on the envelope.").hfText(.small).foregroundStyle(Palette.ink2)
                        }
                    }
                    .listRowBackground(Palette.row)

                    Section {
                        TextField("Tag for everyone", text: $model.defaultTag, prompt: FieldPrompt.of("Tag for everyone"))
                            .font(.hf(.item))
                        Toggle(isOn: $model.putOnCardList) {
                            Text("Put everyone on the \(model.year) card list").hfText(.item).foregroundStyle(Palette.ink)
                        }
                        .tint(Palette.ink)
                        if preview.counts.previouslyRemoved > 0 || model.restoreRemoved {
                            Toggle(isOn: $model.restoreRemoved) {
                                Text("Bring back removed households").hfText(.item).foregroundStyle(Palette.ink)
                            }
                            .tint(Palette.ink)
                        }
                    }
                    .listRowBackground(Palette.row)

                    Section {
                        ForEach(preview.rows) { row in ContactsImportRow(row: row) }
                    } header: {
                        HomeGroupHeading(text: "In the file")
                    }
                    .listRowBackground(Palette.row)
                } else if model.failure == nil {
                    Section {
                        ProgressView().frame(maxWidth: .infinity)
                    }
                    .listRowBackground(Color.clear)
                }
                if let failure = model.failure {
                    Section { FailedLine(text: failure) }
                        .listRowBackground(Color.clear)
                }
            }
            .personalForm()
            .navigationTitle("Import")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { ToolbarCancelButton { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    ToolbarConfirmButton(fallbackTitle: "Import", accessibilityLabel: "Import") {
                        Task {
                            if let result = await model.run(store) {
                                Haptics.success()
                                onImported(result)
                                dismiss()
                            }
                        }
                    }
                    .disabled(!model.canImport)
                }
            }
            .task(id: model.previewKey) {
                await model.refresh(store, after: .milliseconds(350))
            }
        }
        .presentationDragIndicator(.visible)
    }
}

/// One row of the file: its name, what importing it would do, and why it can't be added.
private struct ContactsImportRow: View {
    let row: CsvRow

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.s) {
            VStack(alignment: .leading, spacing: 2) {
                Text(row.label ?? "No name").hfText(.item).foregroundStyle(row.label == nil ? Palette.ink3 : Palette.ink)
                let place = [row.text("city"), row.text("region")].compactMap { $0 }.joined(separator: ", ")
                if !place.isEmpty {
                    Text(place).hfText(.body).foregroundStyle(Palette.ink2)
                }
                // What an update would change: "Changes street and tags".
                if row.status == .update, let changes = ContactsWords.changes(row.changes) {
                    Text(changes).hfText(.small).foregroundStyle(Palette.ink2)
                }
                if !row.problems.isEmpty {
                    Text(row.problems.map(ContactsWords.problem).joined(separator: " · ")).hfText(.small).foregroundStyle(Palette.error)
                } else if let missing = ContactsWords.missing(row.missingAddress) {
                    Text(missing).hfText(.small).foregroundStyle(Palette.ink2)
                }
            }
            Spacer(minLength: Space.xs)
            Text(ContactsWords.status(row.status)).hfText(.small).foregroundStyle(row.status == .invalid ? Palette.error : Palette.ink2)
        }
        .padding(.vertical, Space.xxs)
        .accessibilityElement(children: .combine)
    }
}
