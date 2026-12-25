import Foundation

// Home's questions (docs/app.md section 18): one at a time, a tap answers it, Skip moves it to the end (and into
// More questions at the foot of Home), and after three in one sitting no more show until the next day. The
// questions and their words are the core's (crates/core/src/questions.txt, through `guidedQuestions`); this file
// only orders them, and never asks "Do you have any pets?" while an animal is in the home: it asks "Any more
// pets?" from the lists' unknown and complete states instead (ios/Homefellow/README.md, "Settled" 3).

/// One question card on Home.
enum HomeQuestionCard: Hashable, Identifiable {
    /// One of the core's questions, in its words.
    case core(GuidedQuestion)
    /// "Any more pets?": animals are here and the list isn't said to be complete.
    case moreAnimals
    /// "Any more cars or bikes?": the same for vehicles.
    case moreVehicles

    var id: String {
        switch self {
        case .core(let q): q.id
        case .moreAnimals: "pets"
        case .moreVehicles: "vehicles"
        }
    }

    /// The question's words.
    var ask: String {
        switch self {
        case .core(let q): q.ask
        // docs/app.md section 3's words for the same question in setup.
        case .moreAnimals: "Any more pets?"
        case .moreVehicles: "Any more cars or bikes?"
        }
    }

    /// What adding opens for Yes, for a question about a list.
    var adds: HomeAddition? {
        switch self {
        case .moreAnimals: .pet
        case .moreVehicles: .carOrBike
        case .core(let q) where q.answer == "none_or_names": q.id == "vehicles" ? .carOrBike : .pet
        case .core: nil
        }
    }
}

/// What this phone remembers about Home's questions: which were skipped, in order, and how many were put today.
struct HomeQuestionMemory: Codable, Equatable {
    /// Skipped question ids, the latest last.
    var skipped: [String] = []
    /// The day `put` counts for.
    var day: String = ""
    /// Questions answered on `day` (skips don't count).
    var put: Int = 0

    /// After three answered in a day, no more show on the card until the next day.
    static let perDay = 3

    /// Whether more may show on `today`.
    func mayAsk(today: Day) -> Bool { day != today.description || put < Self.perDay }

    /// One more answered or skipped on `today`.
    mutating func count(today: Day) {
        if day != today.description { day = today.description; put = 0 }
        put += 1
    }

    /// Skip: to the end, and into More questions. A skip isn't an answer, so it doesn't count toward three.
    mutating func skip(_ id: String, today: Day) {
        skipped.removeAll { $0 == id }
        skipped.append(id)
    }

    /// Answered: no longer among the skipped.
    mutating func answered(_ id: String, today: Day) {
        skipped.removeAll { $0 == id }
        count(today: today)
    }
}

enum HomeQuestions {
    /// The cards the core's questions make, in its order, with a list question turned into "Any more…?" while
    /// something of its kind is here.
    static func cards(_ questions: [GuidedQuestion], lists: HomeLists) -> [HomeQuestionCard] {
        var out: [HomeQuestionCard] = []
        for q in questions {
            if q.revision != nil {
                out.append(.core(q))
                continue
            }
            // Legacy cards and previews lack the list state in their question.
            if q.id == "pets", q.answer == "none_or_names", !lists.animals.isEmpty {
                if lists.animalsList == "unknown" { out.append(.moreAnimals) }
            } else if q.id == "vehicles", q.answer == "none_or_names", !lists.vehicles.isEmpty {
                if lists.vehiclesList == "unknown" { out.append(.moreVehicles) }
            } else {
                out.append(.core(q))
            }
        }
        return out
    }

    /// The one card Home shows now: the first that wasn't skipped, unless three have been put today.
    static func current(_ cards: [HomeQuestionCard], memory: HomeQuestionMemory, today: Day) -> HomeQuestionCard? {
        guard memory.mayAsk(today: today) else { return nil }
        return cards.first { !memory.skipped.contains($0.id) }
    }

    /// The skipped ones still open, in the order they were skipped.
    static func skipped(_ cards: [HomeQuestionCard], memory: HomeQuestionMemory) -> [HomeQuestionCard] {
        memory.skipped.compactMap { id in cards.first { $0.id == id } }
    }

    /// More questions at the foot of Home: the skipped ones; and once the day's three are answered, every one
    /// still open (the card has gone quiet, so this is the way in), the unskipped first.
    static func more(_ cards: [HomeQuestionCard], memory: HomeQuestionMemory, today: Day) -> [HomeQuestionCard] {
        let skipped = skipped(cards, memory: memory)
        guard !memory.mayAsk(today: today) else { return skipped }
        return cards.filter { !memory.skipped.contains($0.id) } + skipped
    }

    /// The question in words about the one it's for when there's one: "Who's Biscuit's vet?" with one animal,
    /// "Who's Eli's dentist?" with one child, "Who insures the Honda?" with one car. With several, the core's own
    /// words ("Who's your vet?"), and for pets the animals are offered as taps.
    /// The question's words. The core already names the one pet, child or car it's for ("Who's Biscuit's vet?",
    /// crates/core/src/questions.txt), so a core question is shown as it comes.
    static func ask(_ card: HomeQuestionCard, lists: HomeLists) -> String { card.ask }

    /// Rust supplies the job, including when its name differs from the question ID.
    static func offered(_ providers: [EntitySummary], for job: String?) -> [EntitySummary] {
        guard let job else { return [] }
        return Array(providers.filter { $0.kind == job }.prefix(4))
    }

    static func forWhom(_ q: GuidedQuestion, chosen: Set<RowID>) -> [String]? {
        let names = q.targets.filter { chosen.contains($0.id) }.map { HomeWords.inSentence($0.name) }
        return names.isEmpty ? nil : names
    }

    /// The job a provider question files, in words: "vet", "dentist", "internet".
    static func jobWord(_ q: GuidedQuestion) -> String {
        let id = q.job ?? q.id
        return HomeWords.helperTaps.first { $0.id == id }?.label.lowercased() ?? id
    }

    /// What the card shows once answered: "Elm Street Vets, Pepper's vet"; "Comcast, the household's internet".
    static func filedLine(_ name: String, _ q: GuidedQuestion, whose: [String]?) -> String {
        "\(name), \(owner(whose)) \(jobWord(q))"
    }

    /// The note after: "Elm Street Vets is Pepper's vet."
    static func filedNote(_ name: String, _ q: GuidedQuestion, whose: [String]?) -> String {
        "\(name) is \(owner(whose)) \(jobWord(q))."
    }

    private static func owner(_ whose: [String]?) -> String {
        guard let whose, !whose.isEmpty else { return "the household's" }
        return HomeWords.possessive(HomeWords.list(whose))
    }

    /// A typed answer that says where they are ("Dr Okafor at Fernhill Vets"): the name and the place, for the
    /// offer to save them apart. Nil when there's no " at " with words on both sides.
    static func splitAt(_ typed: String) -> (name: String, place: String)? {
        let t = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let r = t.range(of: " at ", options: [.caseInsensitive, .backwards]) else { return nil }
        let name = t[..<r.lowerBound].trimmingCharacters(in: .whitespaces)
        let place = t[r.upperBound...].trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty, !place.isEmpty else { return nil }
        return (name, place)
    }

    /// The offer's words: "Dr Okafor, at Fernhill Vets?"
    static func splitOffer(_ split: (name: String, place: String)) -> String { "\(split.name), at \(split.place)?" }

    /// The answer a typed name or a tapped provider makes, for whom (all of the question's choices when it has
    /// them, unless some were taken off).
    static func providerAnswer(existing: RowID?, name: String, choices: [WhomChoice], chosen: Set<RowID>) -> GuidedAnswer? {
        let typed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard existing != nil || !typed.isEmpty else { return nil }
        // In the question's order, so the same choice always makes the same answer.
        let forWhom = choices.map(\.id).filter { chosen.contains($0) }
        if !choices.isEmpty, forWhom.isEmpty { return nil }
        return .provider(existing: existing, name: existing == nil ? typed : nil, forWhom: forWhom)
    }
}

/// Where this phone keeps its HomeQuestionMemory.
enum HomeQuestionMemoryStore {
    private static let key = "home.questions"

    static func load(_ defaults: UserDefaults = .standard) -> HomeQuestionMemory {
        guard let data = defaults.data(forKey: key), let m = try? JSONDecoder().decode(HomeQuestionMemory.self, from: data) else { return HomeQuestionMemory() }
        // A memory that's grown past any sensible size is started again.
        return m.skipped.count > 100 ? HomeQuestionMemory() : m
    }

    static func save(_ m: HomeQuestionMemory, _ defaults: UserDefaults = .standard) {
        if let data = try? JSONEncoder().encode(m) { defaults.set(data, forKey: key) }
    }
}

/// Select everyone on first presentation only. A refresh can remove a
/// selection, but must never select a new person on someone else's behalf.
struct QuestionSelection {
    private var question: String?
    private(set) var chosen: Set<RowID> = []

    mutating func refresh(_ card: GuidedQuestion) {
        let eligible = Set(card.targets.map(\.id))
        chosen = question == card.id ? chosen.intersection(eligible) : eligible
        question = card.id
    }

    mutating func toggle(_ id: RowID) {
        if !chosen.contains(id) { chosen.insert(id) }
        else if chosen.count > 1 { chosen.remove(id) }
    }
}

/// The save can refresh the list before the card displays its confirmation.
/// Keep just the cards being answered in place through their exit animation.
struct QuestionVisit {
    private var pending: [String: (offset: Int, card: HomeQuestionCard)] = [:]
    private(set) var done: Set<String> = []

    mutating func hold(_ card: HomeQuestionCard, among cards: [HomeQuestionCard], active: Bool) {
        if active, let index = cards.firstIndex(where: { $0.id == card.id }) {
            pending[card.id] = (index, card)
        } else {
            pending[card.id] = nil
        }
    }

    mutating func finish(_ card: HomeQuestionCard) {
        done.insert(card.id)
        pending[card.id] = nil
    }

    func visible(_ cards: [HomeQuestionCard]) -> [HomeQuestionCard] {
        var result = cards.filter { !done.contains($0.id) && pending[$0.id] == nil }
        for (offset, card) in pending.values.sorted(by: { $0.offset < $1.offset }) {
            result.insert(card, at: min(offset, result.count))
        }
        return result
    }
}

extension QuestionDelivery {
    struct FiledProvider {
        let done: Done
        let line: String
        let note: String
    }

    func provider(_ question: GuidedQuestion, existing: RowID?, typed: String, chosen: Set<RowID>,
                  split: (name: String, place: String)?, in store: HomeStore) async throws -> FiledProvider? {
        guard let answer = HomeQuestions.providerAnswer(existing: existing, name: split?.name ?? typed,
                                                         choices: question.targets, chosen: chosen) else { return nil }
        let name = existing.flatMap { store.entity($0)?.name } ?? split?.name ?? typed.trimmingCharacters(in: .whitespacesAndNewlines)
        let whose = HomeQuestions.forWhom(question, chosen: chosen)
        let done = try await save(answer, for: question, place: split?.place, in: store)
        return FiledProvider(done: done, line: HomeQuestions.filedLine(name, question, whose: whose),
                             note: HomeQuestions.filedNote(name, question, whose: whose))
    }

    /// Returns false for a device-local dismissal. Old preview cards still
    /// finish lists through their V1 household patch.
    func decline(_ card: HomeQuestionCard, in store: HomeStore) async throws -> Bool {
        switch card {
        case .moreAnimals:
            try await store.change { try await $0.setHousehold(HouseholdChange(animalsList: .set("complete"))) }
        case .moreVehicles:
            try await store.change { try await $0.setHousehold(HouseholdChange(vehiclesList: .set("complete"))) }
        case .core(let question):
            switch question.noAction ?? .recordNone {
            case .dismiss: return false
            case .completeList: _ = try await save(.completeList, for: question, in: store)
            case .recordNone: _ = try await save(.none, for: question, in: store)
            }
        }
        return true
    }
}
