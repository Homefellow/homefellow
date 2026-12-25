import SwiftUI

// What the family screen shows, read in one go: the family (each in their own colour), seven days of events from
// today, the to-dos that need someone, the children's chores and stars, and the lists. A screen never holds
// anything it doesn't show: busy-only calendars come as "Jo is busy" with no title, and private to-dos never come.

/// Someone on the screen: their face is the key to their colour.
struct ScreenPerson: Identifiable, Hashable, Sendable {
    enum Kind: Sendable { case grownUp, other, child, animal }

    let id: RowID
    let name: String
    let picture: String?
    let kind: Kind
    let colour: ScreenColour
}

/// One event, on its day, as the screen words it.
struct ScreenEvent: Identifiable, Hashable, Sendable {
    let id: String
    /// The underlying household event id (for editing or removing a Homefellow-owned event on the screen).
    let eventId: RowID
    let day: Day
    /// Nil for all day.
    let start: DayMinute?
    let end: DayMinute?
    /// Nil for a busy-only calendar: it shows as "Jo is busy".
    let title: String?
    let place: String?
    /// Who it's for, in the family's order.
    let whom: [RowID]
    /// A busy-only calendar's person ("" when the calendar is nobody's in particular).
    let busy: RowID?
    /// Kept in Homefellow only (or a birthday): the gold rule, as on the phone.
    let isHomefellows: Bool

    /// Only events with visible details carry their source calendar's colour.
    var calendarColour: String? = nil

    var allDay: Bool { start == nil }

    /// Whether it's for someone, for the face filter: for them, or their busy time.
    func involves(_ person: RowID) -> Bool { busy == person || whom.contains(person) }
}

/// An event being added or edited directly on the Family Screen.
struct ScreenEventDraft: Equatable, Hashable, Sendable {
    var title: String
    var day: Day
    var allDay: Bool
    var start: DayMinute
    var end: DayMinute
    var place: String
    var whom: [RowID]
}

/// A to-do that needs someone, as it shows on the screen.
struct ScreenTodo: Identifiable, Hashable, Sendable {
    let id: RowID
    let title: String
    let line: String?
    let who: RowID?
    /// Ticked on this screen today: who did it.
    var doneBy: RowID?
}

/// One of a child's chores today.
struct ScreenChore: Identifiable, Hashable, Sendable {
    let chore: RowID
    let child: RowID
    let title: String
    /// Its picture, an SF Symbol, so a child who can't read yet knows it.
    let symbol: String
    let stars: Int
    /// When it was ticked today, if it was.
    var doneAt: Date?
    /// The tick, for taking its star back, and its log entry, for undoing it a moment after.
    var tick: RowID?
    var entry: EntryID?
    var editRevision: String? = nil

    var target: ChartTarget { ChartTarget(id: chore, revision: editRevision) }
    var id: String { chore + "|" + child }
    var done: Bool { doneAt != nil }
}

/// A goal stars count towards: a child's own (`child` set) or the family's.
struct ScreenGoal: Identifiable, Hashable, Sendable {
    let id: RowID
    let title: String
    let stars: Int
    let child: RowID?
    /// The stars towards it now: earned since it was last given.
    var have: Int
    /// Its picture, an SF Symbol, matching the phone's Chores view.
    var symbol: String = ChoresWords.rewardSymbol(nil)
    var editRevision: String? = nil
    var target: ChartTarget { ChartTarget(id: id, revision: editRevision) }

    var reached: Bool { have >= stars }
}

/// A list's thing, and who put it there (nil: added on this screen).
struct ScreenItem: Identifiable, Hashable, Sendable {
    let id: RowID
    let text: String
    let by: RowID?
}

/// A shared list: things to get or pack. Ticked things fold away; its regulars are one-tap chips.
struct ScreenList: Identifiable, Hashable, Sendable {
    let id: RowID
    let name: String
    let symbol: String
    var items: [ScreenItem]
    var ticked: [ScreenItem]
    /// Things often on it and not on it now, most often first: the chips.
    var often: [String]
    var groceries = true
}

/// Everything the screen shows.
struct ScreenSnapshot: Sendable {
    var householdName: String
    /// The family in their order: grown-ups, then children (oldest first), then animals.
    var people: [ScreenPerson]
    /// Today and the six days after it.
    var days: [(day: Day, events: [ScreenEvent])]
    var todos: [ScreenTodo]
    var chores: [ScreenChore]
    var goals: [ScreenGoal]
    var lists: [ScreenList]
    /// A child's stars in all (what their count shows).
    var stars: [RowID: Int]
    /// What this screen shows, from its settings (set on a phone).
    var showsChores = true
    var showsLists = true
    var showsTodos = true
    /// Whether the grown-ups have set a code for this screen.
    var codeSet = true
    /// Whether this is a shared household device (needs grown-up PIN) vs a personal device in family-screen layout.
    var isSharedDevice = true
    /// Who may add or change events on this screen: `off`, `code` (default), or `anyone`.
    var eventsEdit = "code"
    /// Whether the household's week starts on Monday (`household.week_starts == "monday"`).
    var weekStartsMonday = false
    /// Coarse household weather location, when turned on in Settings.
    var weatherConfig: WeatherConfig? = nil
    /// The grown-ups' names, for "Or do it on Sam's or Jo's phone."
    var grownUps: [String] { people.filter { $0.kind == .grownUp }.map(\.name) }
    var children: [ScreenPerson] { people.filter { $0.kind == .child } }

    func person(_ id: RowID?) -> ScreenPerson? { id.flatMap { i in people.first { $0.id == i } } }
    func goal(for child: RowID) -> ScreenGoal? { goals.first { $0.child == child } }
    var familyGoal: ScreenGoal? { goals.first { $0.child == nil } }
    func chores(of child: RowID) -> [ScreenChore] { chores.filter { $0.child == child } }

    static let empty = ScreenSnapshot(householdName: "", people: [], days: [], todos: [], chores: [], goals: [], lists: [], stars: [:])
}

/// A person's own colour, by the word the core keeps (`EntitySummary.colour`): theirs everywhere on the screen,
/// the ring round their face and the rule beside their events. Each with its light and dark value.
enum ScreenColour: String, CaseIterable, Sendable {
    case teal, violet, orange, blue, rose, brown, green, plum, red, slate

    /// The palette's own colour for this word (`Palette.person`): the one table, shared with the phone.
    var colour: Color { Palette.person(rawValue) }

    /// The colour for a word, or the n-th in turn when the core gave none.
    static func named(_ word: String?, else n: Int) -> ScreenColour { word.flatMap(ScreenColour.init(rawValue:)) ?? allCases[n % allCases.count] }
}

enum ScreenReading {
    /// Keep people whose kind is unknown in the family. Name only explicit grown-ups in prompts.
    static func family(_ lists: HomeLists) -> [ScreenPerson] {
        let living = lists.people.filter { $0.left == nil && $0.livesHere != false }
        let grown = living.filter { $0.kind == "adult" }
        let kids = living.filter { $0.kind == "child" }
        let others = living.filter { $0.kind != "adult" && $0.kind != "child" }
        var out: [ScreenPerson] = []
        for p in grown + others {
            out.append(ScreenPerson(id: p.id, name: p.name, picture: p.picture,
                                    kind: p.kind == "adult" ? .grownUp : .other, colour: .named(p.colour, else: out.count)))
        }
        for p in kids { out.append(ScreenPerson(id: p.id, name: p.name, picture: p.picture, kind: .child, colour: .named(p.colour, else: out.count))) }
        for a in lists.animals where a.left == nil {
            out.append(ScreenPerson(id: a.id, name: a.name, picture: a.picture, kind: .animal, colour: .named(a.colour, else: out.count)))
        }
        return out
    }

    /// The agenda's items as the screen's events, on their days, in time order (all day first), the people each is
    /// for in the family's order. Cancelled and gone ones are left out.
    static func events(_ items: [AgendaItem], days: [Day], family: [ScreenPerson]) -> [(day: Day, events: [ScreenEvent])] {
        let order = Dictionary(uniqueKeysWithValues: family.enumerated().map { ($1.id, $0) })
        var byDay: [Day: [ScreenEvent]] = [:]
        for item in items where !item.gone && item.status != "cancelled" {
            guard let start = item.startTime else { continue }
            let whom = item.forWhom.map(\.entity).filter { order[$0] != nil }.sorted { order[$0]! < order[$1]! }
            let busy = item.isBusyOnly ? (item.calendar?.busyOwner?.entity ?? item.calendar?.whose?.entity ?? "") : nil
            var s: DayMinute?, e: DayMinute?
            if !item.allDay, case .at(let w) = start {
                s = DayMinute(w.hour, w.minute)
                if case .at(let we)? = item.endTime { e = we.day == w.day ? DayMinute(we.hour, we.minute) : DayMinute(23, 59) }
            }
            // An all-day event over several days shows on each of them within the week.
            let first = start.day
            let last: Day = item.allDay ? (item.endTime?.day.adding(days: -1) ?? first) : first
            for d in days where d >= first && d <= last {
                byDay[d, default: []].append(ScreenEvent(id: item.id + "|" + d.description, eventId: item.event, day: d, start: s, end: e,
                                                         title: item.isBusyOnly ? nil : item.title, place: item.isBusyOnly ? nil : item.place,
                                                         whom: whom, busy: busy, isHomefellows: item.isHomefellows,
                                                         calendarColour: item.isBusyOnly ? nil : item.calendar?.colour))
            }
        }
        return days.map { d in
            (d, (byDay[d] ?? []).sorted { a, b in
                switch (a.start, b.start) {
                case (nil, nil): (a.title ?? "") < (b.title ?? "")
                case (nil, _): true
                case (_, nil): false
                case let (x?, y?): x < y
                }
            })
        }
    }

    /// The core's chart for today as the screen's chores, goals and counts: each child's chores, eldest first.
    static func chores(_ day: ChoresDay, into s: inout ScreenSnapshot) {
        s.chores = day.children.flatMap { c in
            c.chores.map { t in
                ScreenChore(chore: t.chore, child: c.child, title: t.title, symbol: ChoresWords.symbol(t.icon), stars: t.done?.stars ?? t.stars,
                            doneAt: t.done?.at.date, tick: t.done?.id, entry: t.done?.entry, editRevision: t.editRevision)
            }
        }
        s.stars = Dictionary(day.children.map { ($0.child, $0.stars) }, uniquingKeysWith: { a, _ in a })
        s.goals = day.children.compactMap(\.goal).map(goal) + (day.family.map { [goal($0)] } ?? [])
        // The children in the chart's order (eldest first), as the screen shows them.
        let order = day.children.map(\.child)
        let kids = s.people.filter { $0.kind == .child }.sorted { (order.firstIndex(of: $0.id) ?? .max) < (order.firstIndex(of: $1.id) ?? .max) }
        s.people = s.people.filter { $0.kind == .grownUp || $0.kind == .other } + kids + s.people.filter { $0.kind == .animal }
    }

    static func goal(_ g: Goal) -> ScreenGoal {
        ScreenGoal(id: g.reward, title: g.title, stars: g.stars, child: g.child, have: g.have,
                   symbol: ChoresWords.rewardSymbol(g.icon), editRevision: g.editRevision)
    }

    /// A list as the screen shows it: who added each thing (nil: a family screen).
    static func list(_ l: FamilyList) -> ScreenList {
        func item(_ i: ListItem) -> ScreenItem { ScreenItem(id: i.id, text: i.text, by: i.added?.person) }
        return ScreenList(id: l.id, name: l.name, symbol: ChoreSymbols.listSymbol(l.icon, groceries: l.groceries),
                          items: l.toGet.map(item), ticked: l.ticked.map(item), often: l.suggestions, groceries: l.groceries)
    }

    /// The to-dos the screen shows: those showing today, for anyone, never a private one, worded as on the phone.
    /// One whose day has passed says "Was due Sunday", as on Today, a repeating one too; else a repeating one says
    /// its rhythm ("Every 8 weeks").
    static func todos(_ due: [DueTodo], today: Day) -> [ScreenTodo] {
        due.filter { $0.open && $0.showing && !$0.done }.map { t in
            ScreenTodo(id: t.id, title: t.title, line: line(t, today: today), who: t.who)
        }
    }

    static func line(_ t: DueTodo, today: Day) -> String? {
        let late = t.due.map { t.overdue || $0 < today } ?? false
        guard t.repeats, !late else { return Wording.todoLine(t, today: today) }
        return TodoRepeatWords.every(t) ?? Wording.todoLine(t, today: today)
    }
}

/// "Every 8 weeks" for a repeating to-do's line on the screen.
enum TodoRepeatWords {
    static func every(_ t: DueTodo) -> String? {
        guard let l = t.repeatsEvery else { return nil }
        let unit: String = switch l.unit {
        case .days: l.count == 1 ? "day" : "days"
        case .weeks: l.count == 1 ? "week" : "weeks"
        case .months: l.count == 1 ? "month" : "months"
        case .years: l.count == 1 ? "year" : "years"
        }
        return l.count == 1 ? "Every \(unit)" : "Every \(l.count) \(unit)"
    }
}
