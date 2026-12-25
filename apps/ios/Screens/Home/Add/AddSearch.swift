import Foundation

// The one search `+` opens (docs/app.md section 16): what's already in the home first, then every kind the sheet
// can add, found by its words or its other words ("daycare" is childcare). Plain functions,
// checked in AddFlowTests.swift.

/// Where the adding sheet opens.
enum AddStart: String, Hashable, Identifiable, Sendable {
    /// The one search, with the kinds under it.
    case search
    /// Someone who helps.
    case helper
    /// A car or bike.
    case vehicle
    /// Something at home.
    case appliance
    var id: String { rawValue }

    var root: AddStep {
        switch self {
        case .search: .search
        case .helper: .helperDoes
        case .vehicle: .vehicleKind
        case .appliance: .applianceKind
        }
    }
}

/// What a result does when tapped.
enum AddAction: Hashable, Sendable {
    /// Opens the page of something already here.
    case open(RowID)
    case airFilter
    /// Someone who helps, of this kind: straight to "Which one?".
    case helper(String)
    case profile(job: String, focus: String?, company: String?)
    /// A car or bike: its kind, and its make and model when the words named them.
    case vehicle(kind: String?, make: String?, model: String?)
    /// Something at home: its kind, and its brand when the words named one.
    case appliance(kind: String?, brand: String?, name: String? = nil)
    /// The form for adding someone or a pet, with its kind chosen.
    case form(HomeAddition, kind: String?)
}

/// One result of the search, or one of the kinds under an empty one.
struct AddResult: Identifiable, Hashable, Sendable {
    let title: String
    let detail: String
    let picture: AddPicture.Shown
    let action: AddAction
    var id: String { "\(action)|\(title)" }
    var isSaved: Bool {
        if case .open = action { return true }
        return false
    }
}

enum AddSearch {
    /// Under an empty search: the five things the sheet adds, people who help first.
    static let starts: [AddResult] = [
        AddResult(title: "Someone who helps", detail: "A vet, a plumber, the internet", picture: .symbol("person.2", .sage), action: .helper("")),
        AddResult(title: "A car or bike", detail: "Or a boat, a trailer", picture: .symbol("car", .sand), action: .vehicle(kind: nil, make: nil, model: nil)),
        AddResult(title: "Something at home", detail: "The furnace, the fridge, smoke alarms", picture: .symbol("flame", .peach), action: .appliance(kind: nil, brand: nil)),
        AddResult(title: "A pet", detail: "", picture: .symbol("pawprint", .rose), action: .form(.pet, kind: nil)),
        AddResult(title: "Someone", detail: "In the family, at home or not", picture: .symbol("person", .sky), action: .form(.someone, kind: nil)),
    ]

    /// A kind with the words it's found by.
    private struct Entry {
        let result: AddResult
        let keys: [String]
        /// A model ranks a little below a kind or a make that matches as well.
        var isModel = false
    }

    private static let vehicleKinds: [(id: String, word: String, symbol: String, other: [String])] = [
        ("car", "car", "car", ["auto", "vehicle", "suv", "truck", "minivan"]),
        ("motorcycle", "motorcycle", "motorcycle", ["motorbike", "bike", "scooter"]),
        ("bicycle", "bicycle", "bicycle", ["bike", "ebike", "e-bike", "cycle"]),
        ("boat", "boat", "sailboat", []),
        ("trailer", "trailer", "truck.box", []),
    ]

    private static let applianceOther: [String: [String]] = [
        "fridge": ["refrigerator", "water filter", "fridge filter", "refrigerator filter"], "air_conditioner": ["ac", "hvac", "air con", "aircon", "cooling", "heat pump"],
        "furnace": ["heater", "heating", "hvac"], "water_heater": ["hot water", "tank"],
        "solar_panels": ["solar", "pv", "photovoltaic", "solar array"],
        "inverter": ["solar inverter", "microinverter", "micro inverter"],
        "home_battery": ["battery backup", "powerwall", "energy storage"],
        "smoke_alarm": ["smoke detector", "detector", "alarm", "co alarm", "carbon monoxide"],
        "washer": ["washing machine", "laundry"], "dryer": ["tumble dryer", "laundry"], "oven": ["stove", "range", "cooker"],
        "dishwasher": ["dish"],
    ]

    private static let entries: [Entry] = {
        var out: [Entry] = [
            Entry(result: AddResult(title: "Air filter", detail: "Choose a furnace or AC", picture: .symbol("wind", .sage), action: .airFilter),
                  keys: ["filter", "air filter", "filter size", "air filter size", "furnace filter", "hvac filter", "ac filter", "air conditioner filter"])
        ]
        let catalog = ProviderCatalog.bundled
        for job in ["insurer", "doctor", "dentist"] {
            guard let kind = HelperKinds.kind(job) else { continue }
            for focus in catalog.profiles[job] ?? [] where focus != "other" {
                let label = ProviderCatalog.label(focus)
                let aliases = ["health_insurance": ["medical insurance"], "car_insurance": ["auto insurance"],
                               "home_insurance": ["homeowners insurance"], "pediatrician": ["pediatrics"]]
                out.append(Entry(result: AddResult(title: label, detail: kind.label, picture: .symbol(kind.symbol, kind.fill),
                                                   action: .profile(job: job, focus: focus, company: nil)),
                                 keys: [label.lowercased()] + (aliases[focus] ?? []), isModel: false))
            }
        }
        for name in Set(catalog.companies.values.flatMap { $0 }).sorted() {
            out.append(Entry(result: AddResult(title: name, detail: "Insurance company", picture: .symbol("shield", .lilac),
                                               action: .profile(job: "insurer", focus: nil, company: name)),
                             keys: [name.lowercased()], isModel: true))
        }
        for k in HelperKinds.all {
            out.append(Entry(result: AddResult(title: k.label, detail: "Someone who helps", picture: .symbol(k.symbol, k.fill), action: .helper(k.id)),
                             keys: [k.label.lowercased()] + (HelperKinds.otherWords[k.id] ?? [])))
        }
        for v in vehicleKinds {
            out.append(Entry(result: AddResult(title: "A \(v.word)", detail: "A car or bike", picture: .vehicle(BodyStyle.of(kind: v.id)),
                                               action: .vehicle(kind: v.id, make: nil, model: nil)),
                             keys: [v.word] + v.other))
        }
        for k in ApplianceKinds.all {
            out.append(Entry(result: AddResult(title: k.label, detail: "Something at home", picture: .symbol(k.symbol, k.fill),
                                               action: .appliance(kind: k.id, brand: nil)),
                             keys: [k.label.lowercased()] + (applianceOther[k.id] ?? [])))
        }
        // Start with a useful name without assigning an unrelated filter or tank.
        for (name, symbol) in [("Microwave", "microwave"), ("Freezer", "snowflake"), ("Boiler", "flame")] {
            out.append(Entry(result: AddResult(title: name, detail: "Something at home", picture: .symbol(symbol, .peach),
                                               action: .appliance(kind: "other", brand: nil, name: name)),
                             keys: [name.lowercased()]))
        }
        // A brand goes to the age of the kinds it makes: "carrier" is a Carrier furnace or air conditioner.
        for k in ApplianceKinds.all {
            for b in BrandLists.bundled.brands(k.id) {
                out.append(Entry(result: AddResult(title: "\(b) \(k.label.lowercased())", detail: "Something at home", picture: .symbol(k.symbol, k.fill),
                                                   action: .appliance(kind: k.id, brand: b)),
                                 keys: [b.lowercased()], isModel: true))
            }
        }
        // Makes and models from the bundled lists: "honda" goes to its models, "pilot" to its years.
        let lists = VehicleLists.bundled
        for make in lists.car.makes {
            out.append(Entry(result: AddResult(title: make.name, detail: "A car", picture: .vehicle(make.models.first?.body ?? .sedan),
                                               action: .vehicle(kind: "car", make: make.name, model: nil)),
                             keys: [make.name.lowercased()]))
        }
        for m in lists.motorcycle.makes where !lists.car.makes.contains(where: { $0.name == m }) {
            out.append(Entry(result: AddResult(title: m, detail: "A motorcycle", picture: .vehicle(.motorcycle), action: .vehicle(kind: "motorcycle", make: m, model: nil)),
                             keys: [m.lowercased()]))
        }
        for make in lists.car.makes {
            for model in make.models {
                out.append(Entry(result: AddResult(title: "\(make.name) \(model.name)", detail: model.body.label, picture: .vehicle(model.body),
                                                   action: .vehicle(kind: "car", make: make.name, model: model.name)),
                                 keys: [model.name.lowercased(), "\(make.name) \(model.name)".lowercased()], isModel: true))
            }
        }
        out.append(Entry(result: AddResult(title: "A pet", detail: "Dog, cat or another animal", picture: .symbol("pawprint", .rose), action: .form(.pet, kind: nil)),
                         keys: ["pet", "dog", "cat", "bird", "fish", "rabbit", "puppy", "kitten"]))
        out.append(Entry(result: AddResult(title: "Someone", detail: "Family, at home or not", picture: .symbol("person", .sky), action: .form(.someone, kind: nil)),
                         keys: ["someone", "person", "grandparent", "grandma", "grandpa", "baby"]))
        return out
    }()

    /// How well words match a key: 3 the same, 2 the key starts with them, 1 a word in the key does; 0 none.
    static func score(_ q: String, _ key: String) -> Int {
        if key == q { return 3 }
        if key.hasPrefix(q) { return 2 }
        if key.split(whereSeparator: { $0 == " " || $0 == "-" }).contains(where: { $0.hasPrefix(q) }) { return 1 }
        return 0
    }

    // Exact aliases only. Never strip an ending from a brand, model or family name.
    private static let aliases = [
        "filters": "filter", "air filters": "air filter", "water filters": "water filter",
        "hvac filters": "hvac filter", "furnace filters": "furnace filter",
        "washers": "washer", "washing machines": "washing machine", "dryers": "dryer",
        "fridges": "fridge", "refrigerators": "refrigerator", "furnaces": "furnace",
        "air conditioners": "air conditioner", "cars": "car", "vets": "vet",
        "veterinarian": "vet", "veterinarians": "vet", "groomers": "groomer", "grooming": "groomer",
        "doctors": "doctor", "physician": "doctor", "dentists": "dentist", "mechanics": "mechanic",
        "car repair": "mechanic", "policies": "insurance", "policy": "insurance"
    ]

    /// The kinds the words find, best first.
    static func kinds(_ query: String) -> [AddResult] {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !text.isEmpty else { return [] }
        let q = aliases[text] ?? text
        let scored = entries.enumerated().compactMap { i, e -> (Int, Int, AddResult)? in
            let s = e.keys.map { score(q, $0) }.max() ?? 0
            return s > 0 ? (s * 2 - (e.isModel ? 1 : 0), i, e.result) : nil
        }
        return scored.sorted { ($0.0, -$0.1) > ($1.0, -$1.1) }.map(\.2).map { r in
            // "dog" opens New pet with Dog already chosen.
            guard case .form(.pet, nil) = r.action, let kind = petKind(q) else { return r }
            return AddResult(title: r.title, detail: r.detail, picture: r.picture, action: .form(.pet, kind: kind))
        }
    }

    /// The pet's kind a search names ("dog", "kitten", "rabb"), when it names exactly one.
    static let petKeyKinds = ["dog": "dog", "puppy": "dog", "cat": "cat", "kitten": "cat", "bird": "bird", "fish": "fish", "rabbit": "rabbit"]
    static func petKind(_ query: String) -> String? {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return nil }
        let kinds = Set(petKeyKinds.filter { score(q, $0.key) >= 2 }.map(\.value))
        return kinds.count == 1 ? kinds.first : nil
    }

    /// Everything the words find: what's already here first (as the core's search ranks it), then the kinds.
    static func results(_ query: String, found: [Found], summary: (RowID) -> EntitySummary? = { _ in nil }) -> [AddResult] {
        let here = found.filter { !$0.gone }.prefix(3).map { f in
            AddResult(title: f.name, detail: alreadyHere(f, entity: summary(f.id)), picture: .none, action: .open(f.id))
        }
        return Array((here + kinds(query)).prefix(9))
    }

    /// "Already here", with what it is when that's known: "Already here, vet".
    static func alreadyHere(_ f: Found, entity: EntitySummary? = nil) -> String {
        if let line = HomeSearch.line(f, kindLabel: entity.flatMap(HomeWords.recordLine), location: entity?.location),
           !HomeWords.sameWords(line, f.kind ?? "") {
            return line
        }
        guard let kind = f.kind, let word = HomeWords.kindTap(f.entityType, kind) ?? (f.entityType == .provider ? HelperKinds.kind(kind)?.label : nil),
              !HomeWords.isOther(word) else { return "Already here" }
        return "Already here, \(word.lowercased())"
    }

    /// The kind of help the words found first, for "Or go straight to" Maps and Contacts.
    static func helperFound(_ results: [AddResult]) -> String? {
        for r in results {
            if case .helper(let does) = r.action, !does.isEmpty { return does }
            if case .profile(let job, _, nil) = r.action { return job }
        }
        return nil
    }
}

/// A query and its revision travel with the results. Views never render old rows while a new
/// search is waiting, including when a saved item changed without the search text changing.
struct HouseholdLookup {
    struct Request: Equatable {
        let query: String
        let revision: Int
        let retry: Int
    }

    let request: Request
    var found: [Found] = []
    var failed = false
    var phones: [RowID: String] = [:]
    var todos: [DueTodo] = []
    var events: [AgendaItem] = []
    var complete = false
    var partial = false

    func current(_ key: Request) -> Self? { key == request ? self : nil }

    @MainActor
    static func load(_ key: Request, store: HomeStore, includeAgenda: Bool, publish: (Self) -> Void) async {
        let q = key.query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !q.isEmpty else { return }
        try? await Task.sleep(for: .milliseconds(150))
        guard !Task.isCancelled else { return }
        var result = Self(request: key)
        do {
            result.found = try await store.read { try await $0.find(q, limit: includeAgenda ? 20 : 5) }
        } catch {
            result.failed = true
        }
        guard !Task.isCancelled else { return }
        publish(result)
        guard includeAgenda else { return }

        // These secondary reads must never block the saved rows or overwrite a later query.
        let today = store.today
        for f in result.found where f.entityType == .provider && !f.gone && f.score >= 70 {
            let page = try? await store.read { try await $0.entityPage(f.id, today: today) }
            guard !Task.isCancelled else { return }
            if let page, let phone = HomeWords.text(page, "phone") {
                result.phones[f.id] = phone
            }
        }
        let due = try? await store.read { try await $0.due(today: today) }
        guard !Task.isCancelled else { return }
        result.todos = HomeSearch.matching(due ?? [], q)
        let zone = store.zone
        let from = Moment(today.adding(days: -30).start(in: zone)), to = Moment(today.adding(days: 180).start(in: zone))
        let agenda = try? await store.read { try await $0.agenda(from: from, to: to) }
        guard !Task.isCancelled else { return }
        result.events = HomeSearch.matching(agenda?.items ?? [], q)
        result.partial = due == nil || agenda == nil
        result.complete = true
        publish(result)
    }
}

extension HomeSearch {
    /// Use the room or the specific subject of a link to distinguish similar records.
    static func line(_ f: Found, kindLabel: String?, location: String? = nil) -> String? {
        if f.gone { return "No longer here" }
        let m = f.matched.trimmingCharacters(in: .whitespaces)
        if f.entityType == .provider, let kindLabel, !m.contains("'s ") { return kindLabel }
        let reason = m.isEmpty || HomeWords.sameWords(m, f.name) ? kindLabel : HomeWords.capitalisedFirst(m)
        if f.entityType == .appliance, let location, !location.isEmpty {
            guard let reason else { return location }
            if !reason.localizedCaseInsensitiveContains(location) { return location + " · " + reason }
        }
        return reason
    }
}
