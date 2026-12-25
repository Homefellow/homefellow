import Contacts
import Foundation
import XCTest
@testable import Homefellow

final class CommandBoundaryTests: XCTestCase {
    func testTheSavedPersonMustMatchTheChoiceAndTheUpdatedDevice() async throws {
        let jo = #"{"state":"member","device":"tablet","household":"riveras","role":"grown_up","person":"jo","unsent":0}"#
        let receipt = #"{"ok":true,"id":"jo","entry":"e","existing":true,"status":\#(jo)}"#
        let runner = ModelRunner([
            receipt,
            receipt,
            #"{"ok":true,"id":"sam","entry":"e","existing":true,"status":\#(jo)}"#,
            #"{"ok":true,"id":"sam","entry":"e","existing":true}"#,
            #"{"ok":true,"state":"recovering","device":"tablet","household":"riveras","role":"grown_up","unsent":0}"#,
        ])
        let core = Core(runner: runner)
        let chosen = try await core.setDevicePerson("jo", newName: nil)
        XCTAssertEqual(chosen.id, "jo")
        for _ in 1...3 {
            do {
                _ = try await core.setDevicePerson("sam", newName: nil)
                XCTFail("Wrong person accepted")
            } catch let refusal as CoreRefusal { XCTAssertEqual(refusal.code, .unreadable) }
        }
        do {
            _ = try await core.recover(mailbox: "https://m.example", words: "sample", deviceName: "Tablet")
            XCTFail("Unfinished recovery was treated as admission")
        } catch let refusal as CoreRefusal { XCTAssertEqual(refusal.code, .unreadable) }
    }

    func testMembershipRequiresARecognizedRoleAndPersonOrAnExplicitPicker() async throws {
        func member(_ extra: String) -> String {
            #"{"ok":true,"state":"member","device":"d","household":"riveras","unsent":0,\#(extra)}"#
        }
        let outside = #"{"ok":true,"state":"not_set_up","device":"d","unsent":0}"#
        let invalid = [
            #"{"ok":true,"state":"future","device":"d","unsent":0}"#,
            member(#""person":"p""#),
            member(#""person":"p","role":"future","adult":true"#),
            member(#""person":"p","role":"child","adult":true"#),
            member(#""person":"p","role":"grown_up","adult":false"#),
            member(#""person":"p","role":"grown_up","access_revision":null"#),
            member(#""person":"p","role":"grown_up","family_screen":null"#),
            member(#""person":"p","role":"grown_up","family_screen":"true""#),
            member(#""person":"p","role":"grown_up","person_needed":null"#),
            member(#""person":" ","role":"child""#),
            member(#""role":"child""#),
        ]
        let core = Core(runner: ModelRunner(invalid + [
            member(#""adult":false,"person":"eli""#),
            member(#""adult":true,"person":"jo""#),
            member(#""role":"shared""#),
            member(#""role":"child","person_needed":true"#),
            outside,
        ]))
        for _ in invalid {
            do {
                _ = try await core.status()
                XCTFail("Unrecognized access opened a personal screen")
            } catch let refusal as CoreRefusal { XCTAssertEqual(refusal.code, .unreadable) }
        }
        let child = try await core.status()
        let parent = try await core.status()
        let screen = try await core.status()
        let choose = try await core.status()
        XCTAssertEqual(child.adult, false)
        XCTAssertEqual(parent.adult, true)
        XCTAssertTrue(screen.onFamilyScreen)
        XCTAssertEqual(choose.personNeeded, true)
        do {
            _ = try await core.join(invite: "invitation", deviceName: "Tablet")
            XCTFail("An empty device was reported as joined")
        } catch let refusal as CoreRefusal { XCTAssertEqual(refusal.code, .unreadable) }
    }

    func testAMembershipChangeArrivedEvenThoughTheMailboxPaused() throws {
        let bundle = Bundle(for: CommandBoundaryTests.self)
        let url = try XCTUnwrap(bundle.url(forResource: "sync", withExtension: "json"))
        let report = try CoreJSON.decoder.decode(SyncReport.self, from: Data(contentsOf: url))
        XCTAssertTrue(report.brought)
        XCTAssertEqual(report.stopped?.reason, "maintenance")
        XCTAssertEqual(report.stopped?.retryAfterSeconds, 42)
        XCTAssertFalse(report.mayTransferFiles)
    }

    func testSyncReadsMembershipAndTheMailboxRetryDelay() throws {
        func read(_ extra: String) throws -> SyncReport {
            let data = Data(#"{"sent":[],"received":[],\#(extra)}"#.utf8)
            return try CoreJSON.decoder.decode(SyncReport.self, from: data)
        }
        for name in ["joined", "removed", "this_device_removed", "recovery_changed"] {
            let report = try read(#""events":[{"type":"\#(name)"}]"#)
            XCTAssertTrue(report.brought)
        }
        let future = try read(#""events":[{"type":"future"}],"stopped":{"reason":"future"}"#)
        XCTAssertFalse(future.brought)
        XCTAssertFalse(future.mayTransferFiles)
        XCTAssertEqual(future.stopped?.reason, "future")
        let paused = try read(#""stopped":{"reason":"maintenance","retry_after_secs":42,"retry_after_seconds":1}"#)
        XCTAssertEqual(paused.stopped?.retryAfterSeconds, 42)
        XCTAssertFalse(paused.mayTransferFiles)
        XCTAssertNil(try read(#""stopped":{"reason":"maintenance","retry_after_secs":null,"retry_after_seconds":1}"#).stopped?.retryAfterSeconds)
        XCTAssertEqual(try read(#""stopped":{"reason":"maintenance","retry_after_seconds":0}"#).stopped?.retryAfterSeconds, 0)
        XCTAssertEqual(try read(#""stopped":{"reason":"upgrade_required","min_version":"2"}"#).stopped?.minVersion, "2")
        XCTAssertTrue(try read(#""offline":true"#).unanswered)
        for reason in ["no_answer", "offline", "wait_until", "removed", "not_a_member", "upgrade_required",
                       "maintenance", "household_gone", "unreadable_response", "recovery_refused"] {
            let report = try read(#""stopped":{"reason":"\#(reason)"}"#)
            XCTAssertFalse(report.mayTransferFiles)
            XCTAssertEqual(report.unanswered, ["no_answer", "offline", "wait_until"].contains(reason))
        }
        XCTAssertTrue(try read(#""stopped":null"#).mayTransferFiles)
        XCTAssertTrue(try read(#""stopped":{"reason":"more_to_do"}"#).mayTransferFiles)
    }

    func testUnreadableDeliveryDoesNotBecomeAnEmptySuccess() async throws {
        let bad = [
            #"{"ok":true,"received":[]}"#,
            #"{"ok":true,"sent":[" "],"received":[]}"#,
            #"{"ok":true,"sent":[],"received":[1]}"#,
            #"{"ok":true,"sent":[],"received":[],"events":null}"#,
            #"{"ok":true,"sent":[],"received":[],"events":[{}]}"#,
            #"{"ok":true,"sent":[],"received":[],"events":[{"type":" "}]}"#,
            #"{"ok":true,"sent":[],"received":[],"stopped":{"reason":""}}"#,
            #"{"ok":true,"sent":[],"received":[],"stopped":{"reason":"maintenance","retry_after_secs":-1}}"#,
            #"{"ok":true,"sent":[],"received":[],"stopped":{"reason":"maintenance","retry_after_secs":"1"}}"#,
        ]
        let runner = ModelRunner(bad + [
            #"{"ok":true,"sent":["photo"],"waiting":[]}"#,
            #"{"ok":true,"fetched":[""],"waiting":[]}"#,
            #"{"ok":true,"fetched":["photo"],"waiting":["album"]}"#,
        ])
        let core = Core(runner: runner)
        for _ in bad {
            do {
                _ = try await core.sync()
                XCTFail("Bad sync reply accepted")
            } catch let error as CoreRefusal { XCTAssertEqual(error.code, .unreadable) }
        }
        for _ in 0..<2 {
            do {
                _ = try await core.fetchFiles()
                XCTFail("Invalid fetched photo accepted")
            } catch let error as CoreRefusal { XCTAssertEqual(error.code, .unreadable) }
        }
        let files = try await core.fetchFiles()
        XCTAssertEqual(files.fetched, ["photo"])
        XCTAssertEqual(files.waiting, ["album"])
        for data in await runner.deliveries {
            let fields = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
            XCTAssertNil(fields["id"])
        }
    }

    func testUndoAndPageEditCheckTheOriginalTarget() async throws {
        let runner = ModelRunner([
            #"{"ok":true,"entry":"later","undoes":"first","repeated":true}"#,
            #"{"ok":true,"entry":"later","undoes":"other"}"#,
            #"{"ok":true,"entry":"first","undoes":"first"}"#,
            #"{"ok":true,"entry":null,"undoes":"first"}"#,
            #"{"ok":true,"entry":"later"}"#,
            #"{"ok":true,"id":"item","entry":"screen"}"#,
            #"{"ok":true,"id":"car","entry":null}"#,
            #"{"ok":true,"id":"bike","entry":"later"}"#,
        ])
        let core = Core(runner: runner)
        try await core.undo("first")
        for _ in 1...4 {
            do {
                try await core.undo("first")
                XCTFail("Undo accepted an unrelated or missing receipt")
            } catch let error as CoreRefusal {
                XCTAssertEqual(error.code, .unreadable)
            }
        }
        let board = try await core.undoOnScreen("tick")
        XCTAssertEqual(board.entry, "screen")
        let edit = EntityPageEdit(revision: "original")
        let saved = try await core.editEntity("car", edit)
        XCTAssertNil(saved.entry)
        do {
            _ = try await core.editEntity("car", edit)
            XCTFail("The wrong page was reported as saved")
        } catch let error as CoreRefusal {
            XCTAssertEqual(error.code, .unreadable)
        }
        let commands = await runner.deliveries
        for (index, data) in commands.enumerated() {
            let fields = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
            XCTAssertEqual(fields["do"] as? String, index < 5 ? "undo" : index == 5 ? "undo_on_screen" : "edit_entity")
            XCTAssertNotNil(fields["id"] as? String)
            if index > 5 {
                XCTAssertEqual(fields["entity"] as? String, "car")
                XCTAssertEqual((fields["edit"] as? [String: Any])?["revision"] as? String, "original")
            }
        }
    }

    func testNumericDetailsStayExactThroughEntryAndReview() throws {
        let limit: Int64 = 9_007_199_254_740_991
        var answers = EnergyDraft()
        for invalid in ["1.2", "9007199254740992", "999999999999999999999", "0"] {
            answers[.panels] = invalid
            XCTAssertTrue(EnergyField.invalidCount(invalid))
            XCTAssertNil(answers.details(for: "solar_panels"))
        }
        answers[.panels] = "24"
        XCTAssertEqual(answers.details(for: "solar_panels")?["panel_count"], .number(24))
        for n in [limit, -limit] {
            let value = CoreValue.number(n)
            XCTAssertEqual(try JSONDecoder().decode(CoreValue.self, from: JSONEncoder().encode(value)), value)
        }
        for n in [limit + 1, -limit - 1, Int64.max, Int64.min] {
            XCTAssertThrowsError(try JSONDecoder().decode(CoreValue.self, from: Data(String(n).utf8)))
            XCTAssertThrowsError(try JSONEncoder().encode(CoreValue.number(n)))
            XCTAssertThrowsError(try HomeEditing.edit(revision: "before", type: .appliance, changes: [("alarm_count", .number(Int(n)))]))
        }
    }

    func testTheHouseholdPageMatchesTheRequestAndTheValueMatchesItsControl() async throws {
        let today = try XCTUnwrap(Day("2026-02-28"))
        func reply(_ id: String, _ value: String) -> String {
            #"""
            {"ok":true,"page":{"id":"\#(id)","entity_type":"vehicle","name":"The Honda",
             "columns":[{"id":"year","label":"Year","value_kind":"number","value":\#(value)}],
             "typed":[],"typed_unfilled":[],"free":[],"other_names":[],"providers":[],"looks_after":[],
             "notes":[],"todos":[],"events":[],"future":true}}
            """#
        }
        let runner = ModelRunner([
            reply("car", "2019"), reply("car", "null"), reply("bike", "2020"), reply("car", "false"),
            reply("car", #""2019""#),
        ])
        let core = Core(runner: runner)
        let page = try await core.entityPage("car", today: today)
        XCTAssertEqual(page.columns.first?.value, .number(2019))
        let partial = try await core.entityPage("car", today: today)
        XCTAssertEqual(partial.columns.first?.value, .null)
        for _ in 1...3 {
            do {
                _ = try await core.entityPage("car", today: today)
                XCTFail("An unrelated or malformed response reached the editor")
            } catch let error as CoreRefusal {
                XCTAssertEqual(error.code, .unreadable)
            }
        }
    }

    func testHouseholdBirthdayBelongsToAPersonOnOrAfterTheRequestedDay() async throws {
        let today = try XCTUnwrap(Day("2027-02-28"))
        func reply(_ day: String, _ turns: String, type: String = "person") -> String {
            #"""
            {"ok":true,"page":{"id":"n","entity_type":"\#(type)","name":"Nora",
             "columns":[],"typed":[],"typed_unfilled":[],"free":[],"other_names":[],"providers":[],"looks_after":[],
             "notes":[],"todos":[],"events":[],"next_birthday":{"day":"\#(day)","turns":\#(turns),"event":"b"}}}
            """#
        }
        let core = Core(runner: ModelRunner([
            reply("2027-02-28", "11"), reply("2027-02-28", "null"), reply("2027-02-27", "11"),
            reply("2027-02-28", "-1"), reply("2027-02-28", "11", type: "vehicle"),
        ]))
        let full = try await core.entityPage("n", today: today)
        XCTAssertEqual(full.nextBirthday, NextBirthday(event: "b", day: today, turns: 11))
        let partial = try await core.entityPage("n", today: today)
        XCTAssertEqual(partial.nextBirthday, NextBirthday(event: "b", day: today, turns: nil))
        for _ in 1...3 {
            do {
                _ = try await core.entityPage("n", today: today)
                XCTFail("A mismatched birthday reached the page")
            } catch let error as CoreRefusal {
                XCTAssertEqual(error.code, .unreadable)
            }
        }
    }

    func testOnlyFieldsOnTheChosenContactSupplyTheHelper() {
        let contact = CNMutableContact()
        contact.organizationName = "Oak Clinic"
        contact.phoneNumbers = [CNLabeledValue(label: CNLabelWork, value: CNPhoneNumber(stringValue: "555-0100"))]
        let selected = ContactReading.helper(contact)
        XCTAssertEqual(selected.name, "Oak Clinic")
        XCTAssertEqual(selected.phone, "555-0100")
        XCTAssertEqual(selected.address, "")
        XCTAssertEqual(selected.website, "")
        XCTAssertEqual(selected.email, "")
    }

    @MainActor
    func testReturningToTheSameWordsCannotReviveAnEarlierQuery() async {
        @MainActor
        final class Directory: BusinessSearching {
            weak var sheet: BusinessSearchModel?
            func search(_ words: String) async throws -> [FoundBusiness] {
                sheet?.query = "plumber"
                sheet?.query = words
                return [FoundBusiness(id: 0, name: "Old result", address: "", phone: "", website: "", latitude: 42, longitude: -71)]
            }
        }
        let directory = Directory()
        let search = BusinessSearchModel(words: "vet", searching: directory)
        directory.sheet = search
        await search.search()
        XCTAssertEqual(search.trimmed, "vet")
        XCTAssertTrue(search.results.isEmpty)
        XCTAssertEqual(search.phase, .idle)
    }

    @MainActor
    func testOnlyResultsForTheSubmittedWordsCanBePicked() async {
        struct Directory: BusinessSearching {
            func search(_ words: String) async throws -> [FoundBusiness] {
                [FoundBusiness(id: 0, name: "Oak Clinic", address: "2 Oak St", phone: "", website: "", latitude: 42, longitude: -71)]
            }
        }

        let search = BusinessSearchModel(words: "vet", searching: Directory())
        await search.search()
        XCTAssertEqual(search.results.map(\.name), ["Oak Clinic"])
        search.query = " vet "
        XCTAssertEqual(search.results.count, 1)
        search.query = "plumber"
        XCTAssertTrue(search.results.isEmpty)
        XCTAssertNil(search.searched)
        XCTAssertEqual(search.phase, .idle)
        search.query = "  "
        await search.search()
        XCTAssertTrue(search.results.isEmpty)
    }

    func testTheVehicleDirectoryOnlyOffersNamedModelsAndValidYears() throws {
        func match(_ reply: String) throws -> VehicleMatch? {
            try NHTSA.match(in: Data(reply.utf8), thisYear: 2026)
        }
        let rows = Data(#"""
        {"Results":[null, {"Model_Name":34},{"Model_Name":{}},{"Model_Name":null},
        {"Model_Name":" Not Applicable "},{"Model_Name":" Pilot "},{"Model_Name":"PILOT"},{"Model_Name":"Accord"}]}
        """#.utf8)
        XCTAssertEqual(try NHTSA.names(in: rows), ["Accord", "Pilot"])
        XCTAssertThrowsError(try NHTSA.names(in: Data(#"{"Results":{}}"#.utf8)))
        XCTAssertEqual(try NHTSA.names(in: Data(#"{"Results":[]}"#.utf8)), [])
        XCTAssertNil(try match(#"{"Results":[{"Model":["Accord"]}]}"#))
        XCTAssertNil(try match(#"{"Results":[{"Model":" Not Applicable "}]}"#))
        XCTAssertEqual(try match(#"{"Results":[{"Model":" Pilot ","ModelYear":2020}]}"#), .init(model: "Pilot", year: nil))
        XCTAssertEqual(try match(#"{"Results":[{"Model":"Pilot","ModelYear":"2028"}]}"#), .init(model: "Pilot", year: nil))
        XCTAssertEqual(try match(#"{"Results":[{"Model":"Pilot","ModelYear":"2020"}]}"#), .init(model: "Pilot", year: 2020))
        let url = try NHTSA.url("GetModelsForMake", " A/B? C ")
        XCTAssertTrue(url.absoluteString.hasSuffix("/A%2FB%3F%20C?format=json"))
        XCTAssertThrowsError(try NHTSA.url("GetModelsForMake", "  "))
    }

    @MainActor
    func testADelayedModelAnswerCannotReplaceATypedChoiceOrScannedYear() async {
        struct Directory: VehicleDirectory {
            func model(_ vin: String) async throws -> VehicleMatch? { .init(model: "Pilot", year: 2021) }
            func models(make: String) async throws -> [String] { ["PILOT", "Example"] }
        }

        let search = VehicleSearch(directory: Directory())
        let vin = "5FNYF6H59KB047312"
        var question = AddDraft(root: .vehicleKind)
        question.useVIN(vin, make: "Honda", year: 2019)
        var changed = question
        changed.chooseModel("My model", body: nil)
        var reads = 0
        await search.findModel(vin, draft: {
            reads += 1
            return reads == 1 ? question : changed
        }) { _ in XCTFail("A late answer replaced the manual selection") }
        XCTAssertEqual(reads, 2)
        XCTAssertFalse(search.lookingUp)
        search.more = .asking
        await search.searchMore { question }
        XCTAssertEqual(search.more, .found(["Example"]))
        var answer: AddDraft?
        await search.findModel(vin, draft: { question }) { answer = $0 }
        XCTAssertEqual(answer?.vehicle.year, 2019)
        XCTAssertEqual(answer?.vehicle.model, "Pilot")
        XCTAssertEqual(answer?.vehicle.suggestedNames, ["The Pilot", "The Honda", "The car"])
        XCTAssertEqual(answer?.current, .vehicleYear)
        search.reset()
        XCTAssertEqual(search.more, .notAsked)
    }

    func testAppSupportIsSeparateFromTheHouseholdSwitchAndTheRole() throws {
        let raw = Data(#"""
        {"name":"The Riveras","people_list":"complete","vehicles_list":"unknown","animals_list":"unknown",
         "apps":{"lists":true,"chores":false,"contacts":true,"photos":true,"future":true},
         "app_access":{"lists":"personal","chores":"personal","contacts":"personal","photos":"unknown","future":"personal"},
         "can_manage_apps":true}
        """#.utf8)
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        var household = try decoder.decode(Household.self, from: raw)
        func resolve(onWall: Bool = false, adult: Bool = true, readOnly: Bool = false) -> DeviceApps {
            DeviceApps(household, wall: onWall, adult: adult, readOnly: readOnly, installed: [.lists, .chores, .photos])
        }
        XCTAssertNil(BuiltInApp(rawValue: "future"))
        XCTAssertTrue(household.contactsEnabled)
        XCTAssertEqual(resolve().active, [.lists])
        XCTAssertEqual(resolve().discoverable, [.chores])
        XCTAssertEqual(resolve().settings, [.lists, .chores])
        XCTAssertTrue(resolve(adult: false).discoverable.isEmpty)
        XCTAssertFalse(resolve(readOnly: true).canManage)
        XCTAssertTrue(resolve(onWall: true).active.isEmpty)
        household.apps?["lists"] = nil
        XCTAssertEqual(resolve().settings, [.chores])
        XCTAssertEqual(resolve().discoverable, [.chores])
        household.apps?["lists"] = false
        XCTAssertTrue(resolve().active.isEmpty)
        household.apps?["lists"] = true
        household.appAccess = ["lists": .board, "photos": .frame]
        XCTAssertEqual(resolve(onWall: true).active, [.lists])
        XCTAssertTrue(resolve(onWall: true).frames)
        XCTAssertTrue(resolve().active.isEmpty)
        XCTAssertFalse(resolve().frames)
        household.appAccess = nil
        XCTAssertTrue(resolve().active.isEmpty)
        XCTAssertTrue(resolve().discoverable.isEmpty)
    }

    func testPrivateListFormPreservesItsTokenAndOmitsUntouchedFields() throws {
        var draft = ListDelivery()
        let form = FamilyListForm.create(name: "Birthday gifts", icon: "gift", isPrivate: true)
        let add = draft.request(form)
        let retry = draft.request(form)
        XCTAssertNotNil(add.command.id)
        XCTAssertEqual(try add.command.json(), try retry.command.json())
        XCTAssertEqual(add.command.operation, .saveList)
        let item = try XCTUnwrap(JSONSerialization.jsonObject(with: add.command.json()) as? [String: Any])
        let fields = try XCTUnwrap(item["form"] as? [String: Any])
        XCTAssertEqual(fields["private"] as? Bool, true)
        XCTAssertNil(fields["list"])
        let edit = draft.request(.change(list: "11570000000000000000000000000002", name: nil, icon: "box", isPrivate: nil))
        XCTAssertNotEqual(edit.command.id, add.command.id)
        let edited = try XCTUnwrap(JSONSerialization.jsonObject(with: edit.command.json()) as? [String: Any])
        let changes = try XCTUnwrap(edited["form"] as? [String: Any])
        XCTAssertEqual(Set(changes.keys), ["action", "list", "icon"])
    }

    func testOneReviewedBookingUsesAFlatEventAndChecksTheWriteReceipt() throws {
        var delivery = EventDelivery()
        let day = try XCTUnwrap(EventStart("2026-12-19"))
        let event = NewEvent(title: "Grooming", starts: day, ends: day, allDay: true, timeZone: nil, repeats: nil, place: nil)
        var draft = EventCreation(new: event, forWhom: ["biscuit"], booking: .init(todo: "groom", revision: "round"))
        let first = delivery.request(draft)
        XCTAssertNotNil(first.command.id)
        XCTAssertEqual(try first.command.json(), try delivery.request(draft).command.json())
        let add = try XCTUnwrap(JSONSerialization.jsonObject(with: first.command.json()) as? [String: Any])
        XCTAssertEqual(add["do"] as? String, "add_event")
        XCTAssertEqual(add["title"] as? String, "Grooming")
        XCTAssertEqual(add["starts"] as? String, "2026-12-19")
        XCTAssertEqual(add["all_day"] as? Bool, true)
        XCTAssertEqual(add["for"] as? [String], ["biscuit"])
        XCTAssertEqual(add["booking"] as? [String: String], ["todo": "groom", "revision": "round"])
        XCTAssertNil(add["new"])
        XCTAssertNil(add["draft"])
        draft.booking = .init(todo: "groom", revision: "next")
        XCTAssertNotEqual(first.command.id, delivery.request(draft).command.id)
        let valid = Data(#"{"event":"e","entry":"entry","write":null}"#.utf8)
        XCTAssertEqual(try CoreJSON.decoder.decode(EventAdded.self, from: valid).event, "e")
        for invalid in [#"{"event":"e","entry":null,"write":null}"#, #"{"event":"e","entry":"entry"}"#,
                        #"{"event":"e","entry":"entry","write":{"event":"another","calendar":"c","calendar_key":"k","link":"l"}}"#] {
            XCTAssertThrowsError(try CoreJSON.decoder.decode(EventAdded.self, from: Data(invalid.utf8)))
        }
    }

    func testTodoFormRetriesTheReviewedVersionAndValidatesTheAddedRow() throws {
        var delivery = TodoDelivery()
        var draft = NewTodo(title: "Plan a surprise", note: "Details", about: ["jo"], isPrivate: true)
        guard case .add(let first) = delivery.request(draft), case .add(let retry) = delivery.request(draft) else {
            return XCTFail("Expected a to-do addition")
        }
        XCTAssertNotNil(first.command.id)
        XCTAssertEqual(try first.command.json(), try retry.command.json())
        let add = try XCTUnwrap(JSONSerialization.jsonObject(with: first.command.json()) as? [String: Any])
        XCTAssertEqual(add["do"] as? String, "add_todo")
        XCTAssertEqual(add["private"] as? Bool, true)
        XCTAssertNil(add["draft"])
        XCTAssertThrowsError(try Command(.addTodo, saves: true, payload: ["id": "other"]).json())
        let mismatch = Data(#"{"id":"a","todo":"b","entry":null}"#.utf8)
        XCTAssertThrowsError(try CoreJSON.decoder.decode(AddedTodo.self, from: mismatch))

        let sheet = TodoSheet(id: "a", title: draft.title, note: draft.note, who: nil, status: "open",
                              showsBefore: nil, gone: false, timing: .none, appointment: nil, about: draft.about,
                              addedBy: nil, due: nil, ticks: [], isPrivate: true, editRevision: "reviewed")
        draft.about = []
        draft.note = nil
        draft.timing = .on(due: try XCTUnwrap(Day("2026-12-19")))
        guard case .edit(let request) = delivery.request(draft, replacing: sheet, keepDone: true) else {
            return XCTFail("Expected a reviewed edit")
        }
        XCTAssertNotEqual(first.command.id, request.command.id)
        let edit = try XCTUnwrap(JSONSerialization.jsonObject(with: request.command.json()) as? [String: Any])
        let change = try XCTUnwrap(edit["change"] as? [String: Any])
        XCTAssertEqual(change["revision"] as? String, "reviewed")
        XCTAssertEqual(change["keep_done"] as? Bool, true)
        XCTAssertTrue(change["note"] is NSNull)
        XCTAssertEqual(change["about"] as? [String], [])
        XCTAssertNil(change["private"])
        XCTAssertNil(change["title"])
    }

    func testLegacyPrivateTodoIsReadableButCannotBeChangedWithoutAReview() throws {
        let old = Data(#"{"id":"t1","title":"Groceries","status":"open","gone":false,"timing":{"way":"none"},"about":[],"ticks":[],"private":true}"#.utf8)
        let sheet = try CoreJSON.decoder.decode(TodoSheet.self, from: old)
        XCTAssertTrue(sheet.isPrivateTodo)
        XCTAssertNil(sheet.editRevision)
        let draft = NewTodo(title: "Groceries and dinner", isPrivate: true)
        var delivery = TodoDelivery()
        guard case .edit(let edit) = delivery.request(draft, replacing: sheet) else { return XCTFail() }
        XCTAssertThrowsError(try edit.command.json()) { error in
            XCTAssertEqual((error as? CoreRefusal)?.code, .recordChanged)
        }
        XCTAssertThrowsError(try TodoSheet.reviewed(sheet.editRevision))
        XCTAssertThrowsError(try TodoSheet.reviewed(""))
    }

    func testFieldsCannotReplaceAnOperationOrItsDeliveryID() throws {
        XCTAssertThrowsError(try Command(.status, ["do": "undo"]).json())
        XCTAssertThrowsError(try Command(.addList, saves: true, ["id": "another"]).json())
        XCTAssertThrowsError(try Command(.status, ["id": "unexpected"]).json())
        XCTAssertThrowsError(try Command(.addList, ["if_access": "override"]).json())
        let guarded = try Command(.addList, saves: true).json(ifAccess: "current")
        XCTAssertEqual((try JSONSerialization.jsonObject(with: guarded) as? [String: String])?["if_access"], "current")
        let label = try JSONSerialization.jsonObject(with: Command(.label, ["id": "age"]).json())
        XCTAssertEqual((label as? [String: String])?["id"], "age")
        let command = Command(.addList, saves: true, ["name": "Rivera jobs"])
        XCTAssertEqual(try command.json(), try command.json())
    }

    func testSuccessRequiresABooleanAndNullHasADifferentMeaningFromAnAbsentEntry() throws {
        XCTAssertThrowsError(try Core.check(Data(#"{"ok":"true"}"#.utf8)))
        XCTAssertThrowsError(try Core.check(Data(#"{"ok":1}"#.utf8)))
        XCTAssertThrowsError(try Core.check(Data(#"{}"#.utf8)))
        XCTAssertThrowsError(try Core.check(Data(#"{"ok":false,"error":"new_refusal","message":"stop"}"#.utf8))) {
            XCTAssertEqual(($0 as? CoreRefusal)?.code, .unknown("new_refusal"))
        }
        for invalid in [#"{"id":"a"}"#, #"{"id":"","entry":null}"#, #"{"id":"a","entry":""}"#] {
            XCTAssertThrowsError(try CoreJSON.decoder.decode(Done.self, from: Data(invalid.utf8)))
        }
        let reply = try CoreJSON.decoder.decode(Done.self, from: Data(#"{"id":"a","entry":null,"future":1}"#.utf8))
        XCTAssertNil(reply.entry)
        XCTAssertEqual(try CoreJSON.decoder.decode(Done.self, from: CoreJSON.encoder.encode(reply)), reply)
    }

    func testCalendarChangesRequireAReceiptAndAKnownVisibility() throws {
        for invalid in [#"{}"#, #"{"entry":" "}"#, #"{"entry":null,"repeated":1}"#] {
            XCTAssertThrowsError(try CoreJSON.decoder.decode(Saved.self, from: Data(invalid.utf8)))
        }
        let local = try CoreJSON.decoder.decode(Saved.self, from: Data(#"{"entry":null,"future":1}"#.utf8))
        XCTAssertNil(local.entry)
        XCTAssertEqual(try CoreJSON.decoder.decode(Saved.self, from: CoreJSON.encoder.encode(local)), local)
        let legacy = Data(#"{"id":"a","sent_here":true,"sender_removed":false}"#.utf8)
        XCTAssertNil(try CoreJSON.decoder.decode(CalendarInfo.self, from: legacy).shownAs)
        let unknown = Data(#"{"id":"a","sent_here":true,"sender_removed":false,"shown_as":"unknown"}"#.utf8)
        XCTAssertThrowsError(try CoreJSON.decoder.decode(CalendarInfo.self, from: unknown))
    }

    private func taskCard(status: String = "pending") throws -> AskProposal {
        let body = """
        {"id":"p","domain":"todo","op":"update","is_additive":false,"confirm_label":"Save",
         "title":"Book grooming","details":[],"payload":{"title":"Book grooming","todo_id":"t","due":null},
         "edit_fields":[{"key":"title","kind":"text","label":"Title"},{"key":"due","kind":"day","label":"Due"}],
         "status":{"state":"\(status)"}}
        """
        return try CoreJSON.decoder.decode(AskProposal.self, from: Data(body.utf8))
    }

    func testAllDayReviewEditsTheLastVisibleDay() throws {
        let data = Data(#"""
        {"id":"p","domain":"calendar","op":"add","is_additive":true,"confirm_label":"Add",
         "title":"Break","details":[],"payload":{"starts":"2026-12-16","ends":"2026-12-19"},
         "edit_fields":[{"key":"ends","kind":"event_time","label":"Ends","last_day":"2026-12-18"}],
         "status":{"state":"pending"}}
        """#.utf8)
        var draft = try XCTUnwrap(AskCardDraft(CoreJSON.decoder.decode(AskProposal.self, from: data)))
        let field = try XCTUnwrap(draft.fields.first)
        XCTAssertEqual(draft[field], "2026-12-18")
        draft[field] = "2026-12-18"
        XCTAssertEqual(String(decoding: try CoreJSON.encoder.encode(XCTUnwrap(draft.edit)), as: UTF8.self), "{}")
        draft[field] = "2026-12-19"
        let json = try CoreJSON.encoder.encode(XCTUnwrap(draft.edit))
        XCTAssertEqual(try JSONSerialization.jsonObject(with: json) as? [String: String], ["last_day": "2026-12-19"])
    }

    func testAskEditorUsesOnlyChangedInputsAndDoesNotReopenAnUnknownState() throws {
        var draft = try XCTUnwrap(AskCardDraft(taskCard()))
        XCTAssertEqual(draft.fields.map(\.key), ["title", "due"])
        XCTAssertEqual(draft[draft.fields[0]], "Book grooming")
        let due = draft.fields[1]
        draft[due] = "2026-02-30"
        XCTAssertNil(draft.edit)
        draft[due] = "2026-02-28"
        let json = try CoreJSON.encoder.encode(XCTUnwrap(draft.edit))
        XCTAssertEqual(try JSONSerialization.jsonObject(with: json) as? [String: String], ["due": "2026-02-28"])
        let other = try taskCard(status: "future")
        XCTAssertFalse(other.status.isPending)
        XCTAssertNil(AskCardDraft(other))
        let items = Data(#"""
        {"id":"l","domain":"list","op":"add_items","is_additive":true,"confirm_label":"Add item",
         "title":"Groceries","details":[],"payload":{"items":["Pears, ripe"]},
         "edit_fields":[{"key":"items","kind":"items","label":"Items"}],"status":{"state":"pending"}}
        """#.utf8)
        var groceries = try XCTUnwrap(AskCardDraft(CoreJSON.decoder.decode(AskProposal.self, from: items)))
        XCTAssertEqual(String(decoding: try CoreJSON.encoder.encode(XCTUnwrap(groceries.edit)), as: UTF8.self), "{}")
        let field = groceries.fields[0]
        groceries[field] = "Apples, Milk\n Bread"
        let addition = try CoreJSON.encoder.encode(XCTUnwrap(groceries.edit))
        XCTAssertEqual(try JSONSerialization.jsonObject(with: addition) as? [String: [String]], ["items": ["Apples", "Milk", "Bread"]])
    }

    private actor ModelRunner: CoreRunner {
        nonisolated let folder: URL? = nil
        var deliveries: [Data] = []
        var replies: [String]
        init(_ replies: [String]) { self.replies = replies }
        func run(_ json: Data) async -> Data {
            deliveries.append(json)
            return Data(replies.removeFirst().utf8)
        }
    }

    func testModelSettingRequiresAReceiptAndPreservesTheSelectionAndPerson() async throws {
        let runner = ModelRunner([
            #"{"ok":true,"model":{"kind":"on_device","file":"Choice.gguf","thinking":"short"}}"#,
            #"{"ok":true,"model":null}"#,
            #"{"ok":true,"model":{"kind":"on_device","file":"Other.gguf"}}"#,
            #"{"ok":true}"#,
            #"{"ok":true,"policy":{"mode":"confirm_all"}}"#,
        ])
        let core = Core(runner: runner, accessRevision: "reviewed")
        let choice = AskModelChoice.onDevice(file: "Choice.gguf", thinking: .short)
        let saved = try await core.setAskModel(choice, replacing: nil)
        XCTAssertEqual(saved, choice)
        let cleared = try await core.setAskModel(nil, replacing: saved)
        XCTAssertNil(cleared)
        do {
            try await core.setAskModel(choice, replacing: nil)
            XCTFail("The wrong file must not authorize cleanup")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .unreadable) }
        do {
            try await core.setAskModel(nil, replacing: saved)
            XCTFail("A missing model field is not a cleared selection")
        } catch { XCTAssertTrue(error is DecodingError) }
        do {
            try await core.setAskChangesPolicy(.autoAdd)
            XCTFail("The selected policy wasn't returned")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .unreadable) }
        let deliveries = await runner.deliveries
        let requests = try deliveries.map { try XCTUnwrap(JSONSerialization.jsonObject(with: $0) as? [String: Any]) }
        XCTAssertTrue(requests.allSatisfy { $0["if_access"] as? String == "reviewed" && $0["id"] == nil })
        XCTAssertTrue(requests[0]["if_model"] is NSNull)
        XCTAssertTrue(requests[1]["model"] is NSNull)
        XCTAssertEqual((requests[1]["if_model"] as? [String: String])?["file"], "Choice.gguf")
    }

    func testATestOfAnAskModelNeedsARecognisedStateAndElapsedTime() throws {
        func seconds(_ reply: String) throws -> Double? {
            try CoreJSON.decoder.decode(AskModelTestResult.self, from: Data(reply.utf8)).seconds
        }
        XCTAssertNil(try seconds(#"{"state":"working"}"#))
        XCTAssertEqual(try seconds(#"{"state":"done","seconds":1.2}"#), 1.2)
        XCTAssertThrowsError(try seconds(#"{"state":"done"}"#))
        XCTAssertThrowsError(try seconds(#"{"state":"done","seconds":-1}"#))
        XCTAssertThrowsError(try seconds(#"{"state":"unknown"}"#))
    }

    func testOnlySupersededModelFilesAreRetiredAfterTheReplacementIsHere() throws {
        let files = FileManager.default
        let folder = files.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? files.removeItem(at: folder) }
        for name in ["First.gguf", "Second.gguf", "More.gguf.resume", "More.gguf.checking", "Notes"] {
            try Data([1, 2]).write(to: folder.appendingPathComponent(name))
        }
        try files.createDirectory(at: folder.appendingPathComponent("Folder.gguf"), withIntermediateDirectories: false)
        try files.createSymbolicLink(at: folder.appendingPathComponent("Alias.gguf"), withDestinationURL: folder.appendingPathComponent("Notes"))
        XCTAssertTrue(try AskModelFiles.superseded(in: folder, keeping: "Absent.gguf", bytes: 2).isEmpty)
        XCTAssertTrue(try AskModelFiles.superseded(in: folder, keeping: "Second.gguf", bytes: 3).isEmpty)
        let remove = try AskModelFiles.superseded(in: folder, keeping: "Second.gguf", bytes: 2)
        XCTAssertEqual(remove.map(\.lastPathComponent), ["First.gguf"])
    }

    private actor CardRunner: CoreRunner {
        nonisolated let folder: URL? = nil
        var deliveries: [Data] = []
        func run(_ json: Data) async -> Data {
            deliveries.append(json)
            let status = deliveries.count == 1
                ? #"{"state":"applied","entry_id":"saved","auto":false}"#
                : #"{"state":"undone"}"#
            let body = """
            {"ok":true,"proposal":{"id":"p","domain":"todo","op":"update","is_additive":false,"confirm_label":"Save",
             "title":"Book grooming","details":[],"payload":{},"status":\(status)},
             "done":{"id":"t","entry":"saved","repeated":false},"undoes":"undo"}
            """
            return Data(body.utf8)
        }
    }

    func testAskConfirmAndUndoCarryTheReviewedAccessAndCheckTheReceipt() async throws {
        let runner = CardRunner()
        let core = Core(runner: runner, accessRevision: "personal")
        let card = try await core.askConfirmProposal(
            chat: "c", message: "m", proposal: "p", today: XCTUnwrap(Day("2026-11-24"))
        )
        let wrong = Done(id: "t", entry: "another")
        XCTAssertThrowsError(try AskConfirmation(proposal: card, done: wrong).checked("p"))
        let receipt = AskConfirmation(proposal: card, done: Done(id: "t", entry: "saved"))
        XCTAssertThrowsError(try receipt.checked("another"))
        XCTAssertEqual(try receipt.checked("p"), card)
        let undone = try await core.askUndoProposal(chat: "c", message: "m", proposal: "p")
        XCTAssertEqual(undone.status, .undone)
        let deliveries = await runner.deliveries
        let requests = try deliveries.map { try XCTUnwrap(JSONSerialization.jsonObject(with: $0) as? [String: Any]) }
        XCTAssertEqual(requests.compactMap { $0["do"] as? String }, ["ask_confirm_proposal", "ask_undo_proposal"])
        XCTAssertEqual(Set(requests.compactMap { $0["id"] as? String }).count, 2)
        XCTAssertEqual(requests.compactMap { $0["if_access"] as? String }, ["personal", "personal"])
    }

    func testTownIsCoarseAndTurningWeatherOffKeepsTheHouseholdUnit() throws {
        let city = WeatherPlaceResult(
            id: "town", name: "Chicago", region: "IL", country: nil, latitude: 41.8781, longitude: -87.6298
        )
        let town = HouseholdSetting.town(city, defaultUnit: "f")
        func fields(_ setting: HouseholdSetting, unit: String?) throws -> [String: Any] {
            let request = CoreRequest<Done>.setHousehold(change: setting.patch(currentUnit: unit))
            let item = try XCTUnwrap(JSONSerialization.jsonObject(with: request.command.json()) as? [String: Any])
            return try XCTUnwrap(item["change"] as? [String: Any])
        }
        let expected = ["weather_place": "Chicago, IL", "weather_lat": "41.88", "weather_lon": "-87.63"]
        XCTAssertEqual(try fields(town, unit: "c") as? [String: String], expected)
        XCTAssertEqual(try fields(town, unit: nil)["weather_unit"] as? String, "f")
        let cleared = try fields(.weatherOff, unit: "c")
        XCTAssertEqual(Set(cleared.keys), Set(expected.keys))
        XCTAssertTrue(cleared.values.allSatisfy { $0 is NSNull })
    }

    @MainActor
    func testHouseholdEditorKeepsTheRequestAfterAnUnrelatedReply() async throws {
        // The runner reports a saved member, not the requested household row.
        let runner = SetupRunner()
        let store = HomeStore(runner: runner, preview: true)
        let editor = HouseholdEditor()
        for day in ["sunday", "sunday", "monday"] {
            let saved = await editor.save(.weekStarts(day), in: store)
            XCTAssertFalse(saved)
            XCTAssertNotNil(editor.failure)
            XCTAssertFalse(editor.saving)
        }
        let deliveries = await runner.deliveries
        let requests = try deliveries.map { try XCTUnwrap(JSONSerialization.jsonObject(with: $0) as? [String: Any]) }
        let ids = requests.filter { $0["do"] as? String == "set_household" }.compactMap { $0["id"] as? String }
        guard ids.count == 3 else { return XCTFail("Expected three household deliveries") }
        XCTAssertEqual(ids[0], ids[1])
        XCTAssertNotEqual(ids[0], ids[2])
    }

    @MainActor
    func testGuidedReceiptsStayWithTheReviewedSubjects() async throws {
        let runner = SetupRunner()
        let store = HomeStore(runner: runner, preview: true)
        let delivery = QuestionDelivery()
        let nora = WhomChoice(id: "n", name: "Nora")
        let revision = String(repeating: "a", count: 64)
        var card = GuidedQuestion(id: "pediatrician", ask: "Who's Nora's doctor?", answer: "provider",
                                  no: "No doctor yet", hint: nil, choices: [], job: "doctor",
                                  subjects: [nora], noAction: .recordNone, revision: revision)
        try card.check()
        XCTAssertEqual(card.visibleChoices(chosen: ["e"]), [nora])
        XCTAssertTrue(card.visibleChoices(chosen: ["n"]).isEmpty)
        XCTAssertNil(HomeQuestions.providerAnswer(existing: "clinic", name: "", choices: card.targets, chosen: ["e"]))
        let names = HomeQuestions.forWhom(card, chosen: ["n"])
        XCTAssertEqual(HomeQuestions.filedLine("River Clinic", card, whose: names), "River Clinic, Nora's doctor")
        let answer = try XCTUnwrap(HomeQuestions.providerAnswer(existing: "clinic", name: "", choices: card.targets, chosen: ["n"]))
        for _ in 0..<2 {
            do {
                _ = try await delivery.save(answer, for: card, in: store)
                XCTFail("A member receipt cannot confirm a different clinic")
            } catch let refusal as CoreRefusal {
                XCTAssertEqual(refusal.code, .unreadable)
            }
        }
        var selection = QuestionSelection()
        selection.refresh(card)
        let eli = WhomChoice(id: "e", name: "Eli")
        card.subjects = [nora, eli]
        selection.refresh(card)
        XCTAssertEqual(selection.chosen, ["n"])
        XCTAssertThrowsError(try card.check(), "Two subjects need visible choices")
        selection.toggle("e")
        selection.toggle("n")
        selection.refresh(card)
        XCTAssertEqual(selection.chosen, ["e"])
        card.subjects = [nora]
        selection.refresh(card)
        XCTAssertTrue(selection.chosen.isEmpty)
        XCTAssertEqual(card.visibleChoices(chosen: selection.chosen), [nora])
        card.noAction = .completeList
        XCTAssertThrowsError(try card.check())
        card.noAction = .recordNone
        card.subjects = [nora, nora]
        XCTAssertThrowsError(try card.check())
        card.subjects = [nora]
        card.revision = "stale"
        XCTAssertThrowsError(try card.check())
        let electricity = GuidedQuestion(id: "electricity", ask: "Who's your electricity with?", answer: "provider",
                                         no: "Not sure", hint: nil, choices: [], job: "electricity", subjects: [],
                                         noAction: .dismiss, revision: revision)
        var visit = QuestionVisit()
        let cards: [HomeQuestionCard] = [.core(electricity), .moreAnimals]
        visit.hold(cards[0], among: cards, active: true)
        XCTAssertEqual(visit.visible([.moreAnimals]), cards)
        visit.finish(cards[0])
        XCTAssertEqual(visit.visible(cards), [.moreAnimals])
        let saved = try await delivery.decline(.core(electricity), in: store)
        XCTAssertFalse(saved)
        let deliveries = await runner.deliveries
        guard deliveries.count == 2 else { return XCTFail("Only the two clinic attempts should reach the runner") }
        XCTAssertEqual(deliveries[0], deliveries[1])
        let object = try XCTUnwrap(JSONSerialization.jsonObject(with: deliveries[0]) as? [String: Any])
        XCTAssertEqual(object["revision"] as? String, revision)
        XCTAssertEqual((object["answer"] as? [String: Any])?["for_whom"] as? [String], ["n"])
    }

    private actor SetupRunner: CoreRunner {
        nonisolated let folder: URL? = nil
        var deliveries: [Data] = []

        func run(_ json: Data) async -> Data {
            deliveries.append(json)
            return Data(#"{"ok":true,"id":"member","entry":"saved"}"#.utf8)
        }
    }

    func testAddFormOffersOnlyCurrentDetailsAndLinksTheSpecifiedProvider() async throws {
        let preview = Core(runner: PreviewRunner())
        let fields = try await preview.detailsFor(.appliance, kind: "fridge")
        XCTAssertEqual(fields.map(\.id), ["has_water_filter"])
        let fridge = NewEntity(name: "Kitchen fridge", fields: .appliance(ApplianceFields(kind: .set("fridge"))))
        let add = CoreRequest<Done>.addEntity(entity: fridge, with: AddedWith(details: ["has_water_filter": .bool(false)]))
        let data = try add.command.json()
        let json = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        let details = try XCTUnwrap((json["with"] as? [String: Any])?["details"] as? [String: Bool])
        XCTAssertEqual(details, ["has_water_filter": false])

        let runner = SetupRunner()
        let core = Core(runner: runner)
        do {
            _ = try await core.addUses(provider: "clinic", entities: ["nora", nil], job: "doctor", token: "same")
            XCTFail("A different row cannot confirm this link")
        } catch let refusal as CoreRefusal {
            XCTAssertEqual(refusal.code, .unreadable)
        }
        let deliveries = await runner.deliveries
        let linked = try XCTUnwrap(deliveries.first)
        let request = try XCTUnwrap(JSONSerialization.jsonObject(with: linked) as? [String: Any])
        XCTAssertEqual(request["id"] as? String, "same")
        XCTAssertEqual(request["provider"] as? String, "clinic")
        XCTAssertEqual(request["entities"] as? [String?], ["nora", nil])
    }

    func testSetupRetriesReuseTheMemberTokenAndOrdinaryEditsGetFreshIDs() async throws {
        let runner = SetupRunner()
        let core = Core(runner: runner)
        let pet = NewEntity(name: "Biscuit", fields: .animal(AnimalFields(kind: .set("dog"))))
        let edit = EntityChange(picture: .set("animal-03"))
        for _ in 0..<2 {
            _ = try await core.addEntity(pet, token: "setup-add-biscuit")
            _ = try await core.changeEntity("me", edit, token: "setup-me-sam")
        }
        _ = try await core.addEntity(pet)
        _ = try await core.changeEntity("me", edit)
        let deliveries = await runner.deliveries
        let requests = try deliveries.map { try XCTUnwrap(JSONSerialization.jsonObject(with: $0) as? [String: Any]) }
        guard requests.count == 6 else { return XCTFail("Expected six deliveries") }
        for i in 0..<2 {
            let first = requests[i]
            XCTAssertEqual(first["do"] as? String, i == 0 ? "add_entity" : "change_entity")
            XCTAssertEqual(first["id"] as? String, i == 0 ? "setup-add-biscuit" : "setup-me-sam")
            XCTAssertNil(first["with"])
            XCTAssertEqual(first as NSDictionary, requests[i + 2] as NSDictionary)
            var ordinary = requests[i + 4]
            let fresh = try XCTUnwrap(ordinary.updateValue(try XCTUnwrap(first["id"] as? String), forKey: "id") as? String)
            XCTAssertFalse(fresh.isEmpty)
            XCTAssertNotEqual(fresh, first["id"] as? String)
            XCTAssertEqual(first as NSDictionary, ordinary as NSDictionary)
        }
    }
}
