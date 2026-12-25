import Foundation

// The household and its home (crates/core's README, "The home"): the people, animals, vehicles, appliances and
// providers, their details, other names, who looks after what, notes, a page, Home's lists, search, and the words
// of each list.

enum AppSurface: String, Codable, Sendable {
    case personal, board, frame, hidden

    init(from decoder: Decoder) throws {
        let key = try decoder.singleValueContainer().decode(String.self)
        self = Self(rawValue: key) ?? .hidden
    }
}

/// The household's one row. A list nobody has said anything about is `unknown`.
struct Household: Codable, Hashable, Sendable {
    /// The Riveras.
    var name: String?
    /// America/Chicago.
    var timeZone: String?
    var address: String?
    /// unknown, none or complete.
    var peopleList: String
    var animalsList: String
    var vehiclesList: String
    /// Where an event added in Homefellow is written; nil: kept in Homefellow only.
    var newEventsCalendar: RowID?
    /// sunday or monday; nil until the phone that started it says (read as Monday).
    var weekStarts: String?
    /// Coarse city/town label for local weather, when enabled ("Chicago, IL").
    var weatherPlace: String? = nil
    /// Coarse city latitude rounded to 0.01°.
    var weatherLat: String? = nil
    /// Coarse city longitude rounded to 0.01°.
    var weatherLon: String? = nil
    /// Temperature unit ("f" or "c"); nil follows device locale.
    var weatherUnit: String? = nil
    /// Optional built-in household apps (`lists`, `chores`, `contacts`, `photos`) and whether each is turned on.
    var apps: [String: Bool]? = nil
    /// Local permissions from Rust, independent of a household switch.
    var appAccess: [String: AppSurface]? = nil
    var canManageApps: Bool? = nil

    func surface(_ app: BuiltInApp) -> AppSurface { appAccess?[app.rawValue] ?? .hidden }
    func enabled(_ app: BuiltInApp) -> Bool { apps?[app.rawValue] == true }

    /// The household's zone, or the phone's while it has none.
    var zone: TimeZone { timeZone.flatMap(TimeZone.init(identifier:)) ?? .current }
    var listsEnabled: Bool { enabled(.lists) }
    var choresEnabled: Bool { enabled(.chores) }
    var contactsEnabled: Bool { enabled(.contacts) }
    var photosEnabled: Bool { enabled(.photos) }
}

/// A change to the household's row: only the fields set are changed.
struct HouseholdChange: Encodable, Equatable, Sendable {
    var name: Field<String> = .keep
    var timeZone: Field<String> = .keep
    var address: Field<String> = .keep
    /// unknown, none, complete.
    var peopleList: Field<String> = .keep
    var animalsList: Field<String> = .keep
    var vehiclesList: Field<String> = .keep
    var newEventsCalendar: Field<RowID> = .keep
    /// sunday or monday.
    var weekStarts: Field<String> = .keep
    var weatherPlace: Field<String> = .keep
    var weatherLat: Field<String> = .keep
    var weatherLon: Field<String> = .keep
    var weatherUnit: Field<String> = .keep

    enum CodingKeys: String, CodingKey {
        case name, timeZone, address, peopleList, animalsList, vehiclesList, newEventsCalendar, weekStarts
        case weatherPlace, weatherLat, weatherLon, weatherUnit
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(name, forKey: .name)
        try c.encode(timeZone, forKey: .timeZone)
        try c.encode(address, forKey: .address)
        try c.encode(peopleList, forKey: .peopleList)
        try c.encode(animalsList, forKey: .animalsList)
        try c.encode(vehiclesList, forKey: .vehiclesList)
        try c.encode(newEventsCalendar, forKey: .newEventsCalendar)
        try c.encode(weekStarts, forKey: .weekStarts)
        try c.encode(weatherPlace, forKey: .weatherPlace)
        try c.encode(weatherLat, forKey: .weatherLat)
        try c.encode(weatherLon, forKey: .weatherLon)
        try c.encode(weatherUnit, forKey: .weatherUnit)
    }
}

/// What an entity is.
enum EntityType: String, Codable, CaseIterable, Sendable {
    case person, animal, vehicle, appliance, provider
}

/// A person's columns. Only the fields set are written.
struct PersonFields: Hashable, Sendable {
    /// March 3, or May 9, 2018.
    var birthday: Field<PartialDate> = .keep
    /// adult, child or other.
    var role: Field<String> = .keep
    /// A grandparent who visits is false.
    var livesHere: Field<Bool> = .keep
    var phone: Field<String> = .keep
    var email: Field<String> = .keep
}

/// An animal's columns.
struct AnimalFields: Hashable, Sendable {
    /// dog, cat, bird, fish, rabbit, other.
    var kind: Field<String> = .keep
    var breed: Field<String> = .keep
    var born: Field<PartialDate> = .keep
}

/// A vehicle's columns.
struct VehicleFields: Hashable, Sendable {
    /// car, motorcycle, bicycle, boat, trailer, other.
    var kind: Field<String> = .keep
    var make: Field<String> = .keep
    var model: Field<String> = .keep
    var year: Field<Int> = .keep
    var plate: Field<String> = .keep
    var vin: Field<String> = .keep
    /// The month it runs out: 2027-03.
    var registrationExpires: Field<PartialDate> = .keep
}

/// An appliance's columns.
struct ApplianceFields: Hashable, Sendable {
    /// furnace, air_conditioner, water_heater, fridge, dishwasher, oven, washer, dryer, smoke_alarm, other.
    var kind: Field<String> = .keep
    var make: Field<String> = .keep
    var model: Field<String> = .keep
    var serial: Field<String> = .keep
    /// basement.
    var location: Field<String> = .keep
    var installed: Field<PartialDate> = .keep
    var warrantyUntil: Field<Day> = .keep
}

/// A provider's columns.
struct ProviderFields: Hashable, Sendable {
    /// Its main line of work: vet, groomer, dentist, internet…
    var does: Field<String> = .keep
    var phone: Field<String> = .keep
    var email: Field<String> = .keep
    var website: Field<String> = .keep
    var address: Field<String> = .keep
    /// An account or policy number, shown masked.
    var account: Field<String> = .keep
}

/// One type's columns, tagged by its type.
enum KindFields: Encodable, Hashable, Sendable {
    case person(PersonFields)
    case animal(AnimalFields)
    case vehicle(VehicleFields)
    case appliance(ApplianceFields)
    case provider(ProviderFields)

    var type: EntityType {
        switch self {
        case .person: .person
        case .animal: .animal
        case .vehicle: .vehicle
        case .appliance: .appliance
        case .provider: .provider
        }
    }

    /// Fields with nothing set, for a type.
    static func empty(_ type: EntityType) -> KindFields {
        switch type {
        case .person: .person(PersonFields())
        case .animal: .animal(AnimalFields())
        case .vehicle: .vehicle(VehicleFields())
        case .appliance: .appliance(ApplianceFields())
        case .provider: .provider(ProviderFields())
        }
    }

    private struct Key: CodingKey {
        var stringValue: String
        var intValue: Int? { nil }
        init(_ s: String) { stringValue = s }
        init?(stringValue: String) { self.stringValue = stringValue }
        init?(intValue: Int) { nil }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        try c.encode(type, forKey: Key("type"))
        switch self {
        case .person(let f):
            try c.encode(f.birthday, forKey: Key("birthday")); try c.encode(f.role, forKey: Key("role"))
            try c.encode(f.livesHere, forKey: Key("livesHere")); try c.encode(f.phone, forKey: Key("phone"))
            try c.encode(f.email, forKey: Key("email"))
        case .animal(let f):
            try c.encode(f.kind, forKey: Key("kind")); try c.encode(f.breed, forKey: Key("breed")); try c.encode(f.born, forKey: Key("born"))
        case .vehicle(let f):
            try c.encode(f.kind, forKey: Key("kind")); try c.encode(f.make, forKey: Key("make")); try c.encode(f.model, forKey: Key("model"))
            try c.encode(f.year, forKey: Key("year")); try c.encode(f.plate, forKey: Key("plate")); try c.encode(f.vin, forKey: Key("vin"))
            try c.encode(f.registrationExpires, forKey: Key("registrationExpires"))
        case .appliance(let f):
            try c.encode(f.kind, forKey: Key("kind")); try c.encode(f.make, forKey: Key("make")); try c.encode(f.model, forKey: Key("model"))
            try c.encode(f.serial, forKey: Key("serial")); try c.encode(f.location, forKey: Key("location"))
            try c.encode(f.installed, forKey: Key("installed")); try c.encode(f.warrantyUntil, forKey: Key("warrantyUntil"))
        case .provider(let f):
            try c.encode(f.does, forKey: Key("does")); try c.encode(f.phone, forKey: Key("phone")); try c.encode(f.email, forKey: Key("email"))
            try c.encode(f.website, forKey: Key("website")); try c.encode(f.address, forKey: Key("address")); try c.encode(f.account, forKey: Key("account"))
        }
    }
}

/// A new person, animal, vehicle, appliance or provider. Only the name is needed.
struct NewEntity: Encodable, Equatable, Sendable {
    var name: String
    /// A painted face's name (`animal-03`) or a file's id; nil: their letter.
    var picture: String?
    var fields: KindFields
}

/// What's added with a new entity in the same change, so one Undo takes back the lot: its typed details
/// (`filter_size`), the jobs a provider does, and to-dos about it.
struct AddedWith: Encodable, Equatable, Sendable {
    /// By typed entry id: `filter_size` "16 × 25 × 1".
    var details: [String: CoreValue] = [:]
    /// For a provider: who it looks after, and what for.
    var looksAfter: [NewUse] = []
    /// Each is about the new entity.
    var todos: [NewTodo] = []
    /// The id to give it, made on the phone when adding starts (32 lower-case hex), so its colour is its own from
    /// the first step. One already taken is passed over.
    var id: RowID?

    /// The review that produced the dates and intervals of these to-dos.
    var appliance: ApplianceReview?

    var isEmpty: Bool { details.isEmpty && looksAfter.isEmpty && todos.isEmpty && id == nil && appliance == nil }
}

/// One job a provider does: for someone or something (nil: the household as a whole).
struct NewUse: Encodable, Hashable, Sendable {
    var entity: RowID?
    /// vet, plumber…
    var job: String
}

/// A change to an entity. Its type can't change.
struct EntityChange: Encodable, Sendable {
    var name: Field<String> = .keep
    var picture: Field<String> = .keep
    /// Its own type's columns.
    var fields: KindFields?

    enum CodingKeys: String, CodingKey { case name, picture, fields }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(name, forKey: .name)
        try c.encode(picture, forKey: .picture)
        try c.encodeIfPresent(fields, forKey: .fields)
    }
}

/// The whole draft is one command. Missing fields stay unchanged, explicit null clears.
struct EntityPageEdit: Encodable, Sendable {
    struct Custom: Encodable, Sendable {
        let name: String
        let previousName: String?
        let value: CoreValue
    }

    let revision: String
    var change = EntityChange()
    var details: [String: CoreValue] = [:]
    var colour: Field<String> = .keep
    var addNames: [String] = []
    var removeNames: [RowID] = []
    var custom: Custom?

    enum CodingKeys: String, CodingKey { case revision, change, details, colour, addNames, removeNames, custom }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(revision, forKey: .revision)
        try c.encode(change, forKey: .change)
        try c.encode(details, forKey: .details)
        try c.encode(colour, forKey: .colour)
        try c.encode(addNames, forKey: .addNames)
        try c.encode(removeNames, forKey: .removeNames)
        try c.encodeIfPresent(custom, forKey: .custom)
    }
}

/// One entity in a Home list.
struct EntitySummary: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let name: String
    let picture: String?
    /// Its kind, role or line of work: dog, child, vet.
    let kind: String?
    /// What that's shown as: "Dog", "Child", "Vet".
    let kindLabel: String?
    /// Its type.
    var entityType: EntityType? = nil
    /// A person: whether they live here; nil if nobody has said.
    var livesHere: Bool? = nil
    /// An animal's breed.
    var breed: String? = nil
    /// A vehicle's year.
    var year: Int? = nil
    /// A vehicle's or an appliance's make.
    var make: String? = nil
    /// A vehicle's model.
    var model: String? = nil
    /// Where an appliance is: basement.
    var location: String? = nil
    /// A provider's jobs and who each is for (`other` nil: the household), as its page gives them.
    var jobs: [Job]? = nil
    var providerFocus: Choice? = nil
    /// When and why it left, for one in `gone`.
    var left: Left? = nil
    /// A person's or an animal's colour, theirs everywhere.
    var colour: String? = nil
}

/// Home's lists, each by name, with the household's unknown/none/complete for people, animals and vehicles.
struct HomeLists: Codable, Hashable, Sendable {
    var people: [EntitySummary]
    var animals: [EntitySummary]
    var vehicles: [EntitySummary]
    var appliances: [EntitySummary]
    var providers: [EntitySummary]
    var peopleList: String
    var animalsList: String
    var vehiclesList: String
    /// Everything that's gone, by name, each with `left`: "No longer here".
    var gone: [EntitySummary]? = nil
    var guide: HomeAreaGuide? = nil

    static let empty = HomeLists(people: [], animals: [], vehicles: [], appliances: [], providers: [], peopleList: "unknown", animalsList: "unknown", vehiclesList: "unknown")
}

/// One column or typed detail on a page: its id, label, value, and the value's label for a word.
struct ShownDetail: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let label: String
    /// Nothing when nobody has said.
    let value: CoreValue
    let valueLabel: String?
    /// What sort of value it takes, for the control: text, number, yes_no, day, day_year_optional, day_optional,
    /// any_date, moment, length, choice or row.
    var valueKind: String? = nil
    /// For a choice, every word it may take.
    var choices: [Choice]? = nil

    /// Older saved examples can omit the kind. A live answer must fit the control it supplies.
    var fitsControl: Bool {
        guard let valueKind else { return true }
        switch value {
        case .null: return true
        case .number: return valueKind == "number"
        case .bool: return valueKind == "yes_no"
        case .text: return valueKind != "number" && valueKind != "yes_no"
        }
    }
}

/// A free-form detail: "Favourite toy: the green ball".
struct FreeDetail: Codable, Hashable, Sendable {
    let name: String
    let value: CoreValue
    var label: String? = nil
    var requiresUnlock: Bool? = nil
    var displayName: String { label ?? name }
}

/// Another name an entity goes by ("the dog"), with its row to remove it by.
struct OtherName: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let name: String
}

/// One "who looks after what" as a page shows it.
struct Job: Codable, Hashable, Identifiable, Sendable {
    /// The `uses` row, to remove it by.
    let id: RowID
    /// The other side: the provider, or on a provider's page who it looks after (nil: the whole household).
    let other: RowID?
    let otherName: String
    /// vet, groomer…
    let job: String?
    let jobLabel: String?
    var phone: String? = nil
}

/// A dated note.
struct Note: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let on: Day?
    let text: String
    /// Who wrote it.
    let by: RowID?
    /// Never shown on a family screen.
    var isPrivate: Bool? = nil

    var editRevision: String? = nil

    var isPrivateNote: Bool { isPrivate ?? false }

    enum CodingKeys: String, CodingKey {
        case id, on, text, by, editRevision
        case isPrivate = "private"
    }
}

/// When and why an entity left: the sold car.
struct Left: Codable, Hashable, Sendable {
    let on: String?
    let why: String?
    /// "Sold", when `why` is one of the reasons offered (`goneReasons`); otherwise show `why` as typed.
    var whyLabel: String? = nil
}

/// The date and optional age on a person's page.
struct NextBirthday: Codable, Hashable, Sendable {
    let event: RowID
    let day: Day
    let turns: Int?
}

/// Everything an entity's page shows.
struct EntityPage: Codable, Hashable, Sendable {
    let id: RowID
    let entityType: EntityType
    let name: String
    let picture: String?
    /// Set when it's no longer here.
    let left: Left?
    /// Its type's columns, set or not, in the schema's order.
    let columns: [ShownDetail]
    /// Typed details that fit its kind now.
    let typed: [ShownDetail]
    /// Typed details its kind could have that aren't filled in: "Add a detail" offers these.
    let typedUnfilled: [ShownDetail]
    let free: [FreeDetail]
    let otherNames: [OtherName]
    /// Who looks after it, and what for.
    let providers: [Job]
    /// For a provider: who and what it looks after.
    let looksAfter: [Job]
    /// Latest first.
    let notes: [Note]
    var service: ServiceHistory? = nil
    var supplies: [HouseholdSupply]? = nil
    /// Open to-dos about it.
    let todos: [DueTodo]
    /// Its events in the next 60 days.
    let events: [Occurrence]
    /// From the saved birthday, even outside the sixty-day calendar.
    var nextBirthday: NextBirthday? = nil
    /// Opaque version of this record and its other names when the page was read.
    var editRevision: String? = nil
}

/// One entity a search found, best first; gone ones last.
struct Found: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let name: String
    /// What matched, such as a name, a job ("vet") or a filter code.
    let matched: String
    let entityType: EntityType
    let kind: String?
    let gone: Bool
    /// Out of 100.
    let score: Int
}

/// A typed detail a form offers for a kind ("Dog" offers microchip and rabies shot due).
struct DetailField: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let label: String
    /// text, date, length or word.
    let valueType: String
    /// For a word, its choices.
    let choices: [Choice]
    /// As `ShownDetail.valueKind`: dates by the forms allowed.
    var valueKind: String? = nil
}
