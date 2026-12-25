import SwiftUI

// Photos' places to look at (App/Places.swift): the collections, this year's holiday cards, making a collection and
// the card kit. The preview's Riveras have photo picks (launch with -HFPreview YES -HFPreviewAllApps YES); a real
// household shows its own.

enum PhotosPlaces: PlaceArea {
    static let names = ["photos", "photos-collection", "photos-new", "photos-card-kit"]

    static func open(_ name: String, router: Router) -> Bool {
        guard names.contains(name) else { return false }
        router.openApp(.photos(PhotosRoute()))
        switch name {
        case "photos-collection", "photos-card-kit":
            // This year's holiday cards, in the preview's photo picks (Core/Preview/PhotosFixtures.swift).
            router.openApp(.photos(PhotosRoute()), detail: [.photoCollection(PhotoCollectionRoute(id: PreviewPhotos.holidayCards))])
            if name == "photos-card-kit" { PhotosLook.open = .cardKit }
        case "photos-new":
            PhotosLook.open = .new
        default:
            break
        }
        return true
    }
}

/// What a place asked Photos to open, read once by it.
@MainActor
enum PhotosLook {
    enum Opening { case new, cardKit }
    static var open: Opening?

    /// Takes what a place asked to open, once.
    static func take(_ o: Opening) -> Bool {
        guard open == o else { return false }
        open = nil
        return true
    }
}
