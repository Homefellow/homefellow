import Foundation
import Observation

/// The personal list form always chooses visibility for a new list. An
/// editor sends only changed fields so it cannot overwrite a remote edit.
enum FamilyListForm: Sendable, Equatable, Encodable {
    case create(name: String, icon: String?, isPrivate: Bool)
    case change(list: RowID, name: String?, icon: String?, isPrivate: Bool?)

    private enum Key: String, CodingKey {
        case action, name, icon, list
        case isPrivate = "private"
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        switch self {
        case .create(let name, let icon, let hidden):
            try c.encode("create", forKey: .action)
            try c.encode(name, forKey: .name)
            try c.encodeIfPresent(icon, forKey: .icon)
            try c.encode(hidden, forKey: .isPrivate)
        case .change(let list, let name, let icon, let hidden):
            try c.encode("change", forKey: .action)
            try c.encode(list, forKey: .list)
            try c.encodeIfPresent(name, forKey: .name)
            try c.encodeIfPresent(icon, forKey: .icon)
            try c.encodeIfPresent(hidden, forKey: .isPrivate)
        }
    }
}

/// Owned by a single sheet. Reuse the delivery on an uncertain response.
struct ListDelivery {
    private var pending: (FamilyListForm, CoreRequest<Done>)?

    mutating func request(_ form: FamilyListForm) -> CoreRequest<Done> {
        if let (submitted, request) = pending, submitted == form { return request }
        let request = CoreRequest<Done>.saveList(form: form)
        pending = (form, request)
        return request
    }
}

/// The V1 command accepts either a text or an array. Always send one array
/// from the editor so a dictation stays together on retry.
struct ListAddition: Encodable, Sendable {
    let list: RowID?
    let texts: [String]
    var by: RowID? = nil
}

/// A failed add must never replace later typing. Keep the delivery ID
/// with the exact words until the user edits them or discards the retry.
@MainActor @Observable
final class ListEntryDraft {
    struct Unsent: Identifiable, Sendable {
        let id = UUID()
        let list: RowID
        let text: String
        let request: CoreRequest<Done>
    }

    let list: RowID
    private var restored: Unsent?
    private(set) var unsent: [Unsent] = []
    var text = "" {
        didSet { if text != oldValue { restored = nil } }
    }

    init(list: RowID) { self.list = list }

    func pending(_ words: String) -> Unsent {
        Unsent(list: list, text: words, request: .addListItems(addition: ListAddition(list: list, texts: [words])))
    }

    func take(retry: Unsent? = nil) -> Unsent? {
        if let retry {
            guard let i = unsent.firstIndex(where: { $0.id == retry.id }) else { return nil }
            return unsent.remove(at: i)
        }
        let words = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else { return nil }
        let item = restored ?? pending(words)
        text = ""
        return item
    }

    func recover(_ item: Unsent) {
        guard item.list == list else { return }
        if text.isEmpty {
            text = item.text
            restored = item
        } else {
            unsent.append(item)
        }
    }

    func remove(_ item: Unsent) {
        unsent.removeAll { $0.id == item.id }
    }
}
