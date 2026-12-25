import XCTest
@testable import Homefellow

/// A page's words and parts (PageLogic.swift), on the invented Riveras and their things.
@MainActor
final class PageLogicTests: XCTestCase {
    func testPageEditEncodesChangedFieldsTogetherAndFailsClosed() throws {
        let edit = try HomeEditing.edit(revision: "opened", type: .appliance,
                                        changes: [("make", .text("GE")), ("water_filter_model", .clear), ("has_water_filter", .yesNo(false))],
                                        name: "Fridge", addNames: ["Kitchen"])
        let body = try XCTUnwrap(JSONSerialization.jsonObject(with: CoreJSON.encoder.encode(edit)) as? [String: Any])
        XCTAssertEqual(body["revision"] as? String, "opened")
        XCTAssertEqual(body["add_names"] as? [String], ["Kitchen"])
        XCTAssertNil(body["colour"])
        let details = try XCTUnwrap(body["details"] as? [String: Any])
        XCTAssertTrue(details["water_filter_model"] is NSNull)
        XCTAssertEqual(details["has_water_filter"] as? Bool, false)
        let change = try XCTUnwrap(body["change"] as? [String: Any])
        XCTAssertEqual(change["name"] as? String, "Fridge")
        XCTAssertNil(change["picture"])
        XCTAssertEqual((change["fields"] as? [String: Any])?["make"] as? String, "GE")
        XCTAssertThrowsError(try HomeEditing.edit(revision: "opened", type: .vehicle,
                                                  changes: [("make", .text("Honda")), ("year", .text("bad"))]))
    }

    private let today = Day(year: 2026, month: 11, day: 25)!

    func testHouseholdEditorsUseFieldChoicesAndAllowFutureRenewals() {
        let options = [Choice(id: "gas", label: "Gas"), Choice(id: "electric", label: "Electric")]
        let fuel = ShownDetail(id: "fuel", label: "Fuel", value: .text("gas"), valueLabel: "Gas", valueKind: "choice", choices: options)
        XCTAssertEqual(HomeDetails.choices(for: fuel, type: .appliance).map(\.id), ["gas", "electric"])
        let coverage = ShownDetail(id: "coverage_type", label: "Coverage", value: .null, valueLabel: nil,
                                   valueKind: "choice", choices: [Choice(id: "health_insurance", label: "Health")])
        XCTAssertEqual(HomeDetails.choices(for: coverage, type: .provider).map(\.id), ["health_insurance"])
        let day = Day("2026-12-17")!
        XCTAssertTrue(HomeDetails.partialYears(for: "policy_renews", today: day).contains(2027))
        XCTAssertFalse(HomeDetails.partialYears(for: "installed", today: day).contains(2027))
        XCTAssertTrue(HomeDetails.partialYears(for: "policy_renews", today: day, selected: 2040).contains(2040))
        var field = HomeDetailValue.clear
        XCTAssertNil(field.answer)
        field.answer = false
        XCTAssertEqual(field, .yesNo(false))
        field.answer = nil
        XCTAssertEqual(field, .clear)
    }

    func testOnlyVisibleSupplyRowsReplaceFactsAndKeepTheRoomAndOtherDetails() {
        var unit = page(.appliance, columns: [("location", .text("Basement"), nil)],
                        typed: [("filter_size", .text("16 × 25 × 1")), ("filter_location", .text("Hall closet")), ("fuel", .text("Gas"))])
        unit.supplies = [HouseholdSupply(detail: "filter_size", label: "Air filter", locationDetail: "filter_location", work: "filter", item: "Air filter 16 × 25 × 1")]
        let visible = PageFacts.supplies(on: unit, editable: true)
        XCTAssertEqual(visible.count, 1)
        XCTAssertEqual(PageFacts.groups(unit, featuring: visible).flatMap(\.facts).map(\.value), ["Basement", "Gas"])
        XCTAssertTrue(PageFacts.supplies(on: unit, editable: false).isEmpty)
        XCTAssertEqual(PageFacts.groups(unit).flatMap(\.facts).count, 4)
        var partial = page(.appliance, typed: [("filter_location", .text("Hall closet"))])
        partial.supplies = unit.supplies
        XCTAssertTrue(PageFacts.supplies(on: partial, editable: true).isEmpty)
        XCTAssertEqual(PageFacts.groups(partial).flatMap(\.facts).first?.value, "Hall closet")
    }

    func testCarSuggestsOnlyTheFirstUnknownIdentityField() {
        let fields: [(String, CoreValue, String?)] = [
            ("kind", .text("car"), "Car"), ("year", .number(2020), nil), ("model", .null, nil), ("make", .null, nil)
        ]
        let car = page(.vehicle, columns: fields)
        XCTAssertTrue(PageFacts.lookupFirst(car))
        XCTAssertEqual(PageFacts.nextCarField(car)?.id, "make")
        let honda = page(.vehicle, columns: Array(fields.dropLast()) + [("make", .text("Honda"), nil)])
        XCTAssertEqual(PageFacts.nextCarField(honda)?.id, "model")
        XCTAssertEqual(PageSummary.line(honda, today: today), "2020 Honda.")
        let sold = page(.vehicle, columns: fields, left: Left(on: nil, why: "sold"))
        XCTAssertFalse(PageFacts.lookupFirst(sold))
        XCTAssertNil(PageFacts.nextCarField(sold))
        XCTAssertNil(PageFacts.nextCarField(page(.vehicle, columns: [("kind", .text("bicycle"), "Bike"), ("make", .null, nil)])))
    }

    func testApplianceIdentityAndOilPreferenceAreEasyToFind() {
        let fields: [(String, CoreValue, String?)] = [("kind", .text("oven"), "Oven"), ("make", .text("Samsung"), nil),
                                                    ("location", .null, nil)]
        let oven = page(.appliance, columns: fields + [("model", .null, nil)])
        XCTAssertEqual(PageFacts.appliancePrompt(oven, featuring: [])?.detail.id, "model")
        let complete = page(.appliance, columns: fields + [("model", .text("001-A"), nil)])
        XCTAssertEqual(PageSummary.line(complete, today: today), "Samsung, model 001-A.")
        XCTAssertEqual(PageFacts.appliancePrompt(complete, featuring: [])?.detail.id, "location")
        let gone = page(.appliance, columns: fields, left: Left(on: nil, why: nil))
        XCTAssertNil(PageFacts.appliancePrompt(gone, featuring: []))
        var car = page(.vehicle, columns: [("kind", .text("car"), "Car")], typed: [("oil_change_every", .text("P90D"))])
        XCTAssertNil(PageFacts.oilInterval(car))
        XCTAssertTrue(PageFacts.groups(car).flatMap(\.facts).contains { $0.value.contains("90") })
        car.service = ServiceHistory(options: [Choice(id: "oil_change", label: "Oil change")], records: [])
        XCTAssertEqual(PageFacts.oilInterval(car)?.id, "oil_change_every")
        XCTAssertFalse(PageFacts.groups(car).flatMap(\.facts).contains { $0.value.contains("90") })
    }

    func testLocationShortcutOnlyWhenNoPartIsAlreadyPrompting() {
        let dryer = page(.appliance, name: "Dryer", columns: [("kind", .text("dryer"), "Dryer"), ("location", .null, nil)])
        XCTAssertNil(PageSummary.line(dryer, today: today))
        let named = page(.appliance, name: "Upstairs", columns: [("kind", .text("dryer"), "Dryer")])
        XCTAssertEqual(PageSummary.line(named, today: today), "Dryer.")
        XCTAssertEqual(PageFacts.appliancePrompt(dryer, featuring: [])?.detail.id, "location")
        let part = HouseholdSupply(detail: "filter_size", label: "Air filter", locationDetail: "filter_location", work: "filter", item: nil)
        XCTAssertNil(PageFacts.appliancePrompt(dryer, featuring: [part]))
        XCTAssertTrue(ApplianceKinds.quickChoices(for: "location", kind: "solar_panels").contains("Roof"))
    }

    func testPolicyLookupKeepsNumbersSeparateAndUsesOnlyExplicitCoverageLinks() {
        let policy = page(.provider, columns: [("does", .text("insurer"), nil), ("account", .text("RIV-4471"), "RIV-4471"), ("phone", .null, nil)],
                          typed: [("claims_phone", .text("555-0102")), ("coverage_type", .text("car_insurance")),
                                  ("plan_name", .text("River")), ("policy_renews", .text("2027-04"))],
                          looksAfter: [Job(id: "a", other: "car", otherName: "The Honda", job: "insurer", jobLabel: "Insurer")])
        let sections = PageFacts.providerSections(policy)
        XCTAssertEqual(sections.map(\.kind), [.policy, .contact])
        XCTAssertEqual(sections.flatMap(\.rows).map(\.id), ["coverage_type", "plan_name", "account", "policy_renews", "claims_phone"])
        XCTAssertEqual(policy.columns.first(where: { $0.id == "account" }).flatMap(HomeWords.value), "••••4471")
        XCTAssertNil(PageFacts.policyPrompt(policy))
        XCTAssertTrue(PageFacts.coverageLinks(policy))
        var lists = HomeLists.empty
        lists.vehicles = ["car", "second"].map { EntitySummary(id: $0, name: $0, picture: nil, kind: "car", kindLabel: "Car") }
        let choices = PageLinks.policyTargets(policy, lists: lists)
        XCTAssertEqual(choices?.items.map(\.id), ["second"])
        XCTAssertEqual(choices?.household, false)
        let mixed = page(.provider, columns: [("does", .text("insurer"), nil)],
                         looksAfter: policy.looksAfter + [Job(id: "b", other: "car", otherName: "The Honda", job: "mechanic", jobLabel: "Mechanic")])
        XCTAssertEqual(PageLinks.heading(mixed), "Looks after")
        let former = page(.provider, columns: [("does", .text("insurer"), nil), ("account", .null, nil)],
                          left: Left(on: nil, why: nil))
        XCTAssertNil(PageFacts.policyPrompt(former))
    }

    func testUnlistedEquipmentUsesItsNameAndRealDetails() {
        let maker = page(.appliance, name: "Coffee maker", columns: [("kind", .text("other"), "Other")])
        XCTAssertNil(PageSummary.line(maker, today: today))
        XCTAssertTrue(PageFacts.groups(maker).isEmpty)
        XCTAssertTrue(PageFacts.showLinks(maker, thin: true))
        let pump = page(.appliance, name: "Sump pump", columns: [("kind", .text("other"), "Other"), ("location", .text("basement"), nil)])
        XCTAssertEqual(PageSummary.line(pump, today: today), "In the basement.")
        XCTAssertEqual(PageFacts.groups(pump).first?.heading, "Details")
    }

    func testCarePagesOfferExistingProvidersBeforeTheAgenda() {
        for type in [EntityType.person, .animal] {
            XCTAssertTrue(PageFacts.showLinks(page(type), thin: true))
            XCTAssertEqual(PageLinks.addLabel(page(type)), "Choose a provider")
        }
        let clinic = page(.provider, columns: [("does", .text("dentist"), nil), ("phone", .null, nil)])
        XCTAssertEqual(PageFacts.missingPhone(clinic)?.id, "phone")
        XCTAssertTrue(PageFacts.showLinks(clinic, thin: true))
        let utility = page(.provider, columns: [("does", .text("electricity"), nil), ("phone", .text("555-0101"), nil)],
                           typed: [("outage_phone", .text("555-0102"))])
        XCTAssertEqual(PageFacts.providerSections(utility).flatMap(\.rows).map(\.id), ["phone", "outage_phone"])
    }

    func testServicePhoneNumbersLeadContactAndFilterChoicesAreSpecific() {
        let service = page(.provider, columns: [("does", .text("vet"), nil), ("phone", .text("555-0101"), nil), ("email", .text("service@example.org"), nil)],
                           typed: [("after_hours_phone", .text("555-0102"))])
        XCTAssertEqual(PageFacts.providerSections(service).flatMap(\.rows).map(\.id), ["phone", "after_hours_phone", "email"])
        XCTAssertTrue(ApplianceKinds.filterPlaces("filter_location").contains("Return grille"))
        XCTAssertFalse(ApplianceKinds.filterPlaces("water_filter_location").contains("Return grille"))
        XCTAssertTrue(ApplianceKinds.filterPlaces("location").isEmpty)
    }

    private func page(_ type: EntityType, name: String = "X", columns: [(String, CoreValue, String?)] = [], typed: [(String, CoreValue)] = [],
                      free: [FreeDetail] = [], providers: [Job] = [], looksAfter: [Job] = [], notes: [Note] = [], todos: [DueTodo] = [],
                      events: [Occurrence] = [], left: Left? = nil) -> EntityPage {
        EntityPage(id: "x", entityType: type, name: name, picture: nil, left: left,
                   columns: columns.map { ShownDetail(id: $0.0, label: HomeWords.capitalisedFirst($0.0), value: $0.1, valueLabel: $0.2) },
                   typed: typed.map { ShownDetail(id: $0.0, label: $0.0, value: $0.1, valueLabel: nil) }, typedUnfilled: [], free: free,
                   otherNames: [], providers: providers, looksAfter: looksAfter, notes: notes, todos: todos, events: events)
    }

    private func todo(_ id: RowID, _ title: String, due: Day?, repeats: Length? = nil, lastDone: Day? = nil, target: Bool = false) -> DueTodo {
        DueTodo(id: id, title: title, who: nil, due: due, target: target, weekOf: target ? due : nil, showsFrom: nil, showing: true, overdue: false,
                done: false, repeats: repeats != nil, lastDone: lastDone, repeatsEvery: repeats, open: true, stopped: nil, about: ["x"])
    }

    private func event(_ id: RowID, _ title: String, on day: Day, colour: String? = "#3478F6", madeBy: String? = nil) -> Occurrence {
        Occurrence(event: id, title: title, day: day, starts: EventStart("2026-12-05T09:30")!, ends: nil, allDay: false, timeZone: nil, place: nil,
                   originalStart: nil, colour: colour, madeBy: madeBy)
    }

    private func job(_ name: String, _ job: String, other: RowID?) -> Job {
        Job(id: UUID().uuidString, other: other, otherName: name, job: job, jobLabel: HomeWords.capitalisedFirst(job))
    }

    // MARK: The summary line

    func testEachKindsSummaryIsMadeFromWhatsRecorded() {
        let biscuit = page(.animal, name: "Biscuit", columns: [("kind", .text("dog"), "Dog"), ("breed", .text("Cocker spaniel"), nil), ("born", .text("2022-06"), nil)])
        XCTAssertEqual(PageSummary.line(biscuit, today: today), "Cocker spaniel, 4 years old.")
        XCTAssertEqual(PageSummary.petAgeWords("1"), "1 year old")
        XCTAssertEqual(PageSummary.petAgeWords("8 months"), "8 months old")
        let puppy = page(.animal, columns: [("kind", .text("dog"), "Dog"), ("born", .text("2026-03"), nil)])
        XCTAssertEqual(PageSummary.line(puppy, today: today), "Dog, 8 months old.")

        let sam = page(.person, name: "Sam", columns: [("role", .text("adult"), "Adult"), ("birthday", .text("1985-08-14"), nil)])
        XCTAssertEqual(PageSummary.line(sam, today: today), "41. Turns 42 on August 14.")
        let nora = page(.person, name: "Nora", columns: [("role", .text("child"), "Child"), ("birthday", .text("2017-03-03"), nil)])
        XCTAssertEqual(PageSummary.line(nora, today: today), "9 years old. Turns 10 on March 3.")
        let noYear = page(.person, columns: [("role", .text("adult"), "Adult"), ("birthday", .text("--09-14"), nil)])
        XCTAssertEqual(PageSummary.line(noYear, today: today), "Birthday September 14.")
        let gran = page(.person, name: "Gran", columns: [("role", .text("adult"), "Adult"), ("lives_here", .bool(false), nil)])
        XCTAssertEqual(PageSummary.line(gran, today: today), "Grown-up. Doesn't live here.")
        let birthdayToday = page(.person, columns: [("role", .text("child"), "Child"), ("birthday", .text("2020-11-25"), nil)])
        XCTAssertEqual(PageSummary.line(birthdayToday, today: today), "6 years old. Turns 6 today.")

        let pilot = page(.vehicle, columns: [("kind", .text("car"), "Car"), ("make", .text("Honda"), nil), ("model", .text("Pilot"), nil),
                                             ("year", .number(2019), nil), ("plate", .text("7KLM204"), nil)])
        XCTAssertEqual(PageSummary.line(pilot, today: today), "2019 Honda Pilot. Plate 7KLM204.")

        let furnace = page(.appliance, columns: [("kind", .text("furnace"), "Furnace"), ("make", .text("Carrier"), nil), ("location", .text("basement"), nil)],
                           typed: [("installed_between", .text("2016/2021"))])
        XCTAssertEqual(PageSummary.line(furnace, today: today), "Carrier, in the basement. Estimated installation between 2016 and 2021.")
        XCTAssertEqual(PageSummary.line(page(.appliance, columns: [("kind", .text("furnace"), "Furnace")], typed: [("installed_between", .text("/2016"))]), today: today),
                       "Estimated installation before 2016.")

        let paws = page(.provider, columns: [("does", .text("vet"), "Vet")], looksAfter: [job("Biscuit", "vet", other: "b")])
        XCTAssertEqual(PageSummary.line(paws, today: today), "Biscuit's vet.")
        XCTAssertEqual(PageSummary.line(page(.provider, columns: [("does", .text("vet"), "Vet")]), today: today), "Vet.")
    }

    func testOilIntervalsPreserveCalendarUnits() throws {
        for (stored, label) in [("P180D", "Every 180 days"), ("P6M", "Every 6 months"), ("P1Y", "Every year")] {
            let interval = try XCTUnwrap(Length(stored))
            XCTAssertEqual(HomeWords.length(interval), label)
            XCTAssertEqual(interval.description, stored)
        }
    }

    func testTheSummaryNeverSaysHeOrShe() {
        let people = [page(.person, columns: [("role", .text("adult"), "Adult"), ("birthday", .text("1985-08-14"), nil)]),
                      page(.person, columns: [("role", .text("child"), "Child"), ("birthday", .text("2017-03-03"), nil)])]
        for p in people {
            let words = (PageSummary.line(p, today: today) ?? "").lowercased().split { !$0.isLetter }.map(String.init)
            XCTAssertFalse(words.contains { ["he", "she", "his", "her", "him", "boy", "girl"].contains($0) })
        }
    }

    // MARK: The next thing

    func testTheNextThingIsTheSoonestAndTheRestIsComingUp() {
        let groom = todo("g", "Groom Biscuit", due: Day(year: 2026, month: 11, day: 23)!, repeats: Length(8, .weeks)!,
                         lastDone: Day(year: 2026, month: 9, day: 28)!, target: true)
        let flea = todo("f", "Order flea tablets", due: Day(year: 2026, month: 12, day: 1)!)
        let checkup = event("c", "Yearly checkup", on: Day(year: 2026, month: 12, day: 5)!)
        let biscuit = page(.animal, name: "Biscuit", todos: [flea, groom], events: [checkup])
        let split = PageComing.split(PageComing.items(biscuit))
        XCTAssertEqual(split.next?.id, "t:g")
        XCTAssertEqual(split.rest.map(\.id), ["t:f", "e:c2026-12-05"])
        XCTAssertEqual(PageComing.heading(biscuit), "Coming up")
    }

    func testTheRhythmFillsAsTheGapGoesAndEmptiesWhenDone() throws {
        let groom = todo("g", "Groom Biscuit", due: Day(year: 2026, month: 11, day: 28)!, repeats: Length(8, .weeks)!,
                         lastDone: Day(year: 2026, month: 10, day: 3)!, target: true)
        let r = try XCTUnwrap(PageRhythm.of(groom, today: today))
        XCTAssertEqual(r.segments, 8)
        XCTAssertEqual(r.filled, 53.0 / 56.0, accuracy: 0.001)
        XCTAssertEqual(r.from, "Last done October 3")
        XCTAssertEqual(r.every, "Every 8 weeks")
        XCTAssertEqual(r.fill(0), 1)
        XCTAssertEqual(r.fill(7), 53.0 / 56.0 * 8 - 7, accuracy: 0.001)
        let done = r.emptied()
        XCTAssertEqual(done.filled, 0)
        XCTAssertEqual(done.from, "Today")
        XCTAssertEqual(done.fill(0), 0)
        // After the tick, the line says when the next is due.
        let next = todo("g", "Groom Biscuit", due: Day(year: 2027, month: 1, day: 18)!, repeats: Length(8, .weeks)!, lastDone: today, target: true)
        XCTAssertEqual(PageRhythm.doneLine(next: next), "Done today. Next, the week of January 18.")
        XCTAssertEqual(PageRhythm.doneLine(next: nil), "Done today.")
        // No rhythm for a one-off, or one never done.
        XCTAssertNil(PageRhythm.of(todo("o", "Buy stamps", due: today), today: today))
        XCTAssertNil(PageRhythm.of(todo("n", "Oil change", due: today, repeats: Length(6, .months)!), today: today))
        XCTAssertEqual(PageRhythm.segments(Length(6, .months)!), 6)
        XCTAssertEqual(PageRhythm.segments(Length(1, .years)!), 12)
        XCTAssertEqual(PageRhythm.segments(Length(10, .days)!), 10)
        XCTAssertEqual(PageRhythm.segments(Length(1, .weeks)!), 2)
    }

    func testAPersonsOwnBirthdayIsComingUpHoweverFarOffAndIsTheOnlyYellow() {
        var nora = page(.person, name: "Nora", columns: [("role", .text("child"), "Child"), ("birthday", .text("2017-03-03"), nil)],
                        events: [event("s", "Swim lesson", on: today), event("b", "Nora's birthday", on: Day(year: 2027, month: 3, day: 3)!, colour: nil, madeBy: "person.birthday_event")])
        nora.nextBirthday = NextBirthday(event: "b", day: Day("2027-03-03")!, turns: 10)
        let items = PageComing.items(nora)
        XCTAssertEqual(items.count, 2, "the birthday event and the birthday are one")
        guard case .birthday(let b) = items[1] else { return XCTFail("the birthday comes second") }
        XCTAssertEqual(b.title, "Nora's birthday")
        XCTAssertEqual(b.turns, "Turns 10")
        XCTAssertEqual(b.day, Day(year: 2027, month: 3, day: 3)!)
        XCTAssertEqual(PageComing.heading(nora), "What's on for Nora")
        XCTAssertTrue(PageRows.isBirthday(items[1]))
        XCTAssertFalse(PageRows.isBirthday(items[0]))
    }

    // MARK: A thin page

    func testAThinPageOffersTapsAndNoEmptySections() {
        let gran = page(.person, name: "Gran", columns: [("role", .text("adult"), "Adult"), ("lives_here", .bool(false), nil)])
        XCTAssertTrue(PageThin.isThin(gran, items: []))
        XCTAssertEqual(PageThin.invites(.person), [.birthday, .phone, .picture, .helper])
        XCTAssertEqual(PageThin.invites(.person).map { PageThin.label($0, gran) }, ["Birthday", "Phone", "Picture", "Who looks after Gran"])
        XCTAssertTrue(PageFacts.groups(gran).isEmpty)
        let furnace = page(.appliance, name: "The furnace", columns: [("kind", .text("furnace"), "Furnace")])
        XCTAssertTrue(PageThin.isThin(furnace, items: []), "its kind alone doesn't fill it")
        XCTAssertEqual(PageThin.invites(.appliance).map { PageThin.label($0, furnace) }, ["Where it is", "Picture", "Who helps with the furnace"])
        let withNote = page(.person, name: "Gran", notes: [Note(id: "n", on: today, text: "Visits on Sundays", by: nil)])
        XCTAssertFalse(PageThin.isThin(withNote, items: []))
        XCTAssertFalse(PageThin.isThin(page(.person, columns: [("birthday", .text("1951-05-09"), nil)]), items: []))
        XCTAssertFalse(PageThin.isThin(gran, items: [.todo(todo("t", "Call Gran", due: today))]))
    }

    // MARK: The action bar

    func testTheActionBarPerKind() {
        let paws = page(.provider, name: "Paws & Claws", columns: [("does", .text("vet"), "Vet"), ("phone", .text("(555) 010-4417"), nil), ("address", .text("214 Alder Road"), nil)])
        XCTAssertEqual(PageAction.of(paws), [.call, .message, .directions])
        XCTAssertEqual(PageAction.askLabel(paws, actions: PageAction.of(paws)), "Ask")
        XCTAssertEqual(PageAction.call.url(paws)?.absoluteString, "tel:5550104417")
        XCTAssertEqual(PageAction.message.url(paws)?.absoluteString, "sms:5550104417")
        let insurer = page(.provider, columns: [("does", .text("insurer"), "Insurer"), ("phone", .text("555 010 0099"), nil)])
        XCTAssertEqual(PageAction.of(insurer), [.call, .message])
        let sam = page(.person, name: "Sam", columns: [("phone", .text("555 010 2231"), nil), ("address", .text("anywhere"), nil)])
        XCTAssertEqual(PageAction.of(sam), [.call, .message], "a person has no Directions")
        XCTAssertEqual(PageAction.askLabel(sam, actions: PageAction.of(sam)), "Ask about Sam")
        let biscuit = page(.animal, name: "Biscuit")
        XCTAssertEqual(PageAction.of(biscuit), [])
        XCTAssertEqual(PageAction.askLabel(biscuit, actions: []), "Ask about Biscuit")
        let pilot = page(.vehicle, name: "The Pilot")
        XCTAssertEqual(PageAction.askLabel(pilot, actions: []), "Ask about the Pilot")
        let gone = page(.provider, columns: [("phone", .text("555 010 4417"), nil)], left: Left(on: nil, why: "replaced"))
        XCTAssertEqual(PageAction.of(gone), [], "nothing to call once it's gone")
    }

    // MARK: Details and the Ask sheet

    func testOvenShowsOneInstallationAndEditsTheOriginalCustomKey() {
        let oven = page(.appliance, name: "Oven", columns: [("installed", .text("2022"), nil)],
                        typed: [("installed_between", .text("2021/"))],
                        free: [FreeDetail(name: "breaker_number", value: .text("7"), label: "Breaker number")])
        XCTAssertEqual(PageSummary.installedLine(oven), "Put in 2022.")
        XCTAssertEqual(PageFacts.groups(oven).flatMap(\.facts).map(\.label), ["Installed", "Breaker number"])
        XCTAssertEqual(HomeDetails.freeKey(original: "breaker_number", label: "Breaker number", edited: "Breaker number"), "breaker_number")
        XCTAssertEqual(HomeDetails.freeKey(original: "breaker_number", label: "Breaker number", edited: "Circuit"), "Circuit")
        let changed = HomeEditing.changed(start: [:], now: ["installed_between": .text("2021/"), "installed": .partial(PartialDate("2022")!)],
                                          order: ["installed", "installed_between"])
        XCTAssertEqual(changed.map(\.id), ["installed"])
    }

    func testSavedAndMissingFactsShareOneOrderAcrossStorageTypes() {
        let car = page(.vehicle, columns: [("make", .text("Honda"), nil), ("plate", .text("RIV"), nil)],
                       typed: [("oil_grade", .text("0W-20")), ("powertrain", .text("hybrid")), ("inspection_due", .text("2027-05-01"))])
        let sections = HomeDetails.sections(car.columns + car.typed, on: car)
        XCTAssertEqual(sections.map(\.id), [.details, .registration, .specifications, .supplies])
        XCTAssertEqual(sections[1].fields.map(\.id), ["plate", "inspection_due"])
        XCTAssertEqual(PageFacts.groups(car).map(\.heading), sections.map(\.heading))
        XCTAssertTrue(PageFacts.showLinks(car, thin: true))
        let oven = page(.appliance, columns: [("serial", .text("001"), nil), ("warranty_until", .text("2028-02-15"), nil)],
                        typed: [("installed_between", .text("2021/")), ("fuel", .text("gas"))])
        let grouped = HomeDetails.sections(HomeDetails.known(oven), on: oven)
        XCTAssertEqual(grouped.map(\.id), [.details, .installation, .specifications])
        XCTAssertEqual(Set(grouped[1].fields.map(\.id)), ["installed_between", "warranty_until"])
    }

    func testDetailsSitInQuietGroups() {
        let biscuit = page(.animal, name: "Biscuit", columns: [("kind", .text("dog"), "Dog"), ("breed", .text("Cocker spaniel"), nil)],
                           typed: [("microchip", .text("985 112 004 417 203"))], free: [FreeDetail(name: "Favourite toy", value: .text("The green ball"))])
        let groups = PageFacts.groups(biscuit)
        XCTAssertEqual(groups.map(\.heading), ["About Biscuit", "Care & records", "Other details"])
        XCTAssertEqual(groups[0].facts.map(\.label), ["Kind", "Breed"])
        XCTAssertEqual(groups[2].facts.map(\.label), ["Favourite toy"])
        XCTAssertEqual(PageFacts.rows(groups[0].facts).map(\.count), [2])
        XCTAssertTrue(groups[1].facts[0].wide, "a long number takes the row")
        XCTAssertTrue(PageFacts.groups(page(.provider, columns: [("phone", .text("1"), nil)])).isEmpty, "a provider's are its Contact")
    }

    func testAskAboutSaysWhatItsAbout() {
        XCTAssertEqual(AskAbout.question("When was the last grooming?", about: "Biscuit"), "About Biscuit: When was the last grooming?")
        XCTAssertEqual(AskAbout.question("What's on this week?", about: nil), "What's on this week?")
        XCTAssertEqual(AskAbout.question("  ", about: "Biscuit"), "  ")
    }
}
