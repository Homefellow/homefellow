import Foundation

// Ask on the household's always-on home hub ("Ask through Home hub" in the app's words), typed (docs/ffi.md, "Home
// hub"): a question left with the hub (`hub_ask_start`) and where it has got to (`hub_ask_poll`). The hub answers
// it with the household's own model and Ask's own lookups while this iPhone, iPad or Mac is put down; the question
// and its earlier turns are sealed inside Rust, so no Swift holds any of the crypto. Each is a read: it changes
// nothing in the household. The chat on screen (HubAsk.swift) keeps the question it's waiting on in this device's
// settings, so it's picked up again on coming back. Foundation only: this folder is compiled for macOS too.

// MARK: Shapes

/// Where a question left with the home hub has got to (`status`).
enum HubAskStatus: String, Codable, Hashable, Sendable {
    /// Still being answered, or waiting its turn.
    case running
    /// Answered: `answer` and `tools_used` say what and where it looked.
    case done
    /// It couldn't be answered: `error_code` and `error` say why.
    case failed

    /// A word this app doesn't know yet is read as failed, so nothing waits on it for ever.
    init(from decoder: Decoder) throws {
        let word = try decoder.singleValueContainer().decode(String.self)
        self = HubAskStatus(rawValue: word) ?? .failed
    }
}

/// One earlier turn of the chat, as `hub_ask_start`'s `history` takes it: its two fields and no others (the core
/// refuses any other), each at most `maxCharacters` long.
struct HubAskTurn: Codable, Hashable, Sendable {
    let question: String
    let answer: String

    /// The most earlier turns the hub is sent: the newest six.
    static let maxTurns = ClientLimits.maxHubAskHistory
    /// The longest a question or an answer may be, in characters as the core counts them (Unicode scalars).
    static let maxCharacters = ClientLimits.maxHubAskTurnChars

    /// A turn the core takes: each side cut to `maxCharacters`, so a long answer never stops the next question.
    init(question: String, answer: String) {
        self.question = Self.clipped(question)
        self.answer = Self.clipped(answer)
    }

    /// `text` cut to `maxCharacters` Unicode scalars (as Rust's `chars()` counts them); itself when it fits.
    static func clipped(_ text: String) -> String {
        let scalars = text.unicodeScalars
        guard scalars.count > maxCharacters else { return text }
        var kept = String.UnicodeScalarView()
        kept.append(contentsOf: scalars.prefix(maxCharacters))
        return String(kept)
    }

    /// The chat's earlier turns as the hub is sent them: the newest `maxTurns`, oldest first.
    static func history(_ turns: [HubAskTurn]) -> [HubAskTurn] { Array(turns.suffix(maxTurns)) }
}

/// A question left with the home hub's Ask, as the hub holds it: `hub_ask_start`'s reply and `hub_ask_poll`'s.
struct HubAskJob: Codable, Hashable, Sendable {
    /// The hub's id for it.
    let jobId: String
    let status: HubAskStatus
    /// The model's words, as they are, once it's done.
    let answer: String?
    /// Each lookup it ran, by name, in the order first run: `address_book`, `whats_on`, …
    let toolsUsed: [String]
    /// Why it failed, in one of Ask's codes: `ask_unreachable`, `ask_model_failed`, `ask_too_slow`, `ask_core`.
    let errorCode: String?
    /// And in words (for logs, never shown).
    let error: String?
    /// When the hub took it, and when it was answered or failed, by the hub's clock.
    let createdAt: String?
    let finishedAt: String?

    init(jobId: String, status: HubAskStatus, answer: String? = nil, toolsUsed: [String] = [], errorCode: String? = nil, error: String? = nil,
         createdAt: String? = nil, finishedAt: String? = nil) {
        self.jobId = jobId
        self.status = status
        self.answer = answer
        self.toolsUsed = toolsUsed
        self.errorCode = errorCode
        self.error = error
        self.createdAt = createdAt
        self.finishedAt = finishedAt
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        jobId = try c.decode(String.self, forKey: .jobId)
        status = try c.decode(HubAskStatus.self, forKey: .status)
        answer = try c.decodeIfPresent(String.self, forKey: .answer)
        toolsUsed = try c.decodeIfPresent([String].self, forKey: .toolsUsed) ?? []
        errorCode = try c.decodeIfPresent(String.self, forKey: .errorCode)
        error = try c.decodeIfPresent(String.self, forKey: .error)
        createdAt = try c.decodeIfPresent(String.self, forKey: .createdAt)
        finishedAt = try c.decodeIfPresent(String.self, forKey: .finishedAt)
    }
}

/// The question this device left with the home hub and hasn't had answered yet, kept in this device's settings
/// (`hub.ask.pending`), so Ask picks it up again after the app was put away, closed or another tab chosen.
struct HubAskPending: Codable, Hashable, Sendable {
    let jobId: String
    let question: String
    /// The hub it was left with: a question is only ever asked after at the hub that has it.
    let hubDeviceId: String
    let startedAt: Date

    enum CodingKeys: String, CodingKey {
        case jobId = "job_id", question, hubDeviceId = "hub_device_id", startedAt = "started_at"
    }
}

/// One question the home hub answered, kept with the chat on this device (`hub.ask.chat`).
struct HubAskExchange: Codable, Hashable, Sendable {
    let jobId: String
    let question: String
    let answer: String
    /// The lookups it ran, by name.
    let toolsUsed: [String]
    /// When it was answered, by the hub's clock (`2026-11-29T15:30:00Z`); empty when the hub didn't say.
    let at: String

    enum CodingKeys: String, CodingKey {
        case jobId = "job_id", question, answer, toolsUsed = "tools_used", at
    }

    /// As an earlier turn for the next question.
    var turn: HubAskTurn { HubAskTurn(question: question, answer: answer) }
}

// MARK: Calls

extension Core {
    /// Leaves `question` with the home hub's Ask, with this device's `today` and the chat's earlier turns (the newest
    /// six are sent). Returns at once with the question as the hub holds it (`running`).
    func hubAskStart(hubUrl: String, hubDeviceId: String, question: String, today: Day?, history: [HubAskTurn]) async throws -> HubAskJob {
        var fields: [String: Encodable & Sendable] = ["hub_url": hubUrl, "hub_device_id": hubDeviceId, "question": question]
        if let today { fields["today"] = today }
        let turns = HubAskTurn.history(history)
        if !turns.isEmpty { fields["history"] = turns }
        return try await call(Command(.hubAskStart, fields))
    }

    /// Where a question left with the home hub has got to, and its answer once it's done.
    func hubAskPoll(hubUrl: String, hubDeviceId: String, jobId: String) async throws -> HubAskJob {
        let fields: [String: Encodable & Sendable] = ["hub_url": hubUrl, "hub_device_id": hubDeviceId, "job_id": jobId]
        return try await call(Command(.hubAskPoll, fields))
    }
}

// MARK: The trail

/// The trail under a home hub's answer: the hub says only which lookups it ran (`tools_used`), so each is a chip
/// known by its name alone, found, in the order first run, with the trail's own words for it ("The address book",
/// "The calendar", "To-dos"). The iPhone and iPad draw them with Ask's own trail (AskTrail.swift); the Mac with
/// `words`. AskTrailTests.swift checks the two say the same.
enum HubAskTrail {
    /// The lookups as the trail takes them: each by name alone, once, each found.
    static func lookedUp(_ tools: [String]) -> [LookedUp] {
        var seen = Set<String>()
        return tools.compactMap { name -> LookedUp? in
            let tool = name.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !tool.isEmpty, seen.insert(tool).inserted else { return nil }
            return LookedUp(lookup: tool, asked: nil, matched: nil, entity: nil, name: nil, from: nil, to: nil, found: true)
        }
    }

    /// A lookup's words on its chip when only its name is known, as the trail says them.
    static func words(_ tool: String) -> String {
        switch tool {
        case "entity_page", "find_entity": "A page"
        case "whats_on", "events_between": "The calendar"
        case "todos": "To-dos"
        case "last_done": "When it was done"
        case "search": "Search"
        case "history": "History"
        case "address_book": "The address book"
        default: "Your home"
        }
    }

    /// Each chip's words, once each, in the order first run.
    static func chips(_ tools: [String]) -> [String] {
        var seen = Set<String>()
        return lookedUp(tools).map { words($0.lookup) }.filter { seen.insert($0).inserted }
    }
}

// MARK: Words

/// What went wrong asking the home hub, in one sentence, and whether it's an ordinary wait (said quietly, the
/// question still with the hub) or needs the person (said in error red).
struct HubAskTrouble: Hashable, Sendable {
    let words: String
    let isWait: Bool
}

/// Ask through the home hub's words (docs/app.md, "The words" and "Ask through Home hub"): warm, plain, sentence
/// case, no exclamation marks; never a node, a server, a model's machinery or "device". The device's own word
/// (iPhone, iPad, Mac) is passed in.
enum HubAskWords {
    /// The switch in Ask's settings.
    static let toggle = "Ask through Home hub"

    /// Under the switch: "Leaves questions with your Home hub so they finish even when you put this iPhone down or
    /// head out."
    static func toggleLine(device: String) -> String {
        "Leaves questions with your Home hub so they finish even when you put this \(device) down or head out."
    }

    /// While the hub answers.
    static let asking = "Asking your home hub…"
    /// After `stillWorkingAfter` with no answer yet.
    static let stillWorking = "Still working on it…"
    static let stillWorkingAfter: TimeInterval = 20

    /// Under an empty chat's starters, in place of "Chats stay on this iPhone."
    static let emptyFooter = "Your questions go to your home hub."
    /// Where Ask runs, said beside the chat (a Mac's header).
    static let through = "Through your home hub"

    /// The hub can't be reached now: an ordinary wait. Left with it already, the question is still there.
    static let cantReachStill = "Can't reach your home hub right now. Your question is still with it."
    static let cantReach = "Can't reach your home hub right now. Try again in a moment."
    static let notYet = "Still catching up with your home hub. Try again in a moment."
    static let askOff = "Ask is off on your home hub."
    static let letGo = "Your home hub let that question go. Ask it again."
    static let busy = "Your home hub has a lot of questions waiting. Try again in a moment."
    static let tooLong = "That question is too long for your home hub. Try a shorter one."
    static let badAddress = HubWords.badAddress
    static let couldntAnswer = "Your home hub couldn't answer that. Try again."
    static let unreachableModel = "Your home hub couldn't reach the computer it asks. Try again in a moment."
    static let modelFailed = "Your home hub couldn't get an answer. Try again in a moment."
    static let tooSlow = "That took your home hub too long. Try again."
    static let stopped = "Stopped waiting for this one."

    /// The hub refused this iPhone, iPad or Mac: "Your home hub doesn't know this iPhone yet. Try again in a moment."
    static func notKnown(device: String) -> String { "Your home hub doesn't know this \(device) yet. Try again in a moment." }

    /// What went wrong leaving a question with the hub (`started`: false) or asking after one left there (true).
    static func trouble(_ error: Error, started: Bool, device: String) -> HubAskTrouble {
        guard let r = error as? CoreRefusal else { return HubAskTrouble(words: started ? cantReachStill : cantReach, isWait: true) }
        switch r.code {
        case .noAnswer, .offline, .waitUntil, .protocol:
            return HubAskTrouble(words: started ? cantReachStill : cantReach, isWait: true)
        case .missingKey:
            return HubAskTrouble(words: notYet, isWait: true)
        case .badAddress:
            return HubAskTrouble(words: badAddress, isWait: false)
        case .badArgument:
            return HubAskTrouble(words: tooLong, isWait: false)
        case .refused:
            if r.mailboxSaid == "stale" { return HubAskTrouble(words: started ? cantReachStill : cantReach, isWait: true) }
            switch r.status {
            case 404?: return HubAskTrouble(words: started ? letGo : askOff, isWait: false)
            case 429?: return HubAskTrouble(words: busy, isWait: true)
            case 503?: return HubAskTrouble(words: notYet, isWait: true)
            default: return HubAskTrouble(words: notKnown(device: device), isWait: false)
            }
        default:
            return HubAskTrouble(words: couldntAnswer, isWait: false)
        }
    }

    /// A question the hub couldn't answer, by its `error_code`.
    static func failed(_ errorCode: String?) -> HubAskTrouble {
        switch errorCode ?? "" {
        case "ask_unreachable": HubAskTrouble(words: unreachableModel, isWait: false)
        case "ask_model_failed": HubAskTrouble(words: modelFailed, isWait: false)
        case "ask_too_slow": HubAskTrouble(words: tooSlow, isWait: false)
        default: HubAskTrouble(words: couldntAnswer, isWait: false)
        }
    }

    /// A refusal that means the question is no longer with the hub (it let it go, or this device isn't one of the
    /// household's to it): stop waiting on it. Anything else (not reachable, not yet) leaves it waiting.
    static func letGoOf(_ error: Error) -> Bool {
        guard let r = error as? CoreRefusal else { return false }
        switch r.code {
        case .refused: return r.mailboxSaid != "stale" && r.status != 429 && r.status != 503
        case .badArgument, .deviceRemoved, .removed: return true
        default: return false
        }
    }

    /// Every word above, for the tests that read them.
    static func all(device: String) -> [String] {
        [toggle, toggleLine(device: device), asking, stillWorking, emptyFooter, through, cantReachStill, cantReach, notYet, askOff, letGo, busy,
         tooLong, badAddress, couldntAnswer, unreachableModel, modelFailed, tooSlow, stopped, notKnown(device: device)]
    }
}
