import Foundation
import Observation

/// Areas are views of the same records. A clinic may appear under several jobs without copying it.
enum HouseholdArea: String, CaseIterable, Hashable {
    case kitchen, systems, vehicles, care, pets, insurance, services, bills

    var title: String {
        switch self {
        case .kitchen: "Kitchen"
        case .systems: "Home systems"
        case .vehicles: "Vehicles"
        case .care: "Family care"
        case .pets: "Pets"
        case .insurance: "Insurance"
        case .services: "Home services"
        case .bills: "Utilities"
        }
    }

    var art: (symbol: String, fill: Pastel, hint: String) {
        switch self {
        case .kitchen: ("refrigerator.fill", .sage, "Add a fridge or oven")
        case .systems: ("fan.fill", .sky, "Add heating or laundry equipment")
        case .vehicles: ("car.side.fill", .peach, "Add a car or bike")
        case .care: ("heart.text.square.fill", .rose, "Add a doctor or dentist")
        case .pets: ("pawprint.fill", .sand, "Add a vet or groomer")
        case .insurance: ("shield.fill", .lilac, "Add a policy")
        case .services: ("wrench.and.screwdriver.fill", .peach, "Add a plumber or repair service")
        case .bills: ("bolt.fill", .sky, "Add power or internet")
        }
    }

    var addLabel: String {
        switch self {
        case .kitchen: "Add a kitchen appliance"
        case .systems: "Add equipment or a filter"
        case .vehicles: "Add a vehicle or mechanic"
        case .care: "Add a care provider"
        case .pets: "Add a pet or provider"
        case .insurance: "Add a policy"
        case .services: "Add a home service"
        case .bills: "Add a utility"
        }
    }

    static func group(forJob job: String?) -> Self {
        job.flatMap { HouseholdRules.jobs[$0] }.flatMap { Self(rawValue: $0.area) } ?? .services
    }

    static func group(forAppliance kind: String?) -> Self {
        kind.flatMap { HouseholdRules.equipment[$0] }.flatMap(Self.init(rawValue:)) ?? .systems
    }

    static func inKitchen(_ room: String?) -> Bool {
        room?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() == HouseholdRules.roomMatch
    }

    static func customDestination(_ location: String?) -> String {
        inKitchen(location)
            ? "Find it in Kitchen and Home systems."
            : "Find it in Home systems. Choose Kitchen to also see it there."
    }

    // Both appearances of a custom appliance use the same existing Home systems bookmark.
    func bookmarkArea(for row: EntitySummary, in lists: HomeLists) -> Self {
        lists.areaGuide.bookmarkAreas[row.id].flatMap(Self.init(rawValue:)) ?? self
    }

    func records(in lists: HomeLists) -> [EntitySummary] {
        guard let ids = lists.areaGuide.areas[rawValue]?.rows, !ids.isEmpty else { return [] }
        let byID = Dictionary((lists.vehicles + lists.animals + lists.appliances + lists.providers).map { ($0.id, $0) },
                              uniquingKeysWith: { first, _ in first })
        return ids.compactMap { byID[$0] }
    }

    static let firstUse = "Pick an area to start. Save a filter size or your vet’s number so it’s easy to find later."

    /// A mechanic in Vehicles isn't another car. Count each saved row once.
    func savedLabel(_ rows: [EntitySummary]) -> String {
        let fallback = "\(rows.count) saved"
        guard self == .vehicles || self == .pets else { return fallback }
        let primary = rows.filter { $0.entityType == (self == .vehicles ? .vehicle : .animal) }
        let helpers = rows.filter { $0.entityType == .provider }.count
        guard helpers > 0, primary.count + helpers == rows.count else { return fallback }
        func count(_ n: Int, _ noun: String) -> String { "\(n) \(noun)" + (n == 1 ? "" : "s") }
        let help = count(helpers, self == .vehicles ? "mechanic" : "provider")
        guard !primary.isEmpty else { return help }
        let noun = self == .pets ? "pet" : (primary.allSatisfy { $0.kind == "car" } ? "car" : "vehicle")
        return count(primary.count, noun) + " · " + help
    }

    private func category(_ row: EntitySummary) -> String? {
        if row.entityType == .provider, Self.group(forJob: row.kind) != self {
            return row.jobs?.first { Self.group(forJob: $0.job) == self }?.jobLabel
        }
        guard self == .systems else { return row.providerFocus?.label ?? row.kindLabel }
        switch row.kind {
        case "furnace": return "Heating"
        case "air_conditioner": return "Cooling"
        case "washer", "dryer": return "Laundry"
        case "solar_panels", "inverter": return "Solar"
        default: return row.kindLabel
        }
    }

    /// Keep small areas recognizable by name. Show the range of a busy area.
    func summary(_ rows: [EntitySummary]) -> String {
        guard !rows.isEmpty else { return art.hint }
        if rows.count > 2 {
            if self == .vehicles, let vehicle = rows.first(where: { $0.entityType == .vehicle }),
               let shop = rows.first(where: { $0.entityType == .provider }) {
                return "\(vehicle.householdName) · \(shop.householdName) +\(rows.count - 2)"
            }
            var labels = [String]()
            for row in rows {
                if let label = category(row), !label.isEmpty, !labels.contains(label) { labels.append(label) }
                if labels.count == 4 { break }
            }
            if labels.count >= 2 {
                return labels.prefix(3).joined(separator: " · ") + (labels.count > 3 ? " + more" : "")
            }
        }
        var names = rows.prefix(2).map(\.householdName)
        if names.count == 2, names[0] == names[1] { names = rows.prefix(2).map(\.linkName) }
        if rows.count > 2 || (names.count == 2 && names[0] == names[1]) {
            return "\(names[0]) +\(rows.count - 1)"
        }
        return names.joined(separator: " · ")
    }

    func visible(in lists: HomeLists) -> Bool {
        lists.areaGuide.areas[rawValue]?.visible == true
    }

    func suggestions(in lists: HomeLists) -> [HouseholdSuggestion] {
        let guide = lists.areaGuide
        guard let panel = guide.areas[rawValue] else { return [] }
        var items: [HouseholdSuggestion] = []
        // Keep the existing Apple filter shortcut and its Later preference.
        if self == .systems, !guide.filterUnits.isEmpty { items.append(.airFilter) }
        for prompt in panel.suggestions {
            if let item = HouseholdSuggestion(prompt, lists: lists) { items.append(item) }
        }
        return items
    }

    func reviewKey(_ status: DeviceStatus?) -> String {
        "home.review.\(status?.household ?? "local").\(status?.person ?? "shared").\(rawValue)"
    }
}

enum HouseholdSuggestion: Hashable {
    case vehicle(AddKind), appliance(AddKind), helper(AddKind, OtherName?), coverage(String), airFilter

    static let vehicles = [
        AddKind(id: "car", label: "Car", symbol: "car.side.fill", fill: .peach),
        AddKind(id: "bicycle", label: "Bicycle", symbol: "bicycle", fill: .sky),
        AddKind(id: "motorcycle", label: "Motorcycle", symbol: "motorcycle", fill: .sage)
    ]

    init?(_ prompt: HomeAreaGuide.Prompt, lists: HomeLists) {
        let id = prompt.kind
        switch prompt.action {
        case .appliance:
            guard let kind = ApplianceKinds.all.first(where: { $0.id == id }) else { return nil }
            self = .appliance(kind)
        case .vehicle:
            guard let kind = Self.vehicles.first(where: { $0.id == id }) else { return nil }
            self = .vehicle(kind)
        case .coverage:
            guard ProviderCatalog.bundled.profiles["insurer"]?.contains(id) == true else { return nil }
            self = .coverage(id)
        case .provider:
            guard let job = HelperKinds.all.first(where: { $0.id == id }) else { return nil }
            var who: OtherName?
            if let key = prompt.subject {
                guard let row = (lists.people + lists.animals + lists.vehicles).first(where: { $0.id == key }) else {
                    return nil
                }
                who = OtherName(id: row.id, name: row.name)
            }
            self = .helper(job, who)
        case .unsupported:
            return nil
        }
    }

    var kind: AddKind {
        switch self {
        case .coverage(let id):
            let symbol = ["car_insurance": "car", "home_insurance": "house", "health_insurance": "heart",
                          "renters_insurance": "key", "vision_insurance": "eye", "pet_insurance": "pawprint",
                          "dental_insurance": "mouth", "umbrella_insurance": "umbrella"][id] ?? "shield"
            return AddKind(id: id, label: ProviderCatalog.label(id), symbol: symbol, fill: .lilac)
        case .airFilter: return AddKind(id: "air_filter", label: "Air filter", symbol: "wind", fill: .sage)
        case .vehicle(let k), .appliance(let k), .helper(let k, _): return k
        }
    }

    var label: String {
        if case .helper(let k, let person?) = self { return HomeWords.possessive(person.name) + " " + k.label.lowercased() }
        return kind.label
    }

    var prompt: String { subject == nil ? label : "Choose " + label }
    var laterLabel: String {
        if subject != nil { return prompt }
        return self == .airFilter ? "Open air filter" : "Add " + label
    }

    var action: AddAction {
        switch self {
        case .coverage(let id): .profile(job: "insurer", focus: id, company: nil)
        case .vehicle: .vehicle(kind: kind.id, make: nil, model: nil)
        case .appliance: .appliance(kind: kind.id, brand: nil)
        case .helper: .helper(kind.id)
        case .airFilter: .airFilter
        }
    }

    var subject: RowID? {
        if case .helper(_, let person) = self { return person?.id }
        return nil
    }

    var key: String { kind.id + "." + (subject ?? "") }
}

/// A personal view preference, local to this membership and area. Never infer a household answer from hiding a prompt.
struct HouseholdProgress: Codable, Equatable {
    enum Choice: String, Codable { case later, hidden }
    private var choices: [String: Choice] = [:]
    var revisit = Set<RowID>()

    init(_ data: Data = Data()) {
        if let prior = try? JSONDecoder().decode(Self.self, from: data) { self = prior }
    }

    var data: Data { (try? JSONEncoder().encode(self)) ?? Data() }

    subscript(_ item: HouseholdSuggestion) -> Choice? {
        get { choices[item.key] }
        set { choices[item.key] = newValue }
    }

    mutating func toggle(_ row: RowID) {
        if !revisit.insert(row).inserted { revisit.remove(row) }
    }
}

extension EntitySummary {
    /// Compact label for a choice, including the context that distinguishes otherwise identical names.
    var linkName: String {
        if let focus = providerFocus { return name + " (" + focus.label + ")" }
        if entityType == .vehicle, let year, !householdName.contains(String(year)) {
            return householdName + " (" + String(year) + ")"
        }
        return householdName
    }

    /// Keep the household's own names. Expand generic defaults using only facts in home_lists.
    var householdName: String {
        var title = name
        if entityType == .appliance, let kind, name == ApplianceKinds.named(kind), let make, !make.isEmpty {
            title = make + " " + name.dropFirst(4)
        } else if entityType == .vehicle, let make, let model,
                  ["The " + make, "The " + model, "The car"].contains(name) {
            title = make + " " + model
        }
        if let location, !location.isEmpty { return title + " (" + location + ")" }
        return title
    }
}

extension HomeLists {
    /// Keep a page-scoped question recognizable when several items share a name or kind.
    func askSubject(id: RowID, fallback: String) -> String {
        let records = vehicles + appliances + providers + (gone ?? [])
        guard let record = records.first(where: { $0.id == id }) else { return fallback }
        let peers = records.filter { $0.id != id && (HomeWords.sameWords($0.name, record.name)
            || ($0.entityType == record.entityType && record.kind != nil && $0.kind == record.kind)) }
        guard !peers.isEmpty else { return fallback }
        // A shared carrier and coverage (or two branches of one practice)
        // can still be ambiguous. Only qualify with a single known subject.
        if record.entityType == .provider, let jobs = record.jobs, jobs.count == 1,
           let job = jobs.first, job.other != nil, !job.otherName.isEmpty,
           peers.contains(where: { HomeWords.sameWords($0.linkName, record.linkName) }) {
            let focus = record.providerFocus.map { $0.label + ", " } ?? ""
            return HomeWords.inSentence(record.name + " (" + focus + job.otherName + ")")
        }
        guard record.linkName != record.name else { return fallback }
        return HomeWords.inSentence(record.linkName)
    }

    var filterUnits: [EntitySummary] {
        let eligible = Set(areaGuide.filterUnits)
        return appliances.filter { eligible.contains($0.id) }
    }

    /// Only unsaved drafts and previews have no projection. The device
    /// adapter marks a restricted reply explicitly empty.
    var areaGuide: HomeAreaGuide { guide ?? localAreaGuide() }

    func localAreaGuide() -> HomeAreaGuide {
        guard let input = try? CoreJSON.encoder.encode(self),
              let inventory = String(data: input, encoding: .utf8),
              let result = householdGuide(inventory: inventory),
              let data = result.data(using: .utf8),
              let projected = try? CoreJSON.decoder.decode(HomeAreaGuide.self, from: data) else { return .empty }
        return projected
    }
}

/// Use the original per-membership keys. Changes to a choice invalidate the board and the open area together.
@Observable final class HouseholdReviews {
    private let defaults: UserDefaults
    private var changed: [String: HouseholdProgress] = [:]

    init(defaults: UserDefaults = .standard) { self.defaults = defaults }

    subscript(_ key: String) -> HouseholdProgress {
        get { changed[key] ?? HouseholdProgress(defaults.data(forKey: key + ".choices") ?? Data()) }
        set {
            defaults.set(newValue.data, forKey: key + ".choices")
            changed[key] = newValue
        }
    }
}

struct HouseholdLater: Identifiable {
    let id: HouseholdArea
    var saved: [EntitySummary]
    let deferred: [HouseholdSuggestion]
    var count: Int { saved.count + deferred.count }

    /// A shared contact can be bookmarked in several areas. Open it just once on the board.
    static func groups(_ contents: [HouseholdAreaContent]) -> [Self] {
        var seen = Set<RowID>()
        return contents.compactMap {
            var group = $0.later
            group.saved = group.saved.filter { seen.insert($0.id).inserted }
            return group.count > 0 ? group : nil
        }
    }
}

struct HouseholdAreaContent: Identifiable {
    let id: HouseholdArea
    let saved: [EntitySummary]
    let later: HouseholdLater
    let suggestions: [HouseholdSuggestion]
    let hidden: [HouseholdSuggestion]
    // home_lists doesn't say whether a filter size is missing. Offer an editor, never an outstanding task.
    let showFilter: Bool
    var addLabel: String { showFilter ? "Add equipment" : id.addLabel }

    init(_ area: HouseholdArea, lists: HomeLists, progress: HouseholdProgress, canChange: Bool = true,
         systemBookmarks: Set<RowID> = []) {
        id = area
        saved = area.records(in: lists)
        let items = canChange ? area.suggestions(in: lists) : []
        let marked = saved.filter { row in
            let ids = area.bookmarkArea(for: row, in: lists) == area ? progress.revisit : systemBookmarks
            return canChange && ids.contains(row.id)
        }
        later = HouseholdLater(id: area, saved: marked, deferred: items.filter { progress[$0] == .later })
        hidden = items.filter { progress[$0] == .hidden }
        // Keep older choices to defer or hide the filter until the user restores them.
        showFilter = items.contains(.airFilter) && progress[.airFilter] == nil
        // Rank after filtering so deferring one person's dentist leaves another dentist in reach.
        var seen = Set<String>()
        var first: [HouseholdSuggestion] = []
        var repeats: [HouseholdSuggestion] = []
        for item in items where item != .airFilter && progress[item] == nil {
            if seen.insert(item.kind.id).inserted { first.append(item) }
            else { repeats.append(item) }
        }
        suggestions = first + repeats
    }
}

extension HomeStore {
    func householdContent(_ area: HouseholdArea) -> HouseholdAreaContent {
        HouseholdAreaContent(area, lists: lists, progress: householdReviews[area.reviewKey(status)], canChange: !cannotChange,
                             systemBookmarks: area == .kitchen ? householdReviews[HouseholdArea.systems.reviewKey(status)].revisit : [])
    }

    func toggleBookmark(_ row: EntitySummary, in area: HouseholdArea) {
        let key = area.bookmarkArea(for: row, in: lists).reviewKey(status)
        householdReviews[key].toggle(row.id)
    }

    var householdAreas: [HouseholdAreaContent] {
        guard hasHomeLists, status?.onFamilyScreen != true else { return [] }
        return HouseholdArea.allCases.compactMap { area in
            guard area.visible(in: lists) else { return nil }
            let content = householdContent(area)
            return cannotChange && content.saved.isEmpty ? nil : content
        }
    }
}

extension HomeLists {
    /// A move to No longer here keeps the page available. Only prune IDs that actually
    /// disappeared between two list reads, never a page still being added or loaded.
    private var pageIDs: Set<RowID> {
        var ids = Set<RowID>()
        for group in [people, animals, vehicles, appliances, providers, gone ?? []] {
            ids.formUnion(group.map(\.id))
        }
        return ids
    }

    func removedPages(since previous: HomeLists) -> Set<RowID> {
        previous.pageIDs.subtracting(pageIDs)
    }

    func area(containing id: RowID, preferring origin: HouseholdArea) -> HouseholdArea? {
        if origin.records(in: self).contains(where: { $0.id == id }) { return origin }
        return HouseholdArea.allCases.first { area in
            area != origin && area.records(in: self).contains(where: { $0.id == id })
        }
    }
}
