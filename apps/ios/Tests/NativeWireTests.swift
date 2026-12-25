import Foundation
#if CLIENT_EXCHANGES
@main
private enum CheckClient {
    static func main() async {
        do {
            try await ClientExchanges.check(Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1])))
            print("Swift passed agenda, save_service and plan_appliance")
        } catch {
            print("Swift client exchange failed — \(error)")
            exit(1)
        }
    }
}
#else
import XCTest
@testable import Homefellow

/// Independent request and receipt bytes shared with Android and Rust.
/// Use the same typed senders as the app, with no device or network.
final class NativeWireTests: XCTestCase {
    func testSyncRequestsOnlyTheDeliveryReport() throws {
        let request = CoreRequest<SyncReport>.sync.command
        let shape = WireModels.shape(.sync)
        let bytes = try request.json(shape: shape)
        let fields = try XCTUnwrap(JSONSerialization.jsonObject(with: bytes) as? [String: Any])
        XCTAssertEqual(fields["include_hash"] as? Bool, false)
        XCTAssertNil(fields["id"])
        var reply: [String: Any] = [
            "ok": true, "offline": false, "sent": [String](), "received": [String](),
            "events": [String](), "stopped": NSNull()
        ]
        XCTAssertTrue(shape.acceptsSuccess(reply))
        reply["hash"] = "invalid"
        XCTAssertFalse(shape.acceptsSuccess(reply))
    }

    func testClientSendersAndReplies() async throws {
        let bundle = Bundle(for: NativeWireTests.self)
        let url = try XCTUnwrap(bundle.url(forResource: "exchanges", withExtension: "json"))
        try await ClientExchanges.check(Data(contentsOf: url))
    }

    func testCompleteExchanges() throws {
        typealias Object = [String: Any]
        let bundle = Bundle(for: NativeWireTests.self)
        let url = try XCTUnwrap(bundle.url(forResource: "exchanges", withExtension: "json"))
        let cases = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: [String: Object]])
        XCTAssertFalse(cases.isEmpty)
        for (name, fields) in cases {
            let operation = try XCTUnwrap(CoreOperation(rawValue: name), name)
            let shape = WireModels.shape(operation)
            try shape.requireRequest(XCTUnwrap(fields["request"]))
            XCTAssertTrue(shape.acceptsSuccess(try XCTUnwrap(fields["reply"])), name)
            let bad = try XCTUnwrap(fields["badRequest"])
            XCTAssertThrowsError(try shape.requireRequest(bad), name)
            XCTAssertFalse(shape.acceptsSuccess(try XCTUnwrap(fields["badReply"])), name)
        }
    }
}
#endif

/// The example values are handwritten. Only the reply is substituted.
/// A non-nil folder exercises the production request and reply validators.
private enum ClientExchanges {
    private struct Mismatch: Error { let field: String }
    private final class Answer: CoreRunner {
        let folder: URL? = FileManager.default.temporaryDirectory
        let data: Data
        init(_ data: Data) { self.data = data }
        func run(_ json: Data) async -> Data { data }
    }

    static func check(_ data: Data) async throws {
        typealias Object = [String: Any]
        guard let examples = try JSONSerialization.jsonObject(with: data) as? [String: [String: Object]] else {
            throw Mismatch(field: "exchanges.json")
        }
        func check<T>(_ name: String, _ request: CoreRequest<T>, token: String? = nil) async throws -> T {
            guard let example = examples[name], var expected = example["request"],
                  let success = example["reply"], let invalid = example["badReply"],
                  let badRequest = example["badRequest"] else { throw Mismatch(field: name) }
            let op = request.command.operation
            let shape = WireModels.shape(op)
            let actual = try request.command.json(shape: shape)
            expected["do"] = name
            expected["id"] = token
            let bytes = try JSONSerialization.data(withJSONObject: expected, options: [.sortedKeys])
            guard actual == bytes else { throw Mismatch(field: "\(name) encoded request") }
            for key in ["omitted", "explicitNull"] {
                if let fields = example[key] { try shape.requireRequest(fields) }
            }
            do {
                try shape.requireRequest(badRequest)
                throw Mismatch(field: "\(name) bad request accepted")
            } catch let refusal as CoreRefusal where refusal.code == .badArgument {}
            func reader(_ reply: Object) throws -> Core {
                try Core(runner: Answer(JSONSerialization.data(withJSONObject: reply)))
            }
            do {
                _ = try await reader(invalid).perform(request)
                throw Mismatch(field: "\(name) bad reply accepted")
            } catch let refusal as CoreRefusal where refusal.code == .unreadable {}
            if let denied = example["denied"] {
                do {
                    _ = try await reader(denied).perform(request)
                    throw Mismatch(field: "\(name) denied")
                } catch let refusal as CoreRefusal where refusal.code == .notOnAScreen {}
            }
            return try await reader(success).perform(request)
        }

        let day = Day("2028-01-31")!
        let agenda = try await check("agenda", .agenda(
            from: Moment(day.start(in: .gmt)), to: Moment(day.adding(days: 1).start(in: .gmt)),
            includeCancelled: false, includeGone: false, forDisplay: true))
        guard let example = examples["agenda"], var reply = example["reply"],
              var list = reply["agenda"] as? Object, var items = list["items"] as? [Object],
              items.count == 1 else { throw Mismatch(field: "agenda items") }
        for key in ["unsupported", "missingPart"] {
            guard let problem = example[key] else { throw Mismatch(field: key) }
            items[0]["repeat_problem"] = problem
            list["items"] = items
            reply["agenda"] = list
            guard WireModels.shape(.agenda).acceptsSuccess(reply) == (key == "unsupported") else {
                throw Mismatch(field: "agenda " + key)
            }
        }
        guard let row = agenda.items.first, row.isBusyOnly, row.title == nil, row.note == nil,
              row.place == nil, row.calendarNotes == nil else { throw Mismatch(field: "agenda busy-only") }

        let reminder = ServiceReminder(id: "10000000000000000000000000000002", title: "Change the oil",
                                       every: Length("P3M")!, due: day, earliest: Day("2028-01-10"))
        let service = ServiceDraft(work: ["oil_change"], on: PartialDate("2028-01-31"), odometer: 12123,
                                   unit: "mi", complete: [reminder])
        let log = MaintenanceAction.trackedVisit("10000000000000000000000000000001", visit: service, delivery: "visit-1")
        let saved = try await check("save_service", log.request, token: "visit-1")
        guard saved.id == "10000000000000000000000000000003", saved.entry == "10000000000000000000000000000004",
              saved.repeated == true else { throw Mismatch(field: "save_service repeated receipt") }

        let furnace = NewEntity(name: "Hall", fields: .appliance(ApplianceFields(kind: .set("furnace"))))
        let choices = ApplianceChoices(today: day, last: .dontKnow, filterMonths: 4)
        let plan = try await check("plan_appliance", .planAppliance(entity: furnace, with: nil, choices: choices))
        guard let expected = examples["plan_appliance"]?["reply"]?["tasks"] as? [Object],
              expected.count == 1, let due = expected[0]["first_due"] as? String,
              plan.tasks.count == 1, let step = plan.tasks.first, step.firstDue == Day(due), step.reason == .unknown,
              step.every == Length("P4M") else { throw Mismatch(field: "plan_appliance nested reminder") }
    }
}
