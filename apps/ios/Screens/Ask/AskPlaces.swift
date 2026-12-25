import SwiftUI

// Ask's places to look at (App/Places.swift): the tab as it is; an empty chat; the tab with Ask getting itself ready
// (`ask-download`: the keeper looks now); the chats; Ask uses; and a question asked as soon as the tab opens (`ask-q-`
// and the words, percent-encoded), to look at an answer forming and its chips.
enum AskPlaces: PlaceArea {
    static let names = ["ask", "ask-new", "ask-chats", "ask-model", "ask-demo", "ask-download", "ask-seed-untagged"]

    /// `-HFAskAwayAt` has run (the tab's task runs again each time it's shown). Debug use only.
    @MainActor static var awayDone = false

    /// What the Ask tab is to show once it appears, for a place. Debug use only; taken once.
    @MainActor static var pending: String?

    static func open(_ name: String, router: Router) -> Bool {
        guard name == "ask" || name.hasPrefix("ask-") else { return false }
        router.place = .ask
        pending = name == "ask" ? nil : String(name.dropFirst(4))
        return true
    }

    /// The place's wish, once.
    @MainActor static func take() -> String? {
        defer { pending = nil }
        return pending
    }
}
