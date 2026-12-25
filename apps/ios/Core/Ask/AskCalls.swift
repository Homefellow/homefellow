import Foundation

// Ask's own calls into the core (crates/ffi/src/ask.rs), typed. Every call returns at once: a model call runs in
// the background. Each step can commit a household change and its card. Poll only the selected question.

extension AskFailure {
    /// The kind of a refusal, from its code.
    init(_ error: Error) {
        guard let r = error as? CoreRefusal else { self = .other; return }
        switch r.code {
        case .askNoModel: self = .noModel
        case .askUnreachable: self = .unreachable
        case .askModelFailed: self = .modelFailed
        case .askModelBroken, .askUnavailable: self = .modelBroken
        case .askTooSlow: self = .tooSlow
        case .askBadAddress: self = .badAddress
        case .askNotHomeNetwork: self = .notHomeNetwork
        case .askQuestionTooLong: self = .questionTooLong
        default: self = .other
        }
    }
}

extension Core {
    /// Asks a question in a chat, or in a new one. Returns the chat and question.
    func ask(_ question: String, in chat: RowID?) async throws -> AskTurn {
        var fields: [String: Encodable & Sendable] = ["question": question]
        if let chat { fields["chat"] = chat }
        let started: AskTurn = try await call(Command(.ask, fields))
        return try started.checked(in: chat)
    }

    /// One step of the question waiting in `chat`.
    func askStep(_ question: AskTurn, today: Day, modelsFolder: URL?) async throws -> AskProgress {
        struct Reply: Decodable { let state: String; let lookedUp: [LookedUp]?; let partial: String?; let line: ChatLine?; let stage: AskStage?; let running: [LookedUp]? }
        var fields: [String: Encodable & Sendable] = ["chat": question.chat, "turn": question.turn, "today": today]
        if let modelsFolder { fields["models_folder"] = modelsFolder.path }
        let r: Reply = try await call(Command(.askStep, fields))
        if r.state == "done", let line = r.line, line.speaker == .homefellow { return .done(line) }
        guard r.state == "working", let looked = r.lookedUp, let partial = r.partial, r.line == nil else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected Ask progress.", mailboxSaid: nil, looksLike: nil)
        }
        return .working(lookedUp: looked, partial: partial, stage: r.stage, running: r.running ?? [])
    }

    /// Has the chosen model read the guidance in the background, so the first question is quicker. True when a
    /// warm-up started (none does while a question or another warm-up runs).
    func askWarm(today: Day, modelsFolder: URL?) async throws -> Bool {
        var fields: [String: Encodable & Sendable] = ["today": today]
        if let modelsFolder { fields["models_folder"] = modelsFolder.path }
        return try await call(Command(.askWarm, fields), member: "warming")
    }

    /// Adds the app's line to Ask's log: numbers, flags and short words only (the core refuses anything else).
    func askLogNote(_ note: [String: AskLogValue], modelsFolder: URL) async throws {
        try await send(Command(.askLogNote, ["note": note, "models_folder": modelsFolder.path]))
    }

    /// Starts Ask's speed check for the model files given.
    func askSpeedCheck(files: [String], today: Day, modelsFolder: URL) async throws {
        try await send(Command(.askSpeedCheck, ["files": files, "today": today, "models_folder": modelsFolder.path]))
    }

    /// The speed check: whether it's running, and how many of its questions are done of how many.
    func askSpeedCheckState() async throws -> (running: Bool, done: Int, total: Int) {
        struct Reply: Decodable { let running: Bool; let done: Int; let total: Int }
        let r: Reply = try await call(Command(.askSpeedCheckState))
        return (r.running, r.done, r.total)
    }

    /// Stops every model call running, leaving its question waiting (the app went to the background); how many.
    func askPause() async throws -> Int { try await call(Command(.askPause), member: "paused") }

    /// Lets the model on this iPhone go (low memory, or the app in the background).
    func askReleaseModel() async throws { try await send(Command(.askReleaseModel)) }

    /// Stops a warm-up.
    func askWarmStop() async throws { try await send(Command(.askWarmStop)) }

    /// Stops the question waiting in `chat`; the answer so far is kept as stopped.
    func askStop(_ question: AskTurn) async throws -> ChatLine? {
        try await call(Command(.askStop, ["chat": question.chat, "turn": question.turn]), member: "line")
    }

    func askChats() async throws -> [ChatSummary] { try await call(Command(.askChats), member: "chats") }
    func askChat(_ chat: RowID) async throws -> ChatState { try await call(Command(.askChat, ["chat": chat])) }
    func askDeleteChat(_ chat: RowID) async throws { try await send(Command(.askDeleteChat, ["chat": chat])) }

    func askModel() async throws -> AskModelChoice? {
        try await call(Command(.askModel), as: AskModelSelection.self).model
    }

    /// V1's unconditional form for an initial setup in the local test harness.
    @discardableResult
    func setAskModel(_ choice: AskModelChoice?) async throws -> AskModelChoice? {
        try await setAskModel(choice, condition: nil)
    }

    @discardableResult
    func setAskModel(_ choice: AskModelChoice?, replacing previous: AskModelChoice?) async throws -> AskModelChoice? {
        try await setAskModel(choice, condition: .some(previous))
    }

    private func setAskModel(_ choice: AskModelChoice?, condition: AskModelChoice??) async throws -> AskModelChoice? {
        var fields: [String: Encodable & Sendable] = [:]
        if let choice { fields["model"] = choice } else { fields["model"] = AskNull() }
        if let previous = condition {
            if let previous { fields["if_model"] = previous } else { fields["if_model"] = AskNull() }
        }
        let kept: AskModelSelection = try await call(Command(.setAskModel, fields))
        return try kept.checked(choice)
    }

    /// Starts asking a model for a word, to see that it answers; returns the test's id. Nothing waits on the model.
    func startAskModelTest(_ choice: AskModelChoice, modelsFolder: URL?) async throws -> String {
        var fields: [String: Encodable & Sendable] = ["model": choice]
        if let modelsFolder { fields["models_folder"] = modelsFolder.path }
        return try await call(Command(.testAskModel, fields), member: "test")
    }

    /// A test's result: nil while it runs, else the seconds it took; or its refusal.
    func askModelTestResult(_ test: String) async throws -> Double? {
        let r: AskModelTestResult = try await call(Command(.testAskModelResult, ["test": test]))
        return r.seconds
    }

    /// Reads this device's Ask changes policy (`confirm_all` or `auto_add`).
    func askChangesPolicy() async throws -> AskChangesPolicy {
        try await call(Command(.askChangesPolicy), member: "policy")
    }

    /// Updates this device's Ask changes policy mode.
    @discardableResult
    func setAskChangesPolicy(_ mode: AskChangesMode) async throws -> AskChangesPolicy {
        let saved: AskChangesPolicy = try await call(Command(.setAskChangesPolicy, ["mode": mode]), member: "policy")
        guard saved.mode == mode else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected Ask mode", mailboxSaid: nil, looksLike: nil)
        }
        return saved
    }

    /// Confirms one pending Draft Action Card (optionally with edited payload fields from the Edit sheet).
    func askConfirmProposal(
        chat: RowID,
        message: String,
        proposal: String,
        today: Day,
        payload: AskCardEdit? = nil
    ) async throws -> AskProposal {
        var fields: [String: Encodable & Sendable] = [
            "chat": chat,
            "message": message,
            "proposal": proposal,
            "today": today,
        ]
        if let payload { fields["payload"] = payload }
        let reply: AskConfirmation = try await call(Command(.askConfirmProposal, saves: true, fields))
        return try reply.checked(proposal)
    }

    /// Dismisses one pending Draft Action Card without changing household data.
    func askDismissProposal(chat: RowID, message: String, proposal: String) async throws -> AskProposal {
        let card: AskProposal = try await call(
            Command(.askDismissProposal, ["chat": chat, "message": message, "proposal": proposal]),
            member: "proposal"
        )
        guard card.id == proposal, card.status == .dismissed else { throw AskCardError.invalidReply }
        return card
    }

    /// Reverses a previously applied Ask proposal via Homefellow's native cross-device undo.
    func askUndoProposal(chat: RowID, message: String, proposal: String) async throws -> AskProposal {
        struct Reply: Decodable {
            let proposal: AskProposal
            let undoes: EntryID
        }
        let reply: Reply = try await call(
            Command(.askUndoProposal, saves: true, ["chat": chat, "message": message, "proposal": proposal])
        )
        guard reply.proposal.id == proposal, reply.proposal.status == .undone, !reply.undoes.isEmpty else {
            throw AskCardError.invalidReply
        }
        return reply.proposal
    }
}

/// JSON's null, as a command's field.
private struct AskNull: Encodable, Sendable {
    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encodeNil()
    }
}

/// A value in a line of Ask's log: a number, a flag or a short word.
enum AskLogValue: Encodable, Sendable {
    case number(Double)
    case flag(Bool)
    case word(String)

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .number(let n): try c.encode(n)
        case .flag(let b): try c.encode(b)
        case .word(let w): try c.encode(w)
        }
    }
}
