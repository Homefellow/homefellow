import Foundation

/// A displayed legacy record can be read without an edit revision. To change it,
/// take the ID and revision together from the same copy the person reviewed.
struct ReviewedService: Hashable, Sendable {
    let id: RowID
    let revision: String

    init(_ record: ServiceRecord) throws {
        guard !record.id.isEmpty, let revision = record.editRevision,
              !revision.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw CoreRefusal(code: .recordChanged, message: "Missing service revision", mailboxSaid: nil, looksLike: nil)
        }
        self.id = record.id
        self.revision = revision
    }
}

/// An immutable delivery. Retrying this value keeps the command ID. Editing the
/// visit or picking a different list creates a fresh delivery.
struct MaintenanceAction: Sendable {
    let request: CoreRequest<Done>

    private init(_ request: CoreRequest<Done>) { self.request = request }

    static func log(_ entity: RowID, visit: ServiceDraft) -> Self {
        Self(.saveService(entity: entity, service: .visit(visit), revision: nil, trackDelivery: nil))
    }

    static func trackedVisit(_ entity: RowID, visit: ServiceDraft, delivery: String? = nil) -> Self {
        Self(.saveService(entity: entity, service: .visit(visit), revision: nil, trackDelivery: true).withToken(delivery))
    }

    static func correct(_ record: ReviewedService, on entity: RowID, visit: ServiceDraft) -> Self {
        Self(.saveService(entity: entity, service: .correction(record.id, visit), revision: record.revision, trackDelivery: nil))
    }

    static func remove(_ record: ReviewedService) -> Self {
        Self(.removeService(revision: record.revision, service: record.id))
    }

    static func restock(_ entity: RowID, detail: String, item: String, list: RowID) -> Self {
        Self(.restockSupply(entity: entity, list: list, detail: detail, item: item))
    }
}

/// The wire ID lives inside a correction. A new visit cannot carry one.
enum ServicePayload: Encodable, Sendable {
    case visit(ServiceDraft)
    case correction(RowID, ServiceDraft)
    private enum CodingKeys: String, CodingKey { case id }

    func encode(to encoder: Encoder) throws {
        switch self {
        case .visit(let draft), .correction(_, let draft):
            if let unit = draft.unit, !["mi", "km"].contains(unit) {
                throw CoreRefusal(code: .outOfRange, message: "Unknown odometer unit", mailboxSaid: nil, looksLike: nil)
            }
        }
        switch self {
        case .visit(let draft):
            try draft.encode(to: encoder)
        case .correction(let id, let draft):
            try draft.encode(to: encoder)
            var fields = encoder.container(keyedBy: CodingKeys.self)
            try fields.encode(id, forKey: .id)
        }
    }
}

extension WireSaveService {
    var expectedID: RowID? {
        if case .correction(let record, _) = service { return record }
        return nil
    }
}

extension WireRemoveService {
    var expectedID: RowID? { service }
}

extension WireServiceReceipt {
    func saved(for expected: RowID?) throws -> Done {
        guard expected == nil || expected == id else {
            throw CoreRefusal(code: .unreadable, message: "The saved record changed.", mailboxSaid: nil, looksLike: nil)
        }
        return Done(id: id, entry: entry, repeated: repeated, editRevision: editRevision)
    }
}

struct ServiceDelivery: Decodable, Sendable {
    let pending: PendingVisit?

    private enum CodingKeys: CodingKey { case pending }

    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        pending = try fields.decode(PendingVisit?.self, forKey: .pending)
    }
}

struct ServiceAcknowledged: Decodable, Sendable {
    let acknowledged: Bool
}

struct PendingVisit: Decodable, Sendable {
    enum Outcome: Sendable {
        case uncertain
        case committed(Done)
        case refused(RefusalCode)
    }

    let entity: RowID
    let delivery: String
    let accessRevision: String
    let service: ServiceDraft
    let outcome: Outcome

    private enum CodingKeys: CodingKey {
        case entity, delivery, accessRevision, service, state, receipt, reason
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        entity = try c.decode(RowID.self, forKey: .entity)
        delivery = try c.decode(String.self, forKey: .delivery)
        accessRevision = try c.decode(String.self, forKey: .accessRevision)
        service = try c.decode(ServiceDraft.self, forKey: .service)
        guard accessRevision.utf8.count == 64, accessRevision.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }),
              (1...64).contains(delivery.utf8.count),
              delivery.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-" || $0 == "_") }) else {
            throw DecodingError.dataCorruptedError(forKey: .delivery, in: c, debugDescription: "Invalid visit")
        }
        switch try c.decode(String.self, forKey: .state) {
        case "uncertain": outcome = .uncertain
        case "committed":
            let saved = try c.decode(WireServiceReceipt.self, forKey: .receipt).saved(for: nil)
            guard saved.entry != nil else {
                throw DecodingError.dataCorruptedError(forKey: .receipt, in: c, debugDescription: "Missing entry")
            }
            outcome = .committed(saved)
        case "refused":
            outcome = .refused(RefusalCode(word: try c.decode(String.self, forKey: .reason)))
        default:
            throw DecodingError.dataCorruptedError(forKey: .state, in: c, debugDescription: "Unknown visit state")
        }
    }
}
