import Foundation

// The preview double: the Riveras in memory (Sam, Jo, Eli, Nora, Biscuit, the Honda, Paws & Claws, a week of
// events and a few to-dos), answering the same commands as Rust, so every screen can be built and looked at in
// Xcode previews and in a simulator without a mailbox. Reads answer from the Riveras; the common changes (adding
// someone, a to-do or an event, ticking) change them; every other change succeeds and changes nothing.
//
// Each area adds its own fixtures and answers in its own folder (Screens/<Area>/<Area>Preview.swift, a
// `PreviewArea`): its `add(to:)` runs once on the Riveras, and its `answer` is asked before the answers here.

/// One area's preview fixtures and answers, kept in its own Screens folder.
protocol PreviewArea {
    /// Adds the area's own fixtures to the Riveras, once, when a preview store opens.
    static func add(to riveras: PreviewRiveras)
    /// Answers a command the area wants answered its own way (`fields` as sent, `do` included), or nil to leave it
    /// to the next area and then to the Riveras' own answers. Answer only your own area's commands.
    static func answer(_ command: String, _ fields: [String: Any], _ riveras: PreviewRiveras) throws -> [String: Any]?
}

/// Every area's preview fixtures, asked in this order. One per Screens folder; each file is its area's own.
#if canImport(UIKit)
let previewAreas: [PreviewArea.Type] = [SetupPreview.self, TodayPreview.self, HomePreview.self, AskPreview.self, SettingsPreview.self]
private let previewGroceriesID: RowID = ListsLook.groceries
#else
let previewAreas: [PreviewArea.Type] = []
private let previewGroceriesID: RowID = "11570000000000000000000000000001"
#endif

/// The route and enabled apps belong to the fixture, including answers read after launch.
struct PreviewInput {
    let place: String?
    let allApps: Bool

    static var launch: Self {
        #if DEBUG
        let defaults = UserDefaults.standard
        return Self(place: defaults.string(forKey: "HFPlace"), allApps: defaults.bool(forKey: "HFPreviewAllApps"))
        #else
        return Self(place: nil, allApps: false)
        #endif
    }
}

final class PreviewRunner: CoreRunner, @unchecked Sendable {
    var input: PreviewInput { riveras.input }
    var folder: URL? { nil }
    private let lock = NSLock()
    private let riveras: PreviewRiveras

    /// The Riveras, set up; or, with `empty`, a phone with no household yet. With `hub` (or, in a debug build,
    /// `-HFPreviewHub YES`), the Riveras also have an always-on home hub with a photo library, its whole library
    /// searchable by words unless `librarySearch` is false (then only its albums are searched).
    init(empty: Bool = false, hub: Bool = false, librarySearch: Bool = true, input: PreviewInput = .launch) {
        riveras = PreviewRiveras(empty: empty, input: input)
        #if DEBUG
        let hubAsked = hub || UserDefaults.standard.bool(forKey: "HFPreviewHub")
        #else
        let hubAsked = hub
        #endif
        riveras.hub.on = hubAsked && !empty
        riveras.hub.librarySearchEnabled = librarySearch
        for area in previewAreas { area.add(to: riveras) }
        // Grandma Rose, family who don't live here: the address book's household for her says it's hers.
        if !empty { riveras.people.append(PreviewContacts.grandmaRose) }
    }

    func run(_ json: Data) async -> Data { lock.withLock { answer(json) } }

    private func answer(_ json: Data) -> Data {
        let fields = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        let name = fields["do"] as? String ?? ""
        var reply: [String: Any]
        do {
            // Each area asked once, in order: a lazy collection's `compactMap(...).first` runs its closure twice for
            // the first match (once to find it, once to read it), and an answer that changes the household (`ask`,
            // an added to-do) then did it twice.
            var areaReply: [String: Any]?
            for area in previewAreas {
                if let r = try? area.answer(name, fields, riveras) { areaReply = r; break }
            }
            reply = try areaReply ?? riveras.answer(name, fields)
            if name == "undo" { reply["undoes"] = fields["entry"] }
            reply["ok"] = true
        } catch let refusal as PreviewRefusal {
            reply = ["ok": false, "error": refusal.code, "message": "the preview refuses \(name)"]
        } catch {
            reply = ["ok": false, "error": "unknown_command", "message": "the preview doesn't answer \(name)"]
        }
        return (try? JSONSerialization.data(withJSONObject: reply)) ?? Data(#"{"ok":false,"error":"other"}"#.utf8)
    }
}

/// A refusal a preview answer gives, as the core would give it (`too_many`, `not_there`).
struct PreviewRefusal: Error {
    let code: String
}

/// The Riveras' home as the preview holds it. Areas read and change it from their `PreviewArea`.
final class PreviewRiveras {
    let zone = TimeZone(identifier: "America/Chicago")!
    var setUp: Bool
    private var chosenPerson: RowID?
    private var mergedPages: [EntryID: (person: EntitySummary, position: Int, mine: Bool)] = [:]
    private var mergeRevision: String?
    private func moved(to person: RowID) {
        pendingVisits.removeAll()
        chosenPerson = person
        mergeRevision = (UUID().uuidString + UUID().uuidString).replacingOccurrences(of: "-", with: "").lowercased()
    }
    var people: [EntitySummary]
    var animals: [EntitySummary]
    private var pendingVisits: [RowID: [String: Any]] = [:]
    var services: [RowID: [ServiceRecord]] = [:]
    var vehicles: [EntitySummary]
    var providers: [EntitySummary]
    var appliances: [EntitySummary] = []
    private let furnaceID = "f0010000000000000000000000000001"
    private let heatingID = "f0020000000000000000000000000001"
    private var applianceChanges: [EntryID: (appliance: EntitySummary, fields: Set<String>)] = [:]
    private var vehicleChanges: [EntryID: (vehicle: EntitySummary, fields: Set<String>)] = [:]
    private var policyNumbers: [RowID: String] = [:]
    private var policyChanges: [EntryID: (id: RowID, field: String, previous: String?)] = [:]
    private var filterChanges: [EntryID: (key: String, previous: String?)] = [:]
    private var calendarSharing: [String: ShownAs] = [:]
    private var filterFacts = ["filter_size": "16 × 25 × 1", "filter_location": "Hall closet"]
    var todos: [DueTodo]
    private let costcoID = "11570000000000000000000000000002"
    private struct ListHeader {
        let id: RowID
        var name: String
        var icon: String?
        var hidden = false
    }
    private lazy var listHeaders: [ListHeader] = [
        ListHeader(id: previewGroceriesID, name: "Groceries", icon: "cart"),
        ListHeader(id: costcoID, name: "Costco", icon: "box"),
    ]
    private var listSaves: [String: [String: Any]] = [:]

    private lazy var listItems: [RowID: [ListItem]] = [
        previewGroceriesID: [
            ListItem(id: "17e00000000000000000000000000001", text: "Milk", ticked: false, added: ItemAdder(person: sam, screen: nil, at: Moment(.now))),
            ListItem(id: "17e00000000000000000000000000002", text: "Bananas", ticked: false,
                     added: ItemAdder(person: "5a1e0000000000000000000000000002", screen: nil, at: Moment(.now))),
            ListItem(id: "17e00000000000000000000000000003", text: "Eggs", ticked: true, added: ItemAdder(person: sam, screen: nil, at: Moment(.now))),
        ],
        costcoID: [
            ListItem(id: "17e00000000000000000000000000004", text: "Coffee beans", ticked: false,
                     added: ItemAdder(person: "5a1e0000000000000000000000000002", screen: nil, at: Moment(.now))),
        ],
    ]
    private var appChanges: [String: Bool] = [:]
    private var addedEntities: [EntryID: RowID] = [:]
    private var removedLinks: [EntryID: (provider: RowID, job: Job)] = [:]
    private var removedItems: [EntryID: (list: RowID, items: [ListItem])] = [:]
    var events: [AgendaItem]
    private let eventFixtures = PreviewEvents()
    let sam = "5a1e0000000000000000000000000001"
    /// Anything an area keeps for its own answers, under keys it chooses (prefix them with the area's name).
    var extra: [String: Any] = [:]
    /// The address book: the households the Riveras send cards to (Core/Preview/ContactsFixtures.swift).
    let contacts = PreviewContacts()
    /// Shared photo picks: this year's holiday cards, the kitchen frame (Core/Preview/PhotosFixtures.swift).
    let photos = PreviewPhotos()
    /// The always-on home hub and its photo library, off unless asked for (Core/Preview/HubFixtures.swift).
    let hub = PreviewHub()

    let input: PreviewInput

    init(empty: Bool, input: PreviewInput = .launch) {
        self.input = input
        setUp = !empty
        let today = Day.today(in: TimeZone(identifier: "America/Chicago")!)
        func person(_ id: String, _ name: String, _ face: String?, _ role: String) -> EntitySummary {
            EntitySummary(id: id, name: name, picture: face, kind: role, kindLabel: role == "child" ? "Child" : "Grown-up")
        }
        people = [
            person("5a1e0000000000000000000000000001", "Sam", "person-04", "adult"),
            person("5a1e0000000000000000000000000002", "Jo", "person-07", "adult"),
            person("5a1e0000000000000000000000000003", "Eli", "person-01", "child"),
            person("5a1e0000000000000000000000000004", "Nora", nil, "child"),
        ]
        animals = [EntitySummary(id: "b15c0000000000000000000000000001", name: "Biscuit", picture: "animal-01", kind: "dog", kindLabel: "Dog")]
        vehicles = [EntitySummary(id: "40da0000000000000000000000000001", name: "The Honda", picture: "thing-vehicle-suv", kind: "car", kindLabel: "Car")]
        providers = [EntitySummary(id: "9a550000000000000000000000000001", name: "Paws & Claws", picture: nil, kind: "vet", kindLabel: "Vet", entityType: .provider)]
        func todo(_ id: String, _ title: String, who: String?, due: Day?, target: Bool = false, repeats: Bool = false, about: [String] = []) -> DueTodo {
            DueTodo(id: id, title: title, who: who, due: due, target: target, weekOf: target ? due?.adding(days: -((due?.weekday ?? 1) - 1)) : nil,
                    showsFrom: due?.adding(days: -7), showing: true, overdue: false, done: false, repeats: repeats, lastDone: nil, repeatsEvery: repeats ? Length(8, .weeks) : nil, open: true,
                    stopped: nil, about: about)
        }
        todos = [
            todo("70d00000000000000000000000000001", "Book Biscuit's grooming", who: "5a1e0000000000000000000000000002", due: today, about: ["b15c0000000000000000000000000001"]),
            todo("70d00000000000000000000000000002", "Renew the Honda's registration", who: nil, due: today.adding(days: 5), about: ["40da0000000000000000000000000001"]),
            todo("70d00000000000000000000000000003", "Take Biscuit to the groomer", who: nil, due: today.adding(days: 4), target: true, repeats: true, about: ["b15c0000000000000000000000000001"]),
            todo("70d00000000000000000000000000004", "Buy stamps", who: nil, due: nil),
        ]
        let family = AgendaCalendar(id: "ca100000000000000000000000000001", name: "Family", colour: "#3F8A4E", whose: nil, busyOnly: false)
        let kids = AgendaCalendar(id: "ca100000000000000000000000000002", name: "Kids", colour: "#E07A2E", whose: nil, busyOnly: false)
        let work = AgendaCalendar(id: "ca100000000000000000000000000003", name: "Work", colour: "#7A4FB0",
                                  whose: Whom(entity: "5a1e0000000000000000000000000002", name: "Jo"), busyOnly: true)
        let zone = TimeZone(identifier: "America/Chicago")!
        var n = 0
        func event(_ title: String?, day: Int, _ start: (Int, Int)?, _ minutes: Int, _ cal: AgendaCalendar?, for whom: [(String, String)] = [],
                   place: String? = nil, kind: String? = nil, madeBy: String? = nil) -> AgendaItem {
            n += 1
            let d = today.adding(days: day)
            let id = String(format: "e7e00000000000000000000000%06d", n)
            // As the core sends it: with nobody said, the calendar's person stands in (its owner, or on a busy-only
            // calendar that's nobody's own the person whose device sends it).
            let said = whom.map { Whom(entity: $0.0, name: $0.1) }
            let standsIn = said.isEmpty ? (cal?.whose ?? (cal?.busyOnly == true ? cal?.busyOwner : nil)) : nil
            let people = standsIn.map { [$0] } ?? said
            if let (h, m) = start, let w = WallTime(day: d, hour: h, minute: m) {
                let s = w.date(in: zone), e = s.addingTimeInterval(TimeInterval(minutes * 60))
                return AgendaItem(event: id, occurrence: nil, startsAt: Moment(s), endsAt: Moment(e), starts: w.description,
                                  ends: WallTime(e, in: zone).description, allDay: false, title: title, place: place, calendar: cal,
                                  forWhom: people, note: nil, kind: kind, status: nil, gone: false,
                                  madeBy: madeBy, repeats: false, moved: false, zoneNotKnown: nil, forWhomFromCalendar: standsIn != nil)
            }
            return AgendaItem(event: id, occurrence: nil, startsAt: Moment(d.start(in: zone)), endsAt: Moment(d.adding(days: 1).start(in: zone)),
                              starts: d.description, ends: d.adding(days: 1).description, allDay: true, title: title, place: place, calendar: cal,
                              forWhom: people, note: nil, kind: kind, status: nil, gone: false,
                              madeBy: madeBy, repeats: madeBy != nil, moved: false, zoneNotKnown: nil, forWhomFromCalendar: standsIn != nil)
        }
        let eli = ("5a1e0000000000000000000000000003", "Eli"), nora = ("5a1e0000000000000000000000000004", "Nora")
        let biscuit = ("b15c0000000000000000000000000001", "Biscuit")
        events = [
            event("Dentist", day: 0, (9, 0), 60, family, for: [eli], place: "Dr. Lee"),
            event("Soccer", day: 0, (17, 0), 60, kids, for: [nora], place: "Riverside field"),
            event("Biscuit's grooming", day: 1, (10, 0), 60, nil, for: [biscuit], place: "Paws & Claws"),
            event(nil, day: 2, (13, 0), 60, work),
            event("School holiday", day: 3, nil, 0, kids, for: [eli, nora]),
            event("Piano", day: 3, (16, 30), 45, kids, for: [eli]),
            event("Dinner with Gran", day: 4, (18, 30), 120, family),
            event("Nora's birthday", day: 5, nil, 0, nil, for: [nora], kind: "birthday", madeBy: "person.birthday_event"),
            event("Soccer", day: 7, (17, 0), 60, kids, for: [nora], place: "Riverside field"),
        ]
        #if DEBUG
        if input.place == "page-eli" {
            let jobs = [eli, nora].map { Job(id: "link-" + $0.1, other: $0.0, otherName: $0.1, job: "dentist", jobLabel: "Dentist") }
            providers.append(EntitySummary(id: "dentist", name: "River Dental", picture: nil, kind: "dentist",
                                           kindLabel: "Dentist", entityType: .provider, jobs: jobs))
        }
        if input.place == "page-policy" {
            var policy = EntitySummary(id: "insurer", name: "Harbor Mutual", picture: nil, kind: "insurer", kindLabel: "Insurer",
                                       entityType: .provider, jobs: [Job(id: "link-car", other: vehicles[0].id, otherName: "The Honda", job: "insurer", jobLabel: "Insurer")])
            policy.providerFocus = Choice(id: "car_insurance", label: "Car insurance")
            providers.append(policy)
            policyNumbers[policy.id] = "RIV-4471"
        }
        if input.place == "page-honda" {
            let car = vehicles[0].id
            vehicles[0].entityType = .vehicle
            vehicles[0].make = "Honda"
            vehicles[0].model = "Pilot"
            services[car] = [
                ServiceRecord(id: "f0050000000000000000000000000001", work: "inspection", on: PartialDate("2025-10"), odometer: nil, unit: nil, note: nil, editRevision: UUID().uuidString),
                ServiceRecord(id: "f0050000000000000000000000000002", work: "tires", on: PartialDate("2025-06-12"), odometer: nil, unit: nil, note: nil, editRevision: UUID().uuidString),
                ServiceRecord(id: "f0050000000000000000000000000003", work: "brakes", on: PartialDate("2025-04"), odometer: nil, unit: nil, note: nil, editRevision: UUID().uuidString),
                ServiceRecord(id: "f0050000000000000000000000000004", work: "oil_change", on: PartialDate("2025-03"), odometer: 42000, unit: "km", note: nil, editRevision: UUID().uuidString)
            ]
            for (name, job, label) in [("Harbor Mutual", "insurer", "Insurer"), ("River Auto", "mechanic", "Mechanic")] {
                providers.append(EntitySummary(id: job, name: name, picture: nil, kind: job, kindLabel: label, entityType: .provider,
                                               jobs: [Job(id: "link-" + job, other: car, otherName: "The Honda", job: job, jobLabel: label)]))
            }
        }
        if ["page-furnace", "home-search-furnace"].contains(input.place ?? "") {
            appliances = [EntitySummary(id: furnaceID, name: "The furnace", picture: nil, kind: "furnace", kindLabel: "Furnace",
                                        entityType: .appliance, make: "Carrier", location: "Basement")]
            if UserDefaults.standard.bool(forKey: "HFPreviewBlankFilter") { filterFacts.removeAll() }
            if input.place == "page-furnace" {
                appliances.append(EntitySummary(id: "f0050000000000000000000000000001", name: "The furnace", picture: nil,
                                                kind: "furnace", kindLabel: "Furnace", entityType: .appliance, make: "Trane", location: "Attic"))
            }
            services[furnaceID] = [ServiceRecord(id: "f0040000000000000000000000000001", work: "filter",
                                                 on: PartialDate("2025-08"), odometer: nil, unit: nil, note: nil, editRevision: UUID().uuidString)]
            providers.append(EntitySummary(id: heatingID, name: "River Heating", picture: nil, kind: "heating_and_cooling",
                                           kindLabel: "Heating and cooling", entityType: .provider,
                                           jobs: [Job(id: "f0030000000000000000000000000001", other: furnaceID,
                                                      otherName: "The furnace", job: "heating_and_cooling", jobLabel: "Heating and cooling")]))
        }
        #endif
    }

    var lists: HomeLists {
        HomeLists(people: people, animals: animals, vehicles: vehicles, appliances: appliances, providers: providers,
                  peopleList: "complete", animalsList: "complete", vehiclesList: "complete")
    }

    /// Personal preview fixtures can replace every group, including the empty
    /// household. Build the guide after choosing that snapshot.
    func homeListsReply(_ lists: HomeLists) throws -> [String: Any] {
        var snapshot = lists
        snapshot.guide = snapshot.localAreaGuide()
        return ["lists": try encode(snapshot)]
    }

    /// A model as the reply's JSON, the core's way (snake case).
    func encode<T: Encodable>(_ value: T) throws -> Any {
        try JSONSerialization.jsonObject(with: CoreJSON.encoder.encode(value), options: [.fragmentsAllowed])
    }

    private func link(_ id: RowID?, job: String, to provider: Int) {
        var jobs = providers[provider].jobs ?? []
        guard !jobs.contains(where: { $0.other == id && $0.job == job }) else { return }
        let other = (people + animals + vehicles + appliances).first { $0.id == id }
        jobs.append(Job(id: UUID().uuidString, other: id, otherName: other?.name ?? "The whole household",
                        job: job, jobLabel: HelperKinds.label(job)))
        providers[provider].jobs = jobs
    }

    /// A save's reply.
    func done(_ id: String = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()) -> [String: Any] {
        ["id": id, "entry": UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased(), "todo": id]
    }

    /// The Riveras' shared tablet, only when requested by a simulator test.
    private var previewScreenCode: String? {
        #if DEBUG
        UserDefaults.standard.string(forKey: "HFPreviewScreenCode")
        #else
        nil
        #endif
    }

    func answer(_ name: String, _ f: [String: Any]) throws -> [String: Any] {
        let today = Day.today(in: zone)
        if let reply = try contacts.answer(name, f, self) { return reply }
        if let reply = try photos.answer(name, f, self) { return reply }
        if let reply = try hub.answer(name, f, self) { return reply }
        if let reply = try eventFixtures.answer(name, f, self) { return reply }
        switch name {
        case "status":
            var status: [String: Any] = ["state": setUp ? "member" : "not_set_up", "household": setUp ? "40000000000000000000000000000001" : NSNull(), "adult": true,
                    "device": "de000000000000000000000000000001", "person": setUp ? (chosenPerson ?? sam) : NSNull(), "unsent": 0, "mailbox": NSNull(),
                    "role": "grown_up"]
            status["access_revision"] = mergeRevision
            return status
        case "merge_people":
            guard let from = f["from"] as? String, let into = f["into"] as? String,
                  let index = people.firstIndex(where: { $0.id == from }),
                  people.contains(where: { $0.id == into }) else { throw PreviewRefusal(code: "not_there") }
            guard from != into else { throw PreviewRefusal(code: "merge_with_itself") }
            var receipt = done(into)
            guard let entry = receipt["entry"] as? String else { throw CocoaError(.coderInvalidValue) }
            let mine = (chosenPerson ?? sam) == from
            mergedPages[entry] = (people.remove(at: index), index, mine)
            if mine {
                moved(to: into)
                receipt["merged_access"] = mergeRevision
            }
            return receipt
        case "set_device_person":
            let existing = people.first { person in
                person.id == (f["person"] as? String) || person.name == (f["name"] as? String)
            }
            let id: RowID
            if let existing {
                id = existing.id
            } else {
                guard let name = f["name"] as? String, !name.isEmpty else { throw CocoaError(.coderInvalidValue) }
                id = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
                people.append(EntitySummary(id: id, name: name, picture: nil, kind: nil, kindLabel: "Person"))
            }
            chosenPerson = id
            var reply = done(id)
            reply["existing"] = existing != nil
            reply["status"] = try answer("status", [:])
            return reply
        case "set_household":
            return done("household")
        case "set_household_app":
            guard let app = f["app"] as? String, let enabled = f["enabled"] as? Bool else { throw CocoaError(.coderInvalidValue) }
            appChanges[app] = enabled
            return done()
        case "household":
            let enabled = input.allApps
            // An off switch is discoverable. An omitted key represents an
            // unsupported app and cannot be offered as a setup choice.
            let apps = Dictionary(uniqueKeysWithValues: BuiltInApp.allCases.map {
                ($0.rawValue, appChanges[$0.rawValue] ?? enabled)
            })
            let access: [String: AppSurface] = previewScreenCode == nil
                ? Dictionary(uniqueKeysWithValues: BuiltInApp.allCases.map { ($0.rawValue, .personal) })
                : ["lists": .board, "chores": .board, "photos": .frame]
            let h = Household(name: "The Riveras", timeZone: zone.identifier, address: nil, peopleList: "complete", animalsList: "complete",
                              vehiclesList: "complete", newEventsCalendar: "ca100000000000000000000000000001", weekStarts: "sunday",
                              apps: apps, appAccess: access, canManageApps: previewScreenCode == nil)
            return ["household": try encode(h)]
        case "home_lists": return try homeListsReply(lists)
        case "today", "due":
            let shared = previewScreenCode != nil
            return ["todos": try encode(todos.filter { !$0.done && (!shared || !$0.isPrivateTodo) })]
        case "today_board":
            let fallback = ResolvedTodayBoard.fallback(device: "de000000000000000000000000000001")
            if let saved = extra["today_board"] as? TodayBoard {
                let resolved = ResolvedTodayBoard(
                    device: fallback.device,
                    customized: true,
                    preset: saved.preset,
                    widgets: saved.widgets,
                    presets: fallback.presets,
                    catalog: fallback.catalog
                )
                return ["board": try encode(resolved)]
            }
            let previewWidgets: [WidgetPlacement] = [
                WidgetPlacement(id: "schedule", on: true, variant: "timeline", size: .leftHalf),
                WidgetPlacement(id: "todos", on: true, variant: "list", size: .quarter),
                WidgetPlacement(id: "chores", on: true, variant: "dots", size: .quarter),
                WidgetPlacement(id: "groceries", on: true, variant: "list", size: .quarter),
                WidgetPlacement(id: "photo", on: true, variant: "frame", size: .quarter),
                WidgetPlacement(id: "note", on: false, variant: "sticky", size: .quarter),
            ]
            let resolved = ResolvedTodayBoard(
                device: fallback.device,
                customized: false,
                preset: "family",
                widgets: previewWidgets,
                presets: fallback.presets,
                catalog: fallback.catalog
            )
            return ["board": try encode(resolved)]
        case "set_today_board":
            if let expected = previewScreenCode, f["code"] as? String != expected { throw PreviewRefusal(code: "wrong_code") }
            if let raw = f["board"], let data = try? JSONSerialization.data(withJSONObject: raw),
               let parsed = try? CoreJSON.decoder.decode(TodayBoard.self, from: data) {
                extra["today_board"] = parsed
            } else if let preset = f["preset"] as? String {
                let widgets: [WidgetPlacement] = switch preset {
                case "nori":
                    [
                        WidgetPlacement(id: "schedule", on: true, variant: "person", size: .topWide),
                        WidgetPlacement(id: "todos", on: true, variant: "list", size: .compact),
                        WidgetPlacement(id: "chores", on: true, variant: "dots", size: .compact),
                        WidgetPlacement(id: "groceries", on: true, variant: "list", size: .compact),
                    ]
                case "skylight":
                    [
                        WidgetPlacement(id: "schedule", on: true, variant: "threeday", size: .topWide),
                        WidgetPlacement(id: "chores", on: true, variant: "dots", size: .compact),
                        WidgetPlacement(id: "groceries", on: true, variant: "list", size: .compact),
                        WidgetPlacement(id: "todos", on: true, variant: "list", size: .compact),
                    ]
                case "minimal":
                    [
                        WidgetPlacement(id: "schedule", on: true, variant: "timeline", size: .leftHalf),
                        WidgetPlacement(id: "todos", on: true, variant: "list", size: .medium),
                        WidgetPlacement(id: "note", on: true, variant: "sticky", size: .medium),
                    ]
                default:
                    [
                        WidgetPlacement(id: "schedule", on: true, variant: "timeline", size: .leftHalf),
                        WidgetPlacement(id: "todos", on: true, variant: "list", size: .quarter),
                        WidgetPlacement(id: "chores", on: true, variant: "dots", size: .quarter),
                        WidgetPlacement(id: "groceries", on: true, variant: "list", size: .quarter),
                        WidgetPlacement(id: "photo", on: true, variant: "frame", size: .quarter),
                    ]
                }
                extra["today_board"] = TodayBoard(preset: preset, widgets: widgets)
            } else {
                extra.removeValue(forKey: "today_board")
            }
            return done("de000000000000000000000000000001")
        case "agenda":
            let from = (f["from"] as? String).flatMap(Moment.init), to = (f["to"] as? String).flatMap(Moment.init)
            let items = events.filter { e in (from.map { e.endsAt > $0 } ?? true) && (to.map { e.startsAt < $0 } ?? true) }
            return ["agenda": try encode(Agenda(zone: zone.identifier, zoneKnown: true, items: items, cutShort: false, cutShortBecause: [], notWorkedOut: [], weekStarts: "sunday"))]
        case "week_around":
            let day = (f["day"] as? String).flatMap(Day.init) ?? today
            let sunday = day.adding(days: -(day.weekday - 1))
            return ["from": Moment(sunday.start(in: zone)).description, "to": Moment(sunday.adding(days: 7).start(in: zone)).description]
        case "edit_entity":
            guard let id = f["entity"] as? String, let edit = f["edit"] as? [String: Any] else {
                throw CocoaError(.coderInvalidValue)
            }
            // Translate the single-field edits supported by the preview fixtures.
            if let change = edit["change"] as? [String: Any], !change.isEmpty {
                return try answer("change_entity", ["entity": id, "change": change])
            }
            if let (key, value) = (edit["details"] as? [String: Any])?.first {
                return try answer(value is NSNull ? "remove_detail" : "set_detail",
                                  ["entity": id, "key": key, "value": value])
            }
            return done(id)
        case "change_entity" where providers.contains(where: { $0.id == f["entity"] as? String && $0.kind == "insurer" }),
             "set_detail" where f["key"] as? String == "coverage_type",
             "remove_detail" where f["key"] as? String == "coverage_type":
            guard let id = f["entity"] as? String, let index = providers.firstIndex(where: { $0.id == id }) else {
                throw CocoaError(.coderInvalidValue)
            }
            let reply = done(id)
            if let entry = reply["entry"] as? String {
                if let fields = (f["change"] as? [String: Any])?["fields"] as? [String: Any] {
                    if fields["account"] != nil {
                        policyChanges[entry] = (id, "account", policyNumbers[id])
                        policyNumbers[id] = fields["account"] as? String
                    }
                } else {
                    policyChanges[entry] = (id, "coverage_type", providers[index].providerFocus?.id)
                    providers[index].providerFocus = (f["value"] as? String).map { Choice(id: $0, label: ProviderCatalog.label($0)) }
                }
            }
            return reply
        case "change_entity" where appliances.contains(where: { $0.id == f["entity"] as? String }):
            guard let id = f["entity"] as? String, let index = appliances.firstIndex(where: { $0.id == id }) else {
                throw CocoaError(.coderInvalidValue)
            }
            let reply = done(id)
            if let entry = reply["entry"] as? String,
               let fields = (f["change"] as? [String: Any])?["fields"] as? [String: Any] {
                applianceChanges[entry] = (appliances[index], Set(fields.keys))
                if fields["location"] != nil { appliances[index].location = fields["location"] as? String }
                if fields["make"] != nil { appliances[index].make = fields["make"] as? String }
                if fields["model"] != nil { appliances[index].model = fields["model"] as? String }
            }
            return reply
        case "change_entity" where vehicles.contains(where: { $0.id == f["entity"] as? String }):
            guard let id = f["entity"] as? String, let index = vehicles.firstIndex(where: { $0.id == id }),
                  let change = f["change"] as? [String: Any], let fields = change["fields"] as? [String: Any] else {
                throw CocoaError(.coderInvalidValue)
            }
            let reply = done(id)
            if let entry = reply["entry"] as? String { vehicleChanges[entry] = (vehicles[index], Set(fields.keys)) }
            if fields["make"] != nil { vehicles[index].make = fields["make"] as? String }
            if fields["model"] != nil { vehicles[index].model = fields["model"] as? String }
            if fields["year"] != nil { vehicles[index].year = fields["year"] as? Int }
            return reply
        case "set_detail" where f["entity"] as? String == furnaceID,
             "remove_detail" where f["entity"] as? String == furnaceID:
            let reply = done(furnaceID)
            if let key = f["key"] as? String, let entry = reply["entry"] as? String {
                filterChanges[entry] = (key, filterFacts[key])
                filterFacts[key] = f["value"] as? String
            }
            return reply
        case "add_uses", "add_use":
            guard let id = f["provider"] as? String, let i = providers.firstIndex(where: { $0.id == id }),
                  let job = f["job"] as? String else { throw CocoaError(.coderInvalidValue) }
            let subjects = f["entities"] as? [Any] ?? [f["entity"] ?? NSNull()]
            for subject in subjects { link(subject as? String, job: job, to: i) }
            return done(id)
        case "remove_use":
            guard let id = f["row"] as? String else { throw CocoaError(.coderInvalidValue) }
            let reply = done(id)
            for i in providers.indices {
                if let job = providers[i].jobs?.first(where: { $0.id == id }), let entry = reply["entry"] as? String {
                    removedLinks[entry] = (providers[i].id, job)
                    providers[i].jobs?.removeAll { $0.id == id }
                }
            }
            return reply
        case "plan_registration":
            // Static December 2026 example for the preview catalog.
            let fixture = ["2027-03": "2027-03-17", "2028-02": "2028-02-15", "2026-12-25": "2026-12-11"]
            let years = [2026, 2027, 2028, 2029]
            let months = [2027, 2027, 2027, 2027, 2027, 2027, 2027, 2027, 2027, 2027, 2027, 2026]
            return ["years": years, "months": months.enumerated().map { ["month": $0.offset + 1, "first_year": $0.element] },
                    "due": (fixture[f["expires"] as? String ?? ""] as Any?) ?? NSNull()]
        case "plan_appliance":
            // Static previews have no household date or Rust store.
            return ["revision": String(repeating: "0", count: 64), "state": "off", "tasks": [String]()]
        case "service_delivery":
            guard let entity = f["entity"] as? String else { throw CocoaError(.coderInvalidValue) }
            return ["pending": (pendingVisits[entity] as Any?) ?? NSNull()]
        case "acknowledge_service":
            guard let entity = f["entity"] as? String, let token = f["delivery"] as? String,
                  pendingVisits[entity]?["delivery"] as? String == token else { throw PreviewRefusal(code: "record_changed") }
            pendingVisits.removeValue(forKey: entity)
            return ["acknowledged": true]
        case "save_service":
            guard let entity = f["entity"] as? String, let values = f["service"] as? [String: Any] else { throw CocoaError(.coderInvalidValue) }
            let draft = try CoreJSON.decoder.decode(ServiceDraft.self, from: JSONSerialization.data(withJSONObject: values))
            let reviewed = values["id"] as? String
            if let id = reviewed {
                guard let record = services[entity]?.first(where: { $0.id == id }),
                      let revision = f["revision"] as? String, revision == record.editRevision
                else { throw PreviewRefusal(code: "record_changed") }
                services[entity]?.removeAll { $0.id == id }
            }
            let records = draft.work.map {
                ServiceRecord(id: reviewed ?? UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased(), work: $0, on: draft.on, odometer: draft.odometer,
                              unit: draft.unit, note: draft.note, editRevision: UUID().uuidString)
            }
            services[entity, default: []].insert(contentsOf: records, at: 0)
            services[entity]?.sort { ($0.on?.description ?? "") > ($1.on?.description ?? "") }
            if let on = draft.on, let day = Day(on.description) {
                for task in draft.complete ?? [] {
                    guard let index = todos.firstIndex(where: { $0.id == task.id && $0.about.contains(entity) }) else { continue }
                    let previous = todos[index]
                    let due = task.next(after: day)
                    todos[index] = DueTodo(id: task.id, title: task.title, who: previous.who, due: due, target: true,
                                           weekOf: due.map { $0.adding(days: 1 - $0.weekday) }, showsFrom: due?.adding(days: -7),
                                           showing: false, overdue: false, done: false, repeats: true, lastDone: day,
                                           repeatsEvery: task.every, open: true, stopped: nil, about: previous.about)
                }
            }
            let receipt = done(records.first?.id ?? "")
            if f["track_delivery"] as? Bool == true, let token = f["id"] as? String {
                pendingVisits[entity] = ["entity": entity, "delivery": token, "service": values, "state": "committed",
                                         "receipt": receipt, "access_revision": mergeRevision ?? String(repeating: "a", count: 64)]
            }
            return receipt
        case "remove_service":
            guard let id = f["service"] as? String else { throw CocoaError(.coderInvalidValue) }
            guard let revision = f["revision"] as? String,
                  let entity = services.first(where: { $0.value.contains { $0.id == id && $0.editRevision == revision } })?.key
            else { throw PreviewRefusal(code: "record_changed") }
            services[entity]?.removeAll { $0.id == id }
            return done(id)
        case "entity_page":
            let id = f["entity"] as? String ?? ""
            guard let e = (people + animals + vehicles + providers + appliances).first(where: { $0.id == id }) else { throw CocoaError(.fileNoSuchFile) }
            let type: EntityType = people.contains(e) ? .person : animals.contains(e) ? .animal : vehicles.contains(e) ? .vehicle : appliances.contains(e) ? .appliance : .provider
            var typed: [ShownDetail] = []
            var helpers: [Job] = []
            for provider in providers {
                for job in provider.jobs ?? [] where job.other == id {
                    helpers.append(Job(id: job.id, other: provider.id, otherName: provider.name, job: job.job, jobLabel: job.jobLabel,
                                       phone: provider.id == "dentist" ? "555-0113" : nil))
                }
            }
            var columns = [ShownDetail(id: type == .provider ? "does" : "kind", label: "Kind", value: .text(e.kind ?? ""), valueLabel: e.kindLabel)]
            var unfilled: [ShownDetail] = []
            if type == .provider, e.kind == "insurer" {
                columns.append(ShownDetail(id: "account", label: "Account", value: policyNumbers[id].map(CoreValue.text) ?? .null, valueLabel: nil))
                columns.append(ShownDetail(id: "phone", label: "Phone", value: .null, valueLabel: nil))
                if id == "insurer" {
                    typed.append(ShownDetail(id: "policy_renews", label: "Next renewal", value: .text("2027-04"), valueLabel: nil, valueKind: "day_optional"))
                    typed.append(ShownDetail(id: "claims_phone", label: "Claims number", value: .text("555-0102"), valueLabel: nil))
                }
            }
            if type == .provider, let job = e.kind, let field = ProviderCatalog.field(job) {
                let choices = (ProviderCatalog.bundled.profiles[job] ?? []).map { Choice(id: $0, label: ProviderCatalog.label($0)) }
                let detail = ShownDetail(id: field, label: job == "insurer" ? "Insurance type" : "Specialty",
                                         value: e.providerFocus.map { .text($0.id) } ?? .null, valueLabel: e.providerFocus?.label,
                                         valueKind: "choice", choices: choices)
                if e.providerFocus == nil { unfilled.append(detail) } else { typed.append(detail) }
            }
            if type == .vehicle {
                if input.place == "page-honda", id == vehicles.first?.id {
                    typed.append(ShownDetail(id: "oil_change_every", label: "Oil change every", value: .text("P90D"), valueLabel: nil, valueKind: "length"))
                }
                columns.append(ShownDetail(id: "make", label: "Make", value: e.make.map(CoreValue.text) ?? .null, valueLabel: nil))
                columns.append(ShownDetail(id: "model", label: "Model", value: e.model.map(CoreValue.text) ?? .null, valueLabel: nil))
                columns.append(ShownDetail(id: "year", label: "Year", value: e.year.map { .number(Int64($0)) } ?? .null,
                                           valueLabel: nil, valueKind: "number"))
            }
            if id == "dentist" {
                columns.append(ShownDetail(id: "phone", label: "Phone", value: .text("555-0113"), valueLabel: nil))
                typed.append(ShownDetail(id: "after_hours_phone", label: "After hours", value: .text("555-0114"), valueLabel: nil))
            }
            if id == heatingID {
                columns.append(ShownDetail(id: "phone", label: "Phone", value: .text("555-0101"), valueLabel: nil))
                columns.append(ShownDetail(id: "email", label: "Email", value: .text("service@example.org"), valueLabel: nil))
            }
            if type == .appliance {
                columns.append(ShownDetail(id: "make", label: "Brand", value: e.make.map(CoreValue.text) ?? .null, valueLabel: nil))
                columns.append(ShownDetail(id: "model", label: "Model number", value: e.model.map(CoreValue.text) ?? .null, valueLabel: nil))
                columns.append(ShownDetail(id: "location", label: "Where it is", value: e.location.map(CoreValue.text) ?? .null, valueLabel: nil))
            }
            if id == furnaceID {
                for (key, label) in [("filter_size", "Filter size"), ("filter_location", "Where the filter is")] {
                    let d = ShownDetail(id: key, label: label, value: filterFacts[key].map(CoreValue.text) ?? .null,
                                        valueLabel: nil, valueKind: "text")
                    if filterFacts[key] == nil { unfilled.append(d) } else { typed.append(d) }
                }
            }
            var page = EntityPage(id: e.id, entityType: type, name: e.name, picture: e.picture, left: nil,
                                  columns: columns,
                                  typed: typed, typedUnfilled: unfilled, free: [], otherNames: [], providers: helpers, looksAfter: e.jobs ?? [], notes: [],
                                  todos: todos.filter { $0.about.contains(id) }, events: [], editRevision: "preview")
            if type == .animal {
                let options = [Choice(id: "vet_visit", label: "Vet visit"), Choice(id: "grooming", label: "Grooming"),
                               Choice(id: "boarding", label: "Boarding"), Choice(id: "other", label: "Other care")]
                page.service = ServiceHistory(options: options, records: services[id] ?? [])
            } else if e.kind == "car" || type == .appliance {
                let options = type == .vehicle
                    ? [Choice(id: "oil_change", label: "Oil change"), Choice(id: "tire_rotation", label: "Tire rotation"), Choice(id: "brakes", label: "Brake service"),
                       Choice(id: "tires", label: "Tire replacement"), Choice(id: "battery", label: "Battery replacement"), Choice(id: "inspection", label: "Inspection"),
                       Choice(id: "other", label: "Other work")]
                    : [Choice(id: "cleaning", label: "Cleaning"), Choice(id: "repair", label: "Repair")]
                page.service = ServiceHistory(options: options, records: services[id] ?? [])
            }
            if id == furnaceID {
                page.supplies = [HouseholdSupply(detail: "filter_size", label: "Air filter", locationDetail: "filter_location",
                                                 work: "filter", item: filterFacts["filter_size"].map { "Air filter " + $0 })]
                page.service = ServiceHistory(options: [Choice(id: "filter", label: "Air filter change")], records: services[id] ?? [])
            }
            if page.service != nil {
                let reminders: [ServiceReminder] = page.todos.compactMap { task in
                    guard let every = task.repeatsEvery else { return nil }
                    return ServiceReminder(id: task.id, title: task.title, every: every, due: task.due, earliest: task.lastDone?.adding(days: 1))
                }
                page.service?.reminders = reminders
            }
            return ["page": try encode(page)]
        case "choices" where f["table"] as? String == "chores_reward" && f["column"] as? String == "stars":
            // As the core offers them (crates/core/src/labels.rs), written as text.
            return ["choices": ["10", "15", "20", "30", "40", "60"].map { ["id": $0, "label": $0] }]
        case "details_for":
            let fields: [DetailField]
            switch (f["type"] as? String, f["kind"] as? String) {
            case ("animal", "dog"):
                fields = [DetailField(id: "microchip", label: "Microchip number", valueType: "text", choices: [], valueKind: "text")]
            case ("appliance", "fridge"):
                fields = [DetailField(id: "has_water_filter", label: "Water filter", valueType: "yes_no", choices: [], valueKind: "yes_no")]
            default: fields = []
            }
            return ["details": try encode(fields)]
        case "guided_questions":
            return ["questions": try encode([GuidedQuestion(id: "internet", ask: "Who's your internet with?", answer: "provider", no: "We don't have it", hint: nil, choices: [])])]
        case "find":
            let query = (f["query"] as? String)?.lowercased() ?? ""
            if query == "basement filter", appliances.contains(where: { $0.id == furnaceID }) {
                return ["found": try encode([Found(id: furnaceID, name: "The furnace", matched: "Basement filter",
                                                   entityType: .appliance, kind: "furnace", gone: false, score: 94)])]
            }
            guard ["vet", "the vet", "veterinarian"].contains(query), let vet = providers.first(where: { $0.kind == "vet" }) else {
                return ["found": []]
            }
            return ["found": try encode([Found(id: vet.id, name: vet.name, matched: "vet", entityType: .provider,
                                               kind: "vet", gone: false, score: 92)])]
        case "set_shown_as":
            guard let key = f["key"] as? String, let raw = f["shown_as"] as? String,
                  let shown = ShownAs(rawValue: raw) else { throw CocoaError(.coderInvalidValue) }
            calendarSharing[key] = shown
            return ["entry": NSNull()]
        case "shown_as":
            guard let key = f["key"] as? String else { throw CocoaError(.coderInvalidValue) }
            return ["shown_as": (calendarSharing[key] ?? .everything).rawValue]
        case "link_local_calendar":
            guard let key = f["key"] as? String, let id = f["calendar"] as? String else { throw CocoaError(.coderInvalidValue) }
            return ["key": key, "calendar": id]
        case "likely_calendar_matches": return ["matches": []]
        case "calendars", "devices", "lookups", "found", "calendar_writes":
            return [name == "calendar_writes" ? "writes" : name: []]
        case "sync": return ["offline": false, "sent": [], "received": [], "events": [], "stopped": NSNull()]
        case "watch_auth": return ["url": "wss://preview.invalid/v1/watch", "headers": [:]]
        case "send_files", "fetch_files": return ["sent": [], "fetched": [], "waiting": [], "failed": []]
        case "file_path": return ["path": NSNull()]
        case "recovery_words":
            return ["words": "harbor lantern meadow ribbon walnut orbit canvas pepper timber velvet anchor saddle marble cobalt willow ember lunar quartz meadow tulip violet harvest pebble zephyr"]
        case "recovery_made":
            // Sam made the Riveras' code on his iPhone, before this device joined.
            return ["made": ["device": "de1a0000000000000000000000000001", "device_name": "Sam's iPhone",
                             "by": ["entity": sam, "name": "Sam"], "at": "2026-11-23T15:04:00.000Z", "on": "2026-11-23"]]
        case "notification_plan": return ["plan": ["schedule": [], "cancel": []]]
        case "save_list":
            guard previewScreenCode == nil, let form = f["form"] as? [String: Any],
                  let token = f["id"] as? String else { throw CocoaError(.coderInvalidValue) }
            if let reply = listSaves[token] { return reply }
            let reply: [String: Any]
            switch form["action"] as? String {
            case "create":
                guard let name = form["name"] as? String, let hidden = form["private"] as? Bool else {
                    throw CocoaError(.coderInvalidValue)
                }
                reply = done()
                guard let id = reply["id"] as? String else { throw CocoaError(.coderInvalidValue) }
                listHeaders.append(ListHeader(id: id, name: name, icon: form["icon"] as? String, hidden: hidden))
            case "change":
                guard let id = form["list"] as? String,
                      let i = listHeaders.firstIndex(where: { $0.id == id }),
                      id != previewGroceriesID || form["private"] as? Bool != true else {
                    throw CocoaError(.coderInvalidValue)
                }
                if let name = form["name"] as? String { listHeaders[i].name = name }
                if let icon = form["icon"] as? String { listHeaders[i].icon = icon }
                if let hidden = form["private"] as? Bool { listHeaders[i].hidden = hidden }
                reply = done(id)
            default: throw CocoaError(.coderInvalidValue)
            }
            listSaves[token] = reply
            return reply
        case "lists":
            let summaries = listHeaders.filter { !$0.hidden || previewScreenCode == nil }.map { row in
                ListSummary(id: row.id, name: row.name, icon: row.icon, groceries: row.id == previewGroceriesID, made: true,
                            toGet: listItems[row.id, default: []].filter { !$0.ticked }.count,
                            addedBy: row.id == costcoID ? ["5a1e0000000000000000000000000002"] : [sam],
                            isPrivate: row.hidden)
            }
            return ["lists": try encode(summaries)]
        case "add_list_items", "restock_supply":
            guard let texts = f["texts"] as? [String] ?? (f["item"] as? String).map({ [$0] }) else { throw CocoaError(.coderInvalidValue) }
            let list = f["list"] as? String ?? previewGroceriesID
            for text in texts {
                let id = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
                let item = ListItem(id: id, text: text, ticked: false, added: ItemAdder(person: chosenPerson ?? sam, screen: nil, at: Moment(.now)))
                listItems[list, default: []].insert(item, at: 0)
            }
            return done()
        case "edit_list_item", "tick_list_item", "remove_list_item", "clear_ticked":
            let id = f["item"] as? String
            guard let list = f["list"] as? String ?? listItems.first(where: { $0.value.contains { $0.id == id } })?.key,
                  var items = listItems[list] else { throw CocoaError(.coderInvalidValue) }
            let reply = done(id ?? list)
            if name == "remove_list_item" || name == "clear_ticked" {
                let removing = items.filter { name == "clear_ticked" ? $0.ticked : $0.id == id }
                if let entry = reply["entry"] as? String { removedItems[entry] = (list, removing) }
                items.removeAll { removing.contains($0) }
            } else if let id, let i = items.firstIndex(where: { $0.id == id }) {
                let old = items[i]
                items[i] = ListItem(id: id, text: f["text"] as? String ?? old.text,
                                    ticked: f["ticked"] as? Bool ?? old.ticked, added: old.added)
            }
            listItems[list] = items
            return reply
        case "undo", "undo_on_screen":
            if let entry = f["entry"] as? String, let merged = mergedPages.removeValue(forKey: entry) {
                people.insert(merged.person, at: min(merged.position, people.count))
                if merged.mine { moved(to: merged.person.id) }
            }
            if let entry = f["entry"] as? String, let old = policyChanges.removeValue(forKey: entry),
               let index = providers.firstIndex(where: { $0.id == old.id }) {
                if old.field == "account" { policyNumbers[old.id] = old.previous }
                else { providers[index].providerFocus = old.previous.map { Choice(id: $0, label: ProviderCatalog.label($0)) } }
            }
            if let entry = f["entry"] as? String, let old = applianceChanges.removeValue(forKey: entry),
               let index = appliances.firstIndex(where: { $0.id == old.appliance.id }) {
                if old.fields.contains("location") { appliances[index].location = old.appliance.location }
                if old.fields.contains("make") { appliances[index].make = old.appliance.make }
                if old.fields.contains("model") { appliances[index].model = old.appliance.model }
            }
            if let entry = f["entry"] as? String, let old = vehicleChanges.removeValue(forKey: entry),
               let index = vehicles.firstIndex(where: { $0.id == old.vehicle.id }) {
                if old.fields.contains("make") { vehicles[index].make = old.vehicle.make }
                if old.fields.contains("model") { vehicles[index].model = old.vehicle.model }
                if old.fields.contains("year") { vehicles[index].year = old.vehicle.year }
            }
            if let entry = f["entry"] as? String, let change = filterChanges.removeValue(forKey: entry) {
                filterFacts[change.key] = change.previous
            }
            if let entry = f["entry"] as? String, let id = addedEntities.removeValue(forKey: entry) {
                people.removeAll { $0.id == id }
                animals.removeAll { $0.id == id }
                vehicles.removeAll { $0.id == id }
                providers.removeAll { $0.id == id }
                appliances.removeAll { $0.id == id }
            }
            if let entry = f["entry"] as? String, let removed = removedLinks.removeValue(forKey: entry),
               let i = providers.firstIndex(where: { $0.id == removed.provider }) {
                providers[i].jobs?.append(removed.job)
            }
            if let entry = f["entry"] as? String, let removedItems = removedItems.removeValue(forKey: entry) {
                listItems[removedItems.list, default: []].insert(contentsOf: removedItems.items, at: 0)
            }
            return done()
        case "list":
            let id = (f["list"] as? String) ?? previewGroceriesID
            guard let row = listHeaders.first(where: { $0.id == id }), !row.hidden || previewScreenCode == nil else {
                throw PreviewRefusal(code: "not_there")
            }
            let isGroceries = id == previewGroceriesID
            let items = listItems[id] ?? []
            // The sample has Bread at the front. Add it to reveal Rice.
            let recent = ["Bread", "Apples", "Oats", "Pasta", "Peaches", "Olive oil", "Rice", "Yogurt"]
            let list = FamilyList(
                id: id,
                name: row.name,
                icon: row.icon,
                groceries: isGroceries,
                made: true,
                toGet: items.filter { !$0.ticked },
                ticked: items.filter(\.ticked),
                chips: recent,
                suggestions: Array(recent.filter { choice in
                    !items.contains { $0.text == choice }
                }.prefix(6)),
                isPrivate: row.hidden
            )
            return ["list": try encode(list)]
        case "chores":
            let day = (f["on"] as? String).flatMap(Day.init) ?? today
            let eli = "5a1e0000000000000000000000000003", nora = "5a1e0000000000000000000000000004"
            let c1 = Chore(id: "c4000000000000000000000000000001", title: "Make your bed", icon: "bed", days: 127, stars: 1, forWhom: [eli, nora], editRevision: "preview-bed")
            let c2 = Chore(id: "c4000000000000000000000000000002", title: "Feed Biscuit", icon: "bowl", days: 127, stars: 1, forWhom: [eli], editRevision: "preview-bowl")
            let chart = ChoresDay(
                on: day,
                children: [
                    ChildChores(child: eli, name: "Eli", picture: "person-01", colour: "orange", stars: 12,
                                chores: [ChoreToday(chore: c1.id, title: c1.title, icon: c1.icon, stars: 1, days: 127, done: nil, editRevision: c1.editRevision),
                                         ChoreToday(chore: c2.id, title: c2.title, icon: c2.icon, stars: 1, days: 127, done: nil, editRevision: c2.editRevision)],
                                left: 2,
                                goal: Goal(reward: "r1000000000000000000000000000001", title: "Movie night", icon: "film", stars: 15, have: 12, reached: false, child: eli, editRevision: "preview-eli")),
                    ChildChores(child: nora, name: "Nora", picture: nil, colour: "blue", stars: 8,
                                chores: [ChoreToday(chore: c1.id, title: c1.title, icon: c1.icon, stars: 1, days: 127, done: nil, editRevision: c1.editRevision)],
                                left: 1,
                                goal: Goal(reward: "r1000000000000000000000000000002", title: "Ice cream", icon: "treat", stars: 10, have: 8, reached: false, child: nora, editRevision: "preview-nora")),
                ],
                family: Goal(reward: "r1000000000000000000000000000003", title: "Zoo trip", icon: "park", stars: 40, have: 20, reached: false, child: nil, editRevision: "preview-family"),
                chores: [c1, c2]
            )
            return ["chores": try encode(chart)]
        case "device_settings":
            let device = (f["device"] as? String) ?? "de000000000000000000000000000001"
            let shared = previewScreenCode != nil
            let settings = DeviceSettings(device: device, shared: shared, name: shared ? "Kitchen" : "Sam's iPhone", familyScreen: shared,
                                          chores: true, lists: true, todos: true, restsAfter: 5, nightFrom: 21 * 60, nightTo: 6 * 60 + 30,
                                          codeSet: shared, calendars: [], deviceType: shared ? "tablet" : nil,
                                          hubDevices: shared && hub.on ? [PreviewHub.device] : [])
            return ["settings": try encode(settings)]
        case "colours":
            let choices = ["teal", "violet", "orange", "blue", "rose", "brown", "green", "plum", "red", "slate"]
            var map: [RowID: PersonColour] = [:]
            for (i, e) in (people + animals).enumerated() {
                map[e.id] = PersonColour(colour: choices[i % choices.count], picked: false)
            }
            return try encode(Colours(colours: map, choices: choices)) as? [String: Any] ?? [:]
        case "add_todo":
            let id = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
            todos.append(DueTodo(id: id, title: f["title"] as? String ?? "", who: f["who"] as? String, due: nil, target: false, weekOf: nil,
                                 showsFrom: nil, showing: true, overdue: false, done: false, repeats: false, lastDone: nil, open: true, stopped: nil,
                                 about: f["about"] as? [String] ?? [], isPrivate: f["private"] as? Bool))
            return done(id)
        case "tick", "not_needed":
            let id = f["todo"] as? String
            todos.removeAll { $0.id == id }
            return done(id ?? "")
        case "add_entity":
            let entity = f["entity"] as? [String: Any] ?? [:]
            let id = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
            let fields = entity["fields"] as? [String: Any] ?? [:]
            var s = EntitySummary(id: id, name: entity["name"] as? String ?? "", picture: entity["picture"] as? String, kind: fields["kind"] as? String, kindLabel: nil)
            switch fields["type"] as? String {
            case "animal": animals.append(s)
            case "vehicle":
                s.entityType = .vehicle
                s.make = fields["make"] as? String
                s.model = fields["model"] as? String
                s.year = fields["year"] as? Int
                vehicles.append(s)
            case "provider":
                let job = fields["does"] as? String
                let extra = f["with"] as? [String: Any]
                let details = extra?["details"] as? [String: Any]
                s = EntitySummary(id: id, name: s.name, picture: s.picture, kind: job, kindLabel: job?.capitalized, entityType: .provider)
                if let field = ProviderCatalog.field(job), let value = details?[field] as? String {
                    s.providerFocus = Choice(id: value, label: ProviderCatalog.label(value))
                }
                if job == "insurer" { policyNumbers[id] = fields["account"] as? String }
                providers.append(s)
                for use in extra?["looks_after"] as? [[String: Any]] ?? [] {
                    if let role = use["job"] as? String { link(use["entity"] as? String, job: role, to: providers.count - 1) }
                }
            case "appliance":
                s.entityType = .appliance
                s.model = fields["model"] as? String
                s.make = fields["make"] as? String
                s.location = fields["location"] as? String
                appliances.append(s)
            default: people.append(s)
            }
            let reply = done(id)
            if let entry = reply["entry"] as? String { addedEntities[entry] = id }
            return reply
        case "start", "join", "recover":
            // A preview has no Rust store. Reflect the fixture's founding entry once.
            if name == "start", !setUp, let children = f["setup_children"] as? Bool {
                for app in children ? BuiltInApp.withChildren : BuiltInApp.withoutChildren {
                    appChanges[app.rawValue] = true
                }
            }
            setUp = true
            return try answer("status", [:])
        default:
            // Every other change succeeds and changes nothing.
            if f["id"] != nil { return done(f["entity"] as? String ?? f["todo"] as? String ?? UUID().uuidString) }
            throw CocoaError(.featureUnsupported)
        }
    }
}
