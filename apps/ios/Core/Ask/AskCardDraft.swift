import Foundation

/// Core chooses the fields for this particular pending action. The Swift
/// layer owns the text controls and encoding only the values that changed.
struct AskCardField: Codable, Hashable, Sendable, Identifiable {
    enum Kind: String, Codable, Sendable {
        case text, phone, email, multiline, items, day
        case eventTime = "event_time"
    }

    let key: String
    let label: String
    let kind: Kind
    let lastDay: String?
    var id: String { key }

    var prompt: String {
        switch kind {
        case .day: return "\(label) (YYYY-MM-DD)"
        case .eventTime: return "\(label) (YYYY-MM-DD or YYYY-MM-DDTHH:MM)"
        case .items: return "\(label) (comma-separated)"
        default: return label
        }
    }
}

struct AskCardEdit: Encodable, Sendable, Hashable {
    fileprivate let values: [String: AskJSONValue]

    func encode(to encoder: Encoder) throws {
        try values.encode(to: encoder)
    }
}

struct AskCardDraft: Sendable {
    let fields: [AskCardField]
    private let original: [String: String]
    private var changes = [String: String]()

    init?(_ card: AskProposal) {
        guard card.status.isPending, let inputs = card.editFields, !inputs.isEmpty,
              let payload = card.payload.objectValue else { return nil }
        var initial = [String: String]()
        for input in inputs {
            let key = input.key
            guard !key.isEmpty, !input.label.isEmpty, initial[key] == nil else { return nil }
            if key == "ends", let last = input.lastDay {
                guard Day(last) != nil else { return nil }
                initial[key] = last
                continue
            }
            switch (input.kind, payload[key]) {
            case (.items, .array(let list)) where list.allSatisfy({ $0.stringValue != nil }):
                initial[key] = list.compactMap(\.stringValue).joined(separator: ", ")
            case (.items, _): return nil
            case (_, .string(let text)): initial[key] = text
            case (_, nil), (_, .null): initial[key] = ""
            default: return nil
            }
        }
        fields = inputs
        original = initial
    }

    subscript(_ field: AskCardField) -> String {
        get { changes[field.key] ?? original[field.key] ?? "" }
        set { changes[field.key] = newValue }
    }

    var edit: AskCardEdit? {
        var result = [String: AskJSONValue]()
        for field in fields {
            let key = field.key
            guard let raw = changes[key] else { continue }
            let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
            if text == original[key] { continue }
            guard !text.isEmpty else { return nil }
            switch field.kind {
            case .items:
                let items = text.components(separatedBy: CharacterSet(charactersIn: ",\n"))
                    .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
                guard !items.isEmpty else { return nil }
                result[key] = .array(items.map(AskJSONValue.string))
            case .day:
                guard let day = Day(text) else { return nil }
                result[key] = .string(day.description)
            case .eventTime:
                guard let time = EventStart(text.replacingOccurrences(of: " ", with: "T")) else { return nil }
                if key == "ends", case .day = time {
                    result["last_day"] = .string(time.description)
                } else {
                    result[key] = .string(time.description)
                }
            default:
                result[key] = .string(text)
            }
        }
        return AskCardEdit(values: result)
    }
}

/// A missing or mismatched receipt cannot identify the change to undo.
struct AskConfirmation: Decodable {
    let proposal: AskProposal
    let done: Done

    func checked(_ expected: String) throws -> AskProposal {
        guard proposal.id == expected,
              case .applied(let entry, false) = proposal.status,
              entry == (done.entry ?? "") else { throw AskCardError.invalidReply }
        return proposal
    }
}

enum AskCardError: Error { case invalidReply }
