import Foundation

// The adding sheet's state, apart from any screen (docs/app.md section 16): which steps are open, what's been
// said, the thing as it takes shape at the top with each answer as a chip that goes back to its step, and when the
// draft can be saved early. Checked in AddFlowTests.swift.

/// One step of the adding sheet.
enum AddStep: Hashable, Sendable {
    /// The one search, with the kinds under it.
    case search
    /// Someone who helps: what they do, which one, who for, how to reach them.
    case helperDoes, helperWho, helperFor, helperReview
    /// A car or bike: what it is, its make (and all makes), its model, its year, then a review before saving.
    case vehicleKind, vehicleMake, vehicleAllMakes, vehicleModel, vehicleYear, vehicleMore
    /// Something at home: what it is, its brand, its age, what drives its reminders, where it is, its label.
    case applianceKind, applianceBrand, applianceAge, applianceRemind, applianceReview, applianceLabel
}

/// A car or bike, as said so far.
struct VehicleDraft: Hashable, Sendable {
    /// car, motorcycle, bicycle, boat, trailer, other.
    var kind: String?
    var make: String?
    var model: String?
    var body: BodyStyle?
    var year: Int?
    var vin: String?
    /// The year and maker the VIN gave, said on the model and year steps.
    var fromVIN = false
    /// "Call it": nil keeps the name it was added with.
    var nickname: String?
    var plate = ""
    /// The month registration runs out (1 to 12), and its year.
    var registrationMonth: Int?
    var registrationYear: Int?

    /// The drawing: the model's body style, or the kind's.
    var drawing: BodyStyle { body ?? BodyStyle.of(kind: kind) }

    /// What the family will call it: "The Pilot", "The Honda", "The car"; nil for something else with no make.
    var autoName: String? {
        if let model, kind != "motorcycle" { return "The \(model)" }
        if let make { return "The \(make)" }
        guard let kind, kind != "other" else { return nil }
        return "The \(VehicleKinds.label(kind).lowercased())"
    }

    /// The names offered: "The Pilot", "The Honda", "The car".
    var suggestedNames: [String] {
        var out: [String] = []
        if let m = model, kind != "motorcycle" { out.append("The \(m)") }
        if let m = make { out.append("The \(m)") }
        if let k = kind, k != "other" { out.append("The \(VehicleKinds.label(k).lowercased())") }
        var seen = Set<String>()
        return out.filter { seen.insert($0).inserted }
    }

    /// Its name: the one chosen to call it, or what it's called by itself.
    var name: String? { nickname ?? autoName }

    /// "2019 Honda Pilot".
    var line: String? { HomeWords.vehicleLine(year: year.map(String.init), make: make, model: model) }
}

/// The kinds a car or bike can be, with their words.
enum VehicleKinds {
    static let all: [(id: String, label: String)] = [
        ("car", "Car"), ("motorcycle", "Motorcycle"), ("bicycle", "Bicycle"), ("boat", "Boat"), ("trailer", "Trailer"), ("other", "Something else"),
    ]
    static func label(_ id: String) -> String { all.first { $0.id == id }?.label ?? "Something else" }
    /// Kinds that go on to a make.
    static func hasMake(_ id: String) -> Bool { ["car", "motorcycle", "bicycle"].contains(id) }
}

/// Where a helper's name and ways to reach them came from.
enum HelperSource: Hashable, Sendable {
    case typed
    case maps
    /// A contact, by the name on its card.
    case contacts(String)
    /// Someone who helps who's already here: only who they look after is added.
    case existing(RowID)
}

/// What Maps or a contact brings: a name and whatever ways to reach them it has.
struct FoundHelper: Hashable, Sendable {
    var name: String
    var phone = ""
    var address = ""
    var website = ""
    var email = ""
}

/// Someone who helps, as said so far.
struct HelperDraft: Hashable, Sendable {
    var does: String?
    var name = ""
    var source: HelperSource?
    /// Who they look after, in the order chosen.
    var forWhom: [ForWhom] = []
    var phone = ""
    var address = ""
    var website = ""
    var email = ""
    var account = ""
    var focus: String?

    var profileDetails: [String: CoreValue] {
        guard let does, let field = ProviderCatalog.field(does), let focus,
              ProviderCatalog.bundled.profiles[does]?.contains(focus) == true else { return [:] }
        return [field: .text(focus)]
    }

    /// Only the subject of a specific suggestion starts selected. Never infer a household link.
    func question(in lists: HomeLists) -> String {
        let job = does ?? "other"
        guard forWhom.count == 1, let id = forWhom.first?.entity,
              let subject = ProviderCatalog.targets(job, focus: focus, lists: lists).first(where: { $0.id == id }) else {
            return HelperKinds.whichQuestion(job)
        }
        return "Choose \(HomeWords.possessive(subject.name)) \(HelperKinds.label(job).lowercased())"
    }

    /// A change of insurance type clears who is covered and the draft policy number.
    mutating func setFocus(_ value: String?) {
        guard value != focus else { return }
        focus = value
        if does == "insurer" {
            forWhom = []
            account = ""
        }
    }

    var trimmedName: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// The provider already here, when one was picked.
    var existing: RowID? {
        if case .existing(let id) = source { return id }
        return nil
    }
}

/// The whole sheet: its first step, the steps opened since, and what's been said.
struct AddDraft: Hashable, Sendable {
    /// The step the sheet opened on.
    var root: AddStep
    /// The steps opened since, in order: the navigation stack's path.
    var path: [AddStep] = []
    var helper = HelperDraft()
    var vehicle = VehicleDraft()
    var appliance = ApplianceDraft()
    /// The name field of "Which one?" is open.
    var typingName = false

    init(root: AddStep) { self.root = root }

    /// Every step open, the first included.
    var stack: [AddStep] { [root] + path }
    /// The step showing.
    var current: AddStep { path.last ?? root }

    /// Opens a step, unless it's already the one showing.
    mutating func push(_ step: AddStep) {
        guard step != current else { return }
        typingName = false
        if step == root {
            path = []
        } else if let index = path.firstIndex(of: step) {
            path = Array(path[...index])
        } else {
            path.append(step)
        }
    }

    /// A chip opens its picker or returns to it if already visited.
    mutating func go(to step: AddStep) {
        typingName = false
        push(step)
    }

    // MARK: Someone who helps

    /// A tile of "What do they do?": who it's for starts afresh when the kind changes.
    mutating func chooseDoes(_ does: String) {
        if helper.does != does {
            if helper.existing != nil { helper = HelperDraft() }
            helper.focus = nil
            helper.account = ""
            helper.does = does
            helper.forWhom = []
        }
        push(.helperWho)
    }

    /// A name typed on "Which one?". A blank one does nothing. What Maps, a contact or one already here brought
    /// belongs to that name: a different name typed lets it go, so a phone and an address never follow the wrong
    /// name.
    mutating func typed(_ name: String) {
        let n = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !n.isEmpty else { return }
        if n != helper.trimmedName && !helper.trimmedName.isEmpty { clearReach() }
        if case .existing = helper.source { clearReach() }
        helper.name = n
        helper.source = .typed
        push(.helperFor)
    }

    /// What Maps or a contact brought, filled in for the last step to show.
    mutating func found(_ f: FoundHelper, from source: HelperSource) {
        if helper.trimmedName != f.name { helper.account = "" }
        helper.name = f.name
        helper.phone = f.phone
        helper.address = f.address
        helper.website = f.website
        helper.email = f.email
        helper.source = source
        push(.helperFor)
    }

    /// Someone who helps who's already here: what's left to say is who they look after.
    mutating func chooseExisting(_ id: RowID, name: String) {
        clearReach()
        helper.name = name
        if helper.does == "insurer" { helper.forWhom = [] }
        helper.source = .existing(id)
        push(.helperFor)
    }

    private mutating func clearReach() {
        helper.phone = ""; helper.address = ""; helper.website = ""; helper.email = ""; helper.account = ""
    }

    /// A face's tap, or The whole household's: the household stands alone; anyone else ends it.
    mutating func toggle(_ who: ForWhom) {
        if who == .household {
            helper.forWhom = helper.forWhom == [.household] ? [] : [.household]
        } else if let i = helper.forWhom.firstIndex(of: who) {
            helper.forWhom.remove(at: i)
        } else {
            helper.forWhom.removeAll { $0 == .household }
            helper.forWhom.append(who)
        }
    }

    // MARK: A car or bike

    /// "What is it?": a car, a motorcycle or a bicycle goes on to its make; anything else is enough to add.
    /// Returns whether it's time to add.
    @discardableResult
    mutating func chooseKind(_ kind: String) -> Bool {
        if vehicle.kind != kind {
            vehicle = VehicleDraft(kind: kind)
        }
        guard VehicleKinds.hasMake(kind) else { return true }
        push(.vehicleMake)
        return false
    }

    /// A make, typed or picked; nil is Don't know. A bicycle, or a make not known, is enough to add; a new make
    /// forgets the model and year said for the last. Returns whether it's time to add.
    @discardableResult
    mutating func chooseMake(_ make: String?) -> Bool {
        let m = make?.trimmingCharacters(in: .whitespacesAndNewlines)
        let make = (m?.isEmpty ?? true) ? nil : m
        if vehicle.make != make { vehicle.model = nil; vehicle.body = nil; vehicle.year = nil }
        vehicle.make = make
        path.removeAll { $0 == .vehicleAllMakes }
        if make == nil || vehicle.kind == "bicycle" { return true }
        push(.vehicleModel)
        return false
    }

    /// A model, typed or picked, with its body style; nil is Don't know (enough to add). A new model forgets the
    /// year. Returns whether it's time to add.
    @discardableResult
    mutating func chooseModel(_ model: String?, body: BodyStyle?) -> Bool {
        let m = model?.trimmingCharacters(in: .whitespacesAndNewlines)
        let model = (m?.isEmpty ?? true) ? nil : m
        if vehicle.model != model && !vehicle.fromVIN { vehicle.year = nil }
        vehicle.model = model
        vehicle.body = model == nil ? nil : (body ?? vehicle.body)
        if model == nil { return true }
        push(.vehicleYear)
        return false
    }

    /// What a scanned VIN says: a car, its maker and its year, and the VIN itself; the model is asked next.
    mutating func useVIN(_ vin: String, make: String?, year: Int?) {
        vehicle = VehicleDraft(kind: "car", make: make, year: year, vin: vin, fromVIN: true)
        typingName = false
        push(make == nil ? .vehicleMake : .vehicleModel)
    }

    /// Choosing the same month again clears it.
    mutating func registration(month: RegistrationPlan.Month) {
        if vehicle.registrationMonth == month.month { return clearRegistration() }
        guard let selection = month.selection(in: vehicle.registrationYear) else { return }
        vehicle.registrationMonth = selection.month
        vehicle.registrationYear = selection.year
    }

    mutating func registration(year: Int, in plan: RegistrationPlan) {
        vehicle.registrationYear = year
        if plan.choice(vehicle.registrationMonth)?.accepts(year) != true { vehicle.registrationMonth = nil }
    }

    mutating func clearRegistration() {
        vehicle.registrationMonth = nil
        vehicle.registrationYear = nil
    }

    // MARK: Something at home

    /// "What is it?": a kind, or Something else once it has a name. On to its brand. Another kind keeps what fits
    /// any kind (the brand, the age, where it is, the model and serial) and lets go of what was its old kind's own
    /// (a filter, a count of alarms).
    mutating func chooseApplianceKind(_ kind: String) {
        if kind == "other" {
            guard let n = appliance.name?.trimmingCharacters(in: .whitespacesAndNewlines), !n.isEmpty else { return }
            appliance.name = n
        } else if appliance.kind != kind {
            appliance.name = nil
        }
        if appliance.kind != kind {
            let old = appliance
            appliance = ApplianceDraft(kind: kind, name: old.name, brand: old.brand, age: old.age)
            appliance.location = old.location
            appliance.modelNumber = old.modelNumber
            appliance.serial = old.serial
            // A brand from the old kind's list may not make this kind; a typed one or Don't know stays.
            if let b = old.brand, !b.isEmpty, BrandLists.bundled.brands(old.kind).contains(b), !BrandLists.bundled.brands(kind).contains(b) {
                appliance.brand = nil
            }
        }
        typingName = false
        push(.applianceBrand)
    }

    /// A brand; "" is Don't know. Energy equipment keeps age optional on the review page.
    mutating func chooseBrand(_ brand: String) {
        appliance.brand = brand.trimmingCharacters(in: .whitespacesAndNewlines)
        push(EnergyField.fields(for: appliance.kind).isEmpty ? .applianceAge : .applianceReview)
    }

    /// Its age, roughly. On to its reminders, or where it is.
    mutating func chooseAge(_ age: ApplianceAge) {
        appliance.age = age
        push(ApplianceKinds.asksReminders(appliance.kind) ? .applianceRemind : .applianceReview)
    }

    /// Done with the label: back where it was opened, or on from its age.
    mutating func labelDone() {
        path.removeAll { $0 == .applianceLabel }
        typingName = false
        if current == .applianceAge {
            push(ApplianceKinds.asksReminders(appliance.kind) ? .applianceRemind : .applianceReview)
        }
    }

    // MARK: The thing at the top

    /// What the sheet is adding: someone who helps, or a car or bike.
    var isVehicle: Bool {
        switch current {
        case .vehicleKind, .vehicleMake, .vehicleAllMakes, .vehicleModel, .vehicleYear, .vehicleMore: return true
        default: return false
        }
    }

    /// What the sheet is adding: something at home.
    var isAppliance: Bool {
        switch current {
        case .applianceKind, .applianceBrand, .applianceAge, .applianceRemind, .applianceReview, .applianceLabel: return true
        default: return false
        }
    }

    /// A navigation step or an opened picker alone has no answers to discard.
    func hasChanges(from original: AddDraft) -> Bool {
        helper != original.helper || appliance != original.appliance || vehicle != original.vehicle
    }

    var canSave: Bool {
        if isVehicle { return vehicle.kind != nil && vehicle.name != nil }
        if isAppliance {
            guard let kind = appliance.kind, appliance.thingName != nil else { return false }
            return appliance.energy.details(for: kind) != nil
        }
        return helper.does != nil && !helper.trimmedName.isEmpty
    }

    /// Only offer an early save if it won't bypass a typed answer or duplicate a primary save/link.
    func showsSaveNow(on step: AddStep) -> Bool {
        guard canSave, !typingName else { return false }
        switch step {
        case .search, .helperReview, .vehicleMore, .applianceReview, .applianceLabel: return false
        case .helperDoes, .helperWho, .helperFor:
            return ProviderCatalog.field(helper.does) == nil && helper.existing == nil
        case .vehicleKind, .vehicleMake, .vehicleAllMakes, .vehicleModel, .vehicleYear,
             .applianceKind, .applianceBrand, .applianceAge, .applianceRemind: return true
        }
    }

    /// The name at the top: the one given, or what it is ("A vet", "The Pilot"); nil before anything's said.
    var thingName: String? {
        if isVehicle { return vehicle.name }
        if isAppliance { return appliance.thingName }
        if !helper.trimmedName.isEmpty { return helper.trimmedName }
        return helper.does.flatMap(HelperKinds.unnamed)
    }

    /// Everything said that will be saved, each with the step it goes back to: "Vet", "Biscuit". Going back keeps
    /// what came after, and its chips, unless the new answer makes it no longer fit (then it's gone, chip and all).
    func said(names: [RowID: String], on step: AddStep? = nil) -> [(step: AddStep, words: String)] {
        var out: [(AddStep, String)] = []
        if isVehicle {
            let v = vehicle
            if let k = v.kind { out.append((.vehicleKind, VehicleKinds.label(k))) }
            if let m = v.make { out.append((.vehicleMake, m)) }
            if let m = v.model { out.append((.vehicleModel, m)) }
            if let y = v.year { out.append((.vehicleYear, String(y))) }
            let plate = v.plate.trimmingCharacters(in: .whitespaces)
            if !plate.isEmpty { out.append((.vehicleMore, plate.uppercased())) }
            if let m = v.registrationMonth, let y = v.registrationYear { out.append((.vehicleMore, "Renews \(HomeWords.monthName(m)) \(y)")) }
            if v.vin != nil { out.append((.vehicleMore, "VIN")) }
            return out
        }
        if isAppliance {
            let a = appliance
            if let k = a.kind { out.append((.applianceKind, ApplianceKinds.kind(k)?.label ?? "Something else")) }
            if let b = a.brand { out.append((.applianceBrand, b.isEmpty ? "Brand not known" : b)) }
            // The equipment name is already in the header. Keep only the shortcut back to
            // the brand on review, so typing the model or serial never moves the fields.
            if !EnergyField.fields(for: a.kind).isEmpty {
                return out.filter { step == .applianceReview ? $0.0 == .applianceBrand : $0.0 == .applianceKind }
            }
            if let g = a.age { out.append((.applianceAge, g == .dontKnow ? "Age not known" : g.label)) }
            if a.remindAboutFilter { out.append((.applianceRemind, ApplianceKinds.filterFrequency(a.filterMonths))) }
            if let s = a.filterSize, !s.isEmpty { out.append((.applianceRemind, "Filter \(s)")) }
            if let n = a.count { out.append((.applianceRemind, n == 1 ? "1 alarm" : "\(n) alarms")) }
            if let h = a.batteriesLast { out.append((.applianceRemind, "Batteries: \(h.label.lowercased())")) }
            if let b = a.batteryType, !b.isEmpty { out.append((.applianceRemind, ApplianceKinds.batteries.first { $0.id == b }?.label ?? b)) }
            if let f = a.fuel, !f.isEmpty { out.append((.applianceRemind, ApplianceKinds.fuels.first { $0.id == f }?.label ?? f)) }
            if let f = a.fuelOther, !f.isEmpty { out.append((.applianceRemind, f)) }
            if let h = a.flushedLast { out.append((.applianceRemind, "Flushed: \(h.label.lowercased())")) }
            if let present = a.waterFilter {
                let part = a.filterPart.map { "Water filter \($0)" } ?? "Water filter"
                out.append((.applianceRemind, present ? part : "No water filter"))
            }
            if let place = a.filterLocation?.trimmingCharacters(in: .whitespacesAndNewlines), !place.isEmpty {
                out.append((.applianceRemind, "Filter in " + place))
            }
            if let l = a.location, !l.isEmpty { out.append((.applianceReview, l)) }
            if let m = a.modelNumber, !m.isEmpty { out.append((.applianceReview, "Model \(m)")) }
            if let s = a.serial, !s.isEmpty { out.append((.applianceReview, "Serial \(s)")) }
            // Keep a stable header while typing a filter code or changing the schedule.
            // Review still shows each answer and its shortcut back to this step.
            if step == .applianceRemind { out.removeAll { $0.0 == .applianceRemind } }
            return out
        }
        if let does = helper.does {
            out.append((.helperDoes, helper.focus.map(ProviderCatalog.label) ?? HelperKinds.label(does)))
        }
        if !helper.forWhom.isEmpty {
            out.append((.helperFor, HomeWords.list(Self.whom(helper.forWhom, names: names))))
        }
        let reach = [helper.phone, helper.address, helper.website, helper.email, helper.account].filter { !$0.trimmingCharacters(in: .whitespaces).isEmpty }
        if !reach.isEmpty { out.append((.helperReview, "How to reach them")) }
        return out
    }

    /// Who it's for, as words: "The household", "Biscuit", "Nora and Eli".
    static func whom(_ forWhom: [ForWhom], names: [RowID: String]) -> [String] {
        forWhom.compactMap { w in
            switch w {
            case .household: "The household"
            case .entity(let id): names[id]
            }
        }
    }

    /// The last step's button: "Add Paws & Claws", "Add your plumber", or "Add this vet" for a long name.
    var addButton: String {
        let n = helper.trimmedName
        if n.count <= 26, !n.isEmpty { return "Add \(n)" }
        if n.isEmpty, let u = helper.does.flatMap(HelperKinds.unnamed) { return "Add \(HomeWords.lowerFirst(u))" }
        let does = helper.does ?? "other"
        return does == "other" ? "Add this one" : "Add this \(HelperKinds.label(does).lowercased())"
    }

    /// The note after adding: "Added Paws & Claws", "Added your plumber".
    var addedNote: String {
        let n = helper.trimmedName.isEmpty ? (helper.does.flatMap(HelperKinds.unnamed).map(HomeWords.lowerFirst) ?? "") : helper.trimmedName
        return n.count <= 26 && !n.isEmpty ? "Added \(HomeWords.inSentence(n))" : "Added"
    }
}

/// Turning a helper into the core's one call. Checked in AddFlowTests.swift.
enum HelperSaving {
    static func call(_ helper: HelperDraft, lists: HomeLists) -> HouseholdAddition? {
        let links = ProviderLinks(helper, lists: lists)
        guard !links.missingProvider else { return nil }
        var draft = helper
        draft.forWhom = links.pending
        return call(draft)
    }

    /// The call, or nil while there's not enough to save (no kind, or no name for someone new).
    static func call(_ h: HelperDraft) -> HouseholdAddition? {
        guard let does = h.does else { return nil }
        if let id = h.existing {
            guard !h.forWhom.isEmpty else { return nil }
            return .uses(provider: id, entities: h.forWhom.map(\.entity), job: does)
        }
        guard let name = h.trimmedName.isEmpty ? HelperKinds.unnamed(does) : h.trimmedName else { return nil }
        func field(_ s: String) -> Field<String> {
            let t = s.trimmingCharacters(in: .whitespacesAndNewlines)
            return t.isEmpty ? .keep : .set(t)
        }
        let fields = ProviderFields(does: .set(does), phone: field(h.phone), email: field(h.email), website: field(h.website),
                                    address: field(h.address), account: field(h.account))
        let new = NewEntity(name: name, picture: nil, fields: .provider(fields))
        let with = AddedWith(details: h.profileDetails, looksAfter: h.forWhom.map { NewUse(entity: $0.entity, job: does) })
        return .add(new, with)
    }
}

/// Turning a car or bike into the core's one call: the car with everything said about it, the plate and the
/// registration's month included. The core sets the renewal to-do from the registration, in the same entry, so one
/// Undo takes back the lot. Checked in AddFlowTests.swift.
enum VehicleSaving {
    static func add(_ v: VehicleDraft) -> NewEntity? {
        guard let kind = v.kind else { return nil }
        var f = VehicleFields(kind: .set(kind))
        if let m = v.make { f.make = .set(m) }
        if let m = v.model { f.model = .set(m) }
        if let y = v.year { f.year = .set(y) }
        if let vin = v.vin { f.vin = .set(vin) }
        let plate = v.plate.trimmingCharacters(in: .whitespacesAndNewlines)
        if !plate.isEmpty { f.plate = .set(plate.uppercased()) }
        if let d = expiry(v) { f.registrationExpires = .set(d) }
        return NewEntity(name: v.name ?? "The vehicle", picture: v.drawing.picture, fields: .vehicle(f))
    }

    static func typedYear(_ digits: String) -> Int? {
        guard digits.count == 4, let year = Int(digits), (1000...9999).contains(year) else { return nil }
        return year
    }

    static let registrationExplanation = "Choosing a month adds a to-do two weeks before the end of that month."

    static func expiry(_ v: VehicleDraft) -> PartialDate? {
        guard let month = v.registrationMonth, let year = v.registrationYear else { return nil }
        return PartialDate(year: year, month: month, day: nil)
    }

    /// The line under the registration's months: "A to-do on March 17, 2027, two weeks before it runs out."
    static func registrationLine(_ v: VehicleDraft, due: Day) -> (title: String, line: String) {
        let name = HomeWords.inSentence(v.name ?? "The vehicle", type: .vehicle, kind: v.kind)
        return ("Renew \(HomeWords.possessive(name)) registration", "A to-do on \(HomeWords.fullDay(due)), two weeks before it runs out.")
    }
}

/// A matching kind and name prompts a choice between opening the saved record and adding another.
enum AddDuplicates {
    static func find(_ d: AddDraft, lists: HomeLists) -> EntitySummary? {
        guard let name = d.thingName else { return nil }
        let (kind, among): (String?, [EntitySummary]) = {
            if d.isVehicle { return (d.vehicle.kind, lists.vehicles) }
            if d.isAppliance { return (d.appliance.kind, lists.appliances) }
            // One already here, picked as such, isn't a second.
            if d.helper.existing != nil { return (nil, []) }
            return (d.helper.does, lists.providers)
        }()
        guard let kind else { return nil }
        let matches = among.filter { row in
            guard HomeWords.sameWords(row.name, name) else { return false }
            if d.isVehicle || d.isAppliance { return row.kind == kind }
            return ProviderCatalog.relevant(row, job: kind)
        }
        // Prefer an exact policy, then the blank company. Two known, different types are separate.
        if kind == "insurer", let focus = d.helper.focus {
            return matches.first { $0.providerFocus?.id == focus } ?? matches.first { $0.providerFocus == nil }
        }
        return matches.first
    }
}

extension AddDraft {
    /// Prefill answers without inserting their pickers into the navigation history.
    /// A suggestion opens its own sheet. An in-sheet result has search behind it.
    mutating func start(_ action: AddAction, subject: RowID? = nil, direct: Bool = false) {
        // Never carry a plate, policy number or other details into a different item.
        self = AddDraft(root: .search)
        switch action {
        case .profile(let job, let focus, let company):
            chooseDoes(job)
            helper.setFocus(focus)
            if let subject { helper.forWhom = [.entity(subject)] }
            if let company { typed(company) }
        case .helper(let does):
            if does.isEmpty { push(.helperDoes) }
            else {
                chooseDoes(does)
                if let subject { helper.forWhom = [.entity(subject)] }
            }
        case .vehicle(let kind, let make, let modelName):
            if let kind {
                var review = chooseKind(kind)
                if let make { review = chooseMake(make) }
                if let modelName {
                    review = chooseModel(modelName, body: VehicleLists.bundled.model(kind, make: make, name: modelName)?.body)
                }
                if review { push(.vehicleMore) }
            } else { push(.vehicleKind) }
        case .appliance(let kind, let brand, let name):
            if kind == "other" {
                appliance = ApplianceDraft(kind: kind, name: name, brand: brand)
                push(.applianceReview)
            } else {
                if let kind { chooseApplianceKind(kind) } else { push(.applianceKind) }
                if let brand { chooseBrand(brand) }
            }
        case .form, .open, .airFilter: return
        }
        let first = current
        if direct { root = first }
        path = direct ? [] : [first]
    }
}
