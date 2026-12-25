import Foundation

// Where the screen's snapshot comes from and where its taps go: the core, through the store, like any device. On a
// shared device the core's own door allows only what a shared device may do (ticking chores, adding and ticking list
// things, a to-do done with who did it), takes stars back and gives rewards only with the grown-ups' code, and never
// hands over a private to-do.

@MainActor
protocol ScreenSource: AnyObject {
    func load(today: Day) async throws -> ScreenSnapshot
    /// A to-do done, by someone the screen was told.
    func tickTodo(_ id: RowID, by person: RowID, today: Day) async throws
    /// A child's chore ticked; the log entry, for undoing it a moment after.
    func tickChore(_ chore: ChartTarget, child: RowID, today: Day) async throws -> EntryID?
    /// Undoes what this screen did a moment ago (within the core's ten seconds).
    func undo(_ entry: EntryID) async throws
    /// Takes a star back with the grown-ups' code.
    func takeBackStar(_ tick: RowID, entry: EntryID, code: String) async throws
    /// A reward marked given with the grown-ups' code: its stars start again from none.
    func give(_ goal: ChartTarget, code: String, today: Day) async throws
    func addItems(_ texts: [String], to list: RowID) async throws
    func tickItem(_ item: RowID, ticked: Bool) async throws
    /// Loads a calendar range of days for the Month view.
    func loadMonth(days: [Day], family: [ScreenPerson]) async throws -> [(day: Day, events: [ScreenEvent])]
    func reviewEvent(_ id: RowID) async throws -> ScreenEventReview
    /// Adds a Homefellow-owned event from the screen; passes `code` on a shared screen when required.
    func addEvent(_ draft: ScreenEventDraft, code: String?) async throws -> EntryID?
    /// Changes a Homefellow-owned event from the screen (including who it's for).
    func changeEvent(_ review: ScreenEventReview, _ draft: ScreenEventDraft, code: String?) async throws
    /// Removes a Homefellow-owned event from the screen.
    func removeEvent(_ review: ScreenEventReview, code: String?) async throws
    /// Verifies the grown-ups' code on a shared screen (e.g., before opening local photo frame setup).
    func checkCode(_ code: String) async throws
    /// The screen went awake, resting or to night: how often the store keeps in step follows it.
    func setScreenActivity(_ activity: KeepInStepPace.ScreenActivity)
}

@MainActor
final class ScreenHousehold: ScreenSource {
    let store: HomeStore
    /// The household's, shared: taking a star back and giving a reward need the grown-ups' code, and undo is the
    /// core's moment-ago undo. A person's device in the layout acts as that person.
    private var shared = false

    private let access: Int

    init(store: HomeStore) {
        self.store = store
        access = store.accessGeneration
    }

    func setScreenActivity(_ activity: KeepInStepPace.ScreenActivity) { store.setScreenActivity(activity) }

    func load(today: Day) async throws -> ScreenSnapshot {
        try store.checkAccess(access)
        let zone = store.zone
        let home = try await store.read { try await $0.homeLists() }
        let family = ScreenReading.family(home)
        let days = (0..<7).map { today.adding(days: $0) }
        let settings = try? await store.read { try await $0.deviceSettings() }
        let agenda = try await store.read { try await $0.agenda(from: Moment(today.start(in: zone)), to: Moment(today.adding(days: 7).start(in: zone))) }
        let showsTodos = settings?.todos ?? true
        let showsChores = store.choresEnabled && (settings?.chores ?? true)
        let showsLists = store.listsEnabled && (settings?.lists ?? true)
        let due = showsTodos ? try await store.read { try await $0.today(today, everyone: true) } : []
        var s = ScreenSnapshot(householdName: store.household?.name ?? "", people: family, days: ScreenReading.events(agenda.items, days: days, family: family),
                               todos: ScreenReading.todos(due, today: today), chores: [], goals: [], lists: [], stars: [:])
        s.showsTodos = showsTodos
        s.showsChores = showsChores
        s.showsLists = showsLists
        // A person's device in the family-screen layout acts with that person's powers: no code is asked for.
        shared = settings?.shared ?? (store.status?.role == "shared")
        s.isSharedDevice = shared
        s.codeSet = shared ? (settings?.codeSet ?? false) : true
        s.eventsEdit = settings?.eventsEdit ?? "code"
        s.weekStartsMonday = store.household?.weekStarts == "monday"
        s.weatherConfig = WeatherConfig.from(store.household)
        if showsChores {
            let chart = try await store.read { try await $0.chores(on: today) }
            ScreenReading.chores(chart, into: &s)
        }
        if showsLists {
            let all = try await store.read { try await $0.familyLists() }
            var lists: [ScreenList] = []
            for l in all where l.made || l.groceries {
                let id = l.id
                lists.append(ScreenReading.list(try await store.read { try await $0.familyList(id) }))
            }
            s.lists = lists
        }
        try store.checkAccess(access)
        if let settings {
            ScreenModel.shared.times = ScreenTimes(restsAfter: TimeInterval(settings.restsAfter * 60),
                                                   nightFrom: DayMinute(settings.nightFrom / 60, settings.nightFrom % 60),
                                                   nightTo: DayMinute(settings.nightTo / 60, settings.nightTo % 60))
        }
        return s
    }

    func tickTodo(_ id: RowID, by person: RowID, today: Day) async throws {
        try store.checkAccess(access)
        _ = try await store.change { try await $0.tick(id, on: today, doneBy: person) }
    }

    func tickChore(_ chore: ChartTarget, child: RowID, today: Day) async throws -> EntryID? {
        try store.checkAccess(access)
        // A shared screen has no one of its own, so the tick is the child's; on someone's own iPad it's theirs,
        // so the history says who really ticked.
        return try await store.change { [by = Self.tickedBy(child: child, shared: shared)] in try await $0.tickChore(chore, child: child, on: today, by: by) }.entry
    }

    /// Who a chore tick on the family screen is recorded as: the child on a shared screen, the device's own person
    /// (nil) on someone's own iPad.
    nonisolated static func tickedBy(child: RowID, shared: Bool) -> RowID? { shared ? child : nil
    }

    func undo(_ entry: EntryID) async throws {
        try store.checkAccess(access)
        if shared {
            _ = try await store.change { try await $0.undoOnScreen(entry) }
        } else {
            await store.undo(entry)
        }
    }

    func takeBackStar(_ tick: RowID, entry: EntryID, code: String) async throws {
        try store.checkAccess(access)
        let code = shared ? code : nil
        _ = try await store.change { try await $0.takeBackStar(tick, entry: entry, code: code) }
    }

    func give(_ goal: ChartTarget, code: String, today: Day) async throws {
        try store.checkAccess(access)
        let code = shared ? code : nil
        _ = try await store.change { try await $0.giveReward(goal, on: today, code: code) }
    }

    func addItems(_ texts: [String], to list: RowID) async throws {
        try store.checkAccess(access)
        _ = try await store.change { try await $0.addListItems(texts, to: list) }
    }

    func tickItem(_ item: RowID, ticked: Bool) async throws {
        try store.checkAccess(access)
        _ = try await store.change { try await $0.tickListItem(item, ticked: ticked) }
    }

    func loadMonth(days: [Day], family: [ScreenPerson]) async throws -> [(day: Day, events: [ScreenEvent])] {
        try store.checkAccess(access)
        guard let first = days.first, let last = days.last else { return [] }
        let zone = store.zone
        let agenda = try await store.read { try await $0.agenda(from: Moment(first.start(in: zone)), to: Moment(last.adding(days: 1).start(in: zone))) }
        return ScreenReading.events(agenda.items, days: days, family: family)
    }

    func reviewEvent(_ id: RowID) async throws -> ScreenEventReview {
        try store.checkAccess(access)
        let view = try await store.read { try await $0.event(id) }
        try store.checkAccess(access)
        guard let review = ScreenEventReview(view) else {
            throw CoreRefusal(code: .recordChanged, message: "Open the event again.", mailboxSaid: nil, looksLike: nil)
        }
        return review
    }

    func addEvent(_ draft: ScreenEventDraft, code: String?) async throws -> EntryID? {
        try store.checkAccess(access)
        let new = try draft.event(zone: store.zone)
        let sentCode = shared ? code : nil
        let added = try await store.change { try await $0.addEvent(new, forWhom: draft.whom, code: sentCode) }
        return added.entry
    }

    func changeEvent(_ review: ScreenEventReview, _ draft: ScreenEventDraft, code: String?) async throws {
        try store.checkAccess(access)
        let edit = try review.edit(draft, zone: store.zone)
        let sentCode = shared ? code : nil
        try await store.change { try await edit.save($0, code: sentCode) }
    }

    func removeEvent(_ review: ScreenEventReview, code: String?) async throws {
        try store.checkAccess(access)
        let sentCode = shared ? code : nil
        try await store.change {
            try await $0.removeOwnEvent(review.view.item.event, revision: review.view.editRevision, code: sentCode)
        }
    }

    func checkCode(_ code: String) async throws {
        try store.checkAccess(access)
        try await store.read { try await $0.checkScreenCode(code) }
    }
}

enum ScreenListRules {
    /// A thing as typed or said, tidied: trimmed, its first letter a capital; nil when there's nothing.
    static func tidy(_ text: String) -> String? {
        let t = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let first = t.first else { return nil }
        return first.uppercased() + t.dropFirst()
    }
}

/// The core's picture words as SF Symbols, drawn so a child who can't read yet knows them.
/// Chore and reward icons share the single mapping in `ChoresWords`.
enum ChoreSymbols {
    static func symbol(_ word: String) -> String { ChoresWords.symbol(word) }
    static func rewardSymbol(_ word: String?) -> String { ChoresWords.rewardSymbol(word) }

    static func listSymbol(_ word: String?, groceries: Bool) -> String {
        switch word {
        case "cart": "cart"
        case "basket": "basket"
        case "box": "shippingbox"
        case "bag": "bag"
        case "gift": "gift"
        case "home": "house"
        case "list": "list.bullet"
        default: groceries ? "cart" : "list.bullet"
        }
    }
}
