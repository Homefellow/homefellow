import SwiftUI

// The address book's places to look at (App/Places.swift): the list, a household's page, adding one and exporting.
// The preview's Riveras have an address book (launch with -HFPreview YES -HFPreviewAllApps YES); a real household
// shows its own.

enum ContactsPlaces: PlaceArea {
    static let names = ["contacts", "contacts-household", "contacts-add", "contacts-export"]

    static func open(_ name: String, router: Router) -> Bool {
        guard names.contains(name) else { return false }
        router.openApp(.contacts(ContactsRoute()))
        switch name {
        case "contacts-household":
            // The Miller Family, in the preview's address book (Core/Preview/ContactsFixtures.swift).
            router.openApp(.contacts(ContactsRoute()), detail: [.contact(ContactRoute(id: "c0a70000000000000000000000000001"))])
        case "contacts-add":
            ContactsLook.open = .add
        case "contacts-export":
            ContactsLook.open = .export
        default:
            break
        }
        return true
    }
}

/// What a place asked the address book to open, read once by it.
@MainActor
enum ContactsLook {
    enum Opening { case add, export }
    static var open: Opening?

    /// Takes what a place asked to open, once.
    static func take(_ o: Opening) -> Bool {
        guard open == o else { return false }
        open = nil
        return true
    }
}
