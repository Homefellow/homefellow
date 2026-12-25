import SwiftUI
import UIKit

// The family screen's state while it runs: what it shows, which place is up, the face it's filtered to, what's
// open over it, and whether it's awake, resting or in its night. It looks at the clock only when something can
// change (ScreenRules.nextChange), so a screen left alone does no work between.

/// What's open over the screen.
enum ScreenSheet: Identifiable, Equatable {
    /// A day, by person.
    case day(Day)
    /// Adding an event directly on the screen, pre-filled for `Day`.
    case addEvent(Day)
    /// Editing a Homefellow-owned event directly on the screen.
    case editEvent(ScreenEvent)
    /// "Who did it?" for a to-do.
    case who(RowID)
    /// The grown-up's code, for a job only a grown-up may do.
    case code(CodeJob)
    /// Adding to a list by saying it.
    case listen(RowID)
    /// Adding to a list by typing.
    case type(RowID)
    /// Local photo frame settings for this tablet's resting screen.
    case restingPhotos

    var id: String {
        switch self {
        case .day(let d): "day-\(d)"
        case .addEvent(let d): "add-event-\(d)"
        case .editEvent(let e): "edit-event-\(e.id)"
        case .who(let t): "who-\(t)"
        case .code(let j): "code-\(j)"
        case .listen(let l): "listen-\(l)"
        case .type(let l): "type-\(l)"
        case .restingPhotos: "resting-photos"
        }
    }
}

/// A job that needs the grown-up's code.
enum CodeJob: Equatable, CustomStringConvertible {
    /// Taking back a child's star: unticking a chore after the moment for undoing it has passed.
    case untick(chore: RowID, child: RowID, entry: EntryID?)
    /// Marking a reward given: its stars start again.
    case give(goal: RowID, revision: String?)
    /// Adding an event on a shared screen when `events_edit` is `code`.
    case addEvent(ScreenEventDraft)
    /// Changing a Homefellow-owned event on a shared screen.
    case changeEvent(ScreenEventReview, ScreenEventDraft)
    /// Removing a Homefellow-owned event on a shared screen.
    case removeEvent(ScreenEventReview)
    /// Opening local resting photo frame settings on a shared screen.
    case managePhotos

    var description: String {
        switch self {
        case .untick(let c, let k, _): "untick-\(c)-\(k)"
        case .give(let g, _): "give-\(g)"
        case .addEvent(let d): "add-event-\(d.day)-\(d.title)"
        case .changeEvent(let review, _): "change-event-\(review.view.item.event)"
        case .removeEvent(let review): "remove-event-\(review.view.item.event)"
        case .managePhotos: "manage-photos"
        }
    }
}

/// A line at the foot for five seconds, with Undo when there's something to undo.
struct ScreenToast: Identifiable {
    let id = UUID()
    let text: String
    var undo: (() -> Void)?
}

@MainActor
@Observable
final class ScreenModel {
    private(set) static var shared = ScreenModel()

    static func accessChanged() {
        shared.stop()
        shared = ScreenModel()
    }

    private(set) var snapshot: ScreenSnapshot = .empty
    private(set) var loaded = false
    var place: ScreenPlace = .today
    /// Displayed month `(year, month)` for the Month grid.
    private(set) var monthYear: (year: Int, month: Int) = {
        let d = Day.today(in: .current)
        return (d.year, d.month)
    }()
    /// Full month-grid days and their events for `monthYear`.
    private(set) var monthDays: [(day: Day, events: [ScreenEvent])] = []
    /// Local weather forecast when the household has set a coarse weather place.
    private(set) var weather: WeatherForecast?
    /// Just this person, from a tap on their face; nil for everyone.
    var filter: RowID?
    /// The list shown on Lists.
    var list: RowID?
    /// Lists' ticked things shown.
    var tickedShown = false
    var sheet: ScreenSheet?
    /// The reward moment, over everything, once a goal is reached.
    var reward: ScreenGoal?
    var toast: ScreenToast?

    private(set) var rest: ScreenRest = .awake
    /// When it began resting (or its night), for where the words stand.
    private(set) var restingSince = Date.now
    /// Awake in the night: Today, dark and dim.
    private(set) var dimmed = false
    var times = ScreenTimes()
    private(set) var lastTouch = Date.now

    @ObservationIgnored var source: ScreenSource?
    @ObservationIgnored private var watching: Task<Void, Never>?
    @ObservationIgnored private var midnightTask: Task<Void, Never>?
    @ObservationIgnored private var toastEnds: Task<Void, Never>?
    @ObservationIgnored private var loadedDay: Day?
    /// Chores ticked on this screen, for the moment they can be undone without a grown-up: the tick's entry and when.
    @ObservationIgnored private var ticking = Set<String>()
    @ObservationIgnored private var undoable: [String: (entry: EntryID, at: Date)] = [:]

    var today: Day { Day(ScreenClock.now(), in: zone) }
    var zone: TimeZone = .current
    var calendar: Calendar {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = zone
        return c
    }

    // MARK: Reading

    @ObservationIgnored private var readVersion = 0

    private func resetNavigation() {
        toastEnds?.cancel()
        sheet = nil
        reward = nil
        filter = nil
        toast = nil
        tickedShown = false
        place = .today
    }

    /// Dropping the screen must also drop its timers and any snapshot a later session could draw.
    func stop() {
        readVersion += 1
        watching?.cancel()
        midnightTask?.cancel()
        resetNavigation()
        source?.setScreenActivity(.awake)
        source = nil
        loaded = false
        loadedDay = nil
        snapshot = .empty
        monthDays = []
        list = nil
        undoable.removeAll()
        ticking.removeAll()
        weather = nil
        rest = .awake
        dimmed = false
    }

    func start(source: ScreenSource, zone: TimeZone) {
        self.source = source
        self.zone = zone
        ScreenClock.setUp(zone: zone)
        let d = today
        monthYear = (d.year, d.month)
        touched()
        scheduleMidnight()
        Task { await reload() }
    }

    func reload() async {
        guard let source else { return }
        readVersion += 1
        let version = readVersion
        let oldTimes = times
        let day = today
        do {
            let s = try await source.load(today: day)
            guard version == readVersion else { return }
            snapshot = s
            loadedDay = day
            if list == nil || !s.lists.contains(where: { $0.id == list }) { list = s.lists.first?.id }
            // Redirect away from a place if settings just hid it.
            if !shows(place) { resetNavigation() }
            loaded = true
            if place == .month || !monthDays.isEmpty {
                await loadMonth()
            }
            if let wc = s.weatherConfig {
                Task { [weak self] in
                    let f = await WeatherClient.shared.forecast(for: wc)
                    guard let self else { return }
                    if self.snapshot.weatherConfig == wc { self.weather = f }
                }
            } else {
                weather = nil
            }
            // Reschedule rest/night timers whenever settings synced new times.
            if times != oldTimes { evaluate() }
        } catch {
            NSLog("Homefellow: the screen couldn't read the household: %@", String(describing: error))
        }
    }

    /// Sleeps until the next midnight in the household's zone, then reloads for the new day.
    private func scheduleMidnight() {
        midnightTask?.cancel()
        let now = ScreenClock.now()
        let next = calendar.nextDate(after: now, matching: DateComponents(hour: 0, minute: 0, second: 1), matchingPolicy: .nextTime)
            ?? now.addingTimeInterval(3600)
        midnightTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(max(1, next.timeIntervalSince(ScreenClock.now()))))
            guard !Task.isCancelled, let self else { return }
            await self.reload()
            self.scheduleMidnight()
        }
    }

    // MARK: Awake, resting and night

    /// Any touch: the screen is awake again, and the clock to rest starts over.
    func touched() {
        lastTouch = ScreenClock.now()
        evaluate()
    }

    /// Works out how the screen is now and sleeps until that can next change.
    func evaluate() {
        let now = ScreenClock.now()
        if let loadedDay, loadedDay != today {
            Task { await reload() }
            scheduleMidnight()
        }
        let r = ScreenRules.rest(now: now, lastTouch: lastTouch, times: times, calendar: calendar)
        if r != rest {
            if r != .awake {
                restingSince = now
                if r == .resting { RestingPhotosStore.shared.newSession() }
                resetNavigation()
                // The help sheet is a sheet like the others: it closes when the screen rests.
                ScreenJoin.shared.helpShown = false
            }
            rest = r
            source?.setScreenActivity(r == .awake ? .awake : r == .resting ? .resting : .night)
        }
        dimmed = r == .awake && ScreenRules.dimmed(now: now, times: times, calendar: calendar)
        Brightness.shared.night(r == .night || dimmed)
        watching?.cancel()
        let next = ScreenRules.nextChange(now: now, lastTouch: lastTouch, times: times, calendar: calendar)
        watching = Task { [weak self] in
            try? await Task.sleep(for: .seconds(max(1, next.timeIntervalSince(ScreenClock.now()))))
            guard !Task.isCancelled else { return }
            self?.evaluate()
        }
    }

    /// Rests now (the harness and the tests look at it without waiting five minutes).
    func restNow(night: Bool = false) {
        lastTouch = ScreenClock.now().addingTimeInterval(-times.restsAfter - 1)
        if night { times.nightFrom = DayMinute(0); times.nightTo = DayMinute(23, 59) }
        evaluate()
    }

    func wake() {
        touched()
    }

    /// Opens local resting-screen photo frame setup; asks for the grown-ups' code on a shared screen if one is set.
    func openRestingPhotos() {
        touched()
        ScreenJoin.shared.helpShown = false
        if snapshot.isSharedDevice && snapshot.codeSet {
            sheet = .code(.managePhotos)
        } else {
            sheet = .restingPhotos
        }
    }

    // MARK: Places and the face filter

    /// Whether this screen shows a place: its settings may leave out chores or lists.
    func shows(_ p: ScreenPlace) -> Bool {
        switch p {
        case .today, .week, .month: true
        case .chores: snapshot.showsChores
        case .lists: snapshot.showsLists
        }
    }

    func go(_ p: ScreenPlace) {
        guard shows(p) else { return }
        place = p
        filter = nil
        touched()
        if p == .month {
            let d = today
            if monthDays.isEmpty { monthYear = (d.year, d.month) }
            Task { await loadMonth() }
        }
    }

    /// Loads events for `monthYear`'s full 7-column grid.
    func loadMonth() async {
        guard let source else { return }
        let grid = ScreenMonthGrid.days(year: monthYear.year, month: monthYear.month, weekStartsMonday: snapshot.weekStartsMonday)
        guard !grid.isEmpty else { return }
        let version = readVersion
        let month = monthYear
        if let loaded = try? await source.loadMonth(days: grid, family: snapshot.people),
           version == readVersion, month == monthYear {
            monthDays = loaded
        }
    }

    func shiftMonth(by delta: Int) {
        touched()
        monthYear = ScreenMonthGrid.shift(year: monthYear.year, month: monthYear.month, by: delta)
        Task { await loadMonth() }
    }

    func goTodayMonth() {
        touched()
        let d = today
        monthYear = (d.year, d.month)
        Task { await loadMonth() }
    }

    /// Events for any day (works across both Today/Week's 7-day window and the Month grid).
    func events(on day: Day) -> [ScreenEvent] {
        if let found = snapshot.days.first(where: { $0.day == day }) { return found.events }
        if let found = monthDays.first(where: { $0.day == day }) { return found.events }
        return []
    }

    /// Whether adding or editing events is allowed on this screen (`events_edit != "off"`).
    var canAddEvents: Bool { snapshot.eventsEdit != "off" }

    /// Saves a new event from the screen: directly if a personal device or `events_edit == "anyone"`, else asks for the grown-up's code.
    func saveNewEvent(_ draft: ScreenEventDraft) {
        guard canAddEvents else { return }
        touched()
        let cleanTitle = draft.title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleanTitle.isEmpty else { return }
        if snapshot.isSharedDevice && snapshot.eventsEdit == "code" {
            sheet = .code(.addEvent(draft))
            return
        }
        sheet = nil
        Task {
            do {
                let entry = try await source?.addEvent(draft, code: nil)
                await reload()
                show("Added \(cleanTitle)") { [weak self] in
                    guard let self, let entry else { return }
                    Task {
                        try? await self.source?.undo(entry)
                        await self.reload()
                    }
                }
            } catch {
                show(ScreenWords.refusal(error))
            }
        }
    }

    /// Saves changes to a Homefellow-owned event: directly on a personal device, or with the grown-ups' code on a shared screen.
    func saveEditedEvent(_ review: ScreenEventReview, _ draft: ScreenEventDraft) {
        guard canAddEvents else { return }
        touched()
        let cleanTitle = draft.title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleanTitle.isEmpty else { return }
        if snapshot.isSharedDevice {
            sheet = .code(.changeEvent(review, draft))
            return
        }
        sheet = nil
        Task {
            do {
                try await source?.changeEvent(review, draft, code: nil)
                await reload()
                show("Saved \(cleanTitle)")
            } catch {
                show(ScreenWords.refusal(error))
            }
        }
    }

    /// Removes a Homefellow-owned event: directly on a personal device, or with the grown-ups' code on a shared screen.
    func requestRemoveEvent(_ review: ScreenEventReview) {
        guard canAddEvents else { return }
        touched()
        let label = review.original.title
        if snapshot.isSharedDevice {
            sheet = .code(.removeEvent(review))
            return
        }
        sheet = nil
        Task {
            do {
                try await source?.removeEvent(review, code: nil)
                await reload()
                show("Removed \(label)")
            } catch {
                show(ScreenWords.refusal(error))
            }
        }
    }

    /// A tap on a face: just them, or everyone again.
    func tapFace(_ person: RowID) {
        filter = filter == person ? nil : person
        if let filter, let name = snapshot.person(filter)?.name { show("Just \(name). Tap again for everyone.") }
        touched()
    }

    // MARK: To-dos

    func tapTodo(_ todo: ScreenTodo) {
        touched()
        guard todo.doneBy == nil else { return }
        sheet = .who(todo.id)
    }

    func done(_ todo: RowID, by person: RowID) {
        sheet = nil
        touched()
        Task {
            guard let source else { return }
            do { try await source.tickTodo(todo, by: person, today: today); Haptics.success() } catch { show(ScreenWords.refusal(error)); return }
            await reload()
            show("Done by \(snapshot.person(person)?.name ?? "")")
        }
    }

    // MARK: Chores

    /// A tap on a chore: ticked, with its stars; ticked already, undone within a moment of ticking it here, or
    /// after that with the grown-ups' code.
    func tapChore(_ chore: ScreenChore) {
        touched()
        guard let source, !ticking.contains(chore.id) else { return }
        let now = ScreenClock.now()
        if chore.done {
            if let entry = undoable[chore.id], entry.entry == chore.entry, !ChoreRules.untickNeedsCode(tickedHere: entry.at, now: now) {
                undo(entry.entry, chore: chore)
            } else if !snapshot.isSharedDevice {
                // A personal grown-up iPad already has full rights: take back directly without a PIN.
                Task { await takeBackDirectly(chore) }
            } else {
                sheet = .code(.untick(chore: chore.chore, child: chore.child, entry: chore.entry))
            }
            return
        }
        let day = today
        guard loadedDay == day else { Task { await reload() }; return }
        let before = snapshot.stars[chore.child] ?? 0
        let familyBefore = snapshot.familyGoal?.have ?? 0
        ticking.insert(chore.id)
        Task {
            defer { if self.source === source { ticking.remove(chore.id) } }
            let saved: EntryID
            do {
                let entry = try await source.tickChore(chore.target, child: chore.child, today: day)
                guard self.source === source else { return }
                guard let entry else { await reload(); return }
                saved = entry
                undoable[chore.id] = (saved, ScreenClock.now())
            } catch {
                guard self.source === source else { return }
                await reload()
                if self.source === source { show(ScreenWords.refusal(error)) }
                return
            }
            await reload()
            guard self.source === source, snapshot.chores.contains(where: { $0.id == chore.id && $0.entry == saved }) else { return }
            Haptics.success()
            let name = snapshot.person(chore.child)?.name ?? ""
            show("\(name) got \(chore.stars == 1 ? "a star" : "\(chore.stars) stars")") { [weak self] in
                guard let self, self.undoable[chore.id]?.entry == saved,
                      self.snapshot.chores.contains(where: { $0.id == chore.id && $0.entry == saved }) else { return }
                self.undo(saved, chore: chore)
            }
            let reached: ScreenGoal
            if let g = snapshot.goal(for: chore.child), ChoreRules.reachedNow(before: before, after: snapshot.stars[chore.child] ?? 0, goal: g.stars) {
                reached = g
            } else if let f = snapshot.familyGoal, ChoreRules.reachedNow(before: familyBefore, after: f.have, goal: f.stars) {
                reached = f
            } else { return }
            try? await Task.sleep(for: .milliseconds(UIAccessibility.isReduceMotionEnabled ? 300 : 1200))
            guard self.source === source, snapshot.goals.contains(reached) else { return }
            reward = reached
        }
    }

    /// Undoes a tick made here a moment ago: the core's own undo for a screen.
    private func undo(_ entry: EntryID, chore: ScreenChore) {
        undoable[chore.id] = nil
        Task {
            do { try await source?.undo(entry) } catch { show(ScreenWords.refusal(error)) }
            await reload()
        }
    }

    /// "Mark given": directly on a personal device; with the grown-ups' code on a shared screen.
    func askToGive(_ goal: ScreenGoal) {
        touched()
        reward = nil
        if !snapshot.isSharedDevice {
            Task { await giveDirectly(goal) }
        } else {
            sheet = .code(.give(goal: goal.id, revision: goal.editRevision))
        }
    }

    private func takeBackDirectly(_ chore: ScreenChore) async {
        guard let source, let tick = chore.tick, let entry = chore.entry else { return }
        do {
            try await source.takeBackStar(tick, entry: entry, code: "")
            undoable[chore.id] = nil
            await reload()
            show("Took back \(snapshot.person(chore.child)?.name ?? "")'s \(chore.stars == 1 ? "star" : "stars")")
        } catch {
            show(ScreenWords.refusal(error))
        }
    }

    private func giveDirectly(_ goal: ScreenGoal) async {
        guard let source else { return }
        do {
            try await source.give(goal.target, code: "", today: today)
            await reload()
            if let child = goal.child, let name = snapshot.person(child)?.name {
                show("\(goal.title), given. \(name) starts again.")
            } else {
                show("\(goal.title), given. Everyone starts again.")
            }
        } catch {
            show(ScreenWords.refusal(error))
        }
    }

    // MARK: The grown-ups' code

    enum CodeAnswer: Equatable {
        case right
        case wrong
        /// Too many wrong: the core waits this many seconds before the next try.
        case wait(Int?)
        /// No grown-up has set a code yet.
        case noCode
        /// It couldn't be done for another reason, in words.
        case failed(String)
    }

    /// Four digits for a job: the core checks them and does it, or says why not.
    func enter(_ digits: String, for job: CodeJob) async -> CodeAnswer {
        touched()
        guard let source else { return .noCode }
        guard snapshot.codeSet else { return .noCode }
        do {
            switch job {
            case .untick(let chore, let child, let entry):
                guard let c = snapshot.chores.first(where: { $0.chore == chore && $0.child == child }), let tick = c.tick else { return .failed("It isn't ticked.") }
                guard let entry, c.entry == entry else { return .failed("That tick changed. Check the chart again.") }
                try await source.takeBackStar(tick, entry: entry, code: digits)
                undoable[c.id] = nil
                sheet = nil
                await reload()
                show("Took back \(snapshot.person(child)?.name ?? "")'s \(c.stars == 1 ? "star" : "stars")")
            case .give(let goal, let revision):
                guard let g = snapshot.goals.first(where: { $0.id == goal }) else { return .failed("That reward has gone.") }
                guard let revision, g.editRevision == revision else { return .failed("The stars changed. Check the chart again.") }
                try await source.give(g.target, code: digits, today: today)
                sheet = nil
                await reload()
                if let child = g.child, let name = snapshot.person(child)?.name {
                    show("\(g.title), given. \(name) starts again.")
                } else {
                    show("\(g.title), given. Everyone starts again.")
                }
            case .addEvent(let draft):
                let entry = try await source.addEvent(draft, code: digits)
                sheet = nil
                await reload()
                let title = draft.title.trimmingCharacters(in: .whitespacesAndNewlines)
                show("Added \(title)") { [weak self] in
                    guard let self, let entry else { return }
                    Task {
                        try? await self.source?.undo(entry)
                        await self.reload()
                    }
                }
            case .changeEvent(let review, let draft):
                try await source.changeEvent(review, draft, code: digits)
                sheet = nil
                await reload()
                show("Saved \(draft.title.trimmingCharacters(in: .whitespacesAndNewlines))")
            case .removeEvent(let review):
                try await source.removeEvent(review, code: digits)
                sheet = nil
                await reload()
                show("Removed \(review.original.title)")
            case .managePhotos:
                try await source.checkCode(digits)
                sheet = .restingPhotos
            }
            return .right
        } catch let r as CoreRefusal {
            switch r.code {
            case .wrongCode: return .wrong
            case .codeWait: return .wait(r.waitSeconds)
            case .needsCode, .noScreenCode: return .noCode
            default: return .failed(ScreenWords.refusal(r))
            }
        } catch {
            return .failed(ScreenWords.refusal(error))
        }
    }

    // MARK: Lists

    func add(_ text: String, to list: RowID, completion: ((Bool) -> Void)? = nil) {
        add([text], to: list, completion: completion)
    }

    /// Each typed line or pause in dictation earns its check only after storage confirms it.
    func add(_ texts: [String], to list: RowID, completion: ((Bool) -> Void)? = nil) {
        touched()
        let tidy = texts.compactMap(ScreenListRules.tidy)
        guard let source, !tidy.isEmpty else { completion?(false); return }
        Task {
            do {
                try await source.addItems(tidy, to: list)
            } catch {
                completion?(false)
                show(ScreenWords.refusal(error))
                return
            }
            completion?(true)
            Haptics.success()
            await reload()
        }
    }

    func tick(_ item: ScreenItem, in list: RowID) {
        touched()
        Task {
            guard let source else { return }
            do { try await source.tickItem(item.id, ticked: true) } catch { show(ScreenWords.refusal(error)); return }
            Haptics.success()
            await reload()
        }
    }

    func untick(_ item: ScreenItem, in list: RowID) {
        touched()
        Task {
            guard let source else { return }
            do { try await source.tickItem(item.id, ticked: false) } catch { show(ScreenWords.refusal(error)); return }
            Haptics.selection()
            await reload()
        }
    }

    // MARK: The line at the foot

    func show(_ text: String, undo: (() -> Void)? = nil) {
        toast = ScreenToast(text: text, undo: undo)
        toastEnds?.cancel()
        toastEnds = Task { [weak self] in
            try? await Task.sleep(for: .seconds(5))
            guard !Task.isCancelled else { return }
            self?.toast = nil
        }
    }

    func undoToast() {
        let undo = toast?.undo
        toast = nil
        undo?()
    }

    // MARK: For the harness and the tests

    /// Sets a snapshot directly: the tests, and places that look at a scene.
    func use(_ s: ScreenSnapshot) {
        snapshot = s
        loaded = true
        if list == nil { list = s.lists.first?.id }
    }
}

/// The screen's clock: the real one, or in debug builds one set to a time of day (`-HFScreenTime 07:42`), still
/// running from there, so shots show the morning whatever the hour.
enum ScreenClock {
    static let started = Date.now
    nonisolated(unsafe) static var offset: TimeInterval = 0

    /// Sets the debug clock's time of day in the household's zone.
    static func setUp(zone: TimeZone) {
        #if DEBUG
        let parts = (UserDefaults.standard.string(forKey: "HFScreenTime") ?? "").split(separator: ":").compactMap { Int($0) }
        guard parts.count == 2 else { return }
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = zone
        if let then = cal.date(bySettingHour: parts[0], minute: parts[1], second: 0, of: .now) { offset = then.timeIntervalSinceNow }
        #endif
    }

    static func now() -> Date { Date.now.addingTimeInterval(offset) }
}

/// The display's brightness at night: lowered while the screen is dark, put back when it wakes or stops being a
/// screen. iOS holds it only while the app is in front, and puts back the person's own when the iPad locks.
@MainActor
final class Brightness {
    static let shared = Brightness()
    private var before: CGFloat?

    func night(_ on: Bool) {
        guard let screen = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.screen }).first else { return }
        if on, before == nil {
            before = screen.brightness
            screen.brightness = min(screen.brightness, 0.2)
        } else if !on, let b = before {
            screen.brightness = b
            before = nil
        }
    }
}
