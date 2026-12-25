import Foundation

// What the Mac's chart, its sheets and a child's "Your chores" on Today decide, in the iPhone's words and with the
// iPhone's choices (ChoresScreen.swift, ChoreSheets.swift, ChoresToday.swift), kept apart from the views so the tests
// can hold it. The words themselves that the iPhone keeps in a plain file are ChoresWords (compiled here).
// Checked in Tests/MacListsChoresTests.swift.

enum MacChoresRules {
    /// Under "No chores yet." in a child's card, for a grown-up: what a first chore might be.
    static func firstChoreLine(_ child: String) -> String {
        "Something small \(child) can tick off each day: make the bed, set the table."
    }

    /// Under "Nothing to save for yet": what the stars are for, by example.
    static func noRewardsLine(grownUp: Bool) -> String {
        grownUp ? "Stars from chores add up to a reward: a movie night, an ice cream, a day out. Set one for a child or the whole family."
            : "Stars from chores add up to a reward: a movie night, an ice cream, a day out."
    }

    /// The least width of a reward in Saving for's grid: its face, its title and line, and a star track of 20. Three
    /// stand side by side in a new window; where only two fit, a third runs the card's width under them.
    static let rewardMinWidth: CGFloat = 280

    // MARK: Who may do what

    /// Setting chores and rewards, taking a star back and marking a reward given: a grown-up's Mac.
    static func grownUp(childsDevice: Bool, cannotChange: Bool) -> Bool { !childsDevice && !cannotChange }

    /// Whether a ticked chore's check can be clicked: to take the star back, a grown-up's (asked first).
    static func checkEnabled(done: Bool, canTakeBack: Bool, readOnly: Bool) -> Bool { !readOnly && (!done || canTakeBack) }

    // MARK: Notes

    /// After a tick: "You got a star" / "You got 2 stars" for the child's own, else "Ticked for Nora".
    static func tickNote(stars: Int, childName: String, mine: Bool) -> String {
        mine ? "You got \(ChoresWords.stars(stars))" : "Ticked for \(childName)"
    }

    /// Undo after a tick: not on a child's Mac.
    static func tickUndo(childsDevice: Bool) -> Bool { !childsDevice }

    /// "Took back Nora's star", "Took back Eli's stars".
    static func tookBack(_ name: String, stars: Int) -> String { "Took back \(MacAskFirst.possessive(name)) \(stars > 1 ? "stars" : "star")" }

    /// After New chore: "Added. It's on today's chores." when it falls today, else "Added to chores."
    static func addedNote(dueToday: Bool) -> String { dueToday ? "Added. It's on today's chores." : "Added to chores." }

    static let removedChore = "Removed. The stars it earned stay."
    static let removedReward = "Removed."
    static let saved = "Saved."
    static let addedReward = "Added."

    // MARK: How often

    enum Often: String, CaseIterable { case everyDay = "Every day", someDays = "Some days", onceAWeek = "Once a week" }

    /// The days to tick, Monday 0 … Sunday 6, with their letters and names.
    static let dayNames = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
    static let dayLong = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
    /// Some days starts on Mon, Wed, Fri.
    static let startingDays: Set<Int> = [0, 2, 4]

    /// The core's days (Monday 1 … Sunday 64, added up; 127 every day) for what's chosen.
    static func mask(_ often: Often, days: Set<Int>) -> Int {
        often == .everyDay ? 127 : days.reduce(0) { $0 | (1 << $1) }
    }

    /// How an existing chore's days open in Edit chore.
    static func often(from days: Int) -> (Often, Set<Int>) {
        let picked = Set((0..<7).filter { days & (1 << $0) != 0 })
        if days == 127 { return (.everyDay, startingDays) }
        if picked.count == 1 { return (.onceAWeek, picked) }
        return (.someDays, picked.isEmpty ? startingDays : picked)
    }

    /// Choosing a how-often: Once a week keeps one day (the first chosen, else Saturday); Some days starts on Mon,
    /// Wed, Fri when nothing is chosen.
    static func choose(_ o: Often, days: Set<Int>) -> Set<Int> {
        switch o {
        case .onceAWeek: [days.min() ?? 5]
        case .someDays: days.isEmpty ? startingDays : days
        case .everyDay: days
        }
    }

    /// Clicking a day: Once a week moves to it; Some days turns it on or off.
    static func toggle(_ d: Int, in days: Set<Int>, often: Often) -> Set<Int> {
        if often == .onceAWeek { return [d] }
        var next = days
        if next.contains(d) { next.remove(d) } else { next.insert(d) }
        return next
    }

    /// Whether a chore can be added or saved: a name, someone it's for, and a day.
    static func choreReady(title: String, who: Set<RowID>, mask: Int) -> Bool {
        !title.trimmingCharacters(in: .whitespaces).isEmpty && !who.isEmpty && mask != 0
    }

    /// Whether a chore with these days falls on `today`.
    static func dueToday(mask: Int, today: Day) -> Bool { mask & ChoresWords.bit(weekday: today.weekday) != 0 }

    // MARK: Stars

    /// A chore earns one, two or three stars (the core's most is 3); one to begin with.
    static let choreStars = [1, 2, 3]
    static func choreStars(editing stars: Int) -> Int { max(1, min(3, stars)) }

    /// "Stars to reach it": the stars the core offers (`choices` for `chores_reward`.`stars`, read by
    /// `Core.rewardStarChoices`), 15 to begin with; an edited reward keeps an odd number as an extra choice.
    static let rewardStarsStart = ChoresWords.rewardStarsStart
    static func rewardStarChoices(offered: [Int], current: Int) -> [Int] {
        ChoresWords.rewardStarChoices(offered: offered, current: current)
    }

    // MARK: Saving for

    /// Each child's own goal, eldest first, then the family's.
    static func goals(_ chart: ChoresDay) -> [(Goal, String?)] {
        chart.children.compactMap { c in c.goal.map { ($0, Optional(c.name)) } } + (chart.family.map { [($0, nil)] } ?? [])
    }

    /// "Nora. 16 of 20 stars. 4 more to go.", "Everyone's stars. Reached. A grown-up marks it given."
    static func goalLine(_ g: Goal, name: String?) -> String {
        name.map { "\($0). " + ChoresWords.goal(g) } ?? "Everyone's stars. " + ChoresWords.goal(g)
    }

    /// A goal's stars as marks up to 20; past that, a bar.
    static func trackIsMarks(_ need: Int) -> Bool { need <= 20 }

    /// "Every day · Eli, Nora" under a chore in All chores.
    static func allChoresLine(_ chore: Chore, children: [ChildChores]) -> String {
        let names = chore.forWhom.compactMap { id in children.first(where: { $0.child == id })?.name }.joined(separator: ", ")
        return [ChoresWords.often(chore.days), names.isEmpty ? nil : names].compactMap { $0 }.joined(separator: " · ")
    }

    // MARK: A child's own Today

    /// The child's own row of the chart, when they have something today: chores, or something saved for.
    static func yourChores(_ chart: ChoresDay, me: RowID?) -> ChildChores? {
        guard let me, let mine = chart.children.first(where: { $0.child == me }),
              !mine.chores.isEmpty || mine.goal != nil || chart.family != nil else { return nil }
        return mine
    }

    /// "Movie night: 16 of 20 stars. 4 more to go.", "Zoo trip, together: …".
    static func ownGoalLine(_ g: Goal) -> String { "\(g.title): \(ChoresWords.goal(g))" }
    static func familyGoalLine(_ g: Goal) -> String { "\(g.title), together: \(ChoresWords.goal(g))" }

}

/// What the chart and a child's "Your chores" on Today send: the chart read and every tick are on the household's
/// today, the only day there is on any Mac (the core refuses a child's tick on another day), and a tick's note and
/// its Undo are worked out here for both.
@MainActor
enum MacChoresActions {
    /// Today's chart, or nil when it couldn't be read (the screen keeps what it showed).
    static func chart(_ store: HomeStore) async -> ChoresDay? {
        try? await store.read { [today = store.today] in try await $0.chores(on: today) }
    }

    /// A tick's note ("Ticked for Nora", "You got a star") and its Undo (none on a child's Mac).
    struct Ticked {
        let saved: Bool
        let note: String
        let undo: EntryID?
    }

    /// Ticks a child's chore today.
    static func tick(_ chore: ChoreToday, for child: ChildChores, store: HomeStore) async throws -> Ticked {
        let d = try await store.change { [today = store.today] in try await $0.tickChore(chore.target, child: child.child, on: today) }
        return Ticked(saved: d.entry != nil, note: MacChoresRules.tickNote(stars: chore.stars, childName: child.name, mine: store.me == child.child),
                      undo: MacChoresRules.tickUndo(childsDevice: store.isChildsDevice) ? d.entry : nil)
    }
}

/// Where Chores is asked to go: Saving for, from a reward-reached notification.
@MainActor
enum MacChoresNav {
    static var toGoals = false
}
