import Foundation

// The models only Ask's screens use, as crates/ffi/src/ask.rs writes them. AskWordingTests.swift checks them.

/// One lookup an answer came from: which, what it was asked, and what its chip opens.
struct LookedUp: Codable, Hashable, Sendable {
    let lookup: String
    let asked: String?
    let matched: String?
    /// The entity it was about, if one was found: the chip opens its page.
    let entity: RowID?
    let name: String?
    /// For events, the days looked at: the chip opens the first.
    let from: Day?
    let to: Day?
    let found: Bool
    /// For "Show Ask's working": the arguments as the model gave them, how long it took, and the rows it found.
    var args: String? = nil
    var ms: Int? = nil
    var rows: Int? = nil
}

/// Who said a line.
enum Speaker: String, Codable, Sendable { case person, homefellow }

/// How a turn ended.
enum Ending: String, Codable, Sendable {
    case answered
    /// Stopped, or another question was asked before it finished.
    case stopped
    /// It used every lookup a question may have without answering.
    case gaveUp = "gave_up"
    /// Its answer ran too long, twice.
    case cutOff = "cut_off"
    /// It took longer than a question may.
    case timedOut = "timed_out"
}

/// One line of a chat.
struct ChatLine: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let speaker: Speaker
    let text: String
    let at: String
    let lookedUp: [LookedUp]
    /// Write proposals (Draft Action Cards) emitted during this turn, if any.
    var proposals: [AskProposal]? = nil
    let ending: Ending?
    /// For an answer: where the time went, in a line (counts and timings only), for "Show Ask's timings".
    var timings: String? = nil
}

/// Which Homefellow domain a write proposal belongs to.
enum AskProposalDomain: String, Codable, Hashable, Sendable {
    case calendar, todo, list, home, contact

    var label: String {
        switch self {
        case .calendar: return "Calendar"
        case .todo: return "To-dos"
        case .list: return "Lists"
        case .home: return "Home"
        case .contact: return "Address book"
        }
    }
}

/// One labeled row shown on a Draft Action Card.
struct AskProposalField: Codable, Hashable, Sendable {
    let label: String
    let value: String
}

/// Lifecycle state of an inline Ask Draft Action Card.
enum AskProposalStatus: Codable, Hashable, Sendable {
    case pending
    case applied(entryId: String, auto: Bool)
    case dismissed
    case undone
    case unavailable(String)

    private enum Keys: String, CodingKey { case state, entryId, auto }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        switch try c.decode(String.self, forKey: .state) {
        case "pending": self = .pending
        case "applied":
            self = .applied(
                entryId: try c.decode(String.self, forKey: .entryId),
                auto: try c.decodeIfPresent(Bool.self, forKey: .auto) ?? false
            )
        case "dismissed": self = .dismissed
        case "undone": self = .undone
        case let other: self = .unavailable(other)
        }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: Keys.self)
        switch self {
        case .pending: try c.encode("pending", forKey: .state)
        case .applied(let entryId, let auto):
            try c.encode("applied", forKey: .state)
            try c.encode(entryId, forKey: .entryId)
            try c.encode(auto, forKey: .auto)
        case .dismissed: try c.encode("dismissed", forKey: .state)
        case .undone: try c.encode("undone", forKey: .state)
        case .unavailable(let state): try c.encode(state, forKey: .state)
        }
    }

    var isPending: Bool {
        if case .pending = self { return true }
        return false
    }

    var appliedEntryId: String? {
        if case .applied(let id, _) = self, !id.isEmpty { return id }
        return nil
    }
}

/// Lightweight JSON value for passing editable proposal payloads cleanly across FFI.
enum AskJSONValue: Codable, Hashable, Sendable {
    case string(String)
    case number(Double)
    case bool(Bool)
    case array([AskJSONValue])
    case object([String: AskJSONValue])
    case null

    init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() { self = .null }
        else if let b = try? c.decode(Bool.self) { self = .bool(b) }
        else if let n = try? c.decode(Double.self) { self = .number(n) }
        else if let s = try? c.decode(String.self) { self = .string(s) }
        else if let a = try? c.decode([AskJSONValue].self) { self = .array(a) }
        else if let o = try? c.decode([String: AskJSONValue].self) { self = .object(o) }
        else { self = .null }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .string(let s): try c.encode(s)
        case .number(let n): try c.encode(n)
        case .bool(let b): try c.encode(b)
        case .array(let a): try c.encode(a)
        case .object(let o): try c.encode(o)
        case .null: try c.encodeNil()
        }
    }

    var stringValue: String? {
        if case .string(let s) = self { return s }
        return nil
    }

    var objectValue: [String: AskJSONValue]? {
        if case .object(let o) = self { return o }
        return nil
    }
}

/// One validated Draft Action Card attached to an Ask reply.
struct AskProposal: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let domain: AskProposalDomain
    let op: String
    let isAdditive: Bool
    let confirmLabel: String
    let title: String
    let details: [AskProposalField]
    let payload: AskJSONValue
    var status: AskProposalStatus

    let editFields: [AskCardField]?
}

/// How Ask applies proposed household changes on this device.
enum AskChangesMode: String, Codable, CaseIterable, Hashable, Sendable {
    case confirmAll = "confirm_all"
    case autoAdd = "auto_add"

    var title: String {
        switch self {
        case .confirmAll: return "Ask before every change"
        case .autoAdd: return "Auto-apply additions"
        }
    }

    var detail: String {
        switch self {
        case .confirmAll: return "Every change shows a card to confirm or edit."
        case .autoAdd: return "Ask can save new items like groceries right away with Undo. Calendar events, edits and removals always need your approval."
        }
    }
}

/// Device-local policy governing when Ask may auto-apply changes (extensible with per-domain overrides).
struct AskChangesPolicy: Codable, Hashable, Sendable {
    var mode: AskChangesMode
    var domainOverrides: [String: AskChangesMode]? = nil
}

/// What the model on this iPhone is doing now, from llama.cpp.
enum AskStage: Equatable, Sendable, Decodable {
    case loading
    case reading(done: Int, total: Int)
    case thinking(tokens: Int)
    case writing(tokens: Int)

    private enum Keys: String, CodingKey { case doing, done, total, tokens }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        switch try c.decode(String.self, forKey: .doing) {
        case "loading": self = .loading
        case "reading": self = .reading(done: try c.decode(Int.self, forKey: .done), total: try c.decode(Int.self, forKey: .total))
        case "thinking": self = .thinking(tokens: try c.decode(Int.self, forKey: .tokens))
        default: self = .writing(tokens: (try? c.decode(Int.self, forKey: .tokens)) ?? 0)
        }
    }
}

/// One of this iPhone's chats.
struct ChatSummary: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let title: String
    let startedAt: String
    let lastAt: String
    /// Who and what it was about, from what its lookups found: the faces in the chats list. (Optional, so a list
    /// without them, such as the preview's, still reads.)
    var about: [ChatAbout]? = nil
    /// Whether it looked at days on the calendar.
    var days: Bool? = nil
    /// Its questions, for searching the list.
    var questions: [String]? = nil
}

/// One of who or what a chat was about.
struct ChatAbout: Codable, Hashable, Sendable {
    let entity: RowID
    let name: String
}

/// A durable continuation names the question, even when the same chat
/// receives exactly the same text a second time.
struct AskTurn: Decodable, Equatable, Sendable {
    let chat: RowID
    let turn: RowID

    func checked(in destination: RowID?) throws -> Self {
        guard destination == nil || chat == destination,
              [chat, turn].allSatisfy({ id in
                  id.utf8.count == 32 && id.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
              }) else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected Ask question.", mailboxSaid: nil, looksLike: nil)
        }
        return self
    }
}

/// A chat's lines, whether a question is waiting, and whether a model call is running for it now.
struct ChatState: Decodable, Sendable {
    let lines: [ChatLine]
    let waiting: Bool
    let working: Bool

    func pending(in chat: RowID) -> AskTurn? {
        guard waiting, let last = lines.last, last.speaker == .person else { return nil }
        return AskTurn(chat: chat, turn: last.id)
    }
}

/// Where a question has got to.
enum AskProgress: Sendable, Equatable {
    case working(lookedUp: [LookedUp], partial: String, stage: AskStage?, running: [LookedUp] = [])
    case done(ChatLine)
}

/// Where Ask runs, as Settings offers it: on this iPhone, or a computer at home (a model at an address).
enum AskPlace: String, CaseIterable, Hashable, Sendable {
    case phone, home

    /// Where a choice runs; nil chooses this iPhone (the default, downloaded by itself).
    init(_ choice: AskModelChoice?) {
        if case .address? = choice { self = .home } else { self = .phone }
    }
}

/// How much a model on this iPhone that can think does so before it answers (the core's `Thinking`).
enum AskThinking: String, Codable, Hashable, Sendable, CaseIterable {
    case off, short, full
}

/// Which model Ask uses.
enum AskModelChoice: Codable, Hashable, Sendable {
    /// A small model on this iPhone: its file, in the models folder; and how much it thinks (nil: as shipped).
    case onDevice(file: String, thinking: AskThinking? = nil)
    /// A model at an address.
    case address(url: String, model: String)

    private enum Keys: String, CodingKey { case kind, file, thinking, url, model }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "on_device": self = .onDevice(file: try c.decode(String.self, forKey: .file), thinking: try c.decodeIfPresent(AskThinking.self, forKey: .thinking))
        case "address": self = .address(url: try c.decode(String.self, forKey: .url), model: try c.decode(String.self, forKey: .model))
        default: throw DecodingError.dataCorruptedError(forKey: .kind, in: c, debugDescription: "Unknown Ask model")
        }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: Keys.self)
        switch self {
        case .onDevice(let file, let thinking):
            try c.encode("on_device", forKey: .kind)
            try c.encode(file, forKey: .file)
            try c.encodeIfPresent(thinking, forKey: .thinking)
        case .address(let url, let model):
            try c.encode("address", forKey: .kind)
            try c.encode(url, forKey: .url)
            try c.encode(model, forKey: .model)
        }
    }

    var isOnDevice: Bool { if case .onDevice = self { true } else { false } }
    /// The model file on this iPhone it names, if it names one.
    var onDeviceFile: String? { if case .onDevice(let file, _) = self { file } else { nil } }
    /// The thinking chosen for a model on this iPhone; nil: as shipped.
    var thinking: AskThinking? { if case .onDevice(_, let t) = self { t } else { nil } }
}

/// What went wrong with an ask, by kind (the core's `detail.error`), never shown as an answer.
enum AskFailure: Equatable, Sendable {
    /// No model chosen yet, or its file isn't on this iPhone.
    case noModel
    /// Nothing answered at the address.
    case unreachable
    /// Something answered, but not as a model that could take the question.
    case modelFailed
    /// The model on this iPhone couldn't be loaded.
    case modelBroken
    /// The model took longer than a call may.
    case tooSlow
    /// The address or model name can't be used.
    case badAddress
    /// A plain http address that isn't on the home network.
    case notHomeNetwork
    /// The question is longer than Ask takes.
    case questionTooLong
    /// Anything else: the question was too long, the chat is gone, or the database failed.
    case other
}

/// One small model the app can download, loaded at runtime from bundled `assets/lists/models.json`.
struct SmallModel: Hashable, Sendable, Identifiable, Decodable {
    /// Canonical catalog id (e.g. `"homefellow-ask-0.8b"`), from `models.json`.
    let catalogId: String
    /// "Qwen3.5-2B", as Settings shows it.
    let name: String
    /// Its file's name, in the folder at the download's address and in the models folder here.
    let file: String
    /// Its exact size.
    let bytes: Int64
    /// Its SHA-256, as its publisher lists it.
    let sha256: String
    /// "about 1.3 GB", "about 530 MB", as the first-time screen says it.
    let sizeWords: String
    /// What it is, in words a parent can read, size and all: its row in "Ask uses" when it isn't the one
    /// recommended for this phone.
    let line: String
    /// Who made it and its licence, for Settings → About.
    let notice: String
    /// The least memory an iPhone needs to run it, as iOS reports it.
    let memoryNeeded: UInt64
    /// Whether it can be asked to think before answering (Settings offers Thinking for it).
    let canThink: Bool
    /// Whether this is the recommended default model for devices that meet `memoryNeeded` on its target platform.
    let recommended: Bool
    /// Platforms this model targets (`"ios"`, `"android"`, `"macos"`). Nil means all platforms.
    let platforms: [String]?
    /// Optional direct HTTPS download URL (e.g. Hugging Face). Nil means hosted under `HFModelBaseURL` (R2).
    let url: String?

    var id: String { file }

    /// Current platform tag matching `assets/lists/models.json`.
    static var currentPlatform: String {
        #if os(macOS)
        "macos"
        #else
        "ios"
        #endif
    }

    /// Whether this model is eligible on the current platform.
    var supportsCurrentPlatform: Bool {
        guard let platforms else { return true }
        return platforms.contains(Self.currentPlatform)
    }

    /// Validated direct HTTPS download URL, or nil when this model comes from `HFModelBaseURL` (R2).
    var directURL: URL? {
        guard let url, let parsed = URL(string: url), parsed.scheme == "https", parsed.host != nil else {
            return nil
        }
        return parsed
    }

    /// Short human-readable host label for Settings ("Hugging Face" or "Homefellow R2").
    var sourceLabel: String {
        guard let host = directURL?.host?.lowercased() else { return "Homefellow R2" }
        if host == "huggingface.co" || host.hasSuffix(".huggingface.co") { return "Hugging Face" }
        return host
    }

    private enum CodingKeys: String, CodingKey {
        case catalogId = "id"
        case name, file, bytes, sha256, sizeWords, line, notice, memoryNeeded, canThink, recommended, platforms, url
    }

    private struct CatalogFile: Decodable {
        let models: [SmallModel]
    }

    /// All downloadable models decoded directly from the bundled `assets/lists/models.json`.
    static let all: [SmallModel] = {
        guard let url = Bundle.main.url(forResource: "models", withExtension: "json"),
              let data = try? Data(contentsOf: url) else {
            assertionFailure("assets/lists/models.json must be bundled in Homefellow.app")
            return []
        }
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        guard let catalog = try? decoder.decode(CatalogFile.self, from: data) else {
            assertionFailure("assets/lists/models.json failed to decode")
            return []
        }
        return catalog.models
    }()

    /// All catalog models eligible for the current platform.
    static var platformModels: [SmallModel] {
        all.filter(\.supportsCurrentPlatform)
    }

    private static func byCatalogId(_ id: String) -> SmallModel {
        guard let model = all.first(where: { $0.catalogId == id }) else {
            preconditionFailure("Missing expected model '\(id)' in bundled assets/lists/models.json")
        }
        return model
    }

    /// The universal ultra-light recommended model (`homefellow-ask-0.8b` in `assets/lists/models.json`).
    static var lookups: SmallModel { byCatalogId("homefellow-ask-0.8b") }
    /// The everyday phone recommended model (`homefellow-ask-2b` in `assets/lists/models.json`).
    static var standard: SmallModel { byCatalogId("homefellow-ask-2b") }
    /// Compact 8 GB phone model (`homefellow-ask-4b-compact` in `assets/lists/models.json`).
    static var compact4b: SmallModel { byCatalogId("homefellow-ask-4b-compact") }
    /// High-accuracy tablet & 8 GB Mac model (`homefellow-ask-4b` in `assets/lists/models.json`).
    static var pro4b: SmallModel { byCatalogId("homefellow-ask-4b") }
    /// Alias kept for callers referencing the smallest universal model (`homefellow-ask-0.8b`).
    static var smaller: SmallModel { lookups }
    /// The least memory required for the universal recommended small model.
    static var smallNeeds: UInt64 { lookups.memoryNeeded }

    /// The largest recommended model for this device's platform and memory. Nil when no model fits.
    static func forPhone(memory: UInt64 = ProcessInfo.processInfo.physicalMemory) -> SmallModel? {
        platformModels
            .filter { $0.recommended && memory >= $0.memoryNeeded }
            .max { $0.memoryNeeded < $1.memoryNeeded }
    }

    /// UserDefaults key for the "For testing" override that lists models above this device's RAM tier.
    static let testingShowAllKey = "testing.askShowAllModels"

    /// Whether this model exceeds this device's platform or RAM tier (only offered via "For testing" override).
    func exceedsTier(memory: UInt64 = ProcessInfo.processInfo.physicalMemory) -> Bool {
        !supportsCurrentPlatform || memory < memoryNeeded
    }

    /// Formats a byte count of physical memory as both GiB and decimal GB (e.g. `"7.49 GiB (8.04 GB)"`).
    static func formattedMemory(_ bytes: UInt64 = ProcessInfo.processInfo.physicalMemory) -> String {
        String(format: "%.2f GiB (%.2f GB)", Double(bytes) / 1_073_741_824.0, Double(bytes) / 1_000_000_000.0)
    }

    /// The models this device can run on its platform, recommended first, then largest to smallest.
    static func fitting(memory: UInt64 = ProcessInfo.processInfo.physicalMemory) -> [SmallModel] {
        guard let first = forPhone(memory: memory) else { return [] }
        let rest = platformModels.enumerated()
            .filter { $0.element != first && memory >= $0.element.memoryNeeded }
            .sorted { a, b in
                if a.element.memoryNeeded != b.element.memoryNeeded {
                    return a.element.memoryNeeded > b.element.memoryNeeded
                }
                return a.offset < b.offset
            }
            .map(\.element)
        return [first] + rest
    }

    /// Models shown in "For testing → Ask's model". When `includeAboveTier` is true, appends all remaining
    /// catalog models (sorted smallest RAM requirement first) so testers can benchmark or stress-test any tier.
    static func allForTesting(memory: UInt64 = ProcessInfo.processInfo.physicalMemory, includeAboveTier: Bool) -> [SmallModel] {
        let fit = fitting(memory: memory)
        guard includeAboveTier else { return fit }
        let fitFiles = Set(fit.map(\.file))
        let extra = all.enumerated()
            .filter { !fitFiles.contains($0.element.file) }
            .sorted { a, b in
                if a.element.memoryNeeded != b.element.memoryNeeded {
                    return a.element.memoryNeeded < b.element.memoryNeeded
                }
                return a.offset < b.offset
            }
            .map(\.element)
        return fit + extra
    }
}
