import Foundation

// One `CoreRunner` holds the open device. Reads, transfers and changes reach Rust independently
// off the main thread. Rust controls which writes may overlap. `PreviewRunner` (Core/Preview) holds the
// Riveras in memory for previews and the simulator without a mailbox. Screens never see either: they ask the
// `HomeStore`, which uses the typed calls in CoreCalls.swift.

/// Runs one command and returns its reply's JSON (an object with `"ok"`).
protocol CoreRunner: AnyObject, Sendable {
    func run(_ json: Data) async -> Data
    /// The folder the household's files are kept in; nil for the preview.
    var folder: URL? { get }
}

/// A command: its name and fields, and its id when it saves (so delivering it again saves nothing more).
struct Command: Sendable {
    let operation: CoreOperation
    var fields: [String: Encodable & Sendable] = [:]
    private var payload: (Encodable & Sendable)?
    /// A fresh id for a saving command.
    var id: String?

    init(_ operation: CoreOperation, saves: Bool = false, _ fields: [String: Encodable & Sendable] = [:]) {
        self.operation = operation
        self.fields = fields
        self.id = saves ? UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased() : nil
    }

    /// For records like NewTodo whose fields sit directly inside the V1 envelope.
    init(_ operation: CoreOperation, saves: Bool, payload: Encodable & Sendable) {
        self.init(operation, saves: saves)
        self.payload = payload
    }

    /// The command as JSON: `{"do": name, "id": id, ...fields}`, keys in snake case.
    func json(ifAccess: String? = nil, shape: WireShape? = nil) throws -> Data {
        var object: [String: Any] = [:]
        if let payload {
            let data = try CoreJSON.encoder.encode(AnyEncodable(payload))
            guard fields.isEmpty, let record = try JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed]) as? [String: Any] else {
                throw CoreRefusal(code: .badArgument, message: "Expected an object", mailboxSaid: nil, looksLike: nil)
            }
            object = record
        }
        for (key, value) in fields {
            let data = try CoreJSON.encoder.encode(AnyEncodable(value))
            object[key] = try JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed])
        }
        // Only the label lookup takes a legacy id argument.
        guard object["do"] == nil, object["if_access"] == nil,
              object["id"] == nil || (operation == .label && id == nil) else {
            throw CoreRefusal(code: .badArgument, message: "Reserved command field", mailboxSaid: nil, looksLike: nil)
        }
        try shape?.requireRequest(object)
        object["do"] = operation.rawValue
        if let id { object["id"] = id }
        if let ifAccess { object["if_access"] = ifAccess }
        return try JSONSerialization.data(withJSONObject: object, options: [.sortedKeys])
    }
}

/// A generated request binds one operation to its response model. Keep the
/// command together with its ID so retries can deliver the same request.
struct CoreRequest<Reply: Decodable & Sendable>: Sendable {
    let command: Command
    let member: String?
    /// A boundary with additional response invariants supplies its typed
    /// decoder. Carry it along when restoring a persisted command ID.
    var decode: (@Sendable (Data) throws -> Reply)? = nil

    /// Use the stable delivery ID from a persisted draft when one exists.
    func withToken(_ token: String?) -> Self {
        guard let token, command.id != nil else { return self }
        var retry = command
        retry.id = token
        return Self(command: retry, member: member, decode: decode)
    }
}

/// The JSON reader and writer every call uses: the core's snake case.
enum CoreJSON {
    static let encoder: JSONEncoder = {
        let e = JSONEncoder()
        e.keyEncodingStrategy = .convertToSnakeCase
        return e
    }()
    static let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.keyDecodingStrategy = .convertFromSnakeCase
        return d
    }()
}

struct AnyEncodable: Encodable {
    let value: Encodable
    init(_ value: Encodable) { self.value = value }
    func encode(to encoder: Encoder) throws { try value.encode(to: encoder) }
}

/// One lifetime for all native queues. Retire the handle before a reset, then
/// wait off the main thread for every synchronous native call to return.
/// Even a queued call from a retained Core cannot reach its replacement.
final class CoreQueues<Resource: Sendable>: @unchecked Sendable {
    private let lock = NSLock()
    private var resource: Resource?
    private let changes = DispatchQueue(label: "org.homefellow.app.core", qos: .userInitiated)
    private let transfers = DispatchQueue(label: "org.homefellow.app.core.transfer", qos: .userInitiated)
    private let reads = DispatchQueue(label: "org.homefellow.app.core.read", qos: .userInitiated)

    init(_ resource: Resource) { self.resource = resource }

    func run(read: Bool, transfer: Bool = false, _ work: @escaping @Sendable (Resource) -> Data) async -> Data {
        let queue = read ? reads : (transfer ? transfers : changes)
        return await withCheckedContinuation { done in
            queue.async { [self] in
                guard let active = lock.withLock({ resource }) else {
                    done.resume(returning: Data(#"{"ok":false,"error":"record_changed","message":"This copy was closed."}"#.utf8))
                    return
                }
                done.resume(returning: work(active))
            }
        }
    }

    func close() async {
        await Task.detached(priority: .userInitiated) { [self] in
            lock.withLock { resource = nil }
            changes.sync {}
            transfers.sync {}
            reads.sync {}
        }.value
    }
}

/// The typed side: runs a command and decodes its reply, or throws its refusal.
struct Core: Sendable {
    let runner: CoreRunner
    var accessRevision: String? = nil

    func perform<Reply>(_ request: CoreRequest<Reply>) async throws -> Reply {
        do {
            if let decode = request.decode {
                return try decode(await run(request.command))
            }
            if let member = request.member {
                return try await call(request.command, member: member)
            }
            return try await call(request.command)
        } catch is DecodingError {
            // An incomplete success reply must not settle a pending save.
            // Preserve ordinary typed refusals, including stale revisions.
            throw CoreRefusal(code: .unreadable, message: "Couldn’t read the reply.", mailboxSaid: nil, looksLike: nil)
        }
    }

    /// Device-local Ask actions do not use household retry IDs. Bind
    /// them to their original display just like a reviewed household edit.
    private func run(_ command: Command) async throws -> Data {
        let channel = AppleChannel.current
        if channel.restrictsMailbox {
            let allowed: Bool
            switch command.operation {
            case .start, .recover: allowed = channel.allowsMailbox(command.fields["mailbox"] as? String)
            case .join: allowed = channel.allowsInvite(command.fields["invite"] as? String)
            // Independent builds require HTTPS and enforce the mailbox on the transport.
            // Dev and Nightly still refuse sealed invites before enrollment.
            case .joinNear, .admitNear, .loadNear: allowed = !channel.isolated
            default: allowed = true
            }
            guard allowed else {
                throw CoreRefusal(code: .badAddress, message: "Use this build’s mailbox.",
                                  mailboxSaid: nil, looksLike: nil)
            }
        }
        let scoped: Bool
        switch command.operation {
        case .serviceDelivery, .acknowledgeService, .ask, .askStep, .askStop, .askDeleteChat, .askDismissProposal,
             .setAskModel, .testAskModel, .askWarm, .askSpeedCheck, .setAskChangesPolicy,
             .setVoiceSettings, .voiceKeyterms, .voicePrepareSpoken:
            scoped = true
        default: scoped = command.id != nil
        }
        // Only preview fixtures and closed runners have no device folder.
        let shape = runner.folder == nil ? nil : WireModels.shape(command.operation)
        let reply = await runner.run(try command.json(ifAccess: scoped ? accessRevision : nil, shape: shape))
        try Self.check(reply)
        if let shape {
            guard let object = try? JSONSerialization.jsonObject(with: reply) as? [String: Any],
                  shape.acceptsSuccess(object) else {
                throw CoreRefusal(code: .unreadable, message: "Couldn’t read the reply.", mailboxSaid: nil, looksLike: nil)
            }
        }
        return reply
    }

    /// Runs `command` and decodes the whole reply as `T`.
    func call<T: Decodable>(_ command: Command, as: T.Type = T.self) async throws -> T {
        let reply = try await run(command)
        return try CoreJSON.decoder.decode(T.self, from: reply)
    }

    /// Runs `command` and decodes one member of its reply as `T`.
    func call<T: Decodable>(_ command: Command, member: String, as: T.Type = T.self) async throws -> T {
        let reply = try await run(command)
        let object = try JSONSerialization.jsonObject(with: reply) as? [String: Any] ?? [:]
        let value = object[member] ?? NSNull()
        let data = try JSONSerialization.data(withJSONObject: value, options: [.fragmentsAllowed])
        return try CoreJSON.decoder.decode(T.self, from: data)
    }

    /// Runs `command`, ignoring what it answers beyond success.
    func send(_ command: Command) async throws {
        _ = try await run(command)
    }

    /// Throws the reply's refusal, if it is one.
    static func check(_ reply: Data) throws {
        struct Failure: Decodable {
            struct Detail: Decodable {
                let error: String?
                let calendar: String?
                let seconds: Int?
                /// The home hub's HTTP status, on its refusals; read leniently so no other detail is lost over it.
                let status: Int?
                /// The mailbox's `too_many_tries`: when it takes another try.
                let retryAfter: String?
                enum CodingKeys: String, CodingKey { case error, calendar, seconds, status, retryAfter }
                init(from decoder: Decoder) throws {
                    let c = try decoder.container(keyedBy: CodingKeys.self)
                    error = try c.decodeIfPresent(String.self, forKey: .error)
                    calendar = try c.decodeIfPresent(String.self, forKey: .calendar)
                    seconds = try c.decodeIfPresent(Int.self, forKey: .seconds)
                    status = (try? c.decodeIfPresent(Int.self, forKey: .status)) ?? nil
                    retryAfter = (try? c.decodeIfPresent(String.self, forKey: .retryAfter)) ?? nil
                }
            }
            let ok: Bool
            let error: String?
            let message: String?
            let detail: Detail?
            enum CodingKeys: String, CodingKey { case ok, error, message, detail }
            init(from decoder: Decoder) throws {
                let c = try decoder.container(keyedBy: CodingKeys.self)
                ok = try c.decode(Bool.self, forKey: .ok)
                error = try c.decodeIfPresent(String.self, forKey: .error)
                message = try c.decodeIfPresent(String.self, forKey: .message)
                // A detail is sometimes a list (the events of a refused recovery); only an object's members matter.
                detail = try? c.decodeIfPresent(Detail.self, forKey: .detail)
            }
        }
        let f = try CoreJSON.decoder.decode(Failure.self, from: reply)
        guard !f.ok else { return }
        throw CoreRefusal(code: RefusalCode(word: f.error ?? "other"), message: f.message ?? "", mailboxSaid: f.detail?.error, looksLike: f.detail?.calendar,
                          waitSeconds: f.detail?.seconds, status: f.detail?.status,
                          retryAfter: f.detail?.retryAfter.flatMap(CoreRefusal.mailboxTime))
    }
}

/// Stands in while the household couldn't be opened: every command is refused as secure storage failing, so
/// nothing is shown that isn't there and the store tries opening again.
final class ClosedRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    func run(_ json: Data) async -> Data { Data(#"{"ok":false,"error":"keys","message":"the household isn't open"}"#.utf8) }
}
