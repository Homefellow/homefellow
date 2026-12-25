import Foundation

/// One household change, including any links, details and reminders made in
/// the same entry. A picked photo still has its own delivery and retry.
enum HouseholdAddition: Equatable, Sendable {
    case add(NewEntity, AddedWith)
    case uses(provider: RowID, entities: [RowID?], job: String)

    static func form(_ new: NewEntity, id: RowID, fields: [DetailField], values: [String: HomeDetailValue]) -> Self {
        var extra = AddedWith(id: id)
        for field in fields {
            guard let value = values[field.id], value != .clear else { continue }
            extra.details[field.id] = HomeDetails.coreValue(value)
        }
        return .add(new, extra)
    }

    func send(to core: Core, token: String) async throws -> Done {
        switch self {
        case .add(let entity, let extra):
            return try await core.addEntity(entity, with: extra, token: token)
        case .uses(let provider, let entities, let job):
            return try await core.addUses(provider: provider, entities: entities, job: job, token: token)
        }
    }
}

/// A retry of this exact addition can recover its receipt. A correction,
/// different link target or change of person starts a separate request.
@MainActor
final class AdditionDelivery {
    private var previous: (action: HouseholdAddition, access: Int)?
    private(set) var token = fresh()

    private static func fresh() -> String {
        UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
    }

    func save(_ action: HouseholdAddition, in store: HomeStore) async throws -> Done {
        let access = store.accessGeneration
        if let previous, previous.access != access || previous.action != action {
            token = Self.fresh()
        }
        previous = (action, access)
        return try await store.change { [token] in try await action.send(to: $0, token: token) }
    }
}

/// Shared decisions for the step-by-step appliance, helper and vehicle forms.
/// Each client presents the receipt in its own navigation and reminder flow.
struct AdditionReview {
    let action: HouseholdAddition
    let note: String
    let name: String
    let job: String?
    let datedTodos: Bool

    init?(_ draft: AddDraft, today: Day, lists: HomeLists, id: RowID, linkInParent: Bool,
          appliance: ReviewedAppliance? = nil) {
        guard draft.canSave else { return nil }
        if draft.isVehicle {
            guard let new = VehicleSaving.add(draft.vehicle) else { return nil }
            action = .add(new, AddedWith())
            name = new.name
            note = "Added \(HomeWords.inSentence(new.name, type: .vehicle, kind: draft.vehicle.kind))"
            job = nil
            datedTodos = VehicleSaving.expiry(draft.vehicle) != nil
        } else if draft.isAppliance {
            guard let (new, extra) = appliance?.addition(draft.appliance, today: today, id: id) else { return nil }
            action = .add(new, extra)
            name = new.name
            note = "Added \(HomeWords.inSentence(new.name))"
            job = nil
            datedTodos = !extra.todos.isEmpty
        } else {
            guard let call = HelperSaving.call(draft.helper, lists: lists) else { return nil }
            switch call {
            case .add(let new, var extra):
                extra.id = id
                if linkInParent { extra.looksAfter = [] }
                action = .add(new, extra)
                name = new.name
                note = draft.addedNote
                job = draft.helper.does
            case .uses(_, _, let does):
                action = call
                name = draft.helper.trimmedName
                note = "Linked \(draft.helper.trimmedName)"
                job = does
            }
            datedTodos = false
        }
    }
}
