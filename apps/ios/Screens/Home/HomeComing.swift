import Foundation

// A page's "Coming up" (docs/app.md section 15): the next events for someone or something, the to-dos about it and
// a person's own birthday, soonest first; the first is the next thing under the name, three more shown and the rest
// behind See all. Plain functions, checked in HomeLogicTests.swift.

/// One thing coming up on a page.
enum HomeComingItem: Hashable, Identifiable {
    case event(Occurrence)
    case todo(DueTodo)
    /// A person's own birthday, from their birthday.
    case birthday(PageBirthday)

    var id: String {
        switch self {
        case .event(let o): "e:" + o.event + (o.originalStart?.description ?? o.day.description)
        case .todo(let t): "t:" + t.id
        case .birthday(let b): "b:" + b.day.description
        }
    }

    /// The day it's on or due; a to-do with none goes last.
    var day: Day? {
        switch self {
        case .event(let o): o.day
        case .todo(let t): t.due ?? t.weekOf
        case .birthday(let b): b.day
        }
    }
}

enum HomeComing {
    /// Events and open to-dos, soonest first; on the same day an event before a to-do; undated to-dos last.
    static func items(events: [Occurrence], todos: [DueTodo], extra: [HomeComingItem] = []) -> [HomeComingItem] {
        let all = events.map(HomeComingItem.event) + extra + todos.filter { $0.open && !$0.done }.map(HomeComingItem.todo)
        return all.enumerated().sorted { a, b in
            switch (a.element.day, b.element.day) {
            case let (x?, y?) where x != y: return x < y
            case (nil, _?): return false
            case (_?, nil): return true
            default:
                let ae = if case .todo = a.element { 1 } else { 0 }
                let be = if case .todo = b.element { 1 } else { 0 }
                return ae != be ? ae < be : a.offset < b.offset
            }
        }.map(\.element)
    }

    /// An event's when: "Today, 9 am", "Thursday, November 26, 4:30 pm", "Saturday, November 28" for all day.
    static func when(_ o: Occurrence, today: Day) -> String {
        let day = Wording.dayHeading(o.day, today: today)
        guard !o.allDay, case .at(let w) = o.starts else { return day }
        return "\(day), \(Wording.clock(w, inRange: true))"
    }
}
