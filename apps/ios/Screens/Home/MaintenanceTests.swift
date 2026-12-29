import XCTest
@testable import Homefellow

final class MaintenanceTests: XCTestCase {
    func testCompletingRemindersNeedsAnExactVisitAndAnExplicitSelection() throws {
        let today = try XCTUnwrap(Day("2026-11-30"))
        let filter = ServiceReminder(id: "air", title: "Change upstairs filter", every: try XCTUnwrap(Length("P3M")),
                                     due: today, earliest: today)
        var form = ServiceForm()
        form.work = ["filter"]
        form.date = DateDraft(PartialDate("2026-11"))
        XCTAssertTrue(form.available([filter], today: today).isEmpty)
        form.date = DateDraft(PartialDate("2026-11-29"))
        XCTAssertFalse(form.showsReminders([filter], today: today))
        form.date = DateDraft(PartialDate("2026-11-30"))
        XCTAssertEqual(form.available([filter], today: today), [filter])
        XCTAssertNil(form.draft(correcting: false, today: today)?.complete)
        form.selected.insert(filter)
        let saved = try XCTUnwrap(form.draft(correcting: false, today: today))
        let encoded = try CoreJSON.encoder.encode(saved)
        XCTAssertEqual(try CoreJSON.decoder.decode(ServiceDraft.self, from: encoded).complete, [filter])
        XCTAssertNil(form.draft(correcting: true, today: today)?.complete)
        XCTAssertEqual(filter.next(after: today), Day("2027-02-28"))
        form.date = DateDraft(year: 2026)
        XCTAssertTrue(form.selected.isEmpty)
        XCTAssertNil(form.draft(correcting: false, today: today)?.complete)
    }

    func testGroomingReminderStaysClearedWhenTheExactDateReturns() throws {
        let today = try XCTUnwrap(Day("2026-11-30"))
        let grooming = ServiceReminder(id: "grooming", title: "Take Biscuit to the groomer",
                                       every: try XCTUnwrap(Length("P8W")), due: today, earliest: nil)
        var form = ServiceForm()
        form.work = ["grooming"]
        let exact = DateDraft(month: 11, day: 30, year: 2026)
        form.date = exact
        form.selected.insert(grooming)
        XCTAssertEqual(form.draft(correcting: false, today: today)?.complete, [grooming])
        form.date = ServiceForm.previousMonth(today)
        XCTAssertTrue(form.available([grooming], today: today).isEmpty)
        let month = try XCTUnwrap(form.draft(correcting: false, today: today))
        XCTAssertEqual(month.on, PartialDate("2026-10"))
        XCTAssertNil(month.complete)
        form.date = exact
        XCTAssertEqual(form.available([grooming], today: today), [grooming])
        XCTAssertTrue(form.selected.isEmpty)
        XCTAssertNil(form.draft(correcting: false, today: today)?.complete)
    }

    @MainActor
    func testCareCanBeLoggedWithoutEquipmentFields() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let pet = try XCTUnwrap(store.lists.animals.first { $0.name == "Biscuit" })
        let today = store.today
        let editor = VisitEditor()
        await editor.open(pet.id, store: store)
        editor.form.work = ["vet_visit"]
        editor.form.date = DateDraft(month: today.month, day: today.day, year: today.year)
        let receipt = await editor.save(removing: false, pet: true, store: store, describe: { _ in nil })
        XCTAssertEqual(receipt?.message, "Care saved")
        let page = try await store.read { try await $0.entityPage(pet.id, today: today) }
        let history = try XCTUnwrap(page.service)
        let visit = try XCTUnwrap(history.records.first)
        XCTAssertEqual(history.label(visit.work), "Vet visit")
        XCTAssertEqual(visit.on?.description, today.description)
        XCTAssertNil(visit.odometer)
        XCTAssertNil(visit.unit)
    }

    @MainActor
    func testOneVisitCanRecordTwoJobsWithOnlyAMonth() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let car = try XCTUnwrap(store.lists.vehicles.first { $0.kind == "car" })
        let today = store.today
        let editor = VisitEditor()
        await editor.open(car.id, store: store)
        XCTAssertFalse(editor.canSave(today: today))
        editor.form.work = ["oil_change", "tire_rotation"]
        XCTAssertFalse(editor.canSave(today: today))
        editor.form.date = ServiceForm.previousMonth(today)
        XCTAssertTrue(editor.canSave(today: today))
        let month = try XCTUnwrap(editor.form.date.date(.partial))
        let receipt = await editor.save(removing: false, pet: false, store: store, describe: { _ in nil })
        XCTAssertNotNil(receipt?.entry)
        let page = try await store.read { try await $0.entityPage(car.id, today: today) }
        let history = try XCTUnwrap(page.service)
        XCTAssertEqual(history.records.map(\.work).sorted(), ["oil_change", "tire_rotation"])
        for record in history.records {
            XCTAssertEqual(record.on, month)
            XCTAssertNil(record.on?.day)
        }
        XCTAssertEqual(history.repeatable().map(\.work).sorted(), ["oil_change", "tire_rotation"])
    }

    func testRepeatOnlyCarriesAvailableWork() {
        let retired = ServiceRecord(id: "old", work: "water_filter", on: nil, odometer: nil, unit: nil, note: nil)
        let prior = ServiceRecord(id: "prior", work: "service", on: nil, odometer: 5000, unit: "km", note: "Old visit")
        let history = ServiceHistory(options: [Choice(id: "service", label: "Routine service")], records: [retired, prior, prior])
        XCTAssertEqual(history.repeatable().map(\.id), ["prior"])
        let edit = ServiceEdit(repeatWork: prior.work)
        XCTAssertNil(edit.record)
        XCTAssertEqual(edit.form.work, ["service"])
        XCTAssertTrue(edit.form.note.isEmpty)
        XCTAssertTrue(edit.form.reading.isEmpty)
        XCTAssertNil(edit.form.date.date(.partial))
    }


    func testIncompleteVisitKeepsThePrecisionOfTheAnswer() throws {
        let today = try XCTUnwrap(Day("2026-01-05"))
        var form = ServiceForm()
        form.work = ["tire_rotation", "oil_change"]
        XCTAssertNil(form.draft(correcting: false, today: today))
        form.date = ServiceForm.previousMonth(today)
        let draft = try XCTUnwrap(form.draft(correcting: false, today: today))
        XCTAssertEqual(draft.on?.description, "2025-12")
        XCTAssertNil(draft.odometer)
        XCTAssertNil(draft.unit)
        XCTAssertEqual(draft.work, ["oil_change", "tire_rotation"])
        form.date = DateDraft(year: 2023)
        XCTAssertEqual(form.draft(correcting: false, today: today)?.on?.description, "2023")
        form.date = DateDraft(month: 2, year: 2026)
        XCTAssertNil(form.draft(correcting: false, today: today))
        form.date = DateDraft()
        form.reading = "43900"
        form.unit = "km"
        let distance = try XCTUnwrap(form.draft(correcting: false, today: today))
        XCTAssertNil(distance.on)
        XCTAssertEqual(distance.odometer, 43900)
        XCTAssertEqual(distance.unit, "km")
        form.reading = "12mi"
        XCTAssertNil(form.draft(correcting: false, today: today))
        form.reading = ""
        form.work = ["other"]
        form.note = "  Changed a headlight  "
        XCTAssertEqual(form.draft(correcting: false, today: today)?.note, "Changed a headlight")
    }

    func testSupplyKeepsTheCorrectWorkAndDatePrecision() throws {
        let data = Data(#"{"detail":"filter_size","label":"Air filter","location_detail":"filter_location","work":"filter","item":"Air filter 16x25x1"}"#.utf8)
        let part = try CoreJSON.decoder.decode(HouseholdSupply.self, from: data)
        XCTAssertEqual(part.locationDetail, "filter_location")
        let hit = Found(id: "a", name: "Furnace", matched: "Air filter · 16x25x1", entityType: .appliance,
                        kind: "furnace", gone: false, score: 85)
        XCTAssertEqual(HomeSearch.line(hit, kindLabel: "Furnace", location: "Attic"), "Attic · Air filter · 16x25x1")
        func record(_ work: String, _ on: String?) -> ServiceRecord {
            ServiceRecord(id: work, work: work, on: on.flatMap(PartialDate.init), odometer: nil, unit: nil, note: "Private")
        }
        let history = ServiceHistory(options: [Choice(id: "filter", label: "Air filter"), Choice(id: "repair", label: "Repair")],
                                     records: [record("repair", "2026-12-01"), record("filter", "2026-08")])
        XCTAssertEqual(history.repeatable(excluding: [part]).map(\.work), ["repair"])
        XCTAssertEqual(part.lastChange(in: history), "Last changed · August 2026")
        XCTAssertEqual(part.lastChange(in: ServiceHistory(options: [], records: [record("filter", nil)])), "Change recorded · Date unknown")
        XCTAssertNil(part.lastChange(in: ServiceHistory(options: [], records: [record("repair", nil)])))
    }

    func testVehicleReadingBelongsToItsOwnVisitEvenAfterAnotherJob() {
        let inspection = ServiceRecord(id: "1", work: "inspection", on: PartialDate("2026-04"), odometer: nil, unit: nil, note: nil)
        let newer = ServiceRecord(id: "2", work: "oil_change", on: PartialDate("2026"), odometer: nil, unit: nil, note: "Top up")
        let older = ServiceRecord(id: "3", work: "oil_change", on: PartialDate("2025-03"), odometer: 42000, unit: "km", note: nil)
        let undated = ServiceRecord(id: "4", work: "tires", on: nil, odometer: 0, unit: "mi", note: nil)
        let history = ServiceHistory(options: [], records: [inspection, newer, older, undated])
        XCTAssertEqual(history.vehicleHighlights, [inspection, newer, older])
        XCTAssertEqual(inspection.summary, "April 2026")
        XCTAssertEqual(older.summary, "March 2025 · \(42000.formatted()) km")
        XCTAssertEqual(undated.summary, "Date unknown · 0 mi")
        XCTAssertEqual(ServiceHistory(options: [], records: [older, undated]).vehicleHighlights, [older, undated])
        XCTAssertEqual(ServiceHistory(options: [], records: [inspection, undated]).vehicleHighlights, [inspection, undated])
        XCTAssertEqual(ServiceHistory(options: [], records: []).vehicleHighlights, [])
        let form = ServiceEdit(record: older).form
        XCTAssertEqual(form.draft(correcting: true, today: Day("2026-12-16")!)?.on, older.on)
        XCTAssertEqual(form.unit, "km")
        XCTAssertEqual(form.reading, "42000")
    }

    func testMostRecentPerJobStillHasEveryVisit() {
        let records = ["oil_change", "oil_change", "brakes", "tire_rotation", "alignment"].enumerated().map { index, job in
            ServiceRecord(id: String(index), work: job, on: nil, odometer: 58000 - index, unit: "mi", note: nil)
        }
        let history = ServiceHistory(options: [], records: records)
        XCTAssertEqual(history.highlights.map(\.id), ["0", "2", "3"])
        XCTAssertEqual(history.vehicleHighlights, history.highlights)
        XCTAssertEqual(history.records.count, 5)
    }

    @MainActor
    func testRegistrationPreviewsTheExistingRule() throws {
        XCTAssertNil(HomeDetailValue.clear.registrationExpiry)
        for value in ["2028", "2028-02", "2028-02-02"] {
            let expires = try XCTUnwrap(PartialDate(value))
            XCTAssertEqual(HomeDetailValue.partial(expires).registrationExpiry, expires)
        }
        let existing = try XCTUnwrap(Day("2028-02-02"))
        XCTAssertEqual(HomeDetailValue.day(existing).registrationExpiry, PartialDate("2028-02-02"))
    }

    func testSummariesAndMechanicsFollowTheSelectedVehicle() {
        var lists = HomeLists.empty
        let a = EntitySummary(id: "a", name: "The Pilot", picture: nil, kind: "car", kindLabel: "Car",
                              entityType: .vehicle, make: "Honda", model: "Pilot")
        let b = EntitySummary(id: "b", name: "Blue", picture: nil, kind: "car", kindLabel: "Car", entityType: .vehicle)
        let bike = EntitySummary(id: "bike", name: "Bike", picture: nil, kind: "bicycle", kindLabel: "Bicycle", entityType: .vehicle)
        lists.vehicles = [a, b, bike]
        lists.providers = [EntitySummary(id: "shop", name: "Auto", picture: nil, kind: "mechanic", kindLabel: "Mechanic",
                                         entityType: .provider, jobs: [Job(id: "j", other: "a", otherName: a.name, job: "mechanic", jobLabel: "Mechanic")])]
        let area = HouseholdArea.vehicles
        XCTAssertEqual(area.savedLabel([a, lists.providers[0]]), "1 car · 1 mechanic")
        XCTAssertEqual(area.savedLabel(area.records(in: lists)), "3 vehicles · 1 mechanic")
        var older = a
        older.year = 2018
        var newer = a
        newer.year = 2022
        XCTAssertEqual(area.summary([older, newer]), "Honda Pilot (2018) · Honda Pilot (2022)")
        XCTAssertEqual(area.summary([a, b]), "Honda Pilot · Blue")
        XCTAssertEqual(area.summary([a, b, bike]), "Car · Bicycle")
        XCTAssertEqual(area.suggestions(in: lists).filter { $0.kind.id == "mechanic" }.map(\.label), ["Blue's mechanic"])
        XCTAssertFalse(HouseholdArea.pets.suggestions(in: lists).contains { $0.kind.id == "vet" })
        let fridge = EntitySummary(id: "f", name: "The fridge", picture: nil, kind: "fridge", kindLabel: "Fridge",
                                   entityType: .appliance, make: "LG")
        XCTAssertEqual(HouseholdArea.kitchen.summary([fridge]), "LG fridge")
    }
}
