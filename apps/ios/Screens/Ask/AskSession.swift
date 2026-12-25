import Foundation
import Observation

// The chat on screen: its lines, the question being answered, what it has looked at, the words as they come, and
// what went wrong. It drives the core one step at a time (`askStep`), a few times a second while an answer forms;
// each step returns at once, so nothing waits on the model. If the app was closed mid-answer, the question is
// still waiting with nothing running: the chat says so and offers Carry on.
// With "Ask through Home hub" on (Core/HubAsk.swift), a new chat on the Ask tab is the home hub's: its questions are
// left with the hub and its answers picked up when they're ready, even after the app was put away. A chat of this
// phone's opened from the drawer carries on here, as it began.

@MainActor
@Observable
final class AskSession {
    /// The chat showing; nil for a new one, not yet asked anything.
    private(set) var chat: RowID?
    private var pendingTurn: AskTurn?

    /// Keep unfinished questions with the conversation, never in restoration storage or a synced chat.
    @MainActor @Observable final class Draft {
        var text = ""
        var submitting = false
    }
    private struct DraftKey: Hashable {
        let household: String?
        let person: RowID?
        let hub: Bool
        let chat: RowID?
    }
    @ObservationIgnored private var drafts: [DraftKey: Draft] = [:]

    func draft(_ store: HomeStore) -> Draft {
        let key = DraftKey(household: store.status?.household, person: store.me, hub: showsHub(store), chat: chat)
        if let existing = drafts[key] { return existing }
        let entry = Draft()
        drafts[key] = entry
        return entry
    }

    func forgetDraft(_ id: RowID) {
        drafts = drafts.filter { $0.key.chat != id }
    }

    /// Snapshot the field and its destination before yielding to the core. An unrelated chat cannot
    /// receive the question or have its input cleared if the user switches while sending.
    func submit(_ store: HomeStore, about name: String?) {
        let entry = draft(store)
        let text = entry.text
        guard !entry.submitting, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        entry.submitting = true
        Task {
            defer { entry.submitting = false }
            guard entry === draft(store) else { return }
            let accepted = await send(AskAbout.question(text, about: name), store)
            if accepted && entry.text == text { entry.text = "" }
        }
    }
    private(set) var lines: [ChatLine] = []
    /// A question is being answered now.
    private(set) var working = false
    /// What the question being answered has looked at so far.
    private(set) var lookedUp: [LookedUp] = []
    /// The words written so far.
    private(set) var partial = ""
    /// What the model on this iPhone is doing, as it reports: loading, reading the home's details, thinking, writing.
    /// Nil at a computer, which reports nothing until words come.
    private(set) var stage: AskStage?
    /// The lookups under way, reported as they start: their chips breathe until they end.
    private(set) var running: [LookedUp] = []
    @ObservationIgnored private var runningSince: Date?
    /// The least time a running chip is shown before it settles: a lookup takes milliseconds.
    nonisolated static let leastBreath: TimeInterval = 0.7
    /// When the question being answered was sent.
    private(set) var workingSince: Date?
    /// The question being answered is the first since the app opened: the model may still be starting.
    private(set) var firstSinceLaunch = false
    /// How many answers have come since the app opened.
    @MainActor private static var answeredSinceLaunch = 0
    /// A question was asked before any model was ready: it's kept, and answered the moment one is.
    private(set) var waitingForModel = false
    /// What went wrong with the latest question, if anything.
    private(set) var failure: AskFailure?
    private(set) var confirmationHint: String?
    /// A question was left waiting when the app closed.
    private(set) var closedMidAnswer = false
    /// The question waiting was paused when the app went to the background (iOS lets no app use the graphics
    /// processor there): the chat says so and offers Carry on.
    private(set) var pausedInBackground = false
    /// The model Ask uses; nil until one is chosen.
    private(set) var model: AskModelChoice?
    /// The choice has been read.
    private(set) var loaded = false
    /// The home hub's chat, for the Ask tab; nil for Ask from a page, which always answers here.
    let hubChat: HubAskChat?

    init(hubChat: HubAskChat? = nil) {
        self.hubChat = hubChat
    }

    /// The chat on screen is the home hub's: Ask goes through the hub on this phone, and no chat of this phone's is
    /// open. Never in a household without a hub, or before this phone knows its address.
    func showsHub(_ store: HomeStore) -> Bool {
        guard let hubChat, chat == nil else { return false }
        return hubChat.isOn(store)
    }

    @ObservationIgnored private var pump: Task<Void, Never>?
    /// When the answer's first words came, for Ask's log.
    @ObservationIgnored private var firstWordsAt: Date?
    /// Ask isn't the tab on screen: the answer is still stepped along (the core moves a question on only when asked
    /// to: its lookups and its next call wait for a step), but less often, and nothing on screen is changed until it
    /// ends.
    @ObservationIgnored private(set) var hidden = false
    /// How often a step is asked for while an answer forms, on screen and not.
    private static let interval: Duration = .milliseconds(150)
    /// How often while hidden: a second (shorter in tests).
    @ObservationIgnored var hiddenInterval: Duration = .seconds(1)

    /// Reads the model chosen and opens the latest chat, if there is one.
    func load(_ store: HomeStore) async {
        do { model = try await store.read { try await $0.askModel() } }
        catch { failure = AskFailure(error) }
        loaded = true
        // Through the home hub, the Ask tab opens on the hub's chat, and asks after a question still waiting there.
        if showsHub(store) {
            hubChat?.resume(store)
        } else if chat == nil, let latest = try? await store.read({ try await $0.askChats() }).first {
            await open(latest.id, store)
        }
    }

    /// Forget or replace only the exact on-device model that failed.
    func forgetModel(_ store: HomeStore, downloader: ModelDownloader, retry: Bool) async {
        guard let old = model, old.onDeviceFile == downloader.model.file else { return }
        do {
            _ = try await AskModelActions.update(nil, replacing: old, store: store)
        } catch { return }
        guard old == model, old.onDeviceFile == downloader.model.file else { return }
        model = nil
        failure = nil
        if retry {
            downloader.remove()
            downloader.start()
        }
    }

    /// The model was chosen elsewhere (Settings): read it again.
    func reloadModel(_ store: HomeStore) async {
        do { model = try await store.read { try await $0.askModel() } }
        catch { failure = AskFailure(error); return }
        // The kept question, answered now.
        if model != nil, waitingForModel {
            waitingForModel = false
            run(store)
        }
    }

    /// Whether a question asked now is answered now, or kept until a model is ready.
    nonisolated static func answersNow(model: AskModelChoice?) -> Bool { model != nil }

    /// Shows a chat. A question left waiting with nothing running was cut off when the app closed.
    func open(_ id: RowID, _ store: HomeStore) async {
        pump?.cancel()
        guard let state = try? await store.read({ try await $0.askChat(id) }) else { return }
        if id != chat { pausedInBackground = false }
        chat = id
        pendingTurn = state.pending(in: id)
        lines = state.lines
        failure = nil
        partial = ""
        stage = nil
        running = []
        lookedUp = []
        working = state.working
        // A question left waiting with no model yet is kept, not cut off.
        waitingForModel = state.waiting && !state.working && !Self.answersNow(model: model)
        closedMidAnswer = state.waiting && !state.working && !waitingForModel
        if state.working { run(store, resuming: chat == id && workingSince != nil) }
    }

    /// A new, empty chat. Through the home hub, the hub's chat starts again too (`forgettingHub`), letting go of a
    /// question waiting there; only a chat of this phone's that went (deleted while open) leaves it as it was.
    func newChat(forgettingHub: Bool = true) {
        if forgettingHub, let hubChat, hubChat.enabled { hubChat.clear() }
        pump?.cancel()
        chat = nil
        pendingTurn = nil
        lines = []
        working = false
        partial = ""
        stage = nil
        running = []
        lookedUp = []
        failure = nil
        closedMidAnswer = false
        pausedInBackground = false
        waitingForModel = false
    }

    /// Asks a question; with no model ready yet, it's kept and answered when one is.
    @discardableResult
    func send(_ question: String, _ store: HomeStore) async -> Bool {
        let q = question.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !q.isEmpty else { return false }
        if showsHub(store), let hubChat {
            guard !hubChat.leaving else { return false }
            await hubChat.ask(q, store)
            return hubChat.unsent == nil
        }
        let destination = chat
        let access = store.accessGeneration
        do {
            let question = try await store.read { try await $0.ask(q, in: destination) }
            guard chat == destination, store.accessGeneration == access, !Task.isCancelled else { return true }
            pendingTurn = question
            let id = question.chat
            failure = nil
            if id != chat { chat = id }
            let state = try? await store.read { try await $0.askChat(id) }
            guard chat == id, pendingTurn == question, store.accessGeneration == access else { return true }
            if let state { lines = state.lines }
            closedMidAnswer = false
            if Self.answersNow(model: model) {
                run(store)
            } else {
                waitingForModel = true
            }
            return true
        } catch {
            if chat == destination { failure = AskFailure(error) }
            return false
        }
    }

    /// From the question to its first words: when they came while it formed, or now, with the whole answer.
    private func secondsToFirstWords(answer: String) -> TimeInterval? {
        guard let since = workingSince else { return nil }
        if let at = firstWordsAt { return at.timeIntervalSince(since) }
        return answer.isEmpty ? nil : Date.now.timeIntervalSince(since)
    }

    /// Ask isn't on screen: the answer goes on being stepped along, quietly (`hidden`). A question left with the home
    /// hub stays there, asked after again on coming back.
    func pause() {
        hidden = true
        hubChat?.pause()
    }

    /// Ask is back on screen: what the answer has reached shows again, and a question waiting on the home hub is
    /// asked after.
    func resume(_ store: HomeStore) {
        hidden = false
        if working, pump == nil { run(store, resuming: true) }
        if showsHub(store) { hubChat?.resume(store) }
    }

    /// The app came to the front with Ask on screen: a question waiting on the home hub is asked after again.
    func cameToFront(_ store: HomeStore) {
        if showsHub(store) { hubChat?.resume(store) }
    }

    /// The app went to the background: every model call stops, its question left waiting, and the model on this
    /// iPhone is let go (iOS refuses it the graphics processor there, and may close an app holding that much memory).
    /// On return the chat says it was paused, with Carry on.
    func wentToBackground(_ store: HomeStore) async {
        // A question left with the home hub is answered there while this phone is put away; it's asked after again
        // on coming back.
        hubChat?.pause()
        let paused = (try? await store.read { try await $0.askPause() }) ?? 0
        _ = try? await store.read { try await $0.askReleaseModel() }
        guard working || paused > 0 else { return }
        pump?.cancel()
        pump = nil
        if working {
            AskLog.questionEnded(seconds: workingSince.map { Date.now.timeIntervalSince($0) }, ending: "paused_in_background", store: store)
        }
        working = false
        partial = ""
        stage = nil
        running = []
        lookedUp = []
        pausedInBackground = true
    }

    /// Carries on with a question left waiting, or tries a failed one again.
    func carryOn(_ store: HomeStore) {
        closedMidAnswer = false
        pausedInBackground = false
        run(store)
    }

    /// Stops the answer; what it had written is kept. Through the home hub, the chat stops waiting on its question.
    func stop(_ store: HomeStore) async {
        if showsHub(store) {
            hubChat?.stop()
            return
        }
        pump?.cancel()
        guard let chat, let turn = pendingTurn, turn.chat == chat else { return }
        let previous = lines.last?.id
        let access = store.accessGeneration
        let stopped = try? await store.read { try await $0.askStop(turn) }
        let state = try? await store.read { try await $0.askChat(chat) }
        guard store.accessGeneration == access, pendingTurn == turn else { return }
        if self.chat == chat {
            pendingTurn = state?.pending(in: chat)
            working = false
            pausedInBackground = false
            closedMidAnswer = false
            waitingForModel = false
            partial = ""
            stage = nil
            running = []
            lookedUp = []
            if let state { lines = state.lines }
        }
        // A final step may have finished just before Stop reached the core.
        if let line = stopped ?? state?.lines.last, line.id != previous {
            await refreshAfterAutoAdd(line, store: store)
        }
    }

    private func refreshAfterAutoAdd(_ line: ChatLine, store: HomeStore) async {
        if (line.proposals ?? []).contains(where: { if case .applied(_, true) = $0.status { return true } else { return false } }) {
            await store.noteChanged()
        }
    }

    /// Steps the waiting question along until it ends or fails.
    /// `resuming`: collecting a question already under way again, not a new one.
    private func run(_ store: HomeStore, resuming: Bool = false) {
        guard let chat, let turn = pendingTurn, turn.chat == chat else { return }
        pump?.cancel()
        working = true
        if !resuming || workingSince == nil {
            workingSince = .now
            firstWordsAt = nil
            AskLog.questionStarted(first: Self.answeredSinceLaunch == 0, onDevice: model?.isOnDevice == true, store: store)
        }
        firstSinceLaunch = Self.answeredSinceLaunch == 0
        failure = nil
        pausedInBackground = false
        partial = ""
        stage = nil
        running = []
        lookedUp = []
        let today = store.today
        let access = store.accessGeneration
        pump = Task { [weak self] in
            while !Task.isCancelled, store.accessGeneration == access {
                let step: AskProgress
                do {
                    step = try await store.read { try await $0.askStep(turn, today: today, modelsFolder: ModelDownloader.folder) }
                } catch {
                    guard let self, !Task.isCancelled, self.pendingTurn == turn, store.accessGeneration == access else { return }
                    AskLog.questionEnded(seconds: self.workingSince.map { Date.now.timeIntervalSince($0) }, ending: "failed", store: store)
                    self.working = false
                    self.stage = nil
                    self.failure = AskFailure(error)
                    return
                }
                guard let self, !Task.isCancelled, self.chat == chat, self.pendingTurn == turn, store.accessGeneration == access else { return }
                switch step {
                case .working(let looked, let words, let stage, let running):
                    if self.firstWordsAt == nil, !words.isEmpty { self.firstWordsAt = .now }
                    guard !self.hidden else { break }
                    if !running.isEmpty {
                        // Lookups under way: their chips breathe.
                        if self.running != running { self.running = running; self.runningSince = .now }
                    } else if !self.running.isEmpty, looked.count > self.lookedUp.count {
                        // They ended. A lookup takes milliseconds; its chip breathes long enough to be seen first.
                        if let since = self.runningSince {
                            let left = Self.leastBreath - Date.now.timeIntervalSince(since)
                            if left > 0 { try? await Task.sleep(for: .seconds(left)) }
                            guard !Task.isCancelled, self.pendingTurn == turn, store.accessGeneration == access else { return }
                        }
                        self.running = []
                        self.runningSince = nil
                    }
                    if self.lookedUp != looked { self.lookedUp = looked }
                    if self.partial != words { self.partial = words }
                    if self.stage != stage { self.stage = stage }
                case .done(let line):
                    AskLog.questionEnded(seconds: self.workingSince.map { Date.now.timeIntervalSince($0) }, ending: line.ending?.rawValue ?? "answered",
                                         firstWords: self.secondsToFirstWords(answer: line.text), store: store)
                    Self.answeredSinceLaunch += 1
                    self.lines.append(line)
                    self.pendingTurn = nil
                    self.working = false
                    self.partial = ""
                    self.stage = nil
                    self.running = []
                    self.lookedUp = []
                    await self.refreshAfterAutoAdd(line, store: store)
                    return
                }
                try? await Task.sleep(for: self.hidden ? self.hiddenInterval : Self.interval)
            }
        }
    }

    /// Replaces one proposal in-place on `lines` after confirm, dismiss, or undo.
    private func replaceProposal(_ updated: AskProposal, in messageId: String) {
        guard let lineIdx = lines.firstIndex(where: { $0.id == messageId }) else { return }
        var line = lines[lineIdx]
        var list = line.proposals ?? []
        if let pIdx = list.firstIndex(where: { $0.id == updated.id }) {
            list[pIdx] = updated
            line.proposals = list
            lines[lineIdx] = line
        }
    }

    /// Confirms a pending Draft Action Card (with optional edits), refreshing and syncing the household.
    @discardableResult
    func confirmProposal(
        messageId: String,
        proposalId: String,
        editedPayload: AskCardEdit? = nil,
        store: HomeStore
    ) async -> AskProposal? {
        confirmationHint = nil
        guard let chat else { return nil }
        let today = store.today
        do {
            let updated = try await store.change {
                try await $0.askConfirmProposal(
                    chat: chat,
                    message: messageId,
                    proposal: proposalId,
                    today: today,
                    payload: editedPayload
                )
            }
            if self.chat == chat { replaceProposal(updated, in: messageId) }
            return updated
        } catch {
            if (error as? CoreRefusal)?.code == .recordChanged {
                confirmationHint = "This suggestion is out of date. Ask again to review a fresh one."
            }
            return nil
        }
    }

    /// Finish only the cards the person saw. A refusal leaves the rest available for review.
    func confirmAllProposals(messageId: String, store: HomeStore) async -> Bool {
        confirmationHint = nil
        guard let chat, let line = lines.first(where: { $0.id == messageId }) else { return false }
        let access = store.accessGeneration
        let pending = (line.proposals ?? []).filter { $0.status.isPending }
        for proposal in pending {
            guard access == store.accessGeneration, chat == self.chat, !Task.isCancelled else { return false }
            guard await confirmProposal(messageId: messageId, proposalId: proposal.id, store: store) != nil else {
                return false
            }
        }
        return !pending.isEmpty
    }

    /// Dismissing only changes this device's conversation.
    func dismissProposal(messageId: String, proposalId: String, store: HomeStore) async -> Bool {
        guard let chat, let updated = try? await store.read({
            try await $0.askDismissProposal(chat: chat, message: messageId, proposal: proposalId)
        }) else { return false }
        if self.chat == chat { replaceProposal(updated, in: messageId) }
        return true
    }

    func undoProposal(messageId: String, proposalId: String, store: HomeStore) async -> Bool {
        guard let chat, let updated = try? await store.change({
            try await $0.askUndoProposal(chat: chat, message: messageId, proposal: proposalId)
        }) else { return false }
        if self.chat == chat { replaceProposal(updated, in: messageId) }
        return true
    }
}
