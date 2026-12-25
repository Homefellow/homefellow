// Both Apple targets keep the same setup and joining steps across launches.
// Each view still chooses how to present the question and when it can go back.
enum SetupStage: Hashable, Sendable {
    case start, meet, week, join, recover
}

enum JoinStep: String, Hashable, Sendable {
    case invite, joining, name
    case which = "join:which"
    case picture = "join:picture"
    case hi = "join:hi"
    case calendars = "join:calendars"

    /// Choosing a person persists their next question at save time. Only
    /// these two questions move the checkpoint simply by appearing.
    var onEntry: String? {
        switch self {
        case .which, .calendars: rawValue
        default: nil
        }
    }
}

extension SetupDraft {
    var hasProgress: Bool { beat != .household || !household.isEmpty }

    /// Preserve page order even if a previous launch admitted only some people.
    var appliedOrder: [RowID] { cast.compactMap { applied[$0.id] } }
}

@MainActor
protocol SetupProgress: AnyObject {
    var stage: SetupStage { get set }
    var joinResume: JoinStep? { get set }
}

extension SetupProgress {
    nonisolated static func stage(for step: String?, personNeeded: Bool) -> SetupStage {
        if personNeeded { return .join }
        return step?.hasPrefix("week:") == true ? .week : .join
    }

    /// An earlier release may not have recorded a step after admission.
    nonisolated static func joinStep(_ step: String?) -> JoinStep {
        guard let step, let saved = JoinStep(rawValue: step) else { return .calendars }
        switch saved {
        case .which, .hi, .picture, .calendars: return saved
        case .invite, .joining, .name: return .calendars
        }
    }

    func restore(_ step: String?, personNeeded: Bool = false) {
        stage = Self.stage(for: step, personNeeded: personNeeded)
        joinResume = stage == .join ? (personNeeded ? .which : Self.joinStep(step)) : nil
    }

    /// A refused start, join or recovery without a household has no step to resume.
    static func leaveNothingBehind(_ store: HomeStore) async {
        let state = (try? await store.read { try await $0.status() })?.state
        // A lost reply can follow a committed admission. Keep the step until a read confirms it is safe to clear.
        if state == .notSetUp { store.finishSetup() }
    }
}
