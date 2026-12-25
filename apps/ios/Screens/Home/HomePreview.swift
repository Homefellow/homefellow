import Foundation

// Home's preview fixtures and answers (Core/Preview/PreviewRunner.swift, `PreviewArea`). Home's own states that
// the seeded Riveras can't show are answered here, chosen by `HomePreview.variant` (set by a place, with the
// app launched `-HFPreview YES`): an empty home (Sam alone), a home with only people, a list with one thing, and
// a very long list. With no variant, the Riveras are answered as the preview holds them.
enum HomePreview: PreviewArea {
    enum Variant: String { case empty, people, one, long, longName, child }

    /// The state to answer, or nil for the Riveras as they are.
    nonisolated(unsafe) static var variant: Variant?

    static func add(to riveras: PreviewRiveras) {}

    static func answer(_ command: String, _ fields: [String: Any], _ riveras: PreviewRiveras) throws -> [String: Any]? {
        guard let variant else { return nil }
        switch command {
        // Looking as a child's device (a place only): the Riveras as Eli's iPad sees them.
        case "status" where variant == .child:
            return ["state": "member", "household": "40000000000000000000000000000001", "adult": false, "device": "de000000000000000000000000000002",
                    "person": "5a1e0000000000000000000000000003", "unsent": 0]
        case "entity_page" where variant == .child:
            // A person's page with who they are and where they live, as the core gives them.
            let id = fields["entity"] as? String ?? ""
            guard let e = riveras.people.first(where: { $0.id == id }) else { return nil }
            let page = EntityPage(id: e.id, entityType: .person, name: e.name, picture: e.picture, left: nil,
                                  columns: [ShownDetail(id: "role", label: "Role", value: .text(e.kind ?? "adult"), valueLabel: e.kindLabel, valueKind: "choice"),
                                            ShownDetail(id: "lives_here", label: "Lives here", value: .bool(true), valueLabel: nil, valueKind: "yes_no"),
                                            ShownDetail(id: "birthday", label: "Birthday", value: .null, valueLabel: nil, valueKind: "day_year_optional"),
                                            ShownDetail(id: "phone", label: "Phone", value: .null, valueLabel: nil, valueKind: "text"),
                                            ShownDetail(id: "email", label: "Email", value: .null, valueLabel: nil, valueKind: "text")],
                                  typed: [], typedUnfilled: [], free: [], otherNames: [], providers: [], looksAfter: [], notes: [],
                                  todos: [], events: [])
            return ["page": try riveras.encode(page)]
        case _ where variant == .child: return nil
        case "household" where variant == .longName:
            let h = Household(name: "The Okonkwo-Lindqvist family", timeZone: riveras.zone.identifier, address: nil, peopleList: "complete",
                              animalsList: "complete", vehiclesList: "complete", newEventsCalendar: nil, weekStarts: "sunday")
            return ["household": try riveras.encode(h)]
        case "home_lists" where variant == .longName: return nil
        case "home_lists": return try riveras.homeListsReply(lists(variant, riveras))
        case "guided_questions":
            let pets = GuidedQuestion(id: "pets", ask: "Do you have any pets?", answer: "none_or_names", no: "No pets", hint: "Their names, one at a time", choices: [])
            let net = GuidedQuestion(id: "internet", ask: "Who's your internet with?", answer: "provider", no: "No internet", hint: "The company's name", choices: [])
            return ["questions": try riveras.encode(variant == .long ? [net] : [pets, net])]
        default: return nil
        }
    }

    private static func lists(_ v: Variant, _ r: PreviewRiveras) -> HomeLists {
        var l = HomeLists.empty
        switch v {
        case .empty:
            l.people = Array(r.people.prefix(1))
        case .people:
            l.people = r.people
            l.peopleList = "complete"
        case .longName, .child:
            break
        case .one:
            l.people = r.people
            l.animals = r.animals
            l.vehicles = r.vehicles
            l.providers = r.providers
        case .long:
            l.people = r.people
            l.animals = r.animals
            l.vehicles = r.vehicles
            let names = ["Lincoln Elementary", "Dr. Lee", "Riverside Pediatrics", "Green Thumb Landscaping", "Comcast", "ComEd", "Nicor Gas",
                         "State Farm", "Sparkle Cleaning", "Joe's Garage", "Little Stars Daycare", "City Water", "Paws & Claws", "Happy Tails Grooming",
                         "Bright Smiles Orthodontics", "Lakeview Vet", "T-Mobile", "Allstate", "Swim Academy", "Piano with Ms. Ortiz"]
            let jobs = ["school", "dentist", "doctor", "landscaping", "internet", "electricity", "gas", "insurer", "cleaning", "mechanic",
                        "childcare", "water", "vet", "groomer", "dentist", "vet", "phone", "insurer", "other", "other"]
            l.providers = zip(names, jobs).enumerated().map { i, p in
                EntitySummary(id: String(format: "9a55%028d", i + 10), name: p.0, picture: nil, kind: p.1, kindLabel: HomeWords.capitalisedFirst(p.1))
            }.sorted { $0.name < $1.name }
            l.appliances = ["The furnace", "The fridge", "The dishwasher", "The washer", "The dryer", "The water heater"].enumerated().map { i, n in
                EntitySummary(id: String(format: "a991%028d", i), name: n, picture: nil,
                              kind: ["furnace", "fridge", "dishwasher", "washer", "dryer", "water_heater"][i], kindLabel: nil)
            }
        }
        return l
    }
}
