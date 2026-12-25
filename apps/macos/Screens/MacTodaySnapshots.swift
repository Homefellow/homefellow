import AppKit
import SwiftUI

extension View {
    /// Notes this view's frame in the window under `name` during a debug build's walk-through; nothing otherwise.
    @ViewBuilder
    func macSnapshotTarget(_ name: String) -> some View {
        #if DEBUG
        if MacSnapshotTargets.walking {
            onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { MacSnapshotTargets.frames[name] = $0 }
        } else {
            self
        }
        #else
        self
        #endif
    }
}

#if DEBUG
/// Where the walk-through's real clicks land: each row marked with `.macSnapshotTarget(_:)` notes its frame in the
/// window (from its top-left), so the walk clicks the row itself and the popover hangs from it, as when a person
/// clicks. Noted only during a walk-through (`-HFMacSnapshotDir`).
@MainActor
enum MacSnapshotTargets {
    static let walking = UserDefaults.standard.string(forKey: "HFMacSnapshotDir") != nil
    static var frames: [String: CGRect] = [:]

    /// A target's frame in the window's points from its top-left. A place's frames are noted in its own column's
    /// space, which starts after the sidebar: shifted by where the place (`detail`) sits at the window's trailing edge.
    static func inWindow(_ name: String, _ window: NSWindow) -> CGRect? {
        guard let frame = frames[name] else { return nil }
        guard let detail = frames["detail"] else { return frame }
        return frame.offsetBy(dx: window.frame.width - detail.width - detail.minX, dy: 0)
    }
}

/// Today's and the Calendar's screens for the walk-through (`-HFMacSnapshotExtras 1`): All to-dos, the Calendar's
/// day, week and month, a to-do's sheet, an event's sheet (one from a calendar, one kept in Homefellow, a busy one),
/// New event, Edit event, New to-do with each When? choice open, and the calendar sheet, drawn from what the preview
/// home holds.
@MainActor
enum MacTodaySnapshots {
    /// The preview home answers no to-do's sheet, so one is made from what Today lists.
    @MainActor
    static func standIn(_ todo: DueTodo, store: HomeStore) -> TodoSheet {
        TodoSheet(
            id: todo.id, title: todo.title, note: nil, who: todo.who, status: "open", showsBefore: nil, gone: false,
            timing: todo.repeatsEvery.map { Timing.repeats(every: $0, firstDue: nil) } ?? todo.due.map { Timing.on(due: $0) } ?? Timing.none,
            appointment: nil, about: todo.about, addedBy: store.me, due: todo,
            ticks: [Tick(id: "preview-tick", on: store.today.adding(days: -56), by: store.me, skipped: false)]
        )
    }

    static func capture(store: HomeStore, router: MacRouter, snapshot: (String, CGSize?, AnyView) async -> Void) async {
        let model = TodayModel.shared
        await model.load(store)
        let wide = CGSize(width: 990, height: 760)

        for night in [false, true] {
            let fixture = WeatherForecast.preview(day: store.today, zone: store.zone, night: night)
            let forecast = MacWeatherPopover(forecast: fixture, today: store.today, zone: store.zone,
                                             canOpenSettings: true, onChangeTown: {})
            await snapshot(night ? "weather-night" : "weather-day", nil, AnyView(forecast))
        }

        let all = MacRouter()
        all.todayAllTodos = true
        await snapshot("today-all-todos", wide, AnyView(MacTodayView(store: store, router: all)))

        for mode in MacCalendarMode.allCases {
            let r = MacRouter()
            r.calendarMode = mode
            // A day with something on, for the day's page.
            r.calendarDay = mode == .day ? (model.agendaDays.first { !$0.items.isEmpty }?.day ?? store.today) : store.today
            await snapshot("calendar-\(mode.rawValue.lowercased())", wide, AnyView(MacCalendarView(store: store, router: r)))
        }
        let empty = MacRouter()
        empty.calendarMode = .day
        empty.calendarDay = store.today.adding(days: 300)
        await snapshot("calendar-day-empty", wide, AnyView(MacCalendarView(store: store, router: empty)))

        await snapshot("sheet-new-event", nil, AnyView(MacEventEditorSheet(store: store, router: router, initialDay: store.today, editing: nil)))
        await snapshot("sheet-new-todo", nil, AnyView(MacTodoEditorSheet(store: store, router: router, initialAbout: nil)))
        await snapshot("sheet-calendars", nil, AnyView(MacCalendarsSheet(store: store, router: router)))

        let todos = model.todos.filter { $0.open && !$0.done }
        if let todo = todos.first(where: \.repeats) ?? todos.first {
            let standIn = Self.standIn(todo, store: store)
            await snapshot("sheet-todo", nil, AnyView(MacTodoDetailSheet(todoID: todo.id, store: store, router: router, standIn: standIn)))
            await snapshot("sheet-edit-todo", nil, AnyView(MacTodoEditorSheet(store: store, router: router, initialAbout: nil, editing: standIn)))
        }

        let items = model.items.filter { ($0.startTime?.day ?? store.today) >= store.today }
        let picks: [(String, AgendaItem?)] = [
            ("event", items.first { !$0.isBusyOnly && !$0.isHomefellows }),
            ("event-own", items.first(where: \.isHomefellows)),
            ("event-busy", items.first(where: \.isBusyOnly)),
        ]
        for (name, item) in picks {
            guard let item else { continue }
            // The preview home answers no single event either: its sheet is drawn from the agenda's own item.
            let view = EventView(editRevision: "preview", item: item, skipped: false, own: item.isHomefellows, canChange: true, addedBy: nil, addedAt: nil, calendarKey: nil, sourceId: nil)
            await snapshot("sheet-\(name)", nil, AnyView(MacEventSheet(event: item.event, occurrence: item.occurrence, store: store, router: router, standIn: view)))
            if view.own {
                await snapshot("sheet-edit-event", nil, AnyView(MacEventEditorSheet(store: store, router: router, initialDay: item.startTime?.day ?? store.today, editing: view)))
            }
        }
        if let event = items.first(where: { !$0.isBusyOnly }) {
            await snapshot("sheet-new-todo-before-event", nil, AnyView(MacTodoEditorSheet(store: store, router: router, initialAbout: nil, beforeEvent: event.event, occurrence: event.occurrence)))
        }
        await snapshot("sheet-new-todo-on-day", nil, AnyView(MacTodoEditorSheet(store: store, router: router, initialAbout: nil, day: store.today.adding(days: 3))))
    }
}
#endif
