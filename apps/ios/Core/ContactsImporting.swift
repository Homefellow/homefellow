import Foundation
import Observation

// Bringing a CSV file into the address book, shared by the iPhone, iPad and Mac sheets: the file is previewed first
// (`contacts_preview_csv`, which changes nothing), each column can be read as another field or left out, a tag and
// a year's card list can be given to everyone, households someone removed can be brought back, and Import runs it
// (`contacts_import_csv`). The preview is read again whenever one of those changes.

@MainActor
@Observable
final class ContactsImporting {
    /// The file's text and name.
    let csv: String
    let fileName: String
    /// The card year offered: "Put everyone on the 2026 card list".
    let year: String
    /// Given to every household too.
    var defaultTag = ""
    var putOnCardList = false
    var restoreRemoved = false
    /// The columns chosen here: column to field word (nil leaves the column out).
    private(set) var overrides: [Int: String?] = [:]
    /// The columns as the file's headers name them, before any choice here.
    private(set) var detected: [CsvColumn] = []
    private(set) var preview: CsvPreview?
    private var previewFor: CsvImport?
    private var readID = UUID()
    private var pending: (CsvImport, CoreRequest<CsvImported>)?
    private(set) var failure: String?
    /// Reading the preview, or importing.
    private(set) var working = false
    private(set) var importing = false

    init(csv: String, fileName: String, year: String) {
        self.csv = csv
        self.fileName = fileName
        self.year = year
    }

    /// The field a column is read as now, as the last preview says.
    func field(of column: CsvColumn) -> String? {
        preview?.columns.first { $0.column == column.column }?.field ?? column.field
    }

    /// Reads a column as `field`, or leaves it out (nil). A field chosen for one column comes off any other.
    func choose(_ field: String?, for column: CsvColumn) {
        if let field {
            for (other, chosen) in overrides where other != column.column && chosen == field { overrides.removeValue(forKey: other) }
        }
        let base = detected.first { $0.column == column.column }?.field
        if field == base {
            overrides.removeValue(forKey: column.column)
        } else {
            overrides.updateValue(field, forKey: column.column)
        }
    }

    /// Field word to header text, from the columns chosen here: a column read as another field names it; a column
    /// left out leaves out the field its header named.
    var mapping: [String: String?] {
        var m: [String: String?] = [:]
        let headers = detected.isEmpty ? (preview?.columns ?? []) : detected
        for (column, field) in overrides {
            guard let field, let header = headers.first(where: { $0.column == column })?.header else { continue }
            m[field] = .some(header)
        }
        for (column, field) in overrides where field == nil {
            if let base = detected.first(where: { $0.column == column })?.field, m[base] == nil { m[base] = .some(nil) }
        }
        return m
    }

    /// What the preview and the import are asked.
    var request: CsvImport {
        CsvImport(csv: csv, mapping: mapping, defaultTag: defaultTag, year: putOnCardList ? year : nil, restoreRemoved: restoreRemoved)
    }

    /// Changing a column, tag or year invalidates the displayed preview
    /// immediately, including during the short wait after typing.
    var previewKey: CsvImport { request }

    var canImport: Bool {
        guard let p = preview, let revision = p.revision, !revision.isEmpty,
              previewFor == request, p.hasLabel, !working, !importing else { return false }
        return p.counts.new + p.counts.update > 0 || (restoreRemoved && p.counts.previouslyRemoved > 0)
    }

    func refresh(_ store: HomeStore, after delay: Duration = .zero) async {
        let id = UUID()
        let r = request
        readID = id
        previewFor = nil
        working = true
        defer { if readID == id { working = false } }
        if delay > .zero, preview != nil {
            try? await Task.sleep(for: delay)
            guard !Task.isCancelled, id == readID, request == r else { return }
        }
        do {
            let p = try await store.read { try await $0.previewContactsCSV(r) }
            guard !Task.isCancelled, id == readID, request == r else { return }
            if detected.isEmpty, overrides.isEmpty { detected = p.columns }
            preview = p
            previewFor = r
            failure = p.revision?.isEmpty == false ? nil : "Couldn’t check the preview. Open the file again."
        } catch {
            guard !Task.isCancelled, id == readID, request == r else { return }
            failure = ContactsWords.importFailed(error)
        }
    }

    /// Never apply an older preview to new options. A lost reply keeps
    /// the request ID. A changed match needs a fresh user decision.
    func run(_ store: HomeStore) async -> CsvImported? {
        guard canImport, let revision = preview?.revision else { return nil }
        importing = true
        defer { importing = false }
        var approved = request
        approved.revision = revision
        if pending?.0 != approved { pending = (approved, .contactsImportCsv(file: approved)) }
        guard let delivery = pending?.1 else { return nil }
        do {
            let result = try await store.change { try await $0.perform(delivery) }
            pending = nil
            previewFor = nil
            return result
        } catch {
            if (error as? CoreRefusal)?.code == .recordChanged {
                pending = nil
                await refresh(store)
                guard previewFor == request else { return nil }
            }
            failure = ContactsWords.importFailed(error)
            return nil
        }
    }
}
