import Foundation

// The address book's core calls, typed (docs/ffi.md, "Address book"). Each is one JSON command; every saving call
// gets a fresh command id. A child's device may read and export, and every change, preview and import is refused
// there (`childs_device`); a family screen is refused all of it (`not_on_a_screen`). The core refuses a field it
// doesn't know (`unknown_field`), so only what's set is sent.

extension Core {
    // MARK: Address book

    /// The households that aren't gone, by label, as `filter` asks.
    func contacts(_ filter: ContactsFilter = ContactsFilter()) async throws -> [Contact] {
        try await perform(.contactsList(filter: filter))
    }

    /// One household, with every year's card (the latest first).
    func contact(_ id: RowID) async throws -> Contact {
        try await perform(.contactGet(contact: id))
    }

    /// Adds a household with its tags. The reply's `id` is the new household's.
    func addContact(_ new: NewContact) async throws -> Done {
        try await perform(.addContact(contact: new)).saved
    }

    /// Removes a household; its tags and cards stay with it.
    func removeContact(_ id: RowID) async throws -> Done {
        try await perform(.removeContact(contact: id))
    }

    /// Changes one year's card (`2026`): on the list, sent and received, each kept unless the change says.
    func setCardYear(_ id: RowID, year: String, _ change: CardYearChange) async throws -> Done {
        try await perform(.setCardYear(card: CardYearForm(contact: id, year: year, change: change)))
    }

    /// What importing a file would do. Changes nothing.
    func previewContactsCSV(_ request: CsvImport) async throws -> CsvPreview {
        try await perform(.contactsPreviewCsv(file: request))
    }

    /// Writes the address book as a file's text, in a printing service's columns or every column.
    func exportContactsCSV(_ request: CsvExport) async throws -> CsvExported {
        try await perform(.contactsExportCsv(options: request))
    }
}
