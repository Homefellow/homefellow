import Foundation
import XCTest
@testable import Homefellow

// Compiled by both Apple test targets. Expected requests came from the V1
// device commands, independently of the Swift encoder.
final class MaintenanceContractTests: XCTestCase {
    private typealias Object = [String: Any]

    private func example(_ name: String) throws -> Object {
        let bundle = Bundle(for: MaintenanceContractTests.self)
        let file = try XCTUnwrap(bundle.url(forResource: "maintenance", withExtension: "json"))
        let value = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? Object)
        return try XCTUnwrap(value[name] as? Object)
    }

    private func decode<T: Decodable>(_ value: Any?, as: T.Type) throws -> T {
        let data = try JSONSerialization.data(withJSONObject: XCTUnwrap(value))
        return try CoreJSON.decoder.decode(T.self, from: data)
    }

    private func request(_ action: MaintenanceAction, _ name: String) throws -> Object {
        var wire = try XCTUnwrap(JSONSerialization.jsonObject(with: action.request.command.json()) as? Object)
        XCTAssertEqual(wire.removeValue(forKey: "do") as? String, name)
        XCTAssertFalse(try XCTUnwrap(wire.removeValue(forKey: "id") as? String).isEmpty)
        return wire
    }

    func testRegistrationPreviewUsesOneUnsavedPersonalRead() throws {
        let today = try XCTUnwrap(Day("2026-11-25"))
        let read = CoreRequest<RegistrationPlan>.planRegistration(today: today, expires: nil)
        let data = try read.command.json()
        let wire = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: String])
        XCTAssertEqual(wire, ["do": "plan_registration", "today": "2026-11-25"])
        let preview = WireModels.shape(.planRegistration)
        let months = [["month": 3, "first_year": 2027]]
        XCTAssertTrue(preview.acceptsSuccess(["ok": true, "due": NSNull(), "years": [2026], "months": months]))
        XCTAssertFalse(preview.acceptsSuccess(["ok": true, "due": "2027-02-29", "years": [2026], "months": months]))
    }

    func testGeneratedChecksRunBeforeIgnoringOrProjectingAnyFields() throws {
        let install = WireModels.shape(.notificationsScheduled)
        let fields: Object = ["ids": ["pump"], "plan_version": String(repeating: "b", count: 64)]
        try install.requireRequest(fields)
        XCTAssertThrowsError(try install.requireRequest(["ids": ["pump"], "plan_version": "broken"]))
        XCTAssertFalse(install.acceptsSuccess(["ok": true]))
        XCTAssertFalse(install.acceptsSuccess(["ok": true, "recorded": "1"]))
        XCTAssertFalse(install.acceptsSuccess(["ok": true, "recorded": false]))
        XCTAssertTrue(install.acceptsSuccess(["ok": true, "recorded": 0, "extra": "next"]))
        let invite = WireModels.shape(.invite)
        var replay: Object = ["ok": true, "household": String(repeating: "a", count: 32), "copy_left": false]
        XCTAssertFalse(invite.acceptsSuccess(replay))
        replay["secret_withheld"] = true
        replay["repeated"] = true
        XCTAssertTrue(invite.acceptsSuccess(replay))
        replay["invite"] = "invented"
        XCTAssertFalse(invite.acceptsSuccess(replay))
        let join = WireModels.shape(.join)
        try join.requireRequest(["invite": "invented", "shared": true, "device_type": "tablet"])
        XCTAssertThrowsError(try join.requireRequest(["invite": "invented", "device_type": "future"]))
        XCTAssertThrowsError(try join.requireRequest(["invite": "invented", "shared": 0]))
    }

    func testVisitWireReceiptRequiresEntryAndKeepsLegacyResults() throws {
        let wire = try example("wire")
        let visit = try example("05")
        let expected = try XCTUnwrap(visit["request"] as? Object)
        let entity = try XCTUnwrap(expected["entity"] as? String)
        let draft = try decode(expected["service"], as: ServiceDraft.self)
        let action = MaintenanceAction.log(entity, visit: draft).request.withToken("same-visit")
        let read = try XCTUnwrap(action.decode)
        for input in [visit["result"], visit["replay"], wire["unchanged"], wire["present"]] {
            let data = try JSONSerialization.data(withJSONObject: XCTUnwrap(input))
            let old = try CoreJSON.decoder.decode(Done.self, from: data)
            var current = try read(data)
            XCTAssertEqual(current.editRevision, (input as? Object)?["edit_revision"] as? String)
            current.editRevision = nil
            XCTAssertEqual(current, old)
        }
        for key in ["missingEntry", "badId", "badRevision", "badFlag"] {
            let data = try JSONSerialization.data(withJSONObject: XCTUnwrap(wire[key]))
            XCTAssertThrowsError(try read(data), key)
        }
        let receipt = try decode(wire["present"], as: WireServiceReceipt.self)
        XCTAssertThrowsError(try receipt.saved(for: entity))
        let unit = try XCTUnwrap(wire["unknownUnit"] as? Object)
        let broken = try decode(unit["service"], as: ServiceDraft.self)
        XCTAssertThrowsError(try MaintenanceAction.log(entity, visit: broken).request.command.json()) { error in
            XCTAssertEqual((error as? CoreRefusal)?.code, .outOfRange)
        }
        for (key, code) in [("stale", RefusalCode.recordChanged), ("denied", .childsDevice),
                            ("unknown", .unknown("newer_reason"))] {
            let data = try JSONSerialization.data(withJSONObject: XCTUnwrap(wire[key]))
            XCTAssertThrowsError(try Core.check(data)) { error in
                XCTAssertEqual((error as? CoreRefusal)?.code, code)
            }
        }
    }

    func testPendingVisitNeedsProofAndAnExplicitEmptyAnswer() throws {
        let visit = try example("05")
        let expected = try XCTUnwrap(visit["request"] as? Object)
        let entity = try XCTUnwrap(expected["entity"] as? String)
        var pending: Object = ["entity": entity, "access_revision": String(repeating: "1", count: 64),
                               "delivery": "same", "state": "committed", "receipt": try XCTUnwrap(visit["result"]),
                               "service": try XCTUnwrap(expected["service"])]
        XCTAssertThrowsError(try decode(Object(), as: ServiceDelivery.self))
        XCTAssertNil(try decode(["pending": NSNull()], as: ServiceDelivery.self).pending)
        let saved = try XCTUnwrap(decode(["pending": pending], as: ServiceDelivery.self).pending)
        let retry = MaintenanceAction.trackedVisit(entity, visit: saved.service, delivery: saved.delivery)
        XCTAssertEqual(retry.request.command.id, "same")
        XCTAssertEqual(try request(retry, "save_service")["track_delivery"] as? Bool, true)
        for (field, value) in [("access_revision", "a"), ("delivery", "bad ID"), ("state", "future"), ("receipt", "ok")] {
            var damaged = pending
            damaged[field] = value
            XCTAssertThrowsError(try decode(damaged, as: PendingVisit.self))
        }
        pending["state"] = "refused"
        pending["reason"] = "future"
        guard case .refused(.unknown("future")) = try decode(pending, as: PendingVisit.self).outcome else {
            return XCTFail("An unknown refusal became success")
        }
    }

    @MainActor
    func testVisitWindowsAndCancelledPresentationDoNotShareADraft() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let home = try await store.read { try await $0.homeLists() }
        let car = try XCTUnwrap(home.vehicles.first?.id)
        let first = VisitEditor()
        let second = VisitEditor()
        let opening = Task { @MainActor in
            await first.open(car, store: store)
        }
        opening.cancel() // the actor cannot run it before this method yields
        await opening.value
        XCTAssertFalse(first.loaded)
        let edit = ServiceEdit(repeatWork: "oil_change")
        await first.open(car, edit: edit, store: store)
        first.form.note = "Reviewed"
        first.form.reading = "0"
        await second.open(car, store: store)
        await first.open(car, edit: edit, store: store) // a returning sheet
        XCTAssertEqual(first.form.note, "Reviewed")
        XCTAssertTrue(first.canSave(today: store.today))
        XCTAssertTrue(second.form.note.isEmpty)
        XCTAssertTrue(second.form.reading.isEmpty)
        XCTAssertFalse(second.canSave(today: store.today))
        first.retire()
        await first.open(car, edit: edit, store: store)
        XCTAssertFalse(first.loaded)
        XCTAssertTrue(first.form.note.isEmpty)
        XCTAssertTrue(first.form.reading.isEmpty)
        let result = await first.save(removing: false, pet: false, store: store, describe: { _ in nil })
        XCTAssertNil(result)
        XCTAssertTrue(second.loaded)
    }

    @MainActor
    func testVisitPreviewAcknowledgesExactlyOneAction() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let home = try await store.read { try await $0.homeLists() }
        let car = try XCTUnwrap(home.vehicles.first?.id)
        let editor = VisitEditor()
        let draft = ServiceDraft(work: ["oil_change"], on: PartialDate("2024"), odometer: 0, unit: "km", note: nil)
        XCTAssertFalse(editor.enabled(draft))
        await editor.open(car, store: store)
        XCTAssertTrue(editor.enabled(draft))
        editor.form = ServiceForm(reviewing: draft)
        let answer = await editor.save(removing: false, pet: false, store: store, describe: { _ in nil })
        let result = try XCTUnwrap(answer)
        XCTAssertEqual(result.message, "Maintenance saved")
        XCTAssertNotNil(result.entry)
        XCTAssertFalse(editor.enabled(draft))
        let pending = try await store.read { try await $0.serviceDelivery(car) }
        XCTAssertNil(pending)
    }

    func testPageRequestIncludesTheHouseholdDateWithoutADeliveryID() throws {
        let id = "10000000000000000000000000000001"
        let read = CoreRequest<EntityPage>.entityPage(entity: id, today: try XCTUnwrap(Day("2024-12-31")))
        let wire = try XCTUnwrap(JSONSerialization.jsonObject(with: read.command.json()) as? [String: String])
        XCTAssertEqual(wire, ["do": "entity_page", "entity": id, "today": "2024-12-31"])
        XCTAssertEqual(read.member, "page")
    }

    func testCorrectionAndRemovalCarryTheOriginalRevision() throws {
        let visit = try example("04")
        var old = try decode(visit["old"], as: ServiceRecord.self)
        let reviewed = try ReviewedService(old)
        let change = try XCTUnwrap(visit["change"] as? Object)
        let entity = try XCTUnwrap(change["entity"] as? String)
        let draft = try decode(change["service"], as: ServiceDraft.self)
        let edited = try request(.correct(reviewed, on: entity, visit: draft), "save_service")
        XCTAssertEqual(edited as NSDictionary, change as NSDictionary)
        let removed = try request(.remove(reviewed), "remove_service")
        XCTAssertEqual(removed as NSDictionary, visit["removal"] as? NSDictionary)
        let current = try decode(visit["new"], as: ServiceRecord.self)
        XCTAssertNotEqual(try ReviewedService(current), reviewed)
        XCTAssertNil(current.odometer)
        for missing in [nil, "", " "] as [String?] {
            old.editRevision = missing
            XCTAssertThrowsError(try ReviewedService(old)) { error in
                XCTAssertEqual((error as? CoreRefusal)?.code, .recordChanged)
            }
        }
    }

    func testVisitDoesNotCarryAnEditIDAndKeepsZeroAndTheChosenTask() throws {
        let visit = try example("05")
        let expected = try XCTUnwrap(visit["request"] as? Object)
        let entity = try XCTUnwrap(expected["entity"] as? String)
        let draft = try decode(expected["service"], as: ServiceDraft.self)
        let action = MaintenanceAction.log(entity, visit: draft)
        let received = try request(action, "save_service")
        let shape = WireModels.shape(.saveService)
        try shape.requireRequest(expected)
        try shape.requireRequest(received)
        let fields = try XCTUnwrap(received["service"] as? Object)
        XCTAssertNil(received["revision"])
        XCTAssertNil(fields["id"])
        XCTAssertEqual(received["entity"] as? String, entity)
        XCTAssertEqual(try decode(fields, as: ServiceDraft.self), draft)
        XCTAssertEqual(draft.odometer, 0)
        XCTAssertEqual(draft.unit, "mi")
        XCTAssertEqual(draft.complete?.map(\.title), ["Oil change"])
        let replay = try decode(visit["replay"], as: Done.self)
        let saved = try decode(visit["result"], as: Done.self)
        XCTAssertEqual(replay.entry, saved.entry)
        XCTAssertEqual(replay.id, saved.id)
        XCTAssertEqual(replay.repeated, true)
        XCTAssertNotEqual(action.request.command.id, MaintenanceAction.log(entity, visit: draft).request.command.id)
        let after = try decode(visit["after"], as: ServiceHistory.self)
        XCTAssertEqual(after.records.map(\.work), draft.work)
        XCTAssertEqual(after.reminders?.first(where: { $0.title == "Tyres" })?.due, Day("2024-09-01"))
    }

    func testRestockEchoesTheSelectedShortcutAndAcceptsANullEntry() throws {
        let visit = try example("06")
        let original = try decode(visit["old"], as: HouseholdSupply.self)
        let expected = try XCTUnwrap(visit["purchase"] as? Object)
        let entity = try XCTUnwrap(expected["entity"] as? String)
        let list = try XCTUnwrap(expected["list"] as? String)
        let item = try XCTUnwrap(original.item)
        let action = MaintenanceAction.restock(entity, detail: original.detail, item: item, list: list)
        XCTAssertEqual(try request(action, "restock_supply") as NSDictionary, expected as NSDictionary)
        XCTAssertNil(try decode(visit["again"], as: Done.self).entry)
    }
}

// Local presentation tests supply literal returned dates. The device pair
// tests independently check the answers, adjusted dates and saved schedule.
func exampleAppliance(_ draft: ApplianceDraft, today: Day,
                      _ tasks: [(AppliancePlan.Step.Job, String, String)]) throws -> ReviewedAppliance {
    let steps = try tasks.map { job, day, length in
        AppliancePlan.Step(task: job, firstDue: try XCTUnwrap(Day(day)),
                           every: try XCTUnwrap(Length(length)), reason: .estimate)
    }
    return ReviewedAppliance(input: ApplianceInput(draft: draft, today: today, access: 1),
        plan: AppliancePlan(revision: String(repeating: "a", count: 64), state: .planned, tasks: steps))
}
