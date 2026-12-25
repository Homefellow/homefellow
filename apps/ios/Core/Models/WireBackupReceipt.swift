// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.

struct WireBackupCoverage: Codable, Hashable, Sendable {
    let complete: Bool
    let unconfirmed: UInt64
    let omitted: UInt64
    let gaps: [[UInt64]]
    let waitingForCopy: Bool
    let listVersion: UInt64
    let keyNumber: UInt32
    let recoverySigned: Bool
    let currentKey: Bool
    let makerBelongs: Bool
    let refresh: Bool
    let photos: Bool
    let deviceData: Bool

    var ready: Bool {
        complete && unconfirmed == 0 && omitted == 0 && gaps.isEmpty
            && !waitingForCopy && currentKey && makerBelongs && !refresh
            && !photos && !deviceData
    }

    private enum CodingKeys: String, CodingKey {
        case complete, unconfirmed, omitted, gaps, waitingForCopy, listVersion, keyNumber, recoverySigned, currentKey, makerBelongs, refresh, photos, deviceData
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        complete = try c.decode(Bool.self, forKey: .complete)
        unconfirmed = try c.decode(UInt64.self, forKey: .unconfirmed)
        omitted = try c.decode(UInt64.self, forKey: .omitted)
        gaps = try c.decode([[UInt64]].self, forKey: .gaps)
        if gaps.contains(where: { $0.count != 2 || $0[0] == 0 || $0[1] < $0[0] }) {
            throw DecodingError.dataCorruptedError(forKey: .gaps, in: c, debugDescription: "Invalid gaps")
        }
        waitingForCopy = try c.decode(Bool.self, forKey: .waitingForCopy)
        listVersion = try c.decode(UInt64.self, forKey: .listVersion)
        keyNumber = try c.decode(UInt32.self, forKey: .keyNumber)
        recoverySigned = try c.decode(Bool.self, forKey: .recoverySigned)
        currentKey = try c.decode(Bool.self, forKey: .currentKey)
        makerBelongs = try c.decode(Bool.self, forKey: .makerBelongs)
        refresh = try c.decode(Bool.self, forKey: .refresh)
        photos = try c.decode(Bool.self, forKey: .photos)
        deviceData = try c.decode(Bool.self, forKey: .deviceData)
    }
}

struct WireBackupReceipt: Decodable, Sendable {
    let path: String
    let length: UInt64
    let sha256: String?
    let position: UInt64?
    let records: UInt64?
    let coverage: WireBackupCoverage?

    private enum CodingKeys: String, CodingKey {
        case path, length, sha256, position, records, coverage
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        path = try c.decode(String.self, forKey: .path)
        length = try c.decode(UInt64.self, forKey: .length)
        if length == 0 {
            throw DecodingError.dataCorruptedError(forKey: .length, in: c, debugDescription: "Invalid length")
        }
        sha256 = c.contains(.sha256) ? try c.decode(String.self, forKey: .sha256) : nil
        if let sha256, !Self.isHex(sha256, length: 64) {
            throw DecodingError.dataCorruptedError(forKey: .sha256, in: c, debugDescription: "Invalid sha256")
        }
        position = c.contains(.position) ? try c.decode(UInt64.self, forKey: .position) : nil
        records = c.contains(.records) ? try c.decode(UInt64.self, forKey: .records) : nil
        coverage = c.contains(.coverage) ? try c.decode(WireBackupCoverage.self, forKey: .coverage) : nil
    }

    private static func isHex(_ value: String, length: Int) -> Bool {
        value.utf8.count == length && value.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
    }
}
