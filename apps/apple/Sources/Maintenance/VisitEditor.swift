import Foundation
import Observation

/// One instance per presented editor or Mac window. A new editor must
/// check this copy's journal before offering to start a different visit.
@MainActor
@Observable
final class VisitEditor {
    enum Result {
        case saved(Done, recovered: Bool)
        case review(ServiceDraft)
    }

    struct Confirmation {
        let message: String
        let entry: EntryID?
    }

    var form = ServiceForm()
    var expanded = false
    private(set) var failure: String?
    private(set) var pending: PendingVisit?
    private(set) var busy = false
    private(set) var loaded = false
    private(set) var unavailable = false
    private var generation: Int?
    private var target: RowID?
    private var record: ServiceRecord?
    private var closed = false

    var title: String {
        switch pending?.outcome {
        case .committed: return "Finish"
        case .refused: return "Review visit"
        case .uncertain: return "Retry visit"
        case nil: return "Save"
        }
    }

    func enabled(_ draft: ServiceDraft?) -> Bool {
        loaded && !busy && !closed && (pending != nil || draft != nil)
    }

    func open(_ entity: RowID, edit: ServiceEdit = ServiceEdit(), expanded: Bool = false, store: HomeStore) async {
        guard !closed, generation == nil, !Task.isCancelled else { return }
        generation = store.accessGeneration
        target = entity
        record = edit.record
        form = edit.form
        self.expanded = expanded || edit.repeatWork != nil
        if record == nil { await checkJournal(entity, store: store) }
        else { loaded = true }
    }

    /// Drop a former person's draft even if this window outlives its router.
    /// A committed visit remains in that person's journal until resolved.
    func retire() {
        closed = true
        generation = nil
        form = ServiceForm()
        record = nil
        target = nil
        pending = nil
        failure = nil
        loaded = false
    }

    func issue(today: Day) -> String? {
        failure ?? (pending == nil ? form.issue(today: today) : nil)
    }

    func canSave(today: Day) -> Bool {
        enabled(form.draft(correcting: record != nil, today: today))
    }

    func editReminders(_ current: [ServiceReminder]) {
        form.selected.formIntersection(current)
    }

    /// Keep only navigation, feedback and platform error wording in the sheet.
    func save(removing: Bool, pet: Bool, store: HomeStore,
              describe: (Error) -> String?) async -> Confirmation? {
        guard !busy, !closed else { return nil }
        failure = nil
        let reviewed = form
        let draft = reviewed.draft(correcting: record != nil, today: store.today)
        do {
            switch try await submit(draft, removing: removing, store: store) {
            case .none: return nil
            case .review(let visit):
                form = ServiceForm(reviewing: visit)
                expanded = true
                failure = "Check the visit and select any to-dos to complete."
            case .saved(let done, let recovered):
                let message = recovered ? "Visit saved" : reviewed.savedMessage(removing: removing, pet: pet)
                return Confirmation(message: message, entry: done.entry)
            }
        } catch is CancellationError {
            if generation != store.accessGeneration { retire() }
        } catch {
            guard pending == nil, !closed else { return nil }
            if let refusal = error as? CoreRefusal, refusal.code == .outOfRange, !form.selected.isEmpty {
                form.selected.removeAll()
                failure = ServiceForm.reminderFailure
            } else {
                failure = describe(error)
            }
        }
        return nil
    }

    private func verify(_ store: HomeStore) throws {
        try Task.checkCancellation()
        guard let generation else { throw CancellationError() }
        try store.checkAccess(generation)
    }

    private func checkJournal(_ entity: RowID, store: HomeStore) async {
        do {
            try verify(store)
            let item = try await store.read { try await $0.serviceDelivery(entity) }
            try verify(store)
            pending = item
            loaded = true
            unavailable = false
        } catch is CancellationError {
            if generation != store.accessGeneration { retire() }
            else {
                // An opening task can be cancelled as a sheet moves offscreen.
                // Permit its replacement to check the journal again.
                generation = nil
                loaded = false
                pending = nil
            }
        } catch {
            pending = nil
            loaded = false
            unavailable = true
        }
    }

    private func resolve(_ id: String, on entity: RowID, store: HomeStore) async throws {
        try verify(store)
        let scoped = Core(runner: store.core.runner, accessRevision: store.status?.accessRevision)
        do {
            try await scoped.acknowledgeService(entity, delivery: id)
            try verify(store)
            pending = nil
        } catch {
            // Another window might already have resolved this receipt.
            await checkJournal(entity, store: store)
            throw error
        }
    }

    /// The original save goes through HomeStore.change. A proven save
    /// resumes its normal refresh, reminders and sync with no second write.
    func submit(_ draft: ServiceDraft?, removing: Bool = false, store: HomeStore) async throws -> Result? {
        guard loaded, !closed, !busy, let entity = target else { return nil }
        try verify(store)
        busy = true
        defer { busy = false }
        let prior = pending
        let send: MaintenanceAction
        switch prior?.outcome {
        case .committed(let proof):
            guard let prior else { return nil }
            await store.noteChanged()
            try await resolve(prior.delivery, on: entity, store: store)
            closed = true
            return .saved(proof, recovered: true)
        case .refused:
            guard let prior else { return nil }
            try await resolve(prior.delivery, on: entity, store: store)
            return .review(prior.service)
        case .uncertain:
            guard let prior else { return nil }
            send = .trackedVisit(entity, visit: prior.service, delivery: prior.delivery)
        case nil:
            if let record {
                let reviewed = try ReviewedService(record)
                if removing { send = .remove(reviewed) }
                else if let draft { send = .correct(reviewed, on: entity, visit: draft) }
                else { return nil }
            } else {
                guard !removing, let draft else { return nil }
                send = .trackedVisit(entity, visit: draft)
            }
        }
        let delivery = record == nil ? send.request.command.id : nil
        do {
            let saved = try await store.change { try await $0.maintenance(send) }
            try verify(store)
            if let delivery {
                guard saved.entry != nil else {
                    throw CoreRefusal(code: .unreadable, message: "Missing entry", mailboxSaid: nil, looksLike: nil)
                }
                try await resolve(delivery, on: entity, store: store)
            }
            closed = true
            return .saved(saved, recovered: prior != nil)
        } catch {
            try verify(store)
            if let delivery {
                await checkJournal(entity, store: store)
                // Only a confirmed refusal of this editor's own submission
                // can go straight back to the form it already has.
                if prior == nil, let item = pending, item.delivery == delivery,
                   case .refused = item.outcome, error is CoreRefusal {
                    try await resolve(delivery, on: entity, store: store)
                }
            }
            throw error
        }
    }
}
