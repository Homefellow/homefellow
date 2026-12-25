import Foundation

/// What `+` on Home adds, in the design's words (section 16).
enum HomeAddition: Hashable, CaseIterable, Sendable {
    case someone, pet, carOrBike, somethingAtHome, someoneWhoHelps

    /// The menu's words: "Someone", "A pet"…
    var menuTitle: String {
        switch self {
        case .someone: "Someone"
        case .pet: "A pet"
        case .carOrBike: "A car or bike"
        case .somethingAtHome: "Something at home"
        case .someoneWhoHelps: "Someone who helps"
        }
    }

    var entityType: EntityType {
        switch self {
        case .someone: .person
        case .pet: .animal
        case .carOrBike: .vehicle
        case .somethingAtHome: .appliance
        case .someoneWhoHelps: .provider
        }
    }

    /// The addition whose kind taps a type uses.
    static func of(_ type: EntityType) -> HomeAddition {
        switch type {
        case .person: .someone
        case .animal: .pet
        case .vehicle: .carOrBike
        case .appliance: .somethingAtHome
        case .provider: .someoneWhoHelps
        }
    }
}

/// Turning the add sheet into the core's call, and reading its search. Checked in HomeLogicTests.swift.
enum HomeAdding {
    /// The new entity: only the name is needed; the kind, lives here (someone) and the rest as given.
    static func newEntity(type: EntityType, name: String, kind: String?, livesHere: Bool, face: String?, values: [String: HomeDetailValue]) -> NewEntity {
        var given: [(id: String, value: HomeDetailValue)] = HomeDetails.whenAdding(type).compactMap { id in
            values[id].flatMap { $0 == .clear ? nil : (id, $0) }
        }
        if let kind { given.append((HomeWords.kindColumn(type), .word(kind))) }
        if type == .person { given.append(("lives_here", .yesNo(livesHere))) }
        return NewEntity(name: name.trimmingCharacters(in: .whitespacesAndNewlines), picture: face, fields: HomeDetails.merged(type: type, given))
    }

    /// Something already here by this name (or another of its names): the best match that isn't gone.
    /// The name a kind gives something added with no name typed: "The dishwasher", "The car". Someone isn't
    /// named by being a grown-up, and "Something else" names nothing.
    static func nameFromKind(_ adding: HomeAddition, _ kind: String?) -> String? {
        guard adding != .someone, let kind, kind != "other",
              let label = HomeWords.kindTaps(adding).first(where: { $0.id == kind })?.label else { return nil }
        return "The " + label.lowercased()
    }

    /// The line over a grey Add: what it still needs.
    static func stillNeeded(_ adding: HomeAddition) -> String {
        adding == .someone ? "Type their name to add them." : "Type a name, or tap what it is."
    }

    /// What wasn't saved after an add: "Biscuit was added, but the microchip and the photo weren't saved."
    static func notSaved(name: String, missed: [String]) -> String {
        let things = HomeWords.list(missed.map { "the " + $0 })
        let verb = missed.count == 1 ? "wasn't" : "weren't"
        return "\(name) was added, but \(things) \(verb) saved."
    }

    static func already(_ found: [Found]) -> Found? {
        found.first { !$0.gone && $0.score >= 97 }
    }
}

/// One detail to change, as a page opens it.
struct HomeDetailEdit: Identifiable, Equatable {
    enum Target: Equatable {
        /// A column or typed detail, by id.
        case detail(String)
        /// A free-form detail, by its name; nil for a new one ("Something else").
        case free(String?)
    }

    let target: Target
    let label: String
    let control: HomeDetailControl
    let current: HomeDetailValue
    /// For a choice: the stored words and their taps.
    var choices: [Choice] = []
    var reviewOnly = false

    var id: String {
        switch target {
        case .detail(let d): "d:" + d
        case .free(let n): "f:" + (n ?? "")
        }
    }

    static func == (a: HomeDetailEdit, b: HomeDetailEdit) -> Bool { a.id == b.id && a.current == b.current }
}

/// The core calls a detail's save becomes.
enum HomeSaving {
    @MainActor
    @discardableResult
    static func save(_ detail: HomeDetailSave, entity: RowID, revision: String, store: HomeStore) async throws -> Done {
        var edit = EntityPageEdit(revision: revision)
        edit.include(detail)
        return try await store.change { [edit] in try await $0.editEntity(entity, edit) }
    }

    /// Where the core keeps who set a detail: a column of its type's table, or one of the entity's details, a
    /// family's own under its "free:" key (without it the line was never found). nil for a new one.
    static func whoSetLine(_ target: HomeDetailEdit.Target, type: EntityType) -> (table: String, column: String)? {
        switch target {
        case .detail(let id): HomeDetails.isColumn(id, of: type) ? (type.rawValue, id) : ("entity", "details/" + id)
        case .free(let name?): ("entity", "details/free:" + name)
        case .free(nil): nil
        }
    }
}

/// The reasons for leaving, in one order for every type, so a word sits in the same place for a car and an
/// appliance. The core gives which ones a type has. Checked in HomeLogicTests.swift.
enum HomeGoneReasons {
    /// The fixed order of every reason's id; one the list doesn't know goes after, in the core's order.
    static let order = ["sold", "given_away", "replaced", "stopped_using", "moved_out", "passed_away", "other"]

    static func ordered(_ reasons: [Choice]) -> [Choice] {
        reasons.enumerated().sorted { a, b in
            let x = order.firstIndex(of: a.element.id) ?? order.count, y = order.firstIndex(of: b.element.id) ?? order.count
            return x != y ? x < y : a.offset < b.offset
        }.map(\.element)
    }

    /// "The Subaru moved to No longer here."
    static func movedNote(_ name: String) -> String { "\(name) moved to No longer here." }
}

/// The words of Who looks after what. Checked in HomeLogicTests.swift.
enum HomeLooksAfter {
    /// The main button of "Provider role": "Add as vet"; "Add" for something else.
    static func addButton(_ job: String?) -> String {
        guard let job, job != "other", let label = HomeWords.helperTaps.first(where: { $0.id == job })?.label else { return "Add" }
        return "Add as " + label.lowercased()
    }
}

/// Delete…'s words, and when it's offered. Checked in HomeLogicTests.swift.
enum HomeDeleting {
    /// "Delete the furnace…"
    static func button(_ page: EntityPage) -> String { "Delete \(HomeWords.inSentence(page))…" }

    /// "Delete the furnace?"
    static func question(_ page: EntityPage) -> String { "Delete \(HomeWords.inSentence(page))?" }

    /// What deleting means, under the question.
    static func why(_ type: EntityType) -> String {
        let its = type == .person ? "their" : "its"
        return "It was added by mistake, so it goes from every phone, with \(its) to-dos and what links to it."
    }

    /// "The furnace was deleted."
    static func deletedNote(_ page: EntityPage) -> String { "\(HomeWords.capitalisedFirst(HomeWords.inSentence(page))) was deleted." }

    static func offered(type: EntityType, childsDevice: Bool, isMe: Bool, hasPhone: Bool?) -> Bool {
        guard !childsDevice else { return false }
        guard type == .person else { return true }
        return !isMe && hasPhone == false
    }
}
