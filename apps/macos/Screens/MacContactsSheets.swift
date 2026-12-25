import AppKit
import SwiftUI
import UniformTypeIdentifiers

// The Mac address book's sheets: adding or editing a household (the address checked on is picked, never typed),
// previewing and importing a CSV file with each column's field to choose, and exporting a file for Shutterfly,
// Minted, Avery labels or everything.

// MARK: Add or edit a household

struct MacContactEditorSheet: View {
    let store: HomeStore
    /// The household to edit; nil adds one.
    let editing: Contact?
    /// Every tag the address book has, to tap.
    let knownTags: [String]
    let onSaved: (RowID) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var draft = ContactDraft()
    @State private var delivery: ContactDelivery?
    @State private var checked = false
    @State private var checkedOn = Date()
    @State private var newTag = ""
    @State private var busy = false
    @State private var failure: String?

    var body: some View {
        // An edit sheet names what it changes ("Aunt Sarah"), never just "Edit".
        MacModalSheet(editing.map(\.label).flatMap { $0.isEmpty ? nil : $0 } ?? ContactsWords.editorTitle(adding: editing == nil),
                      width: 540, scroll: .fits(MacSheetMetrics.editorScroll), margins: false, close: { dismiss() }) {
            Form {
                Section {
                    MacRowField("Name on the envelope", text: $draft.label, prompt: "The Miller Family")
                    MacRowField("Greeting", text: $draft.greeting, prompt: "Alex & Priya")
                    MacRowField("Who's in it", text: $draft.members, prompt: "Alex, Priya, Leo, Maya")
                    Picker("In Home", selection: $draft.person) {
                        Text("No one").tag(RowID?.none)
                        ForEach(store.lists.people) { p in
                            Text(p.name).tag(RowID?.some(p.id))
                        }
                    }
                }

                Section("Address") {
                    MacRowField("Street", text: $draft.street1, prompt: "12 Oak St")
                    MacRowField("Apartment or suite", text: $draft.street2)
                    MacRowField("City", text: $draft.city)
                    MacRowField("State or region", text: $draft.region)
                    MacRowField("ZIP or postal code", text: $draft.postalCode)
                    MacRowField("Country", text: $draft.country)
                    Toggle("Address checked", isOn: $checked)
                    if checked {
                        LabeledContent("Checked on") {
                            MacDayField("Checked on", date: $checkedOn, in: ...Date.now, zone: store.zone)
                        }
                    }
                }

                Section("How to reach them") {
                    MacRowField("Phone", text: $draft.phone)
                    MacRowField("Email", text: $draft.email)
                }

                Section("Tags") {
                    MacTagPicker(known: knownTags, chosen: $draft.tags)
                        .padding(.vertical, MacSpace.xxs)
                    HStack(spacing: MacSpace.xs) {
                        TextField("New tag", text: $newTag, prompt: Text("Book club").foregroundStyle(MacPalette.ink3))
                            .labelsHidden()
                            .foregroundStyle(MacPalette.ink)
                            .onSubmit { addTag() }
                        Button("Add") { addTag() }
                            .buttonStyle(.macLink)
                            .disabled(ContactsWords.canonicalTag(newTag) == nil)
                    }
                }

                Section("Notes") {
                    TextField("Notes", text: $draft.notes, axis: .vertical)
                        .lineLimit(3...8)
                        .labelsHidden()
                        .foregroundStyle(MacPalette.ink)
                }
            }
            .macSheetForm(scrolls: false)
        } foot: {
            MacSheetFoot(failure: failure, cancel: { dismiss() }) {
                (editing == nil ? "Add" : "Save", !(busy || !draft.hasLabel), { Task { await save() } })
            }
        }
        .onAppear(perform: fill)
    }

    private func fill() {
        guard delivery == nil else { return }
        delivery = ContactDelivery(editing)
        guard let editing else { return }
        draft = ContactDraft(editing)
        if let day = editing.verifiedDay {
            checked = true
            checkedOn = day.start(in: store.zone)
        }
    }

    private func addTag() {
        guard let t = ContactsWords.canonicalTag(newTag) else { return }
        if !draft.tags.contains(t) { draft.tags.append(t) }
        newTag = ""
    }

    private func save() async {
        guard !busy, delivery?.original?.id == editing?.id else { return }
        var d = draft
        d.verifiedOn = checked ? Day(checkedOn, in: store.zone) : nil
        guard let submission = delivery?.request(d) else { return }
        busy = true
        defer { busy = false }
        do {
            let id = try await submission.save(in: store)
            onSaved(id)
            dismiss()
        } catch {
            failure = ContactsWords.saveFailed(error)
        }
    }
}

/// The tags to tap: every tag the address book has and those chosen here, each a chip that's filled while chosen.
struct MacTagPicker: View {
    let known: [String]
    @Binding var chosen: [String]

    var body: some View {
        let all = Array(Set(known + chosen)).sorted()
        if all.isEmpty {
            Text("No tags yet")
                .macText(.body)
                .foregroundStyle(MacPalette.ink2)
        } else {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 110), spacing: MacSpace.xs)], alignment: .leading, spacing: MacSpace.xs) {
                ForEach(all, id: \.self) { t in
                    MacContactChip(title: ContactsWords.tag(t), on: chosen.contains(t)) {
                        if let i = chosen.firstIndex(of: t) { chosen.remove(at: i) } else { chosen.append(t) }
                    }
                }
            }
        }
    }
}

// MARK: Import a CSV file

struct MacContactsImportSheet: View {
    let store: HomeStore
    let onImported: (CsvImported) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var model: ContactsImporting

    init(store: HomeStore, file: MacContactsFile, year: String, onImported: @escaping (CsvImported) -> Void) {
        self.store = store
        self.onImported = onImported
        _model = State(initialValue: ContactsImporting(csv: file.csv, fileName: file.name, year: year))
    }

    var body: some View {
        // The iPhone's headings: "Import", then the file's name over what it would do, "Columns" and "In the file".
        MacModalSheet("Import", subtitle: model.preview.map { "\(model.fileName) \u{00B7} \(ContactsWords.counts($0.counts))" } ?? model.fileName,
                      width: 820, height: 660, close: { dismiss() }) {
            if let preview = model.preview {
                HStack(alignment: .top, spacing: MacSpace.m) {
                    columnsCard(preview)
                        .frame(width: 300)
                    rowsCard(preview)
                        .frame(maxWidth: .infinity)
                }
                .frame(maxHeight: .infinity)
            } else if model.failure == nil {
                MacCatchingUp()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        } foot: {
            MacSheetFoot(failure: model.failure) {
                if model.working { MacCatchingUp() }
            } cancel: {
                dismiss()
            } main: {
                ("Import", model.canImport, {
                    Task {
                        if let result = await model.run(store) {
                            onImported(result)
                            dismiss()
                        }
                    }
                })
            }
        }
        .task(id: model.previewKey) {
            await model.refresh(store, after: .milliseconds(350))
        }
    }

    /// The file's columns, each with the field it fills, and what's done for everyone in it: one card and a group.
    private func columnsCard(_ preview: CsvPreview) -> some View {
        MacSheetScroll {
            VStack(alignment: .leading, spacing: MacModal.gap) {
                MacModalGroup("Columns", footer: preview.hasLabel ? nil : "Choose the column with the name on the envelope.") {
                    ForEach(preview.columns) { column in
                        Picker(selection: Binding(
                            get: { model.field(of: column) },
                            set: { model.choose($0, for: column) }
                        )) {
                            Text(ContactsWords.field(nil)).tag(String?.none)
                            Divider()
                            ForEach(CsvField.words, id: \.self) { word in
                                Text(ContactsWords.field(word)).tag(String?.some(word))
                            }
                        } label: {
                            Text(column.header.isEmpty ? "Column \(column.column + 1)" : column.header).lineLimit(1)
                        }
                    }
                }

                MacModalGroup("For everyone in the file") {
                    MacRowField("Tag", text: $model.defaultTag, prompt: "Holiday cards")
                    Toggle("On the \(model.year) card list", isOn: $model.putOnCardList)
                    if preview.counts.previouslyRemoved > 0 || model.restoreRemoved {
                        Toggle("Bring back removed households", isOn: $model.restoreRemoved)
                    }
                }
            }
            // Room for the cards' soft edge inside the scroll.
            .padding(.horizontal, 1)
            .padding(.bottom, MacSpace.xs)
        }
    }

    /// The file's rows, as one card that scrolls inside itself.
    private func rowsCard(_ preview: CsvPreview) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            MacModalHeading("In the file")
            MacSheetScroll {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(preview.rows, id: \.row) { row in
                        MacImportRow(row: row)
                    }
                }
                // A long, lazy list: each row keeps its own rule.
                .environment(\.macRowsManaged, false)
                .padding(.horizontal, MacModal.rowInset)
            }
            .frame(maxHeight: .infinity)
            .macCard(radius: MacModal.cardRadius, clips: true)
        }
    }
}

/// One row of the file: its name, what importing it would do, and why it can't be added.
private struct MacImportRow: View {
    let row: CsvRow

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: MacSpace.s) {
            Text("\(row.row)")
                .macText(.small)
                .foregroundStyle(MacPalette.ink2)
                .frame(width: MacSpace.xl, alignment: .trailing)
            VStack(alignment: .leading, spacing: 2) {
                Text(row.label ?? "No name")
                    .macText(.item)
                    .foregroundStyle(row.label == nil ? MacPalette.ink2 : MacPalette.ink)
                let place = [row.text("city"), row.text("region")].compactMap { $0 }.joined(separator: ", ")
                if !place.isEmpty {
                    Text(place)
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                }
                // What an update would change: "Changes street and tags".
                if row.status == .update, let changes = ContactsWords.changes(row.changes) {
                    Text(changes)
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                }
                if !row.problems.isEmpty {
                    Text(row.problems.map(ContactsWords.problem).joined(separator: " · "))
                        .macText(.small)
                        .foregroundStyle(MacPalette.error)
                } else if let missing = ContactsWords.missing(row.missingAddress) {
                    Text(missing)
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                }
            }
            Spacer(minLength: MacSpace.s)
            Text(ContactsWords.status(row.status))
                .macText(.small)
                .foregroundStyle(statusColour)
        }
        .macRow()
    }

    private var statusColour: Color {
        switch row.status {
        // What importing would do is said in ink; only a row that can't be added is red.
        case .new, .update: MacPalette.ink
        case .unchanged, .previouslyRemoved: MacPalette.ink2
        case .invalid: MacPalette.error
        }
    }
}

// MARK: Export a CSV file

struct MacContactsExportSheet: View {
    let store: HomeStore
    /// Every tag the address book has.
    let tags: [String]
    /// The card years offered.
    let years: [String]
    let onSaved: (CsvExported) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var format: ExportFormat = .shutterfly
    @State private var tag = ""
    @State private var year = ""
    @State private var onlyComplete = true
    @State private var busy = false
    @State private var failure: String?
    /// What the file would hold, as chosen: "14 households · 2 missing an address · 3 left out".
    @State private var written: CsvExported?

    private var choices: String { "\(format.rawValue)|\(tag)|\(year)|\(onlyComplete)" }

    var body: some View {
        MacModalSheet("Export CSV", width: 460, margins: false, close: { dismiss() }) {
            Form {
                Section {
                    Picker("For", selection: $format) {
                        ForEach(ExportFormat.allCases) { f in
                            Text(ContactsWords.format(f)).tag(f)
                        }
                    }
                    Picker("Who", selection: $tag) {
                        Text("Everyone").tag("")
                        ForEach(tags, id: \.self) { t in
                            Text(ContactsWords.tag(t)).tag(t)
                        }
                    }
                    Picker("Card list", selection: $year) {
                        Text("Any").tag("")
                        ForEach(years, id: \.self) { y in
                            Text("On the \(y) list").tag(y)
                        }
                    }
                    Toggle("Only complete addresses", isOn: $onlyComplete)
                } footer: {
                    // What the file would hold, as chosen.
                    if let written { Text(ContactsWords.exported(written)) }
                }
            }
            .macSheetForm(scrolls: false)
        } foot: {
            MacSheetFoot(failure: failure, cancel: { dismiss() }) {
                ("Export\u{2026}", !busy, { Task { await export() } })
            }
        }
        .task(id: choices) { await count() }
    }

    /// Reads what the file would hold as the choices change, before anything is written (as the iPhone's sheet says).
    private func count() async {
        let request = CsvExport(format: format, tag: tag.isEmpty ? nil : tag, year: year.isEmpty ? nil : year, onlyComplete: onlyComplete)
        do {
            let exported = try await store.read { try await $0.exportContactsCSV(request) }
            guard !Task.isCancelled else { return }
            written = exported
            failure = nil
        } catch {
            guard !Task.isCancelled else { return }
            // As the iPhone's sheet: a count that can't be read says so.
            written = nil
            failure = (error as? CoreRefusal)?.words(for: .other) ?? "That file couldn't be made. Try again."
        }
    }

    private func export() async {
        busy = true
        defer { busy = false }
        let request = CsvExport(format: format, tag: tag.isEmpty ? nil : tag, year: year.isEmpty ? nil : year, onlyComplete: onlyComplete)
        let file: CsvExported
        do {
            file = try await store.read { try await $0.exportContactsCSV(request) }
        } catch {
            failure = (error as? CoreRefusal)?.words(for: .other) ?? "That didn't work. Try again."
            return
        }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = ContactsWords.fileName(file.format)
        panel.allowedContentTypes = [.commaSeparatedText]
        panel.canCreateDirectories = true
        panel.begin { response in
            guard response == .OK, let url = panel.url else { return }
            do {
                try Data(file.csv.utf8).write(to: url, options: .atomic)
                Task { @MainActor in
                    onSaved(file)
                    dismiss()
                }
            } catch {
                Task { @MainActor in failure = "That file couldn't be saved there. Try another place." }
            }
        }
    }
}
