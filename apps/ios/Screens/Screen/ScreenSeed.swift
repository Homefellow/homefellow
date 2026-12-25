#if DEBUG
import Foundation

// For the harness (debug builds only): with `-HFScreen YES`, after the Riveras are set up, a fuller day for the
// family screen to show, through the real core: chores, rewards and stars, three lists, the school run, Sam's
// lunch, the pies to bake for everyone,
// Sam's work calendar shown as busy only, and the bins. Invented, like the Riveras.

enum ScreenSeed {
    @MainActor static func run(_ store: HomeStore) async throws {
        let core = store.core
        let zone = store.zone
        let today = Day.today(in: zone)
        let lists = try await core.homeLists()
        func id(_ name: String) -> RowID? { (lists.people + lists.animals).first { $0.name == name }?.id }
        guard let sam = id("Sam"), let jo = id("Jo"), let eli = id("Eli"), let nora = id("Nora") else { return }
        func wall(_ day: Int, _ h: Int, _ m: Int) -> WallTime { WallTime(day: today.adding(days: day), hour: h, minute: m)! }
        func add(_ title: String, _ day: Int, _ h: Int, _ m: Int, minutes: Int, place: String? = nil, for whom: [RowID], repeats: String? = nil) async throws {
            let s = wall(day, h, m), e = WallTime(s.date(in: zone).addingTimeInterval(TimeInterval(minutes * 60)), in: zone)
            _ = try await core.addEvent(NewEvent(title: title, starts: .at(s), ends: .at(e), allDay: false, timeZone: zone.identifier, repeats: repeats, place: place),
                                        forWhom: whom, kind: nil, note: nil)
        }
        try await add("School run", 0, 7, 45, minutes: 15, place: "At the corner", for: [eli, nora])
        try await add("Lunch with Dana", 0, 12, 30, minutes: 60, place: "Rosie's Diner", for: [sam])
        try await add("Bake the pies", 0, 18, 30, minutes: 60, place: "For tomorrow", for: [sam, jo, eli, nora])
        try await add("Swim lesson", 1, 16, 30, minutes: 45, place: "Jo drives", for: [nora])
        try await add("Ava's birthday party", 2, 14, 0, minutes: 120, place: "Bounce World", for: [nora])
        try await add("Video call with Grandpa", 3, 16, 0, minutes: 30, for: [sam, jo, eli, nora])
        _ = try await core.addTodo(NewTodo(title: "Take the bins out", timing: .on(due: today)))
        _ = try await core.addTodo(NewTodo(title: "Sign Nora's field trip form", who: jo, about: [nora], timing: .on(due: today)))

        // A work calendar shown as busy only: the screen says "Busy" (or "Sam is busy" for one that is his) and never
        // the title.
        try? await core.setShownAs(key: "seed-work", .busyOnly)
        func timed(_ id: String, _ title: String, _ day: Int, _ h: Int, minutes: Int) -> CalendarReading.Event {
            let s = wall(day, h, 0), e = WallTime(s.date(in: zone).addingTimeInterval(TimeInterval(minutes * 60)), in: zone)
            return CalendarReading.Event(sourceId: id, title: title, starts: s.description, ends: e.description, startsAt: Moment(s.date(in: zone)).description,
                                         endsAt: Moment(e.date(in: zone)).description, allDay: false, timeZone: zone.identifier, place: nil)
        }
        let first = today.adding(days: -7), last = today.adding(days: 60)
        _ = try? await core.takeCalendarReading(CalendarReading(
            calendar: .init(key: "seed-work", name: "Work", colour: "#6E6E73", account: "Exchange"), from: first.description, to: last.description,
            fromAt: Moment(first.start(in: zone)).description, toAt: Moment(last.adding(days: 1).start(in: zone)).description,
            permission: true, finished: true,
            events: [timed("W1", "Quarterly review", 0, 14, minutes: 90), timed("W2", "Planning", 2, 9, minutes: 180)]))
        try? await core.setShownAs(key: "seed-work", .busyOnly)

        // Chores and rewards, and the stars earned before today.
        func chore(_ title: String, _ icon: String, _ stars: Int, _ whom: [RowID]) async throws -> RowID {
            try await core.addChore(NewChore(title: title, icon: icon, days: 127, stars: stars, forWhom: whom)).id
        }
        let bed = try await chore("Make your bed", "bed", 1, [eli, nora])
        _ = try await chore("Feed Biscuit", "bowl", 1, [eli])
        _ = try await chore("Empty the dishwasher", "dish", 2, [eli])
        let read = try await chore("Read for 20 minutes", "book", 2, [eli])
        _ = try await chore("Set the table", "table", 1, [nora])
        _ = try await chore("Shoes by the door", "shoe", 1, [nora])
        _ = try await chore("Water the plants", "plant", 2, [nora])
        _ = try await core.addReward(NewReward(title: "Movie night", icon: "film", stars: 20, child: eli))
        _ = try await core.addReward(NewReward(title: "Pancake Saturday", icon: "treat", stars: 15, child: nora))
        _ = try await core.addReward(NewReward(title: "A day at the zoo", icon: "park", stars: 60, child: nil))
        for d in 1...8 { _ = try? await core.seedTick(read, child: eli, on: today.adding(days: -d)) }
        for d in 1...9 { _ = try? await core.seedTick(bed, child: nora, on: today.adding(days: -d)) }

        // The groceries, the newest first, and three ticked off before (the chips).
        for t in ["Bread", "Eggs", "Yogurt"] {
            let item = try await core.addListItems([t], to: nil)
            _ = try await core.tickListItem(item.id, ticked: true)
        }
        _ = try await core.addListItems(["Cheddar", "Coffee", "Apples", "Dog food", "Whipped cream", "Pumpkin purée", "Pie crust", "Bananas", "Milk"], to: nil)
        let hardware = try await core.addList(name: "Hardware store", icon: "box").id
        _ = try await core.addListItems(["Picture hooks", "AA batteries", "Furnace filter"], to: hardware)
        let gran = try await core.addList(name: "Packing for Gran's", icon: "bag").id
        _ = try await core.addListItems(["Phone chargers", "Board games", "Toothbrushes", "Pajamas"], to: gran)
        _ = try? await core.sync()
        await store.noteChanged()
    }
}
#endif
