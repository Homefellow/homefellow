import SwiftUI

// Exporting the address book as a CSV file for a printing service (Shutterfly, Minted, Avery labels) or with every
// column: for whom (a tag, a year's card list), and only complete addresses. The file is written as the choices
// change, named like `address-book-shutterfly.csv`, and shared from here. A child's phone may export too.

struct ContactsExportSheet: View {
    /// Every tag the address book has.
    let tags: [String]
    /// The card years offered.
    let years: [String]

    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var format: ExportFormat = .shutterfly
    @State private var tag = ""
    @State private var year = ""
    @State private var onlyComplete = true
    @State private var written: CsvExported?
    @State private var file: URL?
    @State private var failure: String?

    private var choices: String { "\(format.rawValue)|\(tag)|\(year)|\(onlyComplete)" }

    var body: some View {
        NavigationStack {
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
                        .tint(Palette.ink)
                }
                .font(.hf(.item))
                .listRowBackground(Palette.row)

                if let written {
                    Section {
                        Text(ContactsWords.exported(written)).hfText(.body).foregroundStyle(Palette.ink2)
                        if let file {
                            ShareLink(item: file) {
                                Label("Share \(file.lastPathComponent)", systemImage: "square.and.arrow.up")
                                    .hfText(.item)
                                    .foregroundStyle(Palette.ink)
                                    .frame(minHeight: Space.tapTarget)
                            }
                        }
                    }
                    .listRowBackground(Palette.row)
                }

                if let failure {
                    Section { FailedLine(text: failure) }
                        .listRowBackground(Color.clear)
                }
            }
            .personalForm()
            .navigationTitle("Export CSV")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { ToolbarCloseButton(fallbackTitle: "Done") { dismiss() } }
            }
            .task(id: choices) { await write() }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }

    private func write() async {
        let request = CsvExport(format: format, tag: tag.isEmpty ? nil : tag, year: year.isEmpty ? nil : year, onlyComplete: onlyComplete)
        do {
            let exported = try await store.read { try await $0.exportContactsCSV(request) }
            guard !Task.isCancelled else { return }
            let url = try ContactsFile.temporary(exported.csv, named: ContactsWords.fileName(exported.format))
            if let old = file { try? FileManager.default.removeItem(at: old.deletingLastPathComponent()) }
            written = exported
            file = url
            failure = nil
        } catch {
            guard !Task.isCancelled else { return }
            written = nil
            file = nil
            failure = (error as? CoreRefusal)?.words(for: .other) ?? "That file couldn't be made. Try again."
        }
    }
}
