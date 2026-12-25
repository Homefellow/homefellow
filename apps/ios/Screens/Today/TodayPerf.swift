#if DEBUG
import SwiftUI
import UIKit

// Debug builds only: a household the size of a real one, to measure Today against with the frame's meter
// (Design/FrameMeter.swift). `-HFPlace perf-seed` (after the Riveras are set up) adds four calendars of about 2,000
// events, 60 of them weekly, notes on many, 40 to-dos and two more people with pictures.

/// A household the size of a real one, added to the Riveras through the real core.
@MainActor
enum PerfSeed {
    static func run(_ store: HomeStore) async {
        let zone = store.zone
        let today = store.today
        let first = today.adding(days: -31), last = today.adding(days: 365)
        let titles = ["Swim practice", "Dentist", "Soccer", "Piano", "Book club", "Parent evening", "Groceries", "Vet", "Haircut", "Dinner out",
                      "Gym", "Work call", "School trip", "Birthday party", "Recital", "Oil change", "Pick-up", "Team meeting", "Ballet", "Library"]
        let places = ["Riverside field", "Dr. Lee, 214 Alder St", "Lincoln Elementary", "Eastside Aquatic Center", "Clip Joint Barbers", nil, nil]
        var n = 0
        for (c, name) in ["Family", "Kids", "Work", "School"].enumerated() {
            var events: [CalendarReading.Event] = []
            // About 500 single events a calendar, spread over the year read.
            for i in 0..<500 {
                n += 1
                let d = first.adding(days: (i * 7 + c * 3) % 396)
                let h = 7 + (i * 5 + c) % 13, m = (i % 4) * 15
                guard let s = WallTime(day: d, hour: h, minute: m) else { continue }
                let e = WallTime(s.date(in: zone).addingTimeInterval(TimeInterval(30 + (i % 4) * 30) * 60), in: zone)
                var ev = CalendarReading.Event(sourceId: "perf-\(c)-\(i)", title: titles[(i + c) % titles.count], starts: s.description, ends: e.description,
                                               startsAt: Moment(s.date(in: zone)).description, endsAt: Moment(e.date(in: zone)).description,
                                               allDay: false, timeZone: zone.identifier, place: places[i % places.count])
                if i % 3 == 0 { ev.notes = "Bring the insurance card and the forms.\nCall 555-0177 if running late.\nCode for the gate: 4417." }
                events.append(ev)
            }
            // 15 weekly events a calendar, 60 in all.
            for w in 0..<15 {
                let d = first.adding(days: w % 7)
                let h = 15 + w % 5
                guard let s = WallTime(day: d, hour: h, minute: 0) else { continue }
                let e = WallTime(s.date(in: zone).addingTimeInterval(3600), in: zone)
                var ev = CalendarReading.Event(sourceId: "perf-\(c)-w\(w)", title: titles[(w * 3 + c) % titles.count] + " (weekly)",
                                               starts: s.description, ends: e.description, startsAt: Moment(s.date(in: zone)).description,
                                               endsAt: Moment(e.date(in: zone)).description, allDay: false, timeZone: zone.identifier,
                                               place: places[w % places.count])
                ev.repeats = "FREQ=WEEKLY"
                ev.occurrenceStarts = stride(from: 0, through: 395, by: 7).compactMap { k in
                    WallTime(day: d.adding(days: k), hour: h, minute: 0).map { Moment($0.date(in: zone)).description }
                }
                if w % 2 == 0 { ev.notes = "Goggles and towel. Locker code 4417." }
                events.append(ev)
            }
            let reading = CalendarReading(calendar: .init(key: "perf-cal-\(c)", name: name, colour: ["#3F8A4E", "#E07A2E", "#7A4FB0", "#2E7BE0"][c],
                                                          account: "iCloud"),
                                          from: first.description, to: last.description, fromAt: Moment(first.start(in: zone)).description,
                                          toAt: Moment(last.adding(days: 1).start(in: zone)).description, permission: true, finished: true, events: events)
            _ = try? await store.read { try await $0.takeCalendarReading(reading) }
        }
        // Two more people with pictures, and 40 to-dos.
        for (name, face) in [("Ada", "person-12"), ("Gran", "person-30")] {
            _ = try? await store.read { try await $0.addEntity(NewEntity(name: name, picture: face, fields: .person(PersonFields(role: .set("adult"), livesHere: .set(true))))) }
        }
        for i in 0..<40 {
            let timing: Timing = i % 4 == 0 ? .none : .on(due: today.adding(days: i % 30))
            _ = try? await store.read { try await $0.addTodo(NewTodo(title: "Perf to-do \(i + 1)", timing: timing)) }
        }
        await store.noteChanged()
    }
}
#endif
