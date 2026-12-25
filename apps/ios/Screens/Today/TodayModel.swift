import Observation
import SwiftUI

// What Today, a day, an event, the to-do sheets and All to-dos read, read once after each change (`store.revision`)
// and shared, so a sheet opened from the frame sees the same agenda and to-dos as Today behind it. Everything here
// comes from the core; the model only keeps it and answers lookups (an event's title for "2 days before Alex's
// party", the to-dos timed before an event).

/// Something just added, so Today scrolls to it and flashes it.
struct JustAdded: Equatable {
    let id: RowID
    let day: Day?
    let token = UUID()
}

@MainActor
@Observable
final class TodayModel {
    /// One per app: the app holds one household.
    private(set) static var shared = TodayModel()

    /// A tab or inspector may still hold the previous projection during dismissal.
    static func accessChanged() {
        shared.loading?.cancel()
        shared = TodayModel()
    }

    /// The agenda from a month back to a year ahead: what Today scrolls through and what sheets look events up in.
    private(set) var items: [AgendaItem] = []
    /// The days `items` covers.
    private(set) var window: ClosedRange<Day>?
    /// sunday or monday, as the agenda carries it.
    private(set) var weekStarts: String?
    /// Every to-do and where it stands today, done ones too.
    private(set) var todos: [DueTodo] = []
    /// Each open to-do whole (its timing, ticks, appointment), by id.
    private(set) var sheets: [RowID: TodoSheet] = [:]
    /// The household's calendars as this phone sees them.
    private(set) var calendars: [CalendarInfo] = []
    /// Every phone and iPad, for "Sam's iPhone keeps it up to date".
    private(set) var devices: [DeviceInfo] = []
    /// True once the first read has come back: until then nothing is said about empty days.
    private(set) var loaded = false
    /// The agenda for ranges outside the window (Week and Month swiped far), by their first and last day.
    private(set) var ranges: [String: [AgendaItem]] = [:]
    /// Everything touching each day, from the window and the ranges read: worked out once per read.
    private(set) var byDay: [Day: [AgendaItem]] = [:]
    /// Calendar has its own agenda. Keep all dated to-dos here even when Today also shows them.
    private(set) var agendaDays: [(day: Day, items: [AgendaItem], todos: [DueTodo])] = []

    /// The agenda's days with "Later" and each later month's heading between them.
    private(set) var agendaLayout: [AgendaBreaks.Entry] = []
    /// The agenda's days by day, and the agenda as the flat run of rows Today's list shows.
    private(set) var agendaByDay: [Day: (items: [AgendaItem], todos: [DueTodo])] = [:]
    private(set) var agendaRows: [AgendaRows.Row] = []
    /// The words of the agenda's rows, worked out with them: each day's heading, each event row's words, and each
    /// to-do's second line.
    private(set) var headings: [Day: String] = [:]
    private(set) var eventWords: [AgendaRows.RowKey: EventWords] = [:]
    private(set) var todoLines: [RowID: String?] = [:]
    /// The day the last read was for: a new day reads again ("Today" moves on).
    private var readDay: Day?
    /// The open to-dos with a day, by day.
    private(set) var todosOnDay: [Day: [DueTodo]] = [:]
    /// The core stopped the agenda short (too much in the range), or couldn't work out some events' times.
    private(set) var cutShort = false
    private(set) var notWorkedOut = 0
    /// To-dos ticked on this phone that stay in their lists, struck through, until the day ends or Today is left (the
    /// Undo note implies they're still there). Undo takes one out.
    var struck: Set<RowID> = []
    @ObservationIgnored private var ticking = Set<RowID>()

    /// What was just added: Today scrolls to it.
    private(set) var justAdded: JustAdded?
    /// Set once the lists hold what was just added, so its row is there to flash.
    private(set) var flash: JustAdded?
    /// Rows that arrived from another phone while Today was on screen, each flashing once as it lands.
    private(set) var arrived: [RowID: UUID] = [:]
    /// What the lists held after the last read, to tell what's new.
    private var known: Set<RowID>?

    /// The flash a row plays: what this phone just added, or what just arrived.
    func flashToken(_ id: RowID) -> UUID? { flash?.id == id ? flash?.token : arrived[id] }

    /// Called by the add sheets after saving: Today scrolls to it, and once it's in the lists, it flashes.
    func added(_ id: RowID, day: Day?) {
        let added = JustAdded(id: id, day: day)
        justAdded = added
        Task { @MainActor in
            // Wait for the read the save set off, then a moment for the row to be laid out.
            for _ in 0..<40 where loading != nil || loadedRevision < 0 { try? await Task.sleep(for: .milliseconds(50)) }
            guard justAdded == added else { return }
            // A to-do timed from something lands on a day worked out by the core: scroll there.
            if day == nil, let due = todos.first(where: { $0.id == id })?.due {
                justAdded = JustAdded(id: id, day: due)
            }
            try? await Task.sleep(for: .milliseconds(350))
            if let now = justAdded, now.id == id { flash = now }
        }
    }

    /// Views outside the cached window fetch their dates after a refresh finishes replacing the index.
    private(set) var indexGeneration = 0
    private var loadedRevision = -1
    @ObservationIgnored private var loading: Task<Void, Never>?

    /// Reads what Today shows before it's on screen, so its first frame is whole (setup's ending rises into it):
    /// the frame or setup can await this before it shows Today.
    func prepare(_ store: HomeStore) async { await load(store) }

    /// Reads everything again if the store has moved on since the last read.
    func load(_ store: HomeStore) async {
        guard store.phase == .member, store.status?.onFamilyScreen != true else { return }
        // A tab, a sheet and the board may all need the same revision. Wait for the same
        // result, including its off-main agenda index, instead of rebuilding the year twice.
        if let loading { await loading.value; return }
        guard loadedRevision != store.revision || !loaded || readDay != store.today else { return }
        let work = Task { @MainActor in
            defer { loading = nil }
            while !Task.isCancelled && store.phase == .member && store.status?.onFamilyScreen != true && (loadedRevision != store.revision || !loaded || readDay != store.today) {
                let revision = store.revision
                await read(store)
                loadedRevision = revision
                indexGeneration += 1
            }
        }
        loading = work
        await work.value
    }

    private func read(_ store: HomeStore) async {
        let today = store.today, zone = store.zone
        let first = today.adding(days: -31), last = today.adding(days: 365)
        let from = Moment(first.start(in: zone)), to = Moment(last.adding(days: 1).start(in: zone))
        // Each read on its own: what fails keeps what was last shown.
        // Every agenda Today shows (Agenda, Week, Month, a day, the sheets) comes through here, without Homefellow's
        // own birthday where a connected calendar already has it.
        if let agenda = try? await store.read({ try await $0.agenda(from: from, to: to) }) {
            items = agenda.items
            weekStarts = agenda.weekStarts
            window = first...last
            ranges = [:]
            cutShort = agenda.cutShort
            notWorkedOut = agenda.notWorkedOut.count
        }
        if let read = try? await store.read({ try await $0.due(today: today) }) {
            // A to-do about someone or something no longer here isn't listed.
            let due = read.filter { $0.aboutGone != true }
            todos = due
            var whole: [RowID: TodoSheet] = [:]
            for t in due where t.open && (!t.done || t.repeats) {
                if let s = try? await store.read({ try await $0.todo(t.id, today: today) }) { whole[t.id] = s }
            }
            sheets = whole
        }
        // Placing a year of events takes a moment: done off the main thread, once per read.
        let (all, due) = (items, todos)
        // So is every word the agenda's rows show: a row's body only places them.
        let faces = Dictionary(store.everyone.map { ($0.id, EventWords.Face(id: $0.id, name: $0.name, picture: $0.picture)) }, uniquingKeysWith: { a, _ in a })
        let wholes = sheets
        let placed = await Task.detached(priority: .userInitiated) { () -> Placed in
            let onDay = TodayModel.todosByDay(due)
            let days = TodayModel.agendaDays(all, todos: onDay, today: today)
            let layout = AgendaBreaks.layout(days.map(\.day), today: today)
            let byAgendaDay = Dictionary(days.map { ($0.day, (items: $0.items, todos: $0.todos)) }, uniquingKeysWith: { a, _ in a })
            var headings: [Day: String] = [:]
            var words: [AgendaRows.RowKey: EventWords] = [:]
            let rows = AgendaRows.flat(layout, days: byAgendaDay,
                                       heading: { d in
                                           let h = TodayWords.dayHeading(d, today: today)
                                           headings[d] = h
                                           return h
                                       },
                                       words: { item, d in
                                           let w = EventWords(item, day: d) { faces[$0] }
                                           words[AgendaRows.RowKey(day: d, id: item.id)] = w
                                           return w
                                       })
            let name = { (t: Timing) in TodayModel.name(t, items: all, sheets: wholes, todos: due) }
            let lines = Dictionary(due.map { t in (t.id, TodoWords.line(t, timing: wholes[t.id]?.timing, today: today, name: name)) }, uniquingKeysWith: { a, _ in a })
            return Placed(byDay: AgendaPlacing.index(all), todosOnDay: onDay, agendaDays: days, layout: layout, agendaByDay: byAgendaDay,
                          rows: rows, headings: headings, eventWords: words, todoLines: lines)
        }.value
        byDay = placed.byDay
        todosOnDay = placed.todosOnDay
        agendaDays = placed.agendaDays
        agendaLayout = placed.layout
        agendaByDay = placed.agendaByDay
        agendaRows = placed.rows
        headings = placed.headings
        eventWords = placed.eventWords
        todoLines = placed.todoLines
        readDay = today
        if let c = try? await store.read({ try await $0.calendars() }) { calendars = c }
        if let d = try? await store.read({ try await $0.devices() }) { devices = d }
        // Anything new that this phone didn't add itself has come from another phone: flash it as it lands.
        let now = Set(items.map(\.event)).union(todos.filter { $0.open && !$0.done }.map(\.id))
        if let known {
            let fresh = now.subtracting(known).subtracting([justAdded?.id].compactMap { $0 })
            if !fresh.isEmpty, fresh.count <= 5 {
                Task { @MainActor in
                    try? await Task.sleep(for: .milliseconds(350))
                    for id in fresh { arrived[id] = UUID() }
                }
            }
        }
        known = now
        loaded = true
    }

    /// What one read places off the main thread.
    private struct Placed: Sendable {
        let byDay: [Day: [AgendaItem]]
        let todosOnDay: [Day: [DueTodo]]
        let agendaDays: [(day: Day, items: [AgendaItem], todos: [DueTodo])]
        let layout: [AgendaBreaks.Entry]
        let agendaByDay: [Day: (items: [AgendaItem], todos: [DueTodo])]
        let rows: [AgendaRows.Row]
        let headings: [Day: String]
        let eventWords: [AgendaRows.RowKey: EventWords]
        let todoLines: [RowID: String?]
    }

    // MARK: Ranges

    /// The agenda between two days (inclusive): from the window when it covers them, else read once and kept.
    func items(from first: Day, through last: Day, store: HomeStore) async -> [AgendaItem] {
        if let window, window.contains(first), window.contains(last) { return items }
        let key = "\(first)|\(last)"
        if let kept = ranges[key] { return kept }
        let zone = store.zone
        let from = Moment(first.start(in: zone)), to = Moment(last.adding(days: 1).start(in: zone))
        let got = (try? await store.read { try await $0.agenda(from: from, to: to) })?.items ?? []
        ranges[key] = got
        for (d, list) in AgendaPlacing.index(got) where window?.contains(d) != true { byDay[d] = list }
        return got
    }

    /// What's already here for a range, without reading: the window, or a range read before.
    func itemsIfHere(from first: Day, through last: Day) -> [AgendaItem]? {
        if let window, window.contains(first), window.contains(last) { return items }
        return ranges["\(first)|\(last)"]
    }

    // MARK: Looking things up

    /// What touches a day, already placed.
    func on(_ day: Day) -> [AgendaItem] { byDay[day] ?? [] }

    /// One occurrence of an event, as the agenda has it; with no occurrence named, its next one from today (else its
    /// latest).
    func item(_ event: RowID, occurrence: String?, today: Day = .today(in: .current)) -> AgendaItem? {
        if let exact = items.first(where: { $0.event == event && $0.occurrence == occurrence })
            ?? ranges.values.lazy.flatMap({ $0 }).first(where: { $0.event == event && $0.occurrence == occurrence }) {
            return exact
        }
        let all = items.filter { $0.event == event }
        return all.first { (AgendaPlacing.days($0)?.upperBound ?? today) >= today } ?? all.last
    }

    /// The agenda's days from today, with the to-dos on each.
    nonisolated static func agendaDays(_ items: [AgendaItem], todos: [Day: [DueTodo]], today: Day) -> [(day: Day, items: [AgendaItem], todos: [DueTodo])] {
        var by: [Day: (items: [AgendaItem], todos: [DueTodo])] = [:]
        for (d, list) in AgendaPlacing.byDay(items, from: today) { by[d] = (list, []) }
        for (d, list) in todos where d >= today && !list.isEmpty {
            by[d, default: ([], [])].todos = list.sorted { $0.title < $1.title }
        }
        return by.keys.sorted().map { ($0, by[$0]!.items, by[$0]!.todos) }
    }

    /// The title a to-do timed from something names: the event's, or the other to-do's.
    func name(_ timing: Timing) -> String? { Self.name(timing, items: items, sheets: sheets, todos: todos) }

    nonisolated static func name(_ timing: Timing, items: [AgendaItem], sheets: [RowID: TodoSheet], todos: [DueTodo]) -> String? {
        switch timing {
        case .beforeEvent(let event, let occurrence, _):
            let match = items.first { $0.event == event && (occurrence == nil || $0.occurrence.flatMap(EventStart.init) == occurrence) }
                ?? items.first { $0.event == event }
            return match?.title
        case .beforeTodo(let todo, _):
            return sheets[todo]?.title ?? todos.first { $0.id == todo }?.title
        default:
            return nil
        }
    }

    /// A to-do row's second line, in the design's words.
    func line(_ t: DueTodo, today: Day) -> String? {
        // Worked out with the read when it's for today; else here.
        if today == readDay, let line = todoLines[t.id] { return line }
        return TodoWords.line(t, timing: sheets[t.id]?.timing, today: today, name: name)
    }

    /// The open to-dos timed before an event (or one occurrence of it), for "To-dos for this".
    func todos(before event: RowID, occurrence: String?) -> [DueTodo] {
        todos.filter { t in
            guard t.open, !t.done, case .beforeEvent(let e, let o, _)? = sheets[t.id]?.timing, e == event else { return false }
            return o == nil || occurrence == nil || o == occurrence.flatMap(EventStart.init)
        }
    }

    /// The open to-dos with a day, by day, for the agenda: a to-do on its day. A repeating one only once it's
    /// booked (its target is a week, not a day).
    nonisolated static func todosByDay(_ todos: [DueTodo]) -> [Day: [DueTodo]] {
        var by: [Day: [DueTodo]] = [:]
        for t in todos where t.open && !t.done && t.stopped == nil && !t.target {
            if let due = t.due { by[due, default: []].append(t) }
        }
        return by
    }

    /// The household calendar an item is on, as this phone sees it.
    func calendar(_ id: RowID?) -> CalendarInfo? {
        guard let id else { return nil }
        return calendars.first { $0.id == id }
    }

    /// "Sam's iPhone", the phone that sends a calendar.
    func deviceName(_ device: String?) -> String? {
        guard let device else { return nil }
        return devices.first { $0.device == device }?.name
    }

    /// Where an event added now goes: the calendar's name when this phone has it, else nil (kept in Homefellow),
    /// and the name of the calendar it would have gone on.
    func newEventsGo(_ household: Household?) -> (writesTo: String?, wanted: String?) {
        guard let id = household?.newEventsCalendar, let cal = calendar(id) else { return (nil, nil) }
        return (cal.key != nil ? (cal.name ?? "") : nil, cal.name)
    }

    // MARK: Saving

    /// What to say when a save fails: the design's words, or a plain "try again" for anything unexpected. Nil for
    /// an ordinary wait (a save never waits on the network).
    static func failure(_ error: Error) -> String? {
        if error is CancellationError { return nil }
        if let refusal = error as? CoreRefusal { return refusal.words(for: .saving) }
        return "That didn't work. Try again."
    }

    /// Runs a save; a failure is said at the foot. With `note`, success shows that note with Undo. Returns what
    /// the save gave, or nil when it failed.
    @discardableResult
    func save<T: Sendable>(_ store: HomeStore, _ router: Router, note: String? = nil, entry: @escaping (T) -> EntryID? = { _ in nil },
                           _ call: @escaping @Sendable (Core) async throws -> T) async -> T? {
        do {
            let result = try await store.change(call)
            if let note { router.show(note, undo: { await store.undo(entry(result)) }) }
            return result
        } catch {
            if let words = Self.failure(error) { router.show(words) }
            return nil
        }
    }

    // MARK: To-do actions, with their notes

    /// Done, by this phone's person or by `by`; the note says "Done" (or what's next for a repeating one) with Undo.
    @discardableResult
    func done(_ t: DueTodo, by: RowID? = nil, store: HomeStore, router: Router) async -> Bool {
        guard !store.cannotChange, ticking.insert(t.id).inserted else { return false }
        defer { ticking.remove(t.id) }
        let today = store.today
        struck.insert(t.id)
        do {
            let saved = try await store.read { try await $0.tick(t.id, on: today, doneBy: by) }
            if struck.contains(t.id) {
                #if os(iOS)
                Haptics.success()
                #endif
                router.show(TodoWords.doneNote(after: saved.next, repeats: t.repeats), undo: { [weak self] in
                    self?.struck.remove(t.id)
                    await store.undo(saved.entry)
                })
            }
            await store.noteChanged()
            return true
        } catch {
            struck.remove(t.id)
            router.show(Self.failure(error) ?? "Couldn’t save that. Try again.")
            return false
        }
    }

    /// Skip this time (repeating ones only); the note says what's next, with Undo.
    func skip(_ t: DueTodo, store: HomeStore, router: Router) async {
        do {
            let today = store.today
            let saved = try await store.change { try await $0.skip(t.id, on: today) }
            let every: Length? = { if case .repeats(let l, _)? = sheets[t.id]?.timing { return l } else { return nil } }()
            router.show(TodoWords.skippedNote(after: saved.next, every: every), undo: { await store.undo(saved.entry) })
        } catch {
            if let words = Self.failure(error) { router.show(words) }
        }
    }

    /// Not done after all, from a to-do's id (a struck row's circle on Today).
    func untick(_ id: RowID, store: HomeStore, router: Router) async {
        let today = store.today
        guard let s = try? await store.read({ try await $0.todo(id, today: today) }) else { return }
        await untick(s, store: store, router: router)
    }

    func untick(_ s: TodoSheet, store: HomeStore, router: Router) async {
        guard Untick.offered(s) else { return }
        await correctCompletion(s, person: nil, store: store, router: router)
    }

    func changeWho(_ s: TodoSheet, to who: RowID, store: HomeStore, router: Router) async {
        await correctCompletion(s, person: who, store: store, router: router)
    }

    private func correctCompletion(_ sheet: TodoSheet, person: RowID?, store: HomeStore, router: Router) async {
        guard !store.cannotChange, ticking.insert(sheet.id).inserted else { return }
        defer { ticking.remove(sheet.id) }
        let request = sheet.correctCompletion(to: person)
        do {
            let saved = try await store.change { try await $0.perform(request) }
            if person == nil { struck.remove(sheet.id) }
            let note = person == nil ? Untick.words(sheet) : "Done"
            if let entry = saved.entry { router.show(note, undo: { await store.undo(entry) }) }
            else { router.show(note) }
        } catch {
            if let words = Self.failure(error) { router.show(words) }
        }
    }

    /// Not needed: it goes; "Not needed" with Undo. (A repeating one is confirmed first, by the screen.)
    func notNeeded(_ t: DueTodo, store: HomeStore, router: Router) async {
        do {
            let saved = try await store.change { try await $0.notNeeded(t.id) }
            router.show("Not needed", undo: { await store.undo(saved.entry) })
        } catch {
            if let words = Self.failure(error) { router.show(words) }
        }
    }
}

/// The face and name for someone in a row, from the store's lists.
extension HomeStore {
    func face(_ id: RowID?) -> (picture: String?, name: String, id: String)? {
        entity(id).map { ($0.picture, $0.name, $0.id) }
    }

    /// The grown-ups who live here: who can be doing a to-do.
    var grownUps: [EntitySummary] { lists.people.filter { $0.kind == "adult" } }
}
