import Foundation

// A page's details (docs/app.md section 15): which ones a page lists for each type and in what order, their
// labels in the design's words, the control each is changed with (a field, taps, the birthday wheels, the
// calendar), what "Add a detail" offers, and turning what a person picked into the one core call that saves it.
// Plain functions, checked in HomeLogicTests.swift.

/// How a detail is changed.
enum HomeDetailControl: Equatable {
    /// Words in a field, with the keyboard that suits them.
    case text(Keyboard)
    /// A year, picked from a wheel.
    case year
    /// A birthday: month and day, the year optional (the birthday wheels).
    case birthday
    /// A date that may be a year, a month and year, or a whole day: when born, when installed.
    case partial
    /// A whole day, on the calendar picker.
    case day
    /// One word from a list, as taps.
    case choice
    /// How often: a number and a unit.
    case length
    /// Yes or no, a switch.
    case yesNo

    enum Keyboard: Equatable { case plain, phone, email, url, account, number }

    var isDate: Bool { self == .birthday || self == .partial || self == .day }

    var dateHint: String {
        switch self {
        case .birthday: "Choose a month and day."
        case .partial: "Choose a year."
        default: "Choose a month, day and year."
        }
    }

    /// The control for a value the core says a detail takes (`value_kind`); an unknown or missing kind is words
    /// in a field. The keyboard suits the detail (a phone number gets the phone pad).
    static func of(kind: String?, id: String) -> HomeDetailControl {
        switch kind {
        case "day": return .day
        case "day_year_optional": return .birthday
        case "day_optional", "any_date": return .partial
        case "number": return id == "year" ? .year : .text(.number)
        case "yes_no": return .yesNo
        case "length": return .length
        case "choice": return .choice
        default: return .text(keyboard(id))
        }
    }

    /// The keyboard for words, by what they are.
    static func keyboard(_ id: String) -> Keyboard {
        switch id {
        case "phone", "claims_phone", "roadside_phone", "after_hours_phone", "outage_phone": .phone
        case "email": .email
        case "website": .url
        case "account", "vin", "serial": .account
        default: .plain
        }
    }

    /// Number-pad input stays numeric through the typed detail save, including in full Edit.
    func enteredText(_ text: String) -> HomeDetailValue {
        guard !text.isEmpty else { return .clear }
        if self == .text(.number), let number = Int(text) { return .number(number) }
        return .text(text)
    }

    /// The control for a detail as a page shows it.
    static func of(_ d: ShownDetail) -> HomeDetailControl? { of(kind: d.valueKind, id: d.id) }

    /// The control for a detail a form offers when adding.
    static func of(_ f: DetailField) -> HomeDetailControl { of(kind: f.valueKind ?? (f.valueType == "word" ? "choice" : f.valueType), id: f.id) }
}

/// What a person picked for one detail, to be saved.
enum HomeDetailValue: Equatable {
    case text(String)
    case partial(PartialDate)
    case day(Day)
    case number(Int)
    case word(String)
    case length(Length)
    case yesNo(Bool)
    /// Nothing: the detail is emptied.
    case clear

    /// Unknown and an explicit “No” have different effects on parts and service.
    var answer: Bool? {
        get { if case .yesNo(let result) = self { return result }; return nil }
        set { self = newValue.map(Self.yesNo) ?? .clear }
    }

    var fieldText: String {
        switch self {
        case .text(let text): text
        case .number(let number): String(number)
        default: ""
        }
    }
}

/// The one save a detail's change becomes.
enum HomeDetailSave: Equatable {
    /// A column of the entity's own type.
    case column(KindFields)
    /// A typed detail ("microchip"), its value in the core's form, or removed when nil.
    case typed(key: String, value: CoreValue?)
    /// A free-form detail ("Favourite toy"), or removed when nil.
    case free(name: String, value: String?, previousName: String? = nil)
}

enum HomeDetails {
    /// One order for saved facts, Edit and Add a detail. A field's storage
    /// (column or typed detail) is independent of where the family looks for it.
    enum Group: String, CaseIterable {
        case details = "Details"
        case policy = "Policy"
        case contact = "Contact"
        case registration = "Registration & inspection"
        case installation = "Installation & warranty"
        case specifications = "Specifications"
        case supplies = "Parts & supplies"
        case maintenance = "Maintenance"
        case care = "Care & records"
    }

    struct Section: Identifiable {
        let id: Group
        let heading: String
        let fields: [ShownDetail]
    }

    /// Only the classification itself uses the list of kinds. Each other
    /// picker has its own vocabulary, supplied with the field by the core.
    static func choices(for field: ShownDetail, type: EntityType) -> [Choice] {
        var options: [Choice]
        if field.id == HomeWords.kindColumn(type) {
            options = HomeWords.kindTaps(HomeAddition.of(type)).map { Choice(id: $0.id, label: $0.label) }
        } else {
            options = field.choices ?? []
        }
        if let saved = field.value.text, !saved.isEmpty, !options.contains(where: { $0.id == saved }) {
            options.append(Choice(id: saved, label: field.valueLabel ?? (field.id == "role" ? HomeWords.roleWord(saved) : saved)))
        }
        return options
    }

    /// Policy renewals can be in the future. Keep the saved selection
    /// available even when it falls outside the usual range.
    static func partialYears(for id: String, today: Day, selected: Int? = nil) -> [Int] {
        let years = id == "policy_renews" ? Array((today.year - 20)...(today.year + 10))
            : Array(stride(from: today.year, through: 1900, by: -1))
        guard let selected, !years.contains(selected) else { return years }
        return [selected] + years
    }

    static let policyOrder = ["coverage_type", "plan_name", "account", "policy_renews"]

    private static func group(_ id: String, on page: EntityPage) -> Group {
        switch page.entityType {
        case .provider:
            if id == "does" { return .details }
            return PageFacts.isInsurer(page) && policyOrder.contains(id) ? .policy : .contact
        case .person:
            return id == "phone" || id == "email" ? .contact : .details
        case .animal:
            return isColumn(id, of: .animal) ? .details : .care
        case .vehicle, .appliance:
            switch id {
            case "plate", "registration_expires", "inspection_due": return .registration
            case "installed", "installed_between", "warranty_until": return .installation
            case "oil_change_every": return .maintenance
            case "tire_size", "battery_size", "oil_grade", "cabin_filter_model", "engine_filter_model",
                 "filter_size", "filter_location", "has_water_filter", "water_filter_model", "water_filter_location", "battery_type":
                return .supplies
            default: return isColumn(id, of: page.entityType) ? .details : .specifications
            }
        }
    }

    static func sections(_ fields: [ShownDetail], on page: EntityPage) -> [Section] {
        let grouped = Dictionary(grouping: fields) { group($0.id, on: page) }
        return Group.allCases.compactMap { group in
            guard var rows = grouped[group] else { return nil }
            if group == .policy {
                rows = policyOrder.compactMap { key in rows.first { $0.id == key } }
            }
            let about = group == .details && (page.entityType == .person || page.entityType == .animal)
            return Section(id: group, heading: about ? "About " + HomeWords.inSentence(page) : group.rawValue, fields: rows)
        }
    }

    /// The columns a page lists as details, in the order a person would read them. Role, lives here and a
    /// provider's line of work are said in the summary and changed in Edit.
    static func listed(_ type: EntityType) -> [String] {
        switch type {
        case .person: ["birthday", "phone", "email"]
        case .animal: ["kind", "breed", "born"]
        case .vehicle: ["kind", "make", "model", "year", "plate", "vin", "registration_expires"]
        case .appliance: ["kind", "make", "model", "serial", "location", "installed", "warranty_until"]
        case .provider: ["phone", "email", "website", "address", "account"]
        }
    }

    /// Every column of a type, as the Edit form shows them.
    static func columns(_ type: EntityType) -> [String] {
        switch type {
        case .person: ["role", "lives_here", "birthday", "phone", "email"]
        case .animal: ["kind", "breed", "born"]
        case .vehicle: ["kind", "make", "model", "year", "plate", "vin", "registration_expires"]
        case .appliance: ["kind", "make", "model", "serial", "location", "installed", "warranty_until"]
        case .provider: ["does", "phone", "email", "website", "address", "account"]
        }
    }

    /// The control for a column of the add form. The thing isn't there yet, so there's no page to say what each
    /// column takes; these are the columns `whenAdding` offers, and the core's own forms for them (schema.md).
    static func addingControl(_ id: String) -> HomeDetailControl {
        switch id {
        case "birthday": .birthday
        case "born", "installed": .partial
        case "year": .year
        default: .text(HomeDetailControl.keyboard(id))
        }
    }

    /// "More about Biscuit" when adding: the rest of the kind's fields in the order a person would give them.
    static func whenAdding(_ type: EntityType) -> [String] {
        switch type {
        case .person: ["birthday", "phone"]
        case .animal: ["breed", "born"]
        case .vehicle: ["make", "model", "year", "plate"]
        case .appliance: ["make", "model", "location", "installed"]
        case .provider: ["phone", "website", "account"]
        }
    }

    static func label(_ detail: ShownDetail, on page: EntityPage) -> String {
        if PageFacts.isInsurer(page) {
            switch detail.id {
            case "account": return "Policy or member number"
            case "coverage_type": return "Coverage"
            case "phone": return "Support number"
            default: break
            }
        }
        return label(detail.id, core: detail.label)
    }

    /// A detail's label in the design's words, else the core's.
    static func label(_ id: String, core: String? = nil) -> String {
        switch id {
        case "location": "Where it is"
        case "serial": "Serial number"
        case "account": "Account"
        case "registration_expires": "Registration renews"
        case "warranty_until": "Warranty until"
        case "role": "Who they are"
        case "does": "What they do"
        case "lives_here": "Lives here"
        case "vin": "VIN"
        default: core ?? HomeWords.capitalisedFirst(id.replacingOccurrences(of: "_", with: " "))
        }
    }

    /// Whether a detail is a date nothing in the app acts on (an inspection, a warranty, a rabies shot): its sheet
    /// offers a to-do for it. A birthday is acted on (it's on the calendar), and a date that may lack its day
    /// (born, installed) is in the past.
    static func nothingActsOn(_ edit: HomeDetailEdit) -> Bool {
        guard case .detail = edit.target, edit.control == .day else { return false }
        if case .day = edit.current { return true }
        return false
    }

    /// The details a page lists, known ones only: its type's columns, then its typed details.
    static func known(_ page: EntityPage) -> [ShownDetail] {
        let wanted = listed(page.entityType)
        let columns = wanted.compactMap { id in page.columns.first { $0.id == id } }.filter { HomeWords.value($0) != nil }
        let typed = page.typed.filter { HomeWords.value($0) != nil }
        // One "Installed": the exact date when it's known, otherwise the rough age.
        if columns.contains(where: { $0.id == "installed" }) { return columns + typed.filter { $0.id != "installed_between" } }
        return columns + typed
    }

    /// What "Add a detail" offers: the listed columns nobody has said, then the typed details its kind could have.
    static func unsaid(_ page: EntityPage) -> [ShownDetail] {
        let wanted = listed(page.entityType)
        let columns = wanted.compactMap { id in page.columns.first { $0.id == id } }.filter { HomeWords.value($0) == nil }
        // Approximate age has a dedicated picker in Edit. Never expose its internal range as a second text field.
        return columns + page.typedUnfilled.filter { $0.id != "installed_between" }
    }

    /// Whether an id is a column of the type (else a typed detail).
    static func isColumn(_ id: String, of type: EntityType) -> Bool { columns(type).contains(id) }

    /// The value as the core stores it: text, a date in its own form, a number.
    static func coreValue(_ v: HomeDetailValue) -> CoreValue {
        switch v {
        case .text(let s): .text(s.trimmingCharacters(in: .whitespacesAndNewlines))
        case .partial(let p): .text(p.description)
        case .day(let d): .text(d.description)
        case .number(let n): .number(Int64(n))
        case .word(let w): .text(w)
        case .length(let l): .text(l.description)
        case .yesNo(let b): .bool(b)
        case .clear: .null
        }
    }

    /// Turns one change into its save, or nil when it doesn't fit the detail (a date for a phone number).
    static func save(type: EntityType, id: String, value: HomeDetailValue) -> HomeDetailSave? {
        // Blank words empty the detail.
        var value = value
        if case .text(let s) = value, s.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { value = .clear }
        if case .number(let n) = value, n.magnitude > ClientLimits.maxSafeInteger { return nil }
        guard isColumn(id, of: type) else {
            if case .clear = value { return .typed(key: id, value: nil) }
            return .typed(key: id, value: coreValue(value))
        }
        return column(type: type, id: id, value: value).map { .column($0) }
    }

    /// A value edit keeps the original name for history and sync, even when the heading is formatted.
    static func freeKey(original: String?, label: String, edited: String) -> String {
        let name = edited.trimmingCharacters(in: .whitespacesAndNewlines)
        return name == label ? original ?? name : name
    }

    /// A free-form detail's save: blank removes it.
    static func saveFree(name: String, value: String, previousName: String? = nil) -> HomeDetailSave? {
        let n = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !n.isEmpty else { return nil }
        let v = value.trimmingCharacters(in: .whitespacesAndNewlines)
        return .free(name: n, value: v.isEmpty ? nil : v, previousName: previousName)
    }

    /// The type's columns with one set (or emptied).
    static func column(type: EntityType, id: String, value: HomeDetailValue) -> KindFields? {
        func text() -> Field<String>? {
            switch value {
            case .text(let s): .set(s.trimmingCharacters(in: .whitespacesAndNewlines))
            case .word(let w): .set(w)
            case .clear: .clear
            default: nil
            }
        }
        func partial() -> Field<PartialDate>? {
            switch value {
            case .partial(let p): .set(p)
            case .day(let d): PartialDate(year: d.year, month: d.month, day: d.day).map { .set($0) }
            case .clear: .clear
            default: nil
            }
        }
        func day() -> Field<Day>? {
            switch value {
            case .day(let d): .set(d)
            case .clear: .clear
            default: nil
            }
        }
        switch type {
        case .person:
            var f = PersonFields()
            switch id {
            case "birthday": guard let v = partial() else { return nil }; f.birthday = v
            case "role": guard let v = text() else { return nil }; f.role = v
            case "lives_here":
                switch value {
                case .yesNo(let b): f.livesHere = .set(b)
                case .clear: f.livesHere = .clear
                default: return nil
                }
            case "phone": guard let v = text() else { return nil }; f.phone = v
            case "email": guard let v = text() else { return nil }; f.email = v
            default: return nil
            }
            return .person(f)
        case .animal:
            var f = AnimalFields()
            switch id {
            case "kind": guard let v = text() else { return nil }; f.kind = v
            case "breed": guard let v = text() else { return nil }; f.breed = v
            case "born": guard let v = partial() else { return nil }; f.born = v
            default: return nil
            }
            return .animal(f)
        case .vehicle:
            var f = VehicleFields()
            switch id {
            case "kind": guard let v = text() else { return nil }; f.kind = v
            case "make": guard let v = text() else { return nil }; f.make = v
            case "model": guard let v = text() else { return nil }; f.model = v
            case "plate": guard let v = text() else { return nil }; f.plate = v
            case "vin": guard let v = text() else { return nil }; f.vin = v
            case "year":
                switch value {
                case .number(let n): f.year = .set(n)
                case .clear: f.year = .clear
                default: return nil
                }
            case "registration_expires": guard let v = partial() else { return nil }; f.registrationExpires = v
            default: return nil
            }
            return .vehicle(f)
        case .appliance:
            var f = ApplianceFields()
            switch id {
            case "kind": guard let v = text() else { return nil }; f.kind = v
            case "make": guard let v = text() else { return nil }; f.make = v
            case "model": guard let v = text() else { return nil }; f.model = v
            case "serial": guard let v = text() else { return nil }; f.serial = v
            case "location": guard let v = text() else { return nil }; f.location = v
            case "installed": guard let v = partial() else { return nil }; f.installed = v
            case "warranty_until": guard let v = day() else { return nil }; f.warrantyUntil = v
            default: return nil
            }
            return .appliance(f)
        case .provider:
            var f = ProviderFields()
            switch id {
            case "does": guard let v = text() else { return nil }; f.does = v
            case "phone": guard let v = text() else { return nil }; f.phone = v
            case "email": guard let v = text() else { return nil }; f.email = v
            case "website": guard let v = text() else { return nil }; f.website = v
            case "address": guard let v = text() else { return nil }; f.address = v
            case "account": guard let v = text() else { return nil }; f.account = v
            default: return nil
            }
            return .provider(f)
        }
    }

    /// Several columns set at once (adding, the Edit form): each value merged into one set of fields.
    static func merged(type: EntityType, _ values: [(id: String, value: HomeDetailValue)]) -> KindFields {
        var fields = KindFields.empty(type)
        for (id, value) in values {
            guard let one = column(type: type, id: id, value: value) else { continue }
            fields = merge(fields, one)
        }
        return fields
    }

    /// `b`'s set fields over `a`'s.
    static func merge(_ a: KindFields, _ b: KindFields) -> KindFields {
        func m<T>(_ x: Field<T>, _ y: Field<T>) -> Field<T> { if case .keep = y { x } else { y } }
        switch (a, b) {
        case let (.person(x), .person(y)):
            return .person(PersonFields(birthday: m(x.birthday, y.birthday), role: m(x.role, y.role), livesHere: m(x.livesHere, y.livesHere),
                                        phone: m(x.phone, y.phone), email: m(x.email, y.email)))
        case let (.animal(x), .animal(y)):
            return .animal(AnimalFields(kind: m(x.kind, y.kind), breed: m(x.breed, y.breed), born: m(x.born, y.born)))
        case let (.vehicle(x), .vehicle(y)):
            return .vehicle(VehicleFields(kind: m(x.kind, y.kind), make: m(x.make, y.make), model: m(x.model, y.model), year: m(x.year, y.year),
                                          plate: m(x.plate, y.plate), vin: m(x.vin, y.vin), registrationExpires: m(x.registrationExpires, y.registrationExpires)))
        case let (.appliance(x), .appliance(y)):
            return .appliance(ApplianceFields(kind: m(x.kind, y.kind), make: m(x.make, y.make), model: m(x.model, y.model), serial: m(x.serial, y.serial),
                                              location: m(x.location, y.location), installed: m(x.installed, y.installed),
                                              warrantyUntil: m(x.warrantyUntil, y.warrantyUntil)))
        case let (.provider(x), .provider(y)):
            return .provider(ProviderFields(does: m(x.does, y.does), phone: m(x.phone, y.phone), email: m(x.email, y.email),
                                            website: m(x.website, y.website), address: m(x.address, y.address), account: m(x.account, y.account)))
        default:
            return a
        }
    }

    /// What a detail holds now, as a draft for its sheet.
    static func current(_ d: ShownDetail) -> HomeDetailValue {
        switch d.value {
        case .null: return .clear
        case .bool(let b): return .yesNo(b)
        case .number(let n): return .number(Int(clamping: n))
        case .text(let s):
            switch HomeDetailControl.of(d) {
            case .birthday?, .partial?: return PartialDate(s).map { .partial($0) } ?? .text(s)
            case .day?: return Day(s).map { .day($0) } ?? .text(s)
            case .choice?: return .word(s)
            case .length?: return Length(s).map { .length($0) } ?? .text(s)
            case .year?: return Int(s).map { .number($0) } ?? .text(s)
            default: return .text(s)
            }
        }
    }
}

/// A child can edit ordinary details. Membership and role changes use separate access checks.
/// Checked in HomeLogicTests.swift.
enum HomeChildRules {
    /// A detail a child's device may change: not anyone's role, nor whether they live here.
    static func mayChange(_ id: String, of type: EntityType, childsDevice: Bool) -> Bool {
        !(childsDevice && type == .person && (id == "role" || id == "lives_here"))
    }

    /// Whether a page offers its leaving step (Moving out… for a person, No longer here… for the rest).
    static func mayLeave(_ type: EntityType, childsDevice: Bool) -> Bool {
        !(childsDevice && type == .person)
    }
}

extension HomeDetails {
    static func airFilter(in page: EntityPage) -> HomeDetailEdit {
        let size = page.typed.first { $0.id == "filter_size" }
        return HomeDetailEdit(target: .detail("filter_size"), label: "Air filter", control: .text(.plain),
                              current: size.map(current) ?? .clear)
    }
}

extension EntityPageEdit {
    mutating func include(_ detail: HomeDetailSave) {
        switch detail {
        case .column(let fields):
            change.fields = change.fields.map { HomeDetails.merge($0, fields) } ?? fields
        case .typed(let key, let value):
            details[key] = value ?? .null
        case .free(let name, let value, let original):
            custom = Custom(name: value == nil ? original ?? name : name,
                            previousName: value == nil ? nil : original, value: value.map(CoreValue.text) ?? .null)
        }
    }
}

enum HomeEditing {
    /// Convert every changed value before sending anything to the store.
    static func edit(revision: String, type: EntityType, changes: [(id: String, value: HomeDetailValue)],
                     name: String? = nil, drawing: String? = nil, colour: Field<String> = .keep,
                     addNames: [String] = [], removeNames: [RowID] = []) throws -> EntityPageEdit {
        var edit = EntityPageEdit(revision: revision, colour: colour, addNames: addNames, removeNames: removeNames)
        if let name { edit.change.name = .set(name) }
        if let drawing { edit.change.picture = .set(drawing) }
        for (id, value) in changes {
            guard let detail = HomeDetails.save(type: type, id: id, value: value) else {
                throw CocoaError(.coderInvalidValue)
            }
            edit.include(detail)
        }
        return edit
    }

    /// The details whose value differs from where they started, in the form's order.
    static func changed(start: [String: HomeDetailValue], now: [String: HomeDetailValue], order: [String]) -> [(id: String, value: HomeDetailValue)] {
        order.compactMap { id in
            // The core replaces the estimate in the same save as Installed.
            if id == "installed_between", (now["installed"] ?? .clear) != .clear { return nil }
            let a = start[id] ?? .clear, b = now[id] ?? .clear
            return a == b ? nil : (id, b)
        }
    }
}
