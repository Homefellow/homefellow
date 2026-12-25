// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.

struct WireServiceReceipt: Decodable, Sendable {
    let id: RowID
    let entry: EntryID?
    let repeated: Bool?
    let editRevision: String?

    private enum CodingKeys: String, CodingKey {
        case id, entry, repeated, editRevision
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(RowID.self, forKey: .id)
        if !Self.isHex(id, length: 32) {
            throw DecodingError.dataCorruptedError(forKey: .id, in: c, debugDescription: "Invalid id")
        }
        entry = try c.decode(EntryID?.self, forKey: .entry)
        if let entry, !Self.isHex(entry, length: 32) {
            throw DecodingError.dataCorruptedError(forKey: .entry, in: c, debugDescription: "Invalid entry")
        }
        repeated = c.contains(.repeated) ? try c.decode(Bool.self, forKey: .repeated) : nil
        editRevision = c.contains(.editRevision) ? try c.decode(String.self, forKey: .editRevision) : nil
        if let editRevision, !Self.isHex(editRevision, length: 64) {
            throw DecodingError.dataCorruptedError(forKey: .editRevision, in: c, debugDescription: "Invalid edit_revision")
        }
    }

    private static func isHex(_ value: String, length: Int) -> Bool {
        value.utf8.count == length && value.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
    }
}
