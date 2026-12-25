import Foundation

// To-dos (crates/core's README, "To-dos" and "What is due"): when one is due, adding and changing one, where each
// stands on a day, and one whole for its sheet.

/// When a to-do is due: one way, or none ("Buy stamps").
enum Timing: Codable, Hashable, Sendable {
    /// No particular day.
    case none
    /// By a day: renew the registration by March 31.
    case on(due: Day)
    /// Some days before an event, or one occurrence of a repeating one; it moves when the event moves.
    case beforeEvent(event: RowID, occurrence: EventStart?, daysBefore: Int)
    /// Some days before another to-do is due: booking the grooming before the grooming.
    case beforeTodo(todo: RowID, daysBefore: Int)
    /// Again and again, a while after it was last done; `firstDue` when it has never been done.
    case repeats(every: Length, firstDue: Day?)

    private enum Keys: String, CodingKey { case way, due, event, occurrence, daysBefore, todo, every, firstDue }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        switch try c.decode(String.self, forKey: .way) {
        case "on": self = .on(due: try c.decode(Day.self, forKey: .due))
        case "before_event":
            self = .beforeEvent(event: try c.decode(RowID.self, forKey: .event), occurrence: try c.decodeIfPresent(EventStart.self, forKey: .occurrence),
                                daysBefore: try c.decodeIfPresent(Int.self, forKey: .daysBefore) ?? 0)
        case "before_todo": self = .beforeTodo(todo: try c.decode(RowID.self, forKey: .todo), daysBefore: try c.decodeIfPresent(Int.self, forKey: .daysBefore) ?? 0)
        case "repeats": self = .repeats(every: try c.decode(Length.self, forKey: .every), firstDue: try c.decodeIfPresent(Day.self, forKey: .firstDue))
        default: self = .none
        }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: Keys.self)
        switch self {
        case .none: try c.encode("none", forKey: .way)
        case .on(let due): try c.encode("on", forKey: .way); try c.encode(due, forKey: .due)
        case .beforeEvent(let event, let occurrence, let days):
            try c.encode("before_event", forKey: .way); try c.encode(event, forKey: .event)
            try c.encodeIfPresent(occurrence, forKey: .occurrence); try c.encode(days, forKey: .daysBefore)
        case .beforeTodo(let todo, let days):
            try c.encode("before_todo", forKey: .way); try c.encode(todo, forKey: .todo); try c.encode(days, forKey: .daysBefore)
        case .repeats(let every, let first):
            try c.encode("repeats", forKey: .way); try c.encode(every, forKey: .every); try c.encodeIfPresent(first, forKey: .firstDue)
        }
    }

    var repeats: Bool { if case .repeats = self { true } else { false } }
}

/// A new to-do. Only the title is needed.
struct NewTodo: Encodable, Equatable, Sendable {
    /// "Book Biscuit's grooming".
    var title: String
    /// The person doing it; nil is anyone.
    var who: RowID?
    var note: String?
    /// What it's about: Biscuit, Paws & Claws.
    var about: [RowID] = []
    var timing: Timing = .none
    /// How far ahead it starts showing (and notifies): "A week before" is P1W.
    var showsBefore: Length?
    /// For a repeating one, when it was last done ("When was it last done?").
    var lastDone: Day?
    var isPrivate = false

    enum CodingKeys: String, CodingKey {
        case title, who, note, about, timing, showsBefore, lastDone
        case isPrivate = "private"
    }

    /// A sheet keeps the version it opened. Send only fields the person changed.
    func changes(from sheet: TodoSheet, keepDone: Bool) -> TodoChange {
        var change = TodoChange(revision: sheet.editRevision)
        if title != (sheet.title ?? "") { change.title = .set(title) }
        if who != sheet.who { change.who = who.map { .set($0) } ?? .clear }
        if note != sheet.note { change.note = note.map { .set($0) } ?? .clear }
        if showsBefore != sheet.showsBefore { change.showsBefore = showsBefore.map { .set($0) } ?? .clear }
        if Set(about) != Set(sheet.about) { change.about = about.sorted() }
        if isPrivate != sheet.isPrivateTodo { change.isPrivate = isPrivate }
        if timing != sheet.timing {
            change.timing = timing
            change.lastDone = lastDone
            change.keepDone = keepDone
        }
        return change
    }
}

struct AddedTodo: Decodable, Sendable {
    let saved: Done
    enum CodingKeys: CodingKey { case todo }
    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        saved = try Done(from: decoder)
        guard try fields.decode(RowID.self, forKey: .todo) == saved.id else {
            throw DecodingError.dataCorruptedError(forKey: .todo, in: fields, debugDescription: "The to-do and the saved row differ")
        }
    }
}

/// A single change to a reviewed to-do, including related rows and tick decisions.
struct TodoChange: Encodable, Sendable {
    var title: Field<String> = .keep
    /// Cleared: anyone.
    var who: Field<RowID> = .keep
    var note: Field<String> = .keep
    var showsBefore: Field<Length> = .keep

    var revision: String?
    var timing: Timing?
    var about: [RowID]?
    var isPrivate: Bool?
    var doneBy: Field<RowID> = .keep
    var keepDone = false
    var lastDone: Day?

    enum CodingKeys: String, CodingKey {
        case title, who, note, showsBefore, revision, timing, about, doneBy, keepDone, lastDone
        case isPrivate = "private"
    }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(title, forKey: .title)
        try c.encode(who, forKey: .who)
        try c.encode(note, forKey: .note)
        try c.encode(showsBefore, forKey: .showsBefore)
        try c.encode(TodoSheet.reviewed(revision), forKey: .revision)
        try c.encodeIfPresent(timing, forKey: .timing)
        try c.encodeIfPresent(about, forKey: .about)
        try c.encodeIfPresent(isPrivate, forKey: .isPrivate)
        try c.encode(doneBy, forKey: .doneBy)
        if keepDone { try c.encode(true, forKey: .keepDone) }
        try c.encodeIfPresent(lastDone, forKey: .lastDone)
    }
}

/// Why a to-do stopped showing: what it's timed from has ended.
enum TodoStopped: String, Codable, Sendable {
    case eventCancelled = "event_cancelled"
    case eventGone = "event_gone"
    case occurrenceSkipped = "occurrence_skipped"
    case todoEnded = "todo_ended"
}

/// Where one to-do stands on a day.
struct DueTodo: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let title: String
    /// The person doing it; nil is anyone.
    let who: RowID?
    /// Its next due day, if it has one.
    let due: Day?
    /// A repeating to-do's target, not a date: shown as "the week of" `weekOf`.
    let target: Bool
    let weekOf: Day?
    /// The day it starts showing.
    let showsFrom: Day?
    /// Showing on Today.
    let showing: Bool
    let overdue: Bool
    /// Done, or done for this round.
    let done: Bool
    let repeats: Bool
    /// For a repeating one, the last time it was done.
    let lastDone: Day?
    /// For a repeating one, the gap between times: 8 weeks.
    var repeatsEvery: Length? = nil
    /// Not "not needed".
    let open: Bool
    let stopped: TodoStopped?
    /// What it's about.
    let about: [RowID]
    /// Everything it's about is gone (the sold car): not showing, not notified, still listed.
    var aboutGone: Bool? = nil
    /// Never shown on a family screen.
    var isPrivate: Bool? = nil

    var isPrivateTodo: Bool { isPrivate ?? false }

    enum CodingKeys: String, CodingKey {
        case id, title, who, due, target, weekOf, showsFrom, showing, overdue, done, repeats, lastDone, repeatsEvery, open, stopped, about, aboutGone
        case isPrivate = "private"
    }
}

/// A tick or a skip.
struct Tick: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let on: Day?
    let by: RowID?
    let skipped: Bool
}

/// One to-do whole, for its sheet.
struct TodoSheet: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let title: String?
    let note: String?
    let who: RowID?
    /// open, or not_needed.
    let status: String?
    let showsBefore: Length?
    let gone: Bool
    let timing: Timing
    /// For a repeating one, the event booked for this round.
    let appointment: RowID?
    let about: [RowID]
    /// The person who added it: "Jo added it".
    let addedBy: RowID?
    /// Where it stands today; nil once it's gone.
    let due: DueTodo?
    /// Ticks and skips, latest first.
    let ticks: [Tick]
    /// Never shown on a family screen.
    var isPrivate: Bool? = nil

    var isPrivateTodo: Bool { isPrivate ?? false }
    /// Old replies and display-only sheets can be read, but must be
    /// reopened on the current core before sending an edit or removal.
    var editRevision: String? = nil

    /// Nil takes back the completion seen on this sheet. Only Rust chooses the standing ticks.
    func correctCompletion(to person: RowID?) -> CoreRequest<Done> {
        let edit = TodoChange(revision: editRevision, doneBy: person.map(Field.set) ?? .clear)
        return .changeTodo(todo: id, change: edit)
    }

    static func reviewed(_ revision: String?) throws -> String {
        guard let revision, !revision.isEmpty else {
            throw CoreRefusal(code: .recordChanged, message: "Missing to-do revision", mailboxSaid: nil, looksLike: nil)
        }
        return revision
    }

    enum CodingKeys: String, CodingKey {
        case id, title, note, who, status, showsBefore, gone, timing, appointment, about, addedBy, due, ticks, editRevision
        case isPrivate = "private"
    }
}

/// Each editor retains one request while its reply is uncertain.
struct TodoDelivery {
    enum Request: Sendable {
        case add(CoreRequest<AddedTodo>)
        case edit(CoreRequest<Done>)

        func save(_ core: Core) async throws -> Done {
            switch self {
            case .add(let request): try await core.perform(request).saved
            case .edit(let request): try await core.perform(request)
            }
        }
    }

    private var pending: (NewTodo, TodoSheet?, Bool, Request)?

    mutating func request(_ draft: NewTodo, replacing: TodoSheet? = nil, keepDone: Bool = false) -> Request {
        if let (submitted, sheet, keep, request) = pending, draft == submitted, sheet == replacing, keep == keepDone {
            return request
        }
        let request: Request
        if let replacing {
            request = .edit(.changeTodo(todo: replacing.id, change: draft.changes(from: replacing, keepDone: keepDone)))
        } else {
            request = .add(.addTodo(draft: draft))
        }
        pending = (draft, replacing, keepDone, request)
        return request
    }
}
