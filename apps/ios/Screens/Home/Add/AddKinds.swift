import SwiftUI

// The words, symbols and pastels the adding sheet offers (docs/app.md section 16): what someone who helps does,
// grouped as the tiles show them, the question each kind asks, who each is for to start with, and the other words
// the one search knows each by ("daycare" finds childcare, "wifi" the internet).

/// One of the six pastels a tile's symbol sits on (docs/app.md, "Colour").
enum Pastel: Int, Hashable, Sendable {
    case peach, sage, sky, lilac, rose, sand
    var colour: Color { Palette.fills[rawValue] }
}

/// A kind a tile offers: the word stored, the words shown, its SF Symbol and its pastel.
struct AddKind: Hashable, Identifiable, Sendable {
    let id: String
    let label: String
    let symbol: String
    let fill: Pastel
}

/// Who someone who helps looks after: the household as a whole, or someone or something in it.
enum ForWhom: Hashable, Sendable {
    case household
    case entity(RowID)

    /// The row a `uses` is for: nil is the household.
    var entity: RowID? {
        if case .entity(let id) = self { return id }
        return nil
    }
}

enum HelperKinds {
    /// The tiles of "What do they do?", in their groups and order.
    static let groups: [(heading: String, kinds: [AddKind])] = [
        ("For the family", [
            AddKind(id: "vet", label: "Vet", symbol: "pawprint.fill", fill: .sage),
            AddKind(id: "doctor", label: "Doctor", symbol: "stethoscope", fill: .sky),
            AddKind(id: "dentist", label: "Dentist", symbol: "mouth", fill: .lilac),
            AddKind(id: "school", label: "School", symbol: "graduationcap", fill: .sand),
            AddKind(id: "childcare", label: "Childcare", symbol: "figure.and.child.holdinghands", fill: .peach),
            AddKind(id: "groomer", label: "Groomer", symbol: "scissors", fill: .rose),
        ]),
        ("For the house", [
            AddKind(id: "plumber", label: "Plumber", symbol: "spigot", fill: .sky),
            AddKind(id: "electrician", label: "Electrician", symbol: "bolt", fill: .sand),
            AddKind(id: "handyman", label: "Handyman", symbol: "hammer", fill: .peach),
            AddKind(id: "heating_and_cooling", label: "Heating and cooling", symbol: "fan", fill: .rose),
            AddKind(id: "mechanic", label: "Mechanic", symbol: "wrench.adjustable", fill: .lilac),
            AddKind(id: "cleaning", label: "Cleaning", symbol: "sparkles", fill: .rose),
            AddKind(id: "landscaping", label: "Landscaping", symbol: "leaf", fill: .sage),
        ]),
        ("Bills and cover", [
            AddKind(id: "internet", label: "Internet", symbol: "wifi", fill: .sky),
            AddKind(id: "electricity", label: "Electricity", symbol: "lightbulb", fill: .sand),
            AddKind(id: "gas", label: "Gas", symbol: "flame", fill: .peach),
            AddKind(id: "water", label: "Water", symbol: "drop", fill: .sky),
            AddKind(id: "phone", label: "Phone", symbol: "phone", fill: .sage),
            AddKind(id: "insurer", label: "Insurer", symbol: "shield", fill: .lilac),
        ]),
    ]

    /// "Something else", under the tiles.
    static let other = AddKind(id: "other", label: "Something else", symbol: "ellipsis", fill: .sand)

    static let all: [AddKind] = groups.flatMap(\.kinds)

    /// A kind by its stored word; "other" and any word this version doesn't know are Something else.
    static func kind(_ id: String?) -> AddKind? {
        guard let id else { return nil }
        return all.first { $0.id == id } ?? other
    }

    /// Offer the whole household above individual choices for trades, bills and coverage.
    static let householdWide = Set(HouseholdRules.jobs.compactMap { $0.value.wide ? $0.key : nil })

    static let bills = Set(HouseholdRules.jobs.compactMap { $0.value.group == "bills" ? $0.key : nil })

    /// The question of "Which one?": "Which vet?", "Who's your internet with?", "Who are they?".
    static func whichQuestion(_ does: String) -> String {
        switch does {
        case "other": "Who are they?"
        case "insurer": "Who's your insurer?"
        case "heating_and_cooling": "Who looks after your heating and cooling?"
        case let d where bills.contains(d): "Who's your \(label(d).lowercased()) with?"
        default: "Which \(label(does).lowercased())?"
        }
    }

    /// The question of "Who for?": the house's trades and the bills are for someone; the rest look after someone.
    static func forQuestion(_ does: String) -> String {
        if does == "insurer" { return "Who or what is covered?" }
        return householdWide.contains(does) ? "Who is it for?" : "Who do they look after?"
    }

    /// The name field's placeholder when typing one.
    static func namePlaceholder(_ does: String) -> String {
        if bills.contains(does) { return "Company name" }
        if ["doctor", "dentist", "vet"].contains(does) { return "Dr. Patel, or the clinic" }
        return "Their name"
    }

    /// What someone who helps is called when no name is given, and saved as: "Your plumber", "Your internet".
    /// Something else has no such name: it needs one typed.
    static func unnamed(_ does: String) -> String? {
        does == "other" ? nil : "Your \(label(does).lowercased())"
    }

    static func label(_ does: String) -> String { kind(does)?.label ?? "Something else" }

    static func newProvider(_ job: String) -> String {
        if job == "insurer" { return "Add a separate policy" }
        if bills.contains(job) || ["other", "heating_and_cooling", "cleaning", "landscaping", "childcare"].contains(job) {
            return "Add a new provider"
        }
        return "Add a new \(label(job).lowercased())"
    }

    /// Who the "Who for?" step offers beside the people and the animals: the cars and bikes, to a mechanic or an
    /// insurer.
    static func offersVehicles(_ does: String) -> Bool { does == "mechanic" || does == "insurer" }

    /// The other words the one search knows each kind by.
    static let otherWords: [String: [String]] = [
        "vet": ["veterinarian", "animal"], "doctor": ["gp", "physician", "clinic"],
        "dentist": ["dental"], "school": ["preschool", "kindergarten"],
        "childcare": ["daycare", "nursery", "babysitter", "nanny", "sitter"],
        "plumber": ["plumbing", "pipes", "drain"], "electrician": ["electrical", "wiring"],
        "handyman": ["odd jobs", "repairs", "handyperson"],
        "heating_and_cooling": ["hvac", "heating", "cooling", "air conditioning", "furnace repair", "heat pump"],
        "mechanic": ["garage", "auto", "car repair", "tires"], "cleaning": ["cleaner", "housekeeper", "maid"],
        "landscaping": ["lawn", "gardener", "yard", "garden", "snow"], "internet": ["wifi", "broadband", "cable", "isp"],
        "electricity": ["power", "electric"], "insurer": ["insurance", "policy"], "phone": ["mobile", "cell"],
        "groomer": ["grooming"], "gas": [], "water": [],
    ]
}

/// A type of policy or a clinician's specialty belongs to a provider, never to a person by default.
/// The shared catalog is ordered for recognition. Stored ids match the core's typed choices.
struct ProviderCatalog: Decodable, Sendable {
    let profiles: [String: [String]]
    let companies: [String: [String]]

    static let bundled: Self = {
        guard let url = Bundle.main.url(forResource: "providers", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let catalog = try? JSONDecoder().decode(Self.self, from: data) else {
            return Self(profiles: [:], companies: [:])
        }
        return catalog
    }()

    func suggestions(focus: String?, query: String) -> [String] {
        let names: [String]
        if let focus {
            names = companies[focus] ?? []
        } else {
            guard query.count >= 2 else { return [] }
            names = Set(companies.values.joined()).sorted()
        }
        return names.filter { query.isEmpty || $0.localizedCaseInsensitiveContains(query) }
    }

    static func field(_ job: String?) -> String? {
        job.flatMap { HouseholdRules.jobs[$0]?.field }
    }

    static func label(_ id: String) -> String {
        let words = id.replacingOccurrences(of: "_", with: " ")
        return words.prefix(1).uppercased() + words.dropFirst()
    }

    private static func policy(_ job: String, focus: String?) -> HouseholdRules.Targets? {
        let base = HouseholdRules.jobs[job]?.target ?? "default"
        if base == "policy", let focus, let ref = HouseholdRules.coverage[focus] {
            return HouseholdRules.targets[ref]
        }
        return HouseholdRules.targets[base]
    }

    static func targets(_ job: String, focus: String?, lists: HomeLists) -> [EntitySummary] {
        let sources = policy(job, focus: focus)?.sources ?? []
        return sources.flatMap { source -> [EntitySummary] in
            switch source {
            case .people: lists.people
            case .residents: lists.people.filter { $0.livesHere != false }
            case .animals: lists.animals
            case .vehicles: lists.vehicles
            case .appliances: lists.appliances
            case .motor: lists.vehicles.filter { HouseholdRules.motor.contains($0.kind ?? "") }
            }
        }
    }

    /// Offer saved practices even when their primary job is different. A missing insurance
    /// type is a prompt to open the company, never evidence of the selected coverage.
    static func relevant(_ provider: EntitySummary, job: String) -> Bool {
        let roles = [provider.kind].compactMap { $0 } + (provider.jobs ?? []).compactMap(\.job)
        let related = HouseholdRules.jobs[job]?.related ?? []
        return roles.contains(job) || roles.contains(where: related.contains)
    }

    static func saved(_ job: String, focus: String?, query: String, lists: HomeLists) -> [EntitySummary] {
        lists.providers.filter { provider in
            guard relevant(provider, job: job),
                  PageLinks.matches(provider, query: query) else { return false }
            return focus == nil || provider.providerFocus?.id == focus || opensCompany(provider, job: job, focus: focus)
        }
    }

    static func opensCompany(_ provider: EntitySummary, job: String, focus: String?) -> Bool {
        job == "insurer" && provider.kind == job && focus != nil && provider.providerFocus == nil
    }

    static func offersHousehold(_ job: String, focus: String?) -> Bool {
        policy(job, focus: focus)?.whole ?? false
    }
}

/// Resolve the confirmation and the write from the same current list. A saved vet relationship
/// never prevents choosing the same practice as a groomer.
struct ProviderLinks {
    let focus: String?
    let faces: [EntitySummary]
    let offersHousehold: Bool
    let linked: String
    let pending: [ForWhom]
    let summary: String
    let missingProvider: Bool

    init(_ helper: HelperDraft, lists: HomeLists) {
        let job = helper.does ?? "other"
        let saved = lists.providers.first { $0.id == helper.existing }
        missingProvider = helper.existing != nil && saved == nil
        let type = helper.existing == nil ? helper.focus : (saved?.kind == job ? saved?.providerFocus?.id : nil)
        focus = type
        let jobs = (saved?.jobs ?? []).filter { ($0.job ?? saved?.kind) == job }
        let already = Set(jobs.map(\.other))
        linked = HomeWords.list(jobs.map { $0.other == nil ? "the whole household" : $0.otherName })
        let choices = ProviderCatalog.targets(job, focus: type, lists: lists).filter { !already.contains($0.id) }
        faces = choices
        let whole = ProviderCatalog.offersHousehold(job, focus: type) && !already.contains(nil)
        offersHousehold = whole
        let names = Dictionary(choices.map { ($0.id, $0.linkName) }, uniquingKeysWith: { first, _ in first })
        let selected = helper.forWhom.filter { $0.entity.map { names[$0] != nil } ?? whole }
        pending = selected
        let who = selected == [.household] ? "the whole household" : HomeWords.list(AddDraft.whom(selected, names: names))
        let role = type.map(ProviderCatalog.label) ?? HelperKinds.label(job)
        summary = who.isEmpty ? "" : "\(role) for \(who)"
    }
}
