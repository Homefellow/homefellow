import Foundation

extension GuidedQuestion {
    /// Original V1 cards named selectable subjects only.
    var targets: [WhomChoice] { subjects ?? choices }

    /// If the selection went away, even one remaining name needs a tap.
    func visibleChoices(chosen: Set<RowID>) -> [WhomChoice] {
        targets.contains { chosen.contains($0.id) } ? choices : targets
    }

    func check() throws {
        // V1 cards can lack the entire review. Reject partial reviews so a
        // malformed new reply cannot silently become an unguarded submission.
        if revision == nil, subjects == nil, job == nil, noAction == nil { return }
        guard !id.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
              !ask.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
              let revision, revision.utf8.count == 64,
              revision.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }),
              let subjects, let noAction, Set(subjects.map(\.id)).count == subjects.count,
              subjects.allSatisfy({ !$0.id.isEmpty && !$0.name.isEmpty }),
              (choices.isEmpty && subjects.count <= 1) || subjects == choices,
              (answer == "provider" && job?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty == false && noAction != .completeList) ||
              (answer == "none_or_names" && job == nil && subjects.isEmpty && noAction != .dismiss) else {
            throw CoreRefusal(code: .unreadable, message: "Incomplete question", mailboxSaid: nil, looksLike: nil)
        }
    }
}

/// One card owns a pending answer while its result remains uncertain.
@MainActor
final class QuestionDelivery {
    private struct Submission: Equatable {
        let question: GuidedQuestion
        let answer: GuidedAnswer
        let place: String?
        let access: Int
    }

    private var pending: (submission: Submission, request: CoreRequest<Done>)?

    func save(_ answer: GuidedAnswer, for question: GuidedQuestion, place: String? = nil, in store: HomeStore) async throws -> Done {
        let submission = Submission(question: question, answer: answer, place: place, access: store.accessGeneration)
        let request: CoreRequest<Done>
        if let pending, pending.submission == submission {
            request = pending.request
        } else {
            request = .answerQuestion(question: question.id, answer: answer, place: place, revision: question.revision)
            pending = (submission, request)
        }
        do {
            let result = try await store.change { try await $0.deliverAnswer(request, answer: answer) }
            pending = nil
            return result
        } catch let error as CoreRefusal where error.code != .unreadable {
            pending = nil
            throw error
        } catch is CancellationError {
            pending = nil
            throw CancellationError()
        }
    }
}

extension Core {
    func deliverAnswer(_ request: CoreRequest<Done>, answer: GuidedAnswer) async throws -> Done {
        let receipt = try await perform(request)
        let matches: Bool
        switch answer {
        case .completeList: matches = receipt.id == "household"
        case .provider(let existing, _, _): matches = receipt.id != "household" && (existing == nil || existing == receipt.id)
        case .none, .skip: matches = receipt.id != "household"
        case .names: matches = true
        }
        guard matches else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected answer", mailboxSaid: nil, looksLike: nil)
        }
        return receipt
    }
}
