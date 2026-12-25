import SwiftUI

// Settings' places to look at (App/Places.swift): a name, and how to open it. The settings-* places open Settings
// with one of its pages pushed.
enum SettingsPlaces: PlaceArea {
    static let names = ["settings", "settings-calendars", "settings-phones", "settings-invite", "settings-recovery", "settings-movingout"]
    /// The page Settings opens on next: for a place, or the "joined" notification (Phones and iPads).
    static var startAt: SettingsPage?

    /// The page to open on, once: the next Settings opens on its list.
    static func takeStart() -> SettingsPage? {
        defer { startAt = nil }
        return startAt
    }

    /// The page to open on, read without taking it: an iPad's shell can make Settings twice as its width settles
    /// (medium, then wide), and the second must open on the same page. It's let go a moment later.
    @MainActor
    static func peekStart() -> SettingsPage? {
        guard let start = startAt else { return nil }
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(2))
            if startAt == start { startAt = nil }
        }
        return start
    }

    static func open(_ name: String, router: Router) -> Bool {
        switch name {
        case "settings": startAt = nil
        case "settings-calendars": startAt = .calendars
        case "settings-phones": startAt = .phones
        case "settings-invite": startAt = .invite
        case "settings-recovery": startAt = .recovery
        case "settings-movingout": startAt = .movingOut
        default: return false
        }
        router.place = .today
        router.sheet = .settings
        return true
    }
}

/// Settings' pages, for opening one from a place.
enum SettingsPage: Hashable {
    case calendars, phones, invite, recovery, movingOut
}
