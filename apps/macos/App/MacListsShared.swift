import Foundation

// The Mac keeps a sidebar selection and supports multi-selection and Delete.
// List labels, permissions and the edit draft live in Core/ListsRules.swift.
enum MacListsRules {
    /// After a failed read the lists shown stay as they were (the iPhone keeps what it last showed).
    static func kept<T>(_ read: T?, else last: T) -> T { read ?? last }

    /// The list a selection lands on: the chosen one while it's there, else the first (Groceries).
    static func selection(_ chosen: RowID?, in lists: [ListSummary]) -> RowID? {
        if let chosen, lists.contains(where: { $0.id == chosen }) { return chosen }
        return lists.first?.id
    }

    /// The note after removing: "Removed milk", or for several selected at once, "Removed milk, bananas and eggs".
    static func removedNote(_ texts: [String]) -> String {
        let words = texts.map { String(ListsWords.note("", $0).dropFirst()) }
        guard words.count > 1, let last = words.last else { return ListsWords.note("Removed", texts.first ?? "") }
        return "Removed \(words.dropLast().joined(separator: ", ")) and \(last)"
    }

    /// The error line under the field while listening failed: this machine's System Settings.
    static func micFailure(_ words: String) -> String {
        words.replacingOccurrences(of: "in Settings", with: "in System Settings")
    }
}

// MARK: Removing

@MainActor
enum MacListsActions {
    /// Removes things (one, or several selected and Deleted at once) and says so in one note whose one Undo brings
    /// them all back. Returns the failure's words when one was refused; what was removed before it is still in the
    /// note.
    static func remove(_ items: [ListItem], store: HomeStore, router: MacRouter) async -> String? {
        var removed: [(text: String, entry: EntryID?)] = []
        var failed: String?
        for item in items {
            do {
                let d = try await store.change { try await $0.removeListItem(item.id) }
                removed.append((item.text, d.entry))
            } catch {
                failed = MacWords.failure(error)
                break
            }
        }
        if !removed.isEmpty {
            let entries = removed.compactMap(\.entry)
            router.showToast(MacListsRules.removedNote(removed.map(\.text)), undo: entries.first, undoAlso: Array(entries.dropFirst()), seconds: 8)
        }
        return failed
    }
}
