import Foundation

// Shared photo picks' core calls, typed (docs/ffi.md, "Photo picks"). Each is one JSON command; every saving call
// gets a fresh command id. A child's device reads, picks photos and likes them, and making, changing or removing a
// collection and taking a photo out are refused there (`childs_device`); a family screen reads only the collections
// made for it (`frame`) and changes nothing (`not_on_a_screen`). The core refuses a field it doesn't know
// (`unknown_field`), so only what's set is sent.

extension Core {
    // MARK: Photo picks

    /// The collections that aren't gone, the latest year first, then by title.
    func photoCollections(_ filter: PhotoCollectionsFilter = PhotoCollectionsFilter()) async throws -> [PhotoCollection] {
        try await perform(.photoCollections(filter: filter))
    }

    func photoCollection(_ id: RowID) async throws -> PhotoCollectionPage {
        try await perform(.photoCollection(collection: id))
    }

    func addPhotoCollection(_ new: NewPhotoCollection) async throws -> Done {
        try await perform(.addPhotoCollection(collection: new)).saved
    }

    func changePhotoCollection(_ id: RowID, _ change: PhotoCollectionChange) async throws -> Done {
        try await perform(.changePhotoCollection(collection: id, change: change))
    }

    func removePhotoCollection(_ album: PhotoCollection) async throws -> Done {
        let review = try PhotoReview(album)
        return try await perform(.removePhotoCollection(collection: review.id, revision: review.revision))
    }

    func addPhotoPick(_ collection: RowID, _ new: NewPhotoPick) async throws -> Done {
        try await perform(.addPhotoPick(photo: PhotoPickForm(collection: collection, pick: new))).saved
    }

    func removePhotoPick(_ pick: RowID) async throws -> Done {
        try await perform(.removePhotoPick(pick: pick))
    }

    func togglePhotoVote(_ pick: RowID, on: Bool? = nil) async throws -> PhotoVoted {
        try await perform(.togglePhotoVote(pick: pick, on: on))
    }
}
