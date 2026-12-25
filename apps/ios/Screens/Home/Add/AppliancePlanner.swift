import Foundation
import Observation

/// A sheet only displays the review for these answers and this person.
struct ApplianceInput: Equatable, Sendable {
    let draft: ApplianceDraft
    let today: Day
    let access: Int

    @MainActor
    static func current(_ form: AddDraft, in store: HomeStore) -> Self? {
        guard form.isAppliance, form.appliance.thingName != nil else { return nil }
        return Self(draft: form.appliance, today: store.today, access: store.accessGeneration)
    }

    var choices: ApplianceChoices { ApplianceSaving.choices(draft, today: today) }

    func read(_ core: Core) async throws -> AppliancePlan {
        guard let (item, extra) = ApplianceSaving.fields(draft, today: today) else { throw CancellationError() }
        return try await core.planAppliance(item, with: extra, choices: choices)
    }
}

struct ReviewedAppliance: Sendable {
    let input: ApplianceInput
    let plan: AppliancePlan

    var lines: [ApplianceReminders.Reminder] {
        ApplianceReminders.all(input.draft, tasks: plan.tasks)
    }

    func addition(_ draft: ApplianceDraft, today: Day, id: RowID) -> (NewEntity, AddedWith)? {
        guard input.draft == draft, input.today == today,
              let (item, made) = ApplianceSaving.fields(draft, today: today) else { return nil }
        var extra = made
        extra.id = id
        extra.todos = lines.map(\.todo)
        extra.appliance = ApplianceReview(choices: input.choices, revision: plan.revision)
        return (item, extra)
    }
}

/// Both sheets keep the draft editable during a read. Changing any answer
/// immediately retires the old review, including on an early "Save now".
@MainActor
@Observable
final class AppliancePlanner {
    private var review: ReviewedAppliance?
    private var failed: ApplianceInput?
    private var attempt = 0

    func current(_ form: AddDraft, in store: HomeStore) -> ReviewedAppliance? {
        guard let review, review.input == ApplianceInput.current(form, in: store) else { return nil }
        return review
    }

    func ready(_ form: AddDraft, in store: HomeStore) -> Bool {
        !form.isAppliance || current(form, in: store) != nil
    }

    func needsRetry(_ form: AddDraft, in store: HomeStore) -> Bool {
        failed != nil && failed == ApplianceInput.current(form, in: store)
    }

    func load(_ input: ApplianceInput?, in store: HomeStore) async {
        attempt &+= 1
        let number = attempt
        failed = nil
        review = nil
        guard let input else { return }
        do {
            let plan = try await store.read { try await input.read($0) }
            guard !Task.isCancelled, attempt == number, store.accessGeneration == input.access else { return }
            review = ReviewedAppliance(input: input, plan: plan)
        } catch {
            guard !Task.isCancelled, attempt == number else { return }
            failed = input
        }
    }
}
