/// One sheet on phone, iPad or Mac. Keep the snapshot from opening the sheet
/// when sync refreshes the page. Retrying unchanged input reuses its ID.
struct ContactDelivery {
    let original: Contact?
    private var pending: (ContactDraft, Submission)?

    init(_ original: Contact?) {
        self.original = original
    }

    enum Submission: Sendable {
        case unchanged(RowID)
        case add(CoreRequest<AddedContact>)
        case edit(CoreRequest<Done>)

        func send(_ core: Core) async throws -> Done {
            switch self {
            case .unchanged(let id): return Done(id: id, entry: nil)
            case .add(let request): return try await core.perform(request).saved
            case .edit(let request): return try await core.perform(request)
            }
        }

        @MainActor
        func save(in store: HomeStore) async throws -> RowID {
            if case .unchanged(let id) = self { return id }
            return try await store.change { try await send($0) }.id
        }
    }

    mutating func request(_ draft: ContactDraft) -> Submission {
        if let (submitted, request) = pending, submitted == draft { return request }
        let request: Submission
        if let original {
            var change = draft.change(from: original)
            if change.isEmpty && !draft.tagsChanged(from: original) {
                request = .unchanged(original.id)
            } else {
                change.review = ContactReview(id: original.id, before: ContactDraft(original).newContact, tags: draft.tags)
                request = .edit(.changeContact(contact: original.id, change: change))
            }
        } else {
            request = .add(.addContact(contact: draft.newContact))
        }
        pending = (draft, request)
        return request
    }
}
