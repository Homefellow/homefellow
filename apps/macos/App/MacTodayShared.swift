import AppKit
import SwiftUI

// MARK: What the shared files need

/// TodayModel's notes go through the iPhone's `Router.show`: on a Mac, the note at the foot of the window.
typealias Router = MacRouter

extension MacRouter {
    /// The note at the foot for eight seconds (the iPhone's `Router.show`): Undo runs `undo`; `go` is a link after
    /// the words; `open` makes the words themselves a link to where the change went.
    func show(_ text: String, undo: (@MainActor () async -> Void)? = nil, go: (label: String, run: @MainActor () -> Void)? = nil,
              open: (@MainActor () -> Void)? = nil) {
        let link: MacToastLink? = go.map { g in MacToastLink(label: g.label) { g.run() } } ?? open.map { o in MacToastLink(label: nil) { o() } }
        showToast(text, undoRun: undo, link: link, seconds: 8)
    }
}

// MARK: The Mac's Today, put together from the shared rules

/// What Today's offers are, in order (TodayScreen.swift's `currentOffers`): only the first that's true shows, and
/// each "Not now" hides it for a week.
enum TodayOffers {
    enum Offer: String, Equatable {
        case calendarAccess = "calendar-access"
        case calendars
        case invite

        /// "Homefellow can't see your calendars", "Connect your calendars", "Invite Jo".
        func words(inviting: [String]) -> String {
            switch self {
            case .calendarAccess: "Homefellow can't see your calendars"
            case .calendars: "Connect your calendars"
            case .invite: inviting.count == 1 ? "Invite \(inviting[0])" : "Invite someone"
            }
        }

        var button: String {
            switch self {
            case .calendarAccess: "Open Settings"
            case .calendars: "Connect"
            case .invite: "Invite"
            }
        }
    }

    /// The offers that are true, in order: the calendars (refused, or not yet connected while the agenda's own
    /// invitation isn't saying it), then the invite (never on a child's device). Nothing on a device that can't
    /// change anything.
    static func all(cannotChange: Bool, access: CalendarAccess, showsInvitation: Bool, nothingToConnect: Bool,
                    inviting: [String], child: Bool) -> [Offer] {
        guard !cannotChange else { return [] }
        var list: [Offer] = []
        if access == .denied || access == .addOnly { list.append(.calendarAccess) }
        else if !showsInvitation, !nothingToConnect { list.append(.calendars) }
        if !inviting.isEmpty, !child { list.append(.invite) }
        return list
    }

    /// The first offer not put off, today.
    static func shown(_ offers: [Offer], today: Day, hiddenUntil: (Offer) -> Day?) -> Offer? {
        offers.first { !OfferHiding.hidden(until: hiddenUntil($0), today: today) }
    }

    static func hiddenUntil(_ offer: Offer) -> Day? {
        UserDefaults.standard.string(forKey: "today.offer.\(offer.rawValue)").flatMap(Day.init)
    }

    static func putOff(_ offer: Offer, today: Day) {
        UserDefaults.standard.set(OfferHiding.until(swipedOn: today).description, forKey: "today.offer.\(offer.rawValue)")
    }

    /// The agenda's invitation to connect, in place of an empty week: only when the household has no calendar and
    /// this device could connect one.
    static func showsInvitation(loaded: Bool, householdHasCalendars: Bool, cannotChange: Bool, access: CalendarAccess, nothingToConnect: Bool) -> Bool {
        loaded && !householdHasCalendars && !cannotChange && access != .denied && access != .addOnly && !nothingToConnect
    }

    /// The grown-ups who have no device yet: who Today offers to invite.
    static func inviting(grownUps: [EntitySummary], me: RowID?, devices: [DeviceInfo]) -> [EntitySummary] {
        let withDevices = Set(devices.filter { $0.removedAt == nil }.compactMap(\.person))
        return grownUps.filter { $0.id != me && !withDevices.contains($0.id) }
    }
}

/// What needs you on a child's device: only the child's own; the rest come under "Everyone's" (TodayScreen.swift).
enum NeedsYouSplit {
    static func split(_ rows: [DueTodo], child: Bool, me: RowID?) -> (mine: [DueTodo], everyones: [DueTodo]) {
        guard child else { return (rows, []) }
        return (rows.filter { $0.who == me }, rows.filter { $0.who != me })
    }

    /// All to-dos is linked only when there are to-dos at all.
    static func linksAll(allTodos: [DueTodo], rows: [DueTodo]) -> Bool {
        allTodos.contains(where: \.open) || !rows.isEmpty
    }

    /// "3 more" when some didn't fit, else "All to-dos".
    static func linkWords(more: Int) -> String { more > 0 ? "\(more) more" : "All to-dos" }
}

/// Where a new event goes, in the form's one line (NewEventSheet.swift's `whereItGoes`).
enum NewEventWhere {
    static func line(editing: Bool, writesTo: String?, wanted: String?) -> String {
        guard !editing else { return "Kept in Homefellow" }
        if let writesTo { return "Goes on \(writesTo)." }
        if let wanted { return "Stays in Homefellow. This \(PlatformDevice.word) doesn't have \(wanted)." }
        return "Stays in Homefellow."
    }
}

/// New event's times as the iPhone's form keeps them: an hour and a minute on the chosen day, five-minute steps.
extension EventClock {
    /// Every five minutes of a day, as the time menu lists them, with `keep` (a time off the steps, from an event
    /// being edited) in its place, so it stays until it's changed.
    static func steps(keeping keep: (hour: Int, minute: Int)? = nil) -> [Int] {
        var all = Array(stride(from: 0, to: 24 * 60, by: TimeSteps.minutes))
        if let keep {
            let m = keep.hour * 60 + keep.minute
            if !all.contains(m) { all.append(m); all.sort() }
        }
        return all
    }

    /// "9:05 am".
    static func words(_ minutes: Int) -> String {
        TodayWords.clock(WallTime(day: Day(year: 2001, month: 1, day: 1)!, hour: minutes / 60, minute: minutes % 60)!)
    }
}

/// New to-do's "When?", as its five rows read once set (NewTodoSheet.swift's `reading` and `missing`).
enum TodoForm {
    enum Kind: CaseIterable, Hashable {
        case none, byDay, beforeEvent, beforeTodo, repeats
        var words: String {
            switch self {
            case .none: "No particular day"
            case .byDay: "By a day"
            case .beforeEvent: "Before something on the calendar"
            case .beforeTodo: "Before another to-do"
            case .repeats: "Again and again"
            }
        }
    }

    /// The How long before? choices, then Another… (a stepper from 1 to 365 days).
    static let beforeChoices = [0, 1, 2, 7]
    static func beforeWords(_ n: Int) -> String { n == 0 ? "The same day" : n == 2 ? "2 days before" : TodoWords.before(n) }

    /// What Add waits for first, said under the title.
    static let needsTitle = "Give it a title"

    /// What Add still waits for, said beside it.
    static func missing(title: String, kind: Kind, hasEvent: Bool, hasTodo: Bool, every: Length?, when: TodoWhen?) -> String? {
        if title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return needsTitle }
        switch kind {
        case .beforeEvent where !hasEvent: return "Choose something on the calendar"
        case .beforeTodo where !hasTodo: return "Choose a to-do"
        case .repeats where every == nil: return "Choose how often"
        case .repeats where when == nil: return "Say when it was last done, or Not sure"
        default: return nil
        }
    }

    /// The events coming up in the next three months, a repeating one once (at its next), busy-only ones left out,
    /// at most 40.
    static func comingEvents(_ items: [AgendaItem], today: Day) -> [AgendaItem] {
        let end = today.adding(days: 90)
        var seen = Set<RowID>()
        return Array(items.filter { item in
            guard !item.isBusyOnly, item.title != nil, let d = item.startTime?.day, d >= today, d <= end else { return false }
            return seen.insert(item.event).inserted
        }.prefix(40))
    }

    /// The other open to-dos a to-do can be before: never a done or stopped one, nor itself.
    static func otherTodos(_ todos: [DueTodo], except: RowID?) -> [DueTodo] {
        todos.filter { $0.open && !$0.done && $0.stopped == nil && $0.id != except }
    }

    /// "It was done November 23, by Bea. Its new day makes it due again. Mark it not done?"
    static func stillDoneQuestion(_ sheet: TodoSheet, person: (RowID?) -> String?) -> String {
        let done = DoneLine.line(sheet, person: person) ?? "Done"
        return "It was \(done.prefix(1).lowercased() + done.dropFirst()). Its new day makes it due again. Mark it not done?"
    }
}
