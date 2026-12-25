import Foundation

// The family calendar (crates/core's README, "The calendar"): the agenda for a range, the household's calendars,
// how each shows, adding an event, and what the phone writes to its own calendar.

/// Someone or something an event is for, or a calendar belongs to.
struct Whom: Codable, Hashable, Sendable {
    let entity: RowID
    let name: String?
    /// A person's or an animal's colour: the line beside their events.
    var colour: String? = nil
}

/// The calendar an agenda item is on.
struct AgendaCalendar: Codable, Hashable, Sendable {
    let id: RowID
    let name: String?
    /// As its phone gave it: `#3A7BD5`.
    let colour: String?
    /// Whose it is; nil: shared.
    let whose: Whom?
    /// Times only: shown as "Jo is busy", with no title or place.
    let busyOnly: Bool
    /// Whose busy times: its owner, or for a shared calendar the person of the phone that sends it.
    var busyOwner: Whom? = nil
}

/// One occurrence on the agenda.
struct AgendaItem: Codable, Hashable, Identifiable, Sendable {
    let event: RowID
    /// For one occurrence of a repeating event, its original start: what a to-do timed from it names.
    let occurrence: String?
    let startsAt: Moment
    let endsAt: Moment
    /// On the wall in the household's zone: `YYYY-MM-DDTHH:MM`, or the first day for an all-day event.
    let starts: String
    /// For an all-day event, the day after its last day.
    let ends: String
    let allDay: Bool
    /// Nil for a busy-only calendar.
    let title: String?
    let place: String?
    /// Nil for Homefellow's own.
    let calendar: AgendaCalendar?
    let forWhom: [Whom]
    let note: String?
    /// appointment, birthday…
    let kind: String?
    /// confirmed, cancelled or gone_from_its_calendar.
    let status: String?
    let gone: Bool
    /// The rule that made it, if one did: `person.birthday_event`.
    let madeBy: String?
    let repeats: Bool
    let moved: Bool
    let zoneNotKnown: String?
    /// How it repeats, in parts to word ("Every 2 weeks on Monday and Thursday"); nil for an event that doesn't.
    var repeatRule: RepeatRule? = nil
    /// The calendar event's own notes ("Bring insurance card."), apart from the family's `note`; nil for none or
    /// a busy-only calendar.
    var calendarNotes: String? = nil
    /// The notes were longer than 4,000 characters and were cut there.
    var calendarNotesCut: Bool? = nil
    /// Nobody was said on the event itself, and `forWhom` is its calendar's person standing in: the person the
    /// calendar belongs to, or on a busy-only calendar that's nobody's own, the person whose device sends it. The
    /// core works this out (crates/core's `agenda::whom_for`), so every screen files and colours an event alike.
    var forWhomFromCalendar: Bool? = nil

    var id: String { event + "|" + (occurrence ?? "") }
    /// Its start on the household's wall.
    var startTime: EventStart? { EventStart(starts) }
    var endTime: EventStart? { EventStart(ends) }
    /// Kept in Homefellow only, or a birthday from someone's page: a gold rule and a pale ground.
    var isHomefellows: Bool { calendar == nil }
    var isBusyOnly: Bool { calendar?.busyOnly == true }
}

/// Why an agenda stopped short.
enum CutShort: String, Codable, Sendable {
    case tooManyItems = "too_many_items"
    case tooMuchWork = "too_much_work"
}

/// The agenda for a range.
struct Agenda: Codable, Hashable, Sendable {
    /// The household's zone, which the wall times are in.
    let zone: String
    let zoneKnown: Bool
    /// Ordered for display: by day, all-day first, then by start.
    let items: [AgendaItem]
    /// Something in the range may be missing.
    let cutShort: Bool
    let cutShortBecause: [CutShort]
    let notWorkedOut: [RowID]
    /// sunday or monday.
    let weekStarts: String

    static let empty = Agenda(zone: TimeZone.current.identifier, zoneKnown: true, items: [], cutShort: false, cutShortBecause: [], notWorkedOut: [], weekStarts: "monday")
}

/// One occurrence of an event, as a page and the to-dos see it.
struct Occurrence: Codable, Hashable, Sendable {
    let event: RowID
    let title: String?
    let day: Day
    let starts: EventStart
    let ends: EventStart?
    let allDay: Bool
    let timeZone: String?
    let place: String?
    let originalStart: EventStart?
    /// Its calendar's colour; nil for Homefellow's own.
    var colour: String? = nil
    /// The rule that made it: `person.birthday_event`.
    var madeBy: String? = nil
}

/// How a calendar shows: everything, only when someone's busy, or not at all.
enum ShownAs: String, Codable, CaseIterable, Sendable {
    case everything
    case busyOnly = "busy_only"
    case off
}

/// A household calendar as this phone sees it.
struct CalendarInfo: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let name: String?
    let colour: String?
    let whose: RowID?
    /// iCloud, Gmail.
    let account: String?
    /// The device that sends it.
    let sentBy: String?
    /// Whether this phone sends it.
    let sentHere: Bool
    /// The phone that sent it was removed: offer "Keep it up to date from this iPhone".
    let senderRemoved: Bool
    let shownAs: ShownAs?
    let readFrom: String?
    let readTo: String?
    /// When it was last read: "Read at 7:02 am".
    let readAt: String?
    /// This phone's own calendar for it (EventKit's identifier), if it has one.
    let key: String?
}

/// One of this phone's calendars, as listed to find which household calendar each is.
struct LocalCalendar: Codable, Hashable, Sendable {
    let key: String
    let name: String
    var account: String?
}

/// A household calendar and the one of this phone's that's likely the same: ask "is this the same calendar?"
struct CalendarMatch: Codable, Hashable, Sendable {
    let calendar: RowID
    let key: String
    /// Omitted unless the core can resume this person's previous sender.
    var restoreFrom: String?
}

/// A new event, as the New event form gives it.
struct NewEvent: Encodable, Equatable, Sendable {
    var title: String
    var starts: EventStart
    var ends: EventStart
    var allDay: Bool
    /// The household's when nil.
    var timeZone: String?
    /// `FREQ=WEEKLY`, `FREQ=WEEKLY;INTERVAL=2`…
    var repeats: String?
    var place: String?
}

/// A task's reviewed round. Only a form with the revision can book one.
struct AppointmentBooking: Encodable, Equatable, Sendable {
    let todo: RowID
    let revision: String
}

/// Freeze the title, participants and due date along with the round before opening the picker.
struct AppointmentDraft: Identifiable, Sendable {
    let booking: AppointmentBooking
    let due: DueTodo
    let title: String
    let whom: [RowID]
    var id: RowID { booking.todo }

    init?(_ sheet: TodoSheet?) {
        guard let sheet, !sheet.gone, let due = sheet.due, due.open, due.repeats,
              let revision = try? TodoSheet.reviewed(sheet.editRevision) else { return nil }
        booking = AppointmentBooking(todo: sheet.id, revision: revision)
        self.due = due
        title = sheet.title ?? due.title
        whom = sheet.about
    }

    func day(today: Day) -> Day { max(today, due.weekOf ?? due.due ?? today) }
}

/// The V1 envelope has one flat time and a separate "for" list. A booking is part of this entry.
struct EventCreation: Encodable, Equatable, Sendable {
    let new: NewEvent
    var forWhom: [RowID]? = nil
    var kind: String? = nil
    var note: String? = nil
    var booking: AppointmentBooking? = nil
    var code: String? = nil

    private enum Keys: String, CodingKey { case forWhom = "for", kind, note, booking, code }
    func encode(to encoder: Encoder) throws {
        try new.encode(to: encoder)
        var fields = encoder.container(keyedBy: Keys.self)
        try fields.encodeIfPresent(forWhom, forKey: .forWhom)
        try fields.encodeIfPresent(kind, forKey: .kind)
        try fields.encodeIfPresent(note, forKey: .note)
        try fields.encodeIfPresent(booking, forKey: .booking)
        try fields.encodeIfPresent(code, forKey: .code)
    }
}

/// Retain a personal editor's delivery ID across a lost reply. Never cache a screen code.
struct EventDelivery {
    private var pending: (EventCreation, CoreRequest<EventAdded>)?
    mutating func request(_ draft: EventCreation) -> CoreRequest<EventAdded> {
        if let (form, request) = pending, draft == form { return request }
        let request = CoreRequest.addEvent(draft: draft)
        pending = draft.code == nil ? (draft, request) : nil
        return request
    }
}

/// An event's whole time, as a change gives it: both ends in one form (days if all day), the zone (the household's
/// when nil), and its repeat.
struct EventTime: Encodable, Hashable, Sendable {
    var starts: EventStart
    var ends: EventStart
    var allDay: Bool
    var timeZone: String?
    var repeats: String?
}

/// A change to an event of Homefellow's own: only the fields set are changed.
struct OwnEventChange: Encodable, Sendable {
    /// Its title; can't be emptied.
    var title: Field<String> = .keep
    /// Its whole time.
    var time: EventTime?
    var place: Field<String> = .keep
    /// Its repeat alone (`FREQ=WEEKLY`); cleared: it no longer repeats.
    var repeats: Field<String> = .keep

    var note: Field<String> = .keep

    enum CodingKeys: String, CodingKey { case title, time, place, repeats, note }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(title, forKey: .title)
        try c.encodeIfPresent(time, forKey: .time)
        try c.encode(place, forKey: .place)
        try c.encode(repeats, forKey: .repeats)
        try c.encode(note, forKey: .note)
    }
}

/// All changed fields share the revision and Undo receipt of the event the user saw.
struct OwnEventEdit: Sendable {
    let view: EventView
    let change: OwnEventChange
    let whom: [RowID]?
}

/// What the phone must write to its own calendar for an event added in Homefellow.
struct EventToWrite: Codable, Hashable, Sendable {
    let event: RowID
    let calendar: RowID
    /// This phone's own key for that calendar.
    let calendarKey: String
    /// What goes in its URL field: `homefellow://event/<id>`.
    let link: String
    let title: String?
    let starts: String?
    let ends: String?
    let allDay: Bool?
    let timeZone: String?
    let repeats: String?
    let place: String?
}

/// What adding an event did: the event, its entry, and what to write (nil: kept in Homefellow only).
struct EventAdded: Codable, Hashable, Sendable {
    let event: RowID
    let entry: EntryID
    let write: EventToWrite?
    let repeated: Bool?

    private enum CodingKeys: CodingKey { case event, entry, write, repeated }
    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        event = try fields.decode(RowID.self, forKey: .event)
        entry = try fields.decode(EntryID.self, forKey: .entry)
        write = try fields.decode(EventToWrite?.self, forKey: .write)
        repeated = try fields.decodeIfPresent(Bool.self, forKey: .repeated)
        guard !entry.isEmpty, !event.isEmpty, write == nil || write?.event == event else {
            throw DecodingError.dataCorruptedError(forKey: .event, in: fields, debugDescription: "Invalid event receipt")
        }
    }
}

/// What taking a reading did.
struct ReadingTaken: Codable, Hashable, Sendable {
    let calendar: RowID?
    let newCalendar: Bool
    let taken: Bool
    let judged: Bool
    let entries: [EntryID]
    let gone: [RowID]
}

/// How an event repeats, in parts a screen words itself. Days the pattern leaves to the first occurrence are
/// filled in from it: weekly from a Tuesday is every Tuesday; monthly from the 9th, the 9th.
struct RepeatRule: Codable, Hashable, Sendable {
    /// daily, weekly, monthly or yearly; nil when the pattern isn't one the core reads (then `complicated`).
    let frequency: String?
    /// Every how many days, weeks, months or years.
    let interval: Int
    /// monday … sunday, Monday first.
    let weekdays: [String]
    /// With `weekdays`, which of them in the month (or year): 1 the first, -1 the last. "The last weekday" is
    /// Monday to Friday with -1.
    let position: Int?
    /// 1 to 31, or from the end: -1 the last day.
    let daysOfMonth: [Int]
    /// 1 for January to 12.
    let months: [Int]
    /// The last day it can fall on.
    let until: Day?
    /// How many times in all, the first included.
    let count: Int?
    /// More than these parts say: word it as "Repeats".
    let complicated: Bool
}

/// One event, or one occurrence of a repeating one, as its sheet shows it.
struct EventView: Codable, Hashable, Identifiable, Sendable {
    var id: String { item.id }
    let editRevision: String
    /// As the agenda shows it, cancelled and removed ones too (`status`, `gone`).
    let item: AgendaItem
    /// The occurrence named is skipped: `item` has the time it would have had.
    let skipped: Bool
    /// Homefellow's own, not from a calendar.
    let own: Bool
    /// Title, time and place can be changed from this phone: `changeOwnEvent` for Homefellow's own; the phone's
    /// own editor for a calendar's (with `sourceId`). Who it's for, kind and note: any event.
    let canChange: Bool
    /// Who added it in Homefellow; nil for one from a calendar or a birthday.
    let addedBy: Whom?
    let addedAt: Moment?
    /// This phone's own key for the event's calendar, if it has it.
    let calendarKey: String?
    /// The phone calendar's own identifier for the event (EventKit), on the phone that has it; nil elsewhere.
    let sourceId: String?
    /// The whole rule when changing the time of a household event without a Repeats picker.
    var ownRepeat: String? = nil
}

/// A to-do tied to an event: where it stands (the due list's fields) and how it's tied.
struct EventTodo: Decodable, Hashable, Sendable {
    let todo: DueTodo
    /// before (timed from it) or appointment.
    let tie: String
    /// For one timed from it, how many days before.
    let daysBefore: Int?
    /// For one timed from one occurrence, its original start; nil when it comes round each time.
    let occurrence: String?

    private enum Keys: String, CodingKey { case tie, daysBefore, occurrence }
    init(from decoder: Decoder) throws {
        // The due list's fields come alongside these, in the same object.
        todo = try DueTodo(from: decoder)
        let c = try decoder.container(keyedBy: Keys.self)
        tie = try c.decode(String.self, forKey: .tie)
        daysBefore = try c.decodeIfPresent(Int.self, forKey: .daysBefore)
        occurrence = try c.decodeIfPresent(String.self, forKey: .occurrence)
    }
}

/// Who set a line as it stands now, and how.
struct SetBy: Codable, Hashable, Sendable {
    /// The person; nil for a calendar or a rule.
    let by: Whom?
    /// person, calendar, rule or other.
    let how: String
    /// What acted when not a person: `calendar:<id>`, `rule:person.birthday_event`.
    let actor: String?
    let at: Moment
    /// That day in the household's zone.
    let on: Day?
    let entry: EntryID
}
