import SwiftUI

// Today's places to look at (App/Places.swift), for the harness's screenshots: `-HFPlace <name>`. Places that need
// a real event or to-do wait for Today's first read, then open it by its title. The `flow-` places drive a step the
// way a tap would (there's no tapping in the harness), so its result can be looked at.
enum TodayPlaces: PlaceArea {
    static let names = ["today", "today-child", "today-agenda", "today-week", "today-month", "today-scrolled", "today-later", "todos", "day", "day-today", "event", "event-own",
                        "event-busy", "newevent", "newevent-day", "newevent-birthday", "newtodo", "newtodo-repeat", "newtodo-before", "todo", "todo-repeat",
                        "booking", "flow-rounds", "flow-arrive", "perf-seed", "flow-done", "flow-added", "flow-skip", "calendar-place"]

    static func open(_ name: String, router: Router) -> Bool {
        guard names.contains(name) else { return false }
        router.place = .today
        let today = Day.today(in: TimeZone(identifier: "America/Chicago") ?? .current)
        switch name {
        case "today": break
        // The iPad's wide shell: Calendar, a place in the sidebar (App/WideShell.swift).
        case "calendar-place": router.place = .calendar
        // With -HFPreview YES: Today as Eli's device sees it.
        case "today-child": TodayPreview.asChild = true
        case "today-agenda", "today-week", "today-month", "today-scrolled", "today-later":
            router.place = .calendar
            router.calendarPosition.view = name == "today-week" ? .week : name == "today-month" ? .month : .agenda
            if name == "today-scrolled" { TodayLook.scrollTo = today.adding(days: 3) }
            if name == "today-later" { TodayLook.scrollTo = today.adding(days: 21) }
        case "todos": router.todayPath.append(TodosRoute())
        case "day": router.todayPath.append(DayRoute(day: today.adding(days: 3)))
        case "day-today": router.todayPath.append(DayRoute(day: today))
        case "newevent": router.sheet = .newEvent(day: nil)
        case "newevent-day": router.sheet = .newEvent(day: today.adding(days: 2))
        // The seed's Nora has her birthday five days on: for adding the calendar's own on that day.
        case "newevent-birthday": router.sheet = .newEvent(day: today.adding(days: 5))
        case "newtodo": router.sheet = .newTodo(beforeEvent: nil)
        case "newtodo-repeat": TodayLook.newTodoKind = .repeats; router.sheet = .newTodo(beforeEvent: nil)
        default:
            Task { @MainActor in await later(name, router: router) }
        }
        return true
    }

    /// The places that need Today's read first.
    @MainActor
    private static func later(_ name: String, router: Router) async {
        #if DEBUG
        PlaceMark.opening += 1
        defer { PlaceMark.opening -= 1 }
        #endif
        let model = TodayModel.shared
        for _ in 0..<100 where !model.loaded { try? await Task.sleep(for: .milliseconds(100)) }
        func event(_ title: String?) -> AgendaItem? { model.items.first { title == nil ? $0.isBusyOnly : $0.title == title } }
        func todo(_ title: String) -> DueTodo? { model.todos.first { $0.title == title } }
        switch name {
        case "event": if let e = event("Dentist") { router.sheet = .event(e.event, occurrence: e.occurrence) }
        case "event-own": if let e = event("Biscuit's grooming") { router.sheet = .event(e.event, occurrence: e.occurrence) }
        case "event-busy": if let e = event(nil) ?? event("Soccer") { router.sheet = .event(e.event, occurrence: e.occurrence) }
        case "newtodo-before": if let e = event("Dinner with Gran") { router.sheet = .newTodo(beforeEvent: e.event) }
        case "todo": if let t = todo("Book Biscuit's grooming") { router.sheet = .todo(t.id) }
        case "todo-repeat": if let t = todo("Take Biscuit to the groomer") { router.sheet = .todo(t.id) }
        #if DEBUG
        case "perf-seed":
            // A real-size household on top of the Riveras (TodayPerf.swift).
            guard let store = TodayLook.store else { return }
            await PerfSeed.run(store)
            if let support = try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true) {
                try? Data().write(to: support.appendingPathComponent("perf-seeded"))
            }
        #endif
        case "flow-arrive":
            // As if another phone added a to-do: saved straight into the core, then published as a round would be.
            guard let store = TodayLook.store else { return }
            try? await Task.sleep(for: .seconds(2))
            _ = try? await store.read { try await $0.addTodo(NewTodo(title: "Book the boiler service", timing: .on(due: store.today))) }
            await store.noteChanged()
        case "flow-rounds":
            // As if keeping in step brought something every two seconds for half a minute, with a to-do's sheet
            // open: for checking a round never closes a sheet or loses what's typed in it.
            if let t = todo("Book Biscuit's grooming") { router.sheet = .todo(t.id) }
            if let store = TodayLook.store {
                Task { @MainActor in
                    for _ in 0..<15 {
                        try? await Task.sleep(for: .seconds(2))
                        await store.noteChanged()
                    }
                }
            }
        case "booking":
            if let t = todo("Take Biscuit to the groomer") { TodayLook.openBooking = true; router.sheet = .todo(t.id) }
        case "flow-done":
            // Done on the first of What needs you: the note "Done" with Undo.
            try? await Task.sleep(for: .milliseconds(600))
            if let t = todo("Pack Eli's swim bag"), let store = TodayLook.store { await model.done(t, store: store, router: router) }
        case "flow-skip":
            try? await Task.sleep(for: .milliseconds(600))
            if let t = todo("Take Biscuit to the groomer"), let store = TodayLook.store { await model.skip(t, store: store, router: router) }
        case "flow-added":
            // An event added as New event adds one: Today scrolls to it, it flashes, "Added to Thursday".
            guard let store = TodayLook.store else { return }
            let day = store.today.adding(days: 2)
            let new = NewEvent(title: "Haircut", starts: .at(WallTime(day: day, hour: 15, minute: 0)!), ends: .at(WallTime(day: day, hour: 15, minute: 30)!),
                               allDay: false, timeZone: nil, repeats: nil, place: nil)
            if let added = try? await store.change({ try await $0.addEvent(new) }) {
                model.added(added.event, day: day)
                router.show("Added to \(TodayWords.dayName(day, today: store.today))", undo: { await store.undo(added.entry) })
            }
        default: break
        }
    }
}

/// Debug places' hooks into Today's own state (a place opens before Today exists).
@MainActor
enum TodayLook {
    static var scrollTo: Day?
    static var newTodoKind: NewTodoSheet.WhenKind?
    static var openBooking = false
    /// The store, for flows; Today sets it when it appears.
    static weak var store: HomeStore?
}
