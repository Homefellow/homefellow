import Foundation
import Observation

// "Ask through Home hub" (docs/app.md, section 19): with the switch on in Ask's settings, and only in a household
// with a home hub whose address this device knows, a question is left with the hub (`hub_ask_start`) instead of
// answered here, so it finishes while this iPhone, iPad or Mac is put down. The question waiting is kept in this
// device's settings (`hub.ask.pending`: its job, question, hub and when it was asked) the moment the hub takes it;
// coming back to Ask, from another tab, the background or a closed app, picks it up again and asks after it
// (`hub_ask_poll`) about once a second, then every two, until it's answered, fails or is let go, and never longer than
// `longest`. The answered turns are kept with it (`hub.ask.chat`, the newest `keptTurns`) and sent as the next
// question's earlier turns. A new chat forgets both. Phones are enough: with no hub, or no address for it here,
// nothing of this shows anywhere. Shared by the iPhone, iPad and Mac.

/// Where "Ask through Home hub" keeps its switch, its question waiting and its chat: this device's settings only.
enum HubAskKept {
    /// The switch, off until someone here turns it on.
    static let enabledKey = "hub.ask.enabled"
    /// The question left with the hub and not yet answered.
    static let pendingKey = "hub.ask.pending"
    /// The answered turns.
    static let chatKey = "hub.ask.chat"
    /// The most turns kept.
    static let keptTurns = 20

    private static let encoder: JSONEncoder = {
        let e = JSONEncoder()
        e.dateEncodingStrategy = .iso8601
        return e
    }()
    private static let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.dateDecodingStrategy = .iso8601
        return d
    }()

    static func enabled(in defaults: UserDefaults) -> Bool { defaults.bool(forKey: enabledKey) }
    static func setEnabled(_ on: Bool, in defaults: UserDefaults) { defaults.set(on, forKey: enabledKey) }

    static func pending(in defaults: UserDefaults) -> HubAskPending? {
        defaults.data(forKey: pendingKey).flatMap { try? decoder.decode(HubAskPending.self, from: $0) }
    }

    static func keep(_ pending: HubAskPending?, in defaults: UserDefaults) {
        if let pending, let data = try? encoder.encode(pending) {
            defaults.set(data, forKey: pendingKey)
        } else {
            defaults.removeObject(forKey: pendingKey)
        }
    }

    static func chat(in defaults: UserDefaults) -> [HubAskExchange] {
        defaults.data(forKey: chatKey).flatMap { try? decoder.decode([HubAskExchange].self, from: $0) } ?? []
    }

    static func keep(_ chat: [HubAskExchange], in defaults: UserDefaults) {
        let kept = Array(chat.suffix(keptTurns))
        if !kept.isEmpty, let data = try? encoder.encode(kept) {
            defaults.set(data, forKey: chatKey)
        } else {
            defaults.removeObject(forKey: chatKey)
        }
    }
}

/// The home hub's chat on this device: its answered turns, the question waiting, and what went wrong.
@MainActor
@Observable
final class HubAskChat {
    /// The app's one chat with the hub, so a tab switch or a closed window never loses the question waiting.
    static let shared = HubAskChat()

    /// "Ask through Home hub" is on here (`hub.ask.enabled`).
    private(set) var enabled: Bool
    /// The answered turns, oldest first.
    private(set) var exchanges: [HubAskExchange]
    /// The question left with the hub and not yet answered.
    private(set) var pending: HubAskPending?
    /// A question the hub didn't take, or couldn't answer: shown under the chat with Try again.
    private(set) var unsent: String?
    /// What went wrong with the latest question.
    private(set) var trouble: HubAskTrouble?
    /// A question is being left with the hub now.
    private(set) var leaving = false

    private let defaults: UserDefaults
    @ObservationIgnored private var poller: Task<Void, Never>?
    /// The polls asked so far for the question waiting, for the gap before the next.
    @ObservationIgnored private var polls = 0
    /// This iPhone, iPad or Mac, as its words say it.
    private var device: String { PlatformDevice.modelName }

    /// The gaps between asking after a question: a second for the first `quickPolls`, then two.
    nonisolated static let quickPolls = 10
    nonisolated static let quickGap: Duration = .seconds(1)
    nonisolated static let slowGap: Duration = .seconds(2)
    /// The longest a question is waited on: well past the hub's own limit, which fails it first.
    nonisolated static let longest: TimeInterval = 15 * 60

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        enabled = HubAskKept.enabled(in: defaults)
        exchanges = HubAskKept.chat(in: defaults)
        pending = HubAskKept.pending(in: defaults)
    }

    // MARK: What shows

    /// Ask goes through the home hub on this device: the switch is on, the household has a hub and this device knows
    /// its address. Otherwise nothing of it shows anywhere.
    nonisolated static func isOn(enabled: Bool, hub: HubPlace?) -> Bool { enabled && hub?.isReady == true }

    func isOn(_ store: HomeStore) -> Bool { Self.isOn(enabled: enabled, hub: store.hub) }

    /// The switch is offered in Ask's settings: only with a hub this device knows the address of.
    nonisolated static func offered(hub: HubPlace?) -> Bool { hub?.isReady == true }

    /// A question is waiting on the hub, with nothing wrong.
    var working: Bool { (pending != nil && trouble == nil) || leaving }

    /// When the question waiting was asked.
    var since: Date? { pending?.startedAt }

    /// The question on screen without its answer yet: the one waiting, the one being left, or the one not taken.
    var openQuestion: String? { pending?.question ?? unsent }

    /// The chat as lines, the way Ask draws them: each question and its answer, with its trail; then the question
    /// waiting (or not taken), with no answer yet.
    var lines: [ChatLine] {
        var out: [ChatLine] = []
        for e in exchanges {
            out.append(ChatLine(id: "hub-q-\(e.jobId)", speaker: .person, text: e.question, at: e.at, lookedUp: [], ending: nil))
            out.append(ChatLine(id: "hub-a-\(e.jobId)", speaker: .homefellow, text: e.answer, at: e.at,
                                lookedUp: HubAskTrail.lookedUp(e.toolsUsed), ending: .answered))
        }
        if let q = openQuestion {
            out.append(ChatLine(id: "hub-q-\(pending?.jobId ?? "open")", speaker: .person, text: q, at: "", lookedUp: [], ending: nil))
        }
        return out
    }

    /// The earlier turns the next question is sent with.
    var history: [HubAskTurn] { HubAskTurn.history(exchanges.map(\.turn)) }

    // MARK: Changing it

    /// Turns "Ask through Home hub" on or off here. Off, a question waiting is left with the hub, kept for when it's
    /// turned on again.
    func setEnabled(_ on: Bool) {
        enabled = on
        HubAskKept.setEnabled(on, in: defaults)
        if !on { pause() }
    }

    /// Leaves `question` with the hub and waits on its answer. A question already waiting is let go first.
    func ask(_ question: String, _ store: HomeStore) async {
        let q = question.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !q.isEmpty, !leaving else { return }
        guard let hub = store.hub, let url = hub.address else { return }
        stopPolling()
        setPending(nil)
        unsent = q
        trouble = nil
        leaving = true
        defer { leaving = false }
        let hubDevice = hub.device, today = store.today, turns = history
        do {
            let job = try await store.read {
                try await $0.hubAskStart(hubUrl: url, hubDeviceId: hubDevice, question: q, today: today, history: turns)
            }
            // Asked again, or a new chat, while the hub took it: this one is no longer wanted.
            guard unsent == q, pending == nil else { return }
            unsent = nil
            // To the second, as it's kept (ISO 8601), so the one kept and the one here are the same.
            let now = Date(timeIntervalSince1970: Date.now.timeIntervalSince1970.rounded(.down))
            let waiting = HubAskPending(jobId: job.jobId, question: q, hubDeviceId: hubDevice, startedAt: now)
            setPending(waiting)
            if !settle(job, for: waiting) { poll(waiting, url: url, store) }
        } catch {
            guard unsent == q else { return }
            trouble = HubAskWords.trouble(error, started: false, device: device)
        }
    }

    /// Asks after the question waiting, if any: on opening Ask, coming back to it, and coming to the front. A question
    /// left with another hub than the household's now is let go.
    func resume(_ store: HomeStore) {
        guard let waiting = pending, poller == nil, !leaving, isOn(store), let hub = store.hub, let url = hub.address else { return }
        guard waiting.hubDeviceId == hub.device else {
            setPending(nil)
            return
        }
        trouble = nil
        poll(waiting, url: url, store)
    }

    /// Ask isn't on screen, or the app went to the background: stop asking after it. The question stays with the hub,
    /// and kept here.
    func pause() { stopPolling() }

    /// Try again: asks after the question waiting again, or leaves the one not taken with the hub again.
    func retry(_ store: HomeStore) async {
        if pending != nil {
            trouble = nil
            resume(store)
        } else if let q = unsent {
            await ask(q, store)
        }
    }

    /// Stop: this chat stops waiting on the question (the hub may still finish it); it can be asked again.
    func stop() {
        guard let waiting = pending else { return }
        stopPolling()
        setPending(nil)
        unsent = waiting.question
        trouble = HubAskTrouble(words: HubAskWords.stopped, isWait: true)
    }

    /// A new chat: the turns, the question waiting and what went wrong are all forgotten.
    func clear() {
        stopPolling()
        setPending(nil)
        exchanges = []
        HubAskKept.keep(exchanges, in: defaults)
        unsent = nil
        trouble = nil
    }

    // MARK: Asking after it

    /// The gap before the next poll, after `polls` of them: a second at first, then two.
    nonisolated static func gap(afterPolls polls: Int) -> Duration { polls < quickPolls ? quickGap : slowGap }

    private func poll(_ waiting: HubAskPending, url: String, _ store: HomeStore) {
        stopPolling()
        polls = 0
        let hubDevice = waiting.hubDeviceId, jobId = waiting.jobId, device = self.device
        poller = Task { [weak self] in
            while !Task.isCancelled {
                let result: Result<HubAskJob, Error>
                do {
                    result = .success(try await store.read { try await $0.hubAskPoll(hubUrl: url, hubDeviceId: hubDevice, jobId: jobId) })
                } catch {
                    result = .failure(error)
                }
                guard let self, !Task.isCancelled, self.pending == waiting else { return }
                switch result {
                case .success(let job):
                    if self.settle(job, for: waiting) {
                        self.poller = nil
                        return
                    }
                    if Date.now.timeIntervalSince(waiting.startedAt) > HubAskChat.longest {
                        self.giveUp(waiting, HubAskTrouble(words: HubAskWords.tooSlow, isWait: false))
                        return
                    }
                case .failure(let error):
                    let trouble = HubAskWords.trouble(error, started: true, device: device)
                    if HubAskWords.letGoOf(error) {
                        self.giveUp(waiting, trouble)
                    } else {
                        // Not reachable now: the question stays with the hub, and kept here; Try again, or coming
                        // back to Ask, asks after it again.
                        self.trouble = trouble
                        self.poller = nil
                    }
                    return
                }
                self.polls += 1
                try? await Task.sleep(for: HubAskChat.gap(afterPolls: self.polls))
            }
        }
    }

    /// Takes in what the hub said of `waiting`: answered, it joins the chat; failed, it's said, with Try again. True
    /// once it's no longer waiting.
    @discardableResult
    func settle(_ job: HubAskJob, for waiting: HubAskPending) -> Bool {
        guard pending == waiting else { return true }
        switch job.status {
        case .running:
            return false
        case .done:
            guard let answer = job.answer, !answer.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
                giveUp(waiting, HubAskWords.failed(nil))
                return true
            }
            stopPolling()
            exchanges.append(HubAskExchange(jobId: waiting.jobId, question: waiting.question, answer: answer, toolsUsed: job.toolsUsed,
                                            at: job.finishedAt ?? ""))
            exchanges = Array(exchanges.suffix(HubAskKept.keptTurns))
            HubAskKept.keep(exchanges, in: defaults)
            setPending(nil)
            unsent = nil
            trouble = nil
            return true
        case .failed:
            giveUp(waiting, HubAskWords.failed(job.errorCode))
            return true
        }
    }

    /// Stops waiting on `waiting`, saying why; its question stays on screen with Try again.
    private func giveUp(_ waiting: HubAskPending, _ why: HubAskTrouble) {
        stopPolling()
        setPending(nil)
        unsent = waiting.question
        trouble = why
    }

    private func stopPolling() {
        poller?.cancel()
        poller = nil
    }

    private func setPending(_ p: HubAskPending?) {
        pending = p
        HubAskKept.keep(p, in: defaults)
    }
}
