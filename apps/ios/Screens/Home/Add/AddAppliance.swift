import Foundation

// Something at home (docs/app.md section 16): the house's systems first, since they're the ones with reminders,
// then the appliances. Its brand from a short list for its kind, its age as a range ("roughly beats exactly"), the
// questions that drive a reminder (the furnace's filter, the smoke alarms' batteries), where it is, and the model
// number picked from the label's lines. Plain values and functions, checked in AddFlowTests.swift.

/// Something at home, as said so far.
struct ApplianceDraft: Hashable, Sendable {
    /// furnace, air_conditioner, water_heater, smoke_alarm, fridge…; other.
    var kind: String?
    /// The name typed for something else ("The sump pump").
    var name: String?
    /// The brand; "" is Don't know (said, and nothing saved).
    var brand: String?
    var age: ApplianceAge?
    /// The furnace's or air conditioner's filter.
    var filterLast: HowLongAgo?
    /// "16 × 25 × 1"; "" is Don't know.
    var filterSize: String?
    /// Where to find the filter, separate from the room the appliance is in.
    var filterLocation: String?

    var filterLabel: String? {
        switch kind {
        case "fridge": "Water filter"
        case "furnace", "air_conditioner": "Air filter"
        default: nil
        }
    }
    /// The smoke alarms.
    var count: Int?
    var batteriesLast: HowLongAgo?
    /// 9-volt, AA, sealed; "" is Don't know.
    var batteryType: String? {
        didSet { if batteryType == "sealed" { batteriesLast = nil } }
    }
    var remindAboutTests = false
    var remindAboutBatteries: Bool {
        get { batteryType != "sealed" && batteriesLast != nil }
        set { batteriesLast = newValue && batteryType != "sealed" ? batteriesLast ?? .dontKnow : nil }
    }
    /// The water heater: one of the core's fuels ("" Don't know), or another typed (`fuelOther`).
    var fuel: String?
    var fuelOther: String?
    var flushedLast: HowLongAgo?
    var waterHeaterType: String? {
        didSet { if waterHeaterType != "tank" { flushedLast = nil } }
    }
    var remindAboutFlush: Bool {
        get { waterHeaterType == "tank" && flushedLast != nil }
        set { flushedLast = newValue && waterHeaterType == "tank" ? flushedLast ?? .dontKnow : nil }
    }
    var dryerVenting: String?
    /// The fridge's water filter: nil not said, true it has one.
    var waterFilter: Bool? {
        didSet {
            if kind == "fridge" && waterFilter != true {
                waterFilterModel = nil
                filterLocation = nil
                waterFilterLast = nil
                filterInterval = nil
            }
        }
    }
    var waterFilterModel: String?
    var waterFilterLast: HowLongAgo?
    var filterInterval: Int?

    var filterMonths: Int {
        get { filterInterval ?? (kind == "fridge" ? ApplianceCare.waterMonths : ApplianceCare.airMonths) }
        set { filterInterval = newValue }
    }

    /// A missing last-change answer means no reminder. "Don't know" is an explicit opt-in.
    var filterChange: HowLongAgo? {
        get { kind == "fridge" ? waterFilterLast : filterLast }
        set {
            if kind == "fridge" { waterFilterLast = waterFilter == true ? newValue : nil }
            else if kind == "furnace" || kind == "air_conditioner" { filterLast = newValue }
        }
    }

    var remindAboutFilter: Bool {
        get { filterChange != nil }
        set { filterChange = newValue ? filterChange ?? .dontKnow : nil }
    }

    var filterPart: String? {
        let value: String?
        switch kind {
        case "fridge" where waterFilter == true: value = waterFilterModel
        case "furnace", "air_conditioner": value = filterSize
        default: value = nil
        }
        guard let part = value?.trimmingCharacters(in: .whitespacesAndNewlines), !part.isEmpty else { return nil }
        return part
    }
    /// Where it is: Basement.
    var location: String?
    /// From the label.
    var modelNumber: String?
    var serial: String?
    var energy = EnergyDraft()

    /// What it's called: the name typed, or "The furnace", "The smoke alarms".
    var thingName: String? {
        if let name = name?.trimmingCharacters(in: .whitespacesAndNewlines), !name.isEmpty { return name }
        guard let kind, kind != "other" else { return nil }
        return ApplianceKinds.named(kind)
    }
}

/// Quick answers use the same keys as a saved item's detail sheet. Units belong to the
/// labels. A family's precise size stays as typed, including the decimal separator.
enum EnergyField: String, Sendable {
    case panels = "panel_count", power = "system_size", inverter = "inverter_type"
    case storage = "storage_capacity", app = "monitoring_app"

    static func fields(for kind: String?) -> [Self] {
        switch kind {
        case "solar_panels": [.panels, .power, .app]
        case "inverter": [.inverter, .app]
        case "home_battery": [.storage, .app]
        default: []
        }
    }

    static func next(in page: EntityPage) -> ShownDetail? {
        page.typedUnfilled.first { Self(rawValue: $0.id) != nil }
    }

    var label: String {
        switch self {
        case .panels: "Number of panels"
        case .power: "System size (kW)"
        case .inverter: "Inverter type"
        case .storage: "Capacity (kWh)"
        case .app: "Monitoring app"
        }
    }

    var choices: [(id: String, label: String)] {
        switch self {
        case .panels: ["12", "16", "20", "24", "32"].map { ($0, $0) }
        case .power: ["4", "6", "8", "10"].map { ($0, "\($0) kW") }
        case .storage: ["5", "10", "13.5", "15"].map { ($0, "\($0) kWh") }
        case .inverter: [("string", "String"), ("microinverter", "Microinverter"), ("hybrid", "Hybrid"), ("other", "Other")]
        case .app: []
        }
    }

    var action: String {
        switch self {
        case .panels: "Add panel count"
        case .power: "Add system size (kW)"
        case .inverter: "Choose inverter type"
        case .storage: "Add capacity (kWh)"
        case .app: "Add monitoring app"
        }
    }

    /// Full Edit must retain an unfinished number until corrected. Only clearing it removes a fact.
    func editValue(_ raw: String) -> HomeDetailValue {
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return .clear }
        if self == .panels { return HomeDetailControl.text(.number).enteredText(text) }
        return self == .inverter ? .word(text) : .text(raw)
    }

    func editText(_ value: HomeDetailValue?) -> String {
        if case .word(let word) = value { return word }
        return value?.fieldText ?? ""
    }

    static let countHint = "Enter a whole number of panels greater than zero."

    static func panelCount(_ raw: String) -> Int64? {
        let value = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let n = Int64(value), n > 0, n <= ClientLimits.maxSafeInteger else { return nil }
        return n
    }

    static func invalidCount(_ raw: String) -> Bool {
        !raw.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && panelCount(raw) == nil
    }
}

struct EnergyDraft: Hashable, Sendable {
    private var answers: [EnergyField: String] = [:]

    subscript(_ field: EnergyField) -> String {
        get { answers[field] ?? "" }
        set { answers[field] = newValue }
    }

    func details(for kind: String) -> [String: CoreValue]? {
        var details: [String: CoreValue] = [:]
        for field in EnergyField.fields(for: kind) {
            let text = self[field].trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { continue }
            switch field {
            case .panels:
                guard let count = EnergyField.panelCount(text) else { return nil }
                details[field.rawValue] = .number(count)
            case .inverter:
                guard field.choices.contains(where: { $0.id == text }) else { return nil }
                details[field.rawValue] = .text(text)
            default:
                details[field.rawValue] = .text(text)
            }
        }
        return details
    }
}

/// How old, roughly: never a year.
enum ApplianceAge: String, CaseIterable, Hashable, Sendable {
    case underFive, fiveToTen, overTen, dontKnow

    var label: String {
        switch self {
        case .underFive: "Under 5 years"
        case .fiveToTen: "5 to 10 years"
        case .overTen: "More than 10"
        case .dontKnow: "Don't know"
        }
    }

    /// When it was installed, as the years it lies between ("2016/2021", "2021/", "/2016"); nil for Don't know.
    func installedBetween(thisYear: Int) -> String? {
        switch self {
        case .underFive: "\(thisYear - 5)/"
        case .fiveToTen: "\(thisYear - 10)/\(thisYear - 5)"
        case .overTen: "/\(thisYear - 10)"
        case .dontKnow: nil
        }
    }

    /// The lower bound is the earliest possible year, not the date of installation.
    static func words(_ range: String) -> String? {
        let parts = range.split(separator: "/", omittingEmptySubsequences: false).map(String.init)
        guard parts.count == 2 else { return nil }
        switch (Int(parts[0]), Int(parts[1])) {
        case let (a?, b?): return "Between \(a) and \(b)"
        case let (a?, nil): return "\(a) or later"
        case let (nil, b?): return "Before \(b)"
        default: return nil
        }
    }
}

/// When something was last done, roughly.
typealias HowLongAgo = CareHistory

extension CareHistory {
    var label: String {
        switch self {
        case .thisMonth: "This month"
        case .oneToThree: "1 to 3 months ago"
        case .threeToSix: "3 to 6 months ago"
        case .thisYear: "This year"
        case .lastYear: "Last year"
        case .longer: "Longer ago"
        case .never: "Never"
        case .dontKnow: "Don't know"
        }
    }

    /// The answers for a filter changed every few months.
    static let months: [HowLongAgo] = [.thisMonth, .oneToThree, .threeToSix, .longer, .dontKnow]
    /// The answers for something done once a year.
    static let years: [HowLongAgo] = [.thisYear, .lastYear, .longer, .dontKnow]
}

enum ApplianceKinds {
    /// The house's systems, first, then the appliances.
    static let systems: [AddKind] = [
        AddKind(id: "furnace", label: "Furnace", symbol: "flame", fill: .peach),
        AddKind(id: "air_conditioner", label: "Air conditioner", symbol: "air.conditioner.horizontal", fill: .sky),
        AddKind(id: "water_heater", label: "Water heater", symbol: "heater.vertical", fill: .lilac),
        AddKind(id: "smoke_alarm", label: "Smoke alarms", symbol: "sensor", fill: .rose),
        AddKind(id: "solar_panels", label: "Solar panels", symbol: "sun.max.fill", fill: .sand),
        AddKind(id: "inverter", label: "Inverter", symbol: "bolt.fill", fill: .lilac),
        AddKind(id: "home_battery", label: "Home battery", symbol: "battery.100percent", fill: .sage),
    ]
    static let appliances: [AddKind] = [
        AddKind(id: "fridge", label: "Fridge", symbol: "refrigerator", fill: .sage),
        AddKind(id: "dishwasher", label: "Dishwasher", symbol: "dishwasher", fill: .sky),
        AddKind(id: "oven", label: "Oven", symbol: "oven", fill: .sand),
        AddKind(id: "washer", label: "Washer", symbol: "washer", fill: .lilac),
        AddKind(id: "dryer", label: "Dryer", symbol: "dryer", fill: .peach),
    ]
    static let other = AddKind(id: "other", label: "Something else", symbol: "ellipsis", fill: .sand)
    static let all = systems + appliances

    static func kind(_ id: String?) -> AddKind? {
        guard let id else { return nil }
        return all.first { $0.id == id } ?? other
    }

    /// What it's called by its kind: "The furnace", "The smoke alarms" (one entry for all of them, with a count).
    static func named(_ kind: String) -> String {
        switch kind {
        case "smoke_alarm": "The smoke alarms"
        case "air_conditioner": "The air conditioner"
        case "water_heater": "The water heater"
        default: "The " + (all.first { $0.id == kind }?.label.lowercased() ?? "thing")
        }
    }

    /// Kinds that ask what drives a reminder.
    static func asksReminders(_ kind: String?) -> Bool {
        ApplianceCare.reminderKinds.contains(kind ?? "")
    }

    static func filterFrequency(_ months: Int) -> String {
        months == 1 ? "Once a month" : "Every \(months) months"
    }

    static func quickChoices(for detail: String?, kind: String?) -> [String] {
        switch detail {
        case "location": places(for: kind)
        case "filter_size": filterSizes
        default: filterPlaces(detail)
        }
    }

    /// Common locations are suggestions only. Keep the room on the appliance separate.
    static func filterPlaces(_ detail: String?) -> [String] {
        ApplianceCare.filterPlaces[detail ?? ""] ?? []
    }

    static let filterSizes = ApplianceCare.filterSizes

    static func places(for kind: String?) -> [String] {
        ApplianceCare.places[kind ?? ""] ?? ApplianceCare.defaultPlaces
    }
    /// What a smoke alarm takes: (stored, shown).
    static let batteries: [(id: String, label: String)] = [("9-volt", "9-volt"), ("AA", "AA"), ("sealed", "Sealed, lasts 10 years")]
    /// A water heater's fuel: (stored, shown).
    static let fuels: [(id: String, label: String)] = [("gas", "Gas"), ("electric", "Electric"), ("propane", "Propane"), ("oil", "Oil")]
}

/// The editor owns these words. Rust has already selected the tasks,
/// recurrence and first dates. Keep the same timing through confirmation.
enum ApplianceReminders {
    struct Reminder: Hashable {
        let title: String
        let line: String
        let todo: NewTodo

        static func == (a: Reminder, b: Reminder) -> Bool { a.title == b.title && a.line == b.line }
        func hash(into h: inout Hasher) { h.combine(title); h.combine(line) }
    }

    static func all(_ a: ApplianceDraft, tasks: [AppliancePlan.Step]) -> [Reminder] {
        let name = HomeWords.inSentence(a.thingName ?? "it", type: .appliance, kind: a.kind)
        return tasks.map { step in
            let due = HomeWords.fullDay(step.firstDue)
            func reminder(_ title: String, _ line: String, note: String? = nil) -> Reminder {
                let todo = NewTodo(title: title, note: note, timing: .repeats(every: step.every, firstDue: step.firstDue))
                return Reminder(title: title, line: line, todo: todo)
            }
            switch step.task {
            case .airFilter, .waterFilter:
                let part = a.filterPart
                let water = step.task == .waterFilter
                let filter = water ? "water filter" : "filter"
                let title = "Change \(HomeWords.possessive(name)) \(filter)"
                let extra = part.map { water ? ". Filter code \($0)" : ", with a \($0) filter to buy" } ?? ""
                let often = ApplianceKinds.filterFrequency(step.every.count)
                return reminder(title, "\(often), first on \(due)\(extra).", note: part.map { "Filter: \($0)" })
            case .batteries:
                let what = [a.count.map(String.init), a.batteryType.flatMap { $0.isEmpty ? nil : $0 }].compactMap { $0 }.joined(separator: " ")
                let note = what.isEmpty ? nil : "\(what) batteries"
                return reminder("Change the smoke alarm batteries",
                                "Once a year, first on \(due)\(note.map { ": \($0)" } ?? "").", note: note)
            case .alarmTest:
                return reminder("Test the smoke alarms", "Once a month, first on \(due).")
            case .flush:
                return reminder("Flush \(name)", "Once a year, first on \(due).")
            }
        }
    }
}

/// The answers used for both the read and the one household save.
enum ApplianceSaving {
    static func choices(_ a: ApplianceDraft, today: Day) -> ApplianceChoices {
        var choices = ApplianceChoices(today: today)
        switch a.kind {
        case "smoke_alarm":
            choices.last = a.batteriesLast
            choices.monthlyTests = a.remindAboutTests
        case "water_heater":
            choices.last = a.flushedLast
        case "fridge", "furnace", "air_conditioner":
            choices.last = a.filterChange
            choices.filterMonths = a.filterInterval
        default: break
        }
        return choices
    }

    static func fields(_ a: ApplianceDraft, today: Day) -> (NewEntity, AddedWith)? {
        guard let kind = a.kind, let name = a.thingName, var details = a.energy.details(for: kind) else { return nil }
        func text(_ s: String?) -> Field<String> {
            guard let t = s?.trimmingCharacters(in: .whitespacesAndNewlines), !t.isEmpty else { return .keep }
            return .set(t)
        }
        let fields = ApplianceFields(kind: .set(kind), make: text(a.brand), model: text(a.modelNumber), serial: text(a.serial),
                                     location: text(a.location.map { $0.lowercased() }))
        if let r = a.age?.installedBetween(thisYear: today.year) { details["installed_between"] = .text(r) }
        if kind == "fridge", let present = a.waterFilter { details["has_water_filter"] = .bool(present) }
        if let part = a.filterPart { details[kind == "fridge" ? "water_filter_model" : "filter_size"] = .text(part) }
        if a.filterLabel != nil, kind != "fridge" || a.waterFilter == true,
           let place = a.filterLocation?.trimmingCharacters(in: .whitespacesAndNewlines), !place.isEmpty {
            details[kind == "fridge" ? "water_filter_location" : "filter_location"] = .text(place)
        }
        if kind == "smoke_alarm" {
            if let n = a.count { details["alarm_count"] = .number(Int64(n)) }
            if let b = a.batteryType, !b.isEmpty { details["battery_type"] = .text(b) }
        }
        if kind == "dryer", let venting = a.dryerVenting { details["dryer_venting"] = .text(venting) }
        if kind == "water_heater", let type = a.waterHeaterType { details["water_heater_type"] = .text(type) }
        if kind == "water_heater", let f = a.fuel, !f.isEmpty { details["fuel"] = .text(f) }
        // A fuel the list doesn't have is kept as typed, as a detail of the family's own.
        if kind == "water_heater", let f = a.fuelOther?.trimmingCharacters(in: .whitespaces), !f.isEmpty { details["free:Other fuel"] = .text(f) }
        let with = AddedWith(details: details)
        return (NewEntity(name: name, picture: nil, fields: .appliance(fields)), with)
    }
}
