import CryptoKit
import SwiftUI

// Lists', chores' and family screens' places to look at (App/Places.swift). Each opens on a phone set up with the
// Riveras; in a debug build, the first of these to open gives the Riveras a few lists, chores and rewards
// (`ListsLook.seedIfAsked`) so there's something to look at.

enum ListsPlaces: PlaceArea {
    static let names = ["lists", "groceries", "sidebar-groceries", "chores", "todaychores", "newchore", "newreward"]

    static func open(_ name: String, router: Router) -> Bool {
        guard names.contains(name) else { return false }
        ListsLook.seed = true
        switch name {
        case "lists":
            router.place = .lists
            ListsLook.wantsPlace = .lists
        case "groceries":
            router.place = .lists
            ListsLook.wantsPlace = .lists
            router.listsPath = [.list(ListRoute(id: ListsLook.groceries, name: "Groceries"))]
        case "sidebar-groceries":
            // The iPad's wide shell: Groceries chosen under Lists in the sidebar (App/WideShell.swift).
            router.place = .lists
            ListsLook.wantsPlace = .lists
            router.sidebarList = ListsLook.groceries
        case "todaychores":
            router.place = .today
        case "chores":
            router.openApp(.chores(ChoresRoute()))
        case "newchore":
            router.openApp(.chores(ChoresRoute()))
            ListsLook.open = .newChore
        case "newreward":
            router.openApp(.chores(ChoresRoute()))
            ListsLook.open = .newReward
        default: return false
        }
        return true
    }
}

/// What a place asked for, read once by the screen it opens.
@MainActor
enum ListsLook {
    enum Opening { case newChore, newReward }
    static var seed = false
    /// The tab a lists place asked for, opened once the seed has turned Lists on.
    static var wantsPlace: Place?
    static var open: Opening?
    /// The Groceries list's id: the same on every phone, made as the core makes it (docs/formats.md section 2).
    nonisolated static let groceries: RowID = madeFrom("list", ["groceries"])

    /// A made-from id: the first 16 bytes of the SHA-256 of the table's name and its parts, joined with 0x1F.
    nonisolated static func madeFrom(_ table: String, _ parts: [String]) -> RowID {
        let joined = ([table] + parts).joined(separator: "\u{1F}")
        return SHA256.hash(data: Data(joined.utf8)).prefix(16).map { String(format: "%02x", $0) }.joined()
    }

    /// Takes what a place asked to open, once.
    static func take(_ o: Opening) -> Bool {
        guard open == o else { return false }
        open = nil
        return true
    }

    /// Debug builds: gives the Riveras lists, chores and rewards once, so the places have something on them.
    static func seedIfAsked(_ store: HomeStore) async {
        #if DEBUG
        guard seed, !store.isPreview, store.phase == .member else { return }
        seed = false
        await ListsSeed.run(store)
        #endif
    }
}
