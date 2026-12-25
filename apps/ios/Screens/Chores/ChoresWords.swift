import Foundation
import SwiftUI
import UserNotifications

// docs/app.md section 24, the words and pictures of chores: how often, when it was done and where, the stars, and
// what a goal says. Checked in ChoresTests.swift.

enum ChoresWords {
    /// A time as the app says it: "7:38 am".
    static func time(_ d: Date, zone: TimeZone) -> String {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = zone
        let h = c.component(.hour, from: d), m = c.component(.minute, from: d)
        return String(format: "%d:%02d %@", (h + 11) % 12 + 1, m, h < 12 ? "am" : "pm")
    }

    /// The days a chore comes back on, as the chart says: "Every day", "Weekdays", "Wednesdays", "Mon, Wed, Fri".
    static func often(_ days: Int) -> String {
        let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
        let long = ["Mondays", "Tuesdays", "Wednesdays", "Thursdays", "Fridays", "Saturdays", "Sundays"]
        switch days {
        case 127: return "Every day"
        case 31: return "Weekdays"
        case 96: return "Weekends"
        default:
            let on = (0..<7).filter { days & (1 << $0) != 0 }
            if on.count == 1 { return long[on[0]] }
            return on.map { names[$0] }.joined(separator: ", ")
        }
    }

    /// The bit for a weekday as `Day.weekday` gives it (1 Sunday … 7 Saturday).
    static func bit(weekday: Int) -> Int { 1 << ((weekday + 5) % 7) }

    /// "a star", "2 stars".
    static func takeBackCount(_ chore: ChoreToday) -> String {
        let n = chore.done?.stars ?? chore.stars
        return n > 1 ? "\(n) stars" : "star"
    }

    static func stars(_ n: Int) -> String { n == 1 ? "a star" : "\(n) stars" }

    /// "2 to do", "All done today".
    static func left(_ n: Int) -> String { n == 0 ? "All done today" : "\(n) to do" }

    /// A tick's line: "Done at 7:38", "Done at 7:38, on the kitchen screen", "Done at 7:41, ticked by Sam".
    static func done(_ t: ChoreTick, child: RowID, byName: String?, zone: TimeZone) -> String {
        let at = time(t.at.date, zone: zone)
        if let screen = t.screen { return "Done at \(at), on \(SetupWords.midSentence(screen))" }
        if let by = t.by, by != child, let byName { return "Done at \(at), ticked by \(byName)" }
        return "Done at \(at)"
    }

    /// A goal's line: "Movie night at 20. 4 more to go.", "Reached. A grown-up marks it given."
    static func goal(_ g: Goal) -> String {
        g.reached ? "Reached. A grown-up marks it given." : "\(g.have) of \(g.stars) stars. \(g.stars - g.have) more to go."
    }

    /// The note after a reward is given: "Movie night, given. Nora starts again." / "…Everyone starts again."
    static func given(_ g: Goal, name: String?) -> String {
        "\(g.title), given. \(name ?? "Everyone") starts again."
    }

    /// The reward-reached moment's heading: "Nora reached movie night", "Movie night, together".
    static func reached(_ g: Goal, name: String?) -> String {
        guard let name else { return "\(g.title), together" }
        return "\(name) reached \(g.title.prefix(1).lowercased() + g.title.dropFirst())"
    }

    /// The SF Symbol for a chore's picture, drawn so a child who can't read yet knows it.
    static func symbol(_ icon: String) -> String {
        switch icon {
        case "bed": "bed.double.fill"
        case "bowl": "pawprint.fill"
        case "dish": "dishwasher.fill"
        case "music": "music.note"
        case "table": "fork.knife"
        case "shoe": "shoe.2.fill"
        case "plant": "leaf.fill"
        case "blocks": "puzzlepiece.fill"
        case "basket": "basket.fill"
        case "tooth": "mouth.fill"
        case "bin": "trash.fill"
        case "book": "book.fill"
        default: "star.fill"
        }
    }

    /// The SF Symbol for a reward's picture.
    static func rewardSymbol(_ icon: String?) -> String {
        switch icon {
        case "film": "film.fill"
        case "star": "star.fill"
        case "game": "gamecontroller.fill"
        case "book": "book.fill"
        case "treat": "birthday.cake.fill"
        case "park": "tree.fill"
        default: "gift.fill"
        }
    }

    /// The common chores: a name and its picture together.
    static let common: [(String, String)] = [
        ("Make your bed", "bed"), ("Feed the pet", "bowl"), ("Set the table", "table"), ("Tidy the toys", "blocks"),
        ("Empty the dishwasher", "dish"), ("Clothes in the basket", "basket"), ("Brush your teeth", "tooth"),
        ("Take the bins out", "bin"), ("Shoes by the door", "shoe"), ("Water the plants", "plant"), ("Practise piano", "music"),
        ("Read for 20 minutes", "book"),
    ]

    static let pictures = ["bed", "bowl", "dish", "table", "blocks", "basket", "tooth", "shoe", "plant", "music", "bin", "book", "star"]
    static let rewardPictures = ["gift", "film", "treat", "park", "game", "book", "star"]

    /// Whether a reward can be added: a name, and whose stars (everyone's, or a child chosen).
    static func rewardReady(title: String, editing: Bool, together: Bool, who: RowID?) -> Bool {
        !title.trimmingCharacters(in: .whitespaces).isEmpty && (editing || together || who != nil)
    }

    /// The line under a new reward: what it takes the place of ("It takes the place of movie night."), else what
    /// happens when it's reached.
    static func rewardLine(together: Bool, who: RowID?, children: [ChildChores], family: Goal?) -> String {
        let now = replacing(together: together, who: who, children: children, family: family)
        guard let now else { return "When it's reached, the grown-ups hear. A grown-up marks it given; then the stars start again." }
        return "It takes the place of \(now.title.prefix(1).lowercased() + now.title.dropFirst())."
    }

    static func replacing(together: Bool, who: RowID?, children: [ChildChores], family: Goal?) -> Goal? {
        together ? family : children.first { $0.child == who }?.goal
    }

    /// The goals a tick has just reached, the child's own first, then the family's, each played once.
    static func newlyReached(before: ChoresDay, after: ChoresDay, child: RowID) -> [(Goal, String?)] {
        var out: [(Goal, String?)] = []
        let was = before.children.first { $0.child == child }?.goal?.reached ?? false
        if let c = after.children.first(where: { $0.child == child }), let g = c.goal, g.reached, !was { out.append((g, c.name)) }
        if let f = after.family, f.reached, !(before.family?.reached ?? false) { out.append((f, nil)) }
        return out
    }

    /// A new reward's stars to begin with.
    static let rewardStarsStart = 15
    /// "Stars to reach it": the stars the core offers (`Core.rewardStarChoices`), with an edited reward's own count
    /// kept as an extra choice when it isn't one of them. Before the core has answered, just the count chosen.
    static func rewardStarChoices(offered: [Int], current: Int) -> [Int] {
        offered.contains(current) ? offered : (offered + [current]).sorted()
    }

    /// Human-readable picture name for VoiceOver.
    static func pictureName(_ icon: String) -> String {
        switch icon {
        case "bed": "Bed"
        case "bowl": "Pet bowl"
        case "dish": "Dishwasher"
        case "music": "Music"
        case "table": "Table"
        case "shoe": "Shoes"
        case "plant": "Plant"
        case "blocks": "Toys"
        case "basket": "Laundry basket"
        case "tooth": "Teeth"
        case "bin": "Trash bin"
        case "book": "Book"
        default: "Star"
        }
    }

    /// Human-readable reward picture name for VoiceOver.
    static func rewardPictureName(_ icon: String) -> String {
        switch icon {
        case "film": "Movie"
        case "star": "Star"
        case "game": "Game"
        case "book": "Book"
        case "treat": "Treat"
        case "park": "Park"
        default: "Gift"
        }
    }
}

/// A reward reached is told once to the grown-ups' phones, as a notification while the app is open, and marked here so
/// it isn't told again until it's given and reached again.
@MainActor
extension ChoresWords {
    /// Under For in New chore when the home has no children yet.
    static let addChildrenFirst = "Add children on Home first to assign chores."
}

enum RewardsTold {
    private static let key = "chores.rewardsTold"

    /// The goals newly reached since last looked, by reward and the count it reached at.
    static func newlyReached(_ chart: ChoresDay) -> [(Goal, String?)] {
        var told = Set(UserDefaults.standard.stringArray(forKey: key) ?? [])
        var out: [(Goal, String?)] = []
        let goals = chart.children.compactMap { c in c.goal.map { ($0, Optional(c.name)) } } + (chart.family.map { [($0, nil)] } ?? [])
        var still = Set<String>()
        for (g, name) in goals {
            let mark = g.reward
            if g.reached {
                still.insert(mark)
                if !told.contains(mark) { out.append((g, name)) }
            }
        }
        told = still
        UserDefaults.standard.set(Array(told), forKey: key)
        return out
    }

    /// Whether this device tells of reached goals: a grown-up's own device (not a child's, not the household's
    /// shared screen), with Chores on, following the normal Reminders setting.
    @MainActor static func tells(_ store: HomeStore) -> Bool {
        tells(member: store.phase == .member, chores: store.choresEnabled, child: store.isChildsDevice,
              shared: store.status?.onFamilyScreen == true, reminders: store.reminders.isOn)
    }

    static func tells(member: Bool, chores: Bool, child: Bool, shared: Bool, reminders: Bool) -> Bool {
        member && chores && !child && !shared && reminders
    }

    /// Reads today's chart and tells of any goal newly reached, wherever it was ticked: after every keeping in step
    /// with the app open, and from the background refresh with it closed, not only when Today shows.
    @MainActor static func look(_ store: HomeStore) async {
        guard tells(store), let c = try? await store.read({ [today = store.today] in try await $0.chores(on: today) }) else { return }
        for (g, name) in newlyReached(c) { notify(g, name: name, revision: store.status?.accessRevision) }
    }

    /// Tells the grown-ups' phone: "Nora reached movie night: 20 stars. Mark it given once it's happened."
    static func notify(_ g: Goal, name: String?, revision: String?) {
        let c = UNMutableNotificationContent()
        c.title = "Homefellow"
        c.body = "\(ChoresWords.reached(g, name: name)): \(g.stars) stars. Mark it given once it's happened."
        c.sound = .default
        c.userInfo = ["chores": true]
        if let revision { c.userInfo["access"] = revision }
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: "reward-\(g.reward)", content: c, trigger: nil))
    }
}
