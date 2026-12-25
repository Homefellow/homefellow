import Foundation

// Today's preview fixtures and answers (Core/Preview/PreviewRunner.swift, `PreviewArea`). The Riveras' preview has
// no calendars connected (the first day after setup) and answers a to-do's sheet from its list.
enum TodayPreview: PreviewArea {
    static func add(to riveras: PreviewRiveras) {
        // The calendar's own notes on the dentist, as Apple Calendar keeps them.
        if let i = riveras.events.firstIndex(where: { $0.title == "Dentist" }) {
            riveras.events[i].calendarNotes = "Bring the retainer case and the insurance form.\nRunning late? Call 555-0177.\nhttps://example.org/dr-lee"
        }
        // One of a child's own, for a child's device to show under What needs you.
        riveras.todos.append(DueTodo(id: "70d00000000000000000000000000009", title: "Pack swim bag", who: "5a1e0000000000000000000000000003",
                                     due: Day.today(in: riveras.zone), target: false, weekOf: nil, showsFrom: nil, showing: true, overdue: false,
                                     done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: []))
    }

    /// Debug: the preview answers as Eli's device (a child's), for the `today-child` place.
    #if DEBUG
    nonisolated(unsafe) static var asChild = UserDefaults.standard.string(forKey: "HFPlace") == "today-child"
    #else
    nonisolated(unsafe) static var asChild = false
    #endif

    static func answer(_ command: String, _ fields: [String: Any], _ riveras: PreviewRiveras) throws -> [String: Any]? {
        switch command {
        case "status" where asChild:
            return ["state": "member", "household": "40000000000000000000000000000001", "adult": false,
                    "device": "de000000000000000000000000000003", "person": "5a1e0000000000000000000000000003", "unsent": 0, "mailbox": NSNull()]
        case "skip", "set_todo_about", "change_todo":
            return riveras.done(fields["todo"] as? String ?? "")
        default:
            return nil
        }
    }
}
