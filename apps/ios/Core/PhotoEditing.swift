/// A sheet edits the collection as it was opened. Repeating the same
/// Save after an interrupted reply must reuse the creation or edit ID.
struct PhotoDelivery {
    let original: PhotoCollection?
    let access: Int
    private var pending: (PhotoCollectionDraft, Submission)?

    init(_ original: PhotoCollection?, access: Int) {
        self.original = original
        self.access = access
    }

    enum Submission: Sendable {
        case unchanged(RowID)
        case add(CoreRequest<AddedPhotoCollection>)
        case edit(CoreRequest<Done>)

        func send(_ core: Core) async throws -> Done {
            switch self {
            case .unchanged(let id): return Done(id: id, entry: nil)
            case .add(let command): return try await core.perform(command).saved
            case .edit(let command): return try await core.perform(command)
            }
        }

        @MainActor
        func save(in store: HomeStore) async throws -> RowID {
            if case .unchanged(let id) = self { return id }
            return try await store.change { try await send($0) }.id
        }
    }

    mutating func request(_ draft: PhotoCollectionDraft, access: Int) throws -> Submission {
        guard self.access == access else { throw PhotoDestination.changed }
        if let (last, request) = pending, last == draft { return request }
        let request: Submission
        if let original {
            var change = draft.change(from: original)
            if change.isEmpty {
                request = .unchanged(original.id)
            } else {
                change.review = try PhotoReview(original)
                request = .edit(.changePhotoCollection(collection: original.id, change: change))
            }
        } else {
            request = .add(.addPhotoCollection(collection: draft.newCollection))
        }
        pending = (draft, request)
        return request
    }
}
