import Foundation

// What every area shares: a value as the core stores it, a field in an edit, and what a change did.

/// One stored value: text, a whole number, yes or no, or nothing (docs/formats.md section 1). A detail's value on
/// a page is one of these; a date is text in its own form.
enum CoreValue: Hashable, Codable, Sendable {
    case text(String)
    case number(Int64)
    case bool(Bool)
    case null

    init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() { self = .null }
        else if let b = try? c.decode(Bool.self) { self = .bool(b) }
        else if let n = try? c.decode(Int64.self) {
            guard n.magnitude <= ClientLimits.maxSafeInteger else {
                throw DecodingError.dataCorruptedError(in: c, debugDescription: "Number outside the supported range")
            }
            self = .number(n)
        }
        else { self = .text(try c.decode(String.self)) }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .text(let s): try c.encode(s)
        case .number(let n):
            guard n.magnitude <= ClientLimits.maxSafeInteger else {
                throw EncodingError.invalidValue(n, .init(codingPath: c.codingPath, debugDescription: "Number outside the supported range"))
            }
            try c.encode(n)
        case .bool(let b): try c.encode(b)
        case .null: try c.encodeNil()
        }
    }

    /// The text, if it's text.
    var text: String? { if case .text(let s) = self { s } else { nil } }
    var isNull: Bool { self == .null }
}

/// One field in an edit: left as it is, set, or emptied. Encoded the core's way: a kept field is left out, an
/// emptied one is `null`.
enum Field<T: Codable & Sendable & Hashable>: Hashable, Sendable {
    case keep
    case set(T)
    case clear
}

extension KeyedEncodingContainer {
    /// Encodes a field the core's way: nothing for keep, `null` for clear, the value for set.
    mutating func encode<T>(_ field: Field<T>, forKey key: Key) throws {
        switch field {
        case .keep: break
        case .clear: try encodeNil(forKey: key)
        case .set(let v): try encode(v, forKey: key)
        }
    }
}

/// A personal Undo is itself a new entry. The previous entry must match the request.
struct Undone: Decodable, Sendable {
    let entry: EntryID
    let undoes: EntryID
}

/// What a change did: the row it was about (the one added, for an add), the entry to undo it by (nil when nothing
/// changed), and whether the command had run before (so nothing more was saved).
struct Done: Codable, Hashable, Sendable {
    let id: RowID
    let entry: EntryID?
    var repeated: Bool?
    /// After a tick or a skip: where the to-do stands that day, its new next due date included (for the note).
    var next: DueTodo? = nil
    var editRevision: String? = nil
}

/// A successful merge always writes one entry. Only a merge that moved
/// this device offers the revision under which that entry can be shown.
struct PeopleMerged: Decodable, Sendable {
    let id: RowID
    let entry: EntryID
    let mergedAccess: String?

    private enum CodingKeys: CodingKey { case mergedAccess }

    init(from decoder: Decoder) throws {
        let saved = try Done(from: decoder)
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        let access = fields.contains(.mergedAccess) ? try fields.decode(String.self, forKey: .mergedAccess) : nil
        guard let entry = saved.entry, access.map({ value in
            value.utf8.count == 64 && value.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
        }) != false else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "Invalid merge receipt"))
        }
        self.entry = entry
        id = saved.id
        mergedAccess = saved.repeated == true ? nil : access
    }
}

// Rust always writes the entry key. An explicit null is a successful no-op.
// A missing key cannot safely stand in for that receipt.
extension Done {
    private enum CodingKeys: String, CodingKey { case id, entry, repeated, next }

    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        id = try fields.decode(RowID.self, forKey: .id)
        entry = try fields.decode(EntryID?.self, forKey: .entry)
        repeated = try fields.decodeIfPresent(Bool.self, forKey: .repeated)
        next = try fields.decodeIfPresent(DueTodo.self, forKey: .next)
        guard !id.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
              entry?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty != true else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "Empty save identifier"))
        }
    }

    func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        try fields.encode(id, forKey: .id)
        try fields.encode(entry, forKey: .entry)
        try fields.encodeIfPresent(repeated, forKey: .repeated)
        try fields.encodeIfPresent(next, forKey: .next)
    }
}

/// A save that names only its entry (calendar and event changes).
struct Saved: Codable, Hashable, Sendable {
    let entry: EntryID?
    var repeated: Bool?
}

extension Saved {
    private enum CodingKeys: String, CodingKey { case entry, repeated }

    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        entry = try fields.decode(EntryID?.self, forKey: .entry)
        repeated = try fields.decodeIfPresent(Bool.self, forKey: .repeated)
        guard entry?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty != true else {
            throw DecodingError.dataCorruptedError(forKey: .entry, in: fields, debugDescription: "Empty save identifier")
        }
    }

    func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        try fields.encode(entry, forKey: .entry)
        try fields.encodeIfPresent(repeated, forKey: .repeated)
    }
}
