import Foundation

/// The in-memory Riveras have no calendar provider. Show the edited occurrence and its receipt.
/// Recurrence expansion, delivery across devices and access checks are exercised with the real core.
final class PreviewEvents {
    private var revisions: [RowID: String] = [:]
    private var booked: [RowID: RowID] = [:]
    private var undo: [EntryID: (PreviewRiveras) -> Void] = [:]

    func answer(_ command: String, _ fields: [String: Any], _ home: PreviewRiveras) throws -> [String: Any]? {
        let event = fields["event"] as? String
        switch command {
        case "todo":
            guard let id = fields["todo"] as? String, let t = home.todos.first(where: { $0.id == id }) else { return nil }
            let timing: Timing = t.repeats ? .repeats(every: Length(8, .weeks)!, firstDue: nil) : t.due.map { .on(due: $0) } ?? .none
            let sheet = TodoSheet(id: id, title: t.title, note: nil, who: t.who, status: "open", showsBefore: Length(1, .weeks), gone: false,
                                  timing: timing, appointment: booked[id], about: t.about, addedBy: home.sam, due: t, ticks: [],
                                  editRevision: revisions[id] ?? "preview")
            return ["todo": try home.encode(sheet)]
        case "event":
            guard let item = home.events.first(where: { $0.event == event }) else { throw PreviewRefusal(code: "not_there") }
            let view = EventView(editRevision: revisions[item.event] ?? "preview", item: item, skipped: false,
                                 own: item.isHomefellows, canChange: item.isHomefellows && item.madeBy == nil,
                                 addedBy: nil, addedAt: nil, calendarKey: nil, sourceId: nil)
            return ["event": try home.encode(view)]
        case "event_todos": return ["todos": []]
        case "calendar_writes": return ["writes": []]
        case "undo":
            if let entry = fields["entry"] as? String { undo.removeValue(forKey: entry)?(home) }
            return nil
        case "add_event", "change_own_event", "remove_own_event", "set_event_whom", "set_event_note", "set_event_kind", "tie_appointment":
            break
        default: return nil
        }
        let new = command == "add_event"
        let tie = command == "tie_appointment"
        let link = tie ? fields : fields["booking"] as? [String: Any]
        let todo = link?["todo"] as? String
        let id = new ? UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased() : event
        guard let id, let entry = home.done(id)["entry"] as? String else { throw PreviewRefusal(code: "bad_argument") }
        let before = home.events.first { $0.event == id }
        guard new || before != nil else { throw PreviewRefusal(code: "not_there") }
        let prior = revisions[id]
        let oldLink = todo.flatMap { booked[$0] }
        let oldRound = todo.flatMap { revisions[$0] }
        if let review = (link ?? fields)["revision"] as? String, review != ((link == nil ? prior : oldRound) ?? "preview") {
            throw PreviewRefusal(code: "record_changed")
        }
        if !tie {
            if command == "remove_own_event" {
                home.events.removeAll { $0.event == id }
            } else {
                let changed = try occurrence(id, before, fields, home)
                if let index = home.events.firstIndex(where: { $0.event == id }) { home.events[index] = changed }
                else { home.events.append(changed) }
            }
            revisions[id] = entry
        }
        if let todo { booked[todo] = id; revisions[todo] = entry }
        undo[entry] = { [weak self] riveras in
            if self?.revisions[id] == entry {
                riveras.events.removeAll { $0.event == id }
                if let before { riveras.events.append(before) }
                self?.revisions[id] = prior
            }
            if let todo, self?.revisions[todo] == entry {
                self?.booked[todo] = oldLink
                self?.revisions[todo] = oldRound
            }
        }
        if new { return ["event": id, "entry": entry, "write": NSNull()] }
        return ["id": tie ? todo ?? "" : id, "entry": entry]
    }

    private func occurrence(_ id: RowID, _ old: AgendaItem?, _ fields: [String: Any], _ home: PreviewRiveras) throws -> AgendaItem {
        let change = fields["change"] as? [String: Any] ?? fields
        let time = change["time"] as? [String: Any] ?? change
        func instant(_ value: EventStart) -> Moment {
            switch value {
            case .day(let day): Moment(day.start(in: home.zone))
            case .at(let wall): Moment(wall.date(in: home.zone))
            }
        }
        guard let start = (time["starts"] as? String).flatMap(EventStart.init) ?? old?.startTime,
              let end = (time["ends"] as? String).flatMap(EventStart.init) ?? old?.endTime else {
            throw PreviewRefusal(code: "bad_event_time")
        }
        var people = old?.forWhom ?? []
        if let ids = fields["for"] as? [String] {
            let names = home.people + home.animals + home.vehicles + home.appliances + home.providers
            people = ids.map { id in Whom(entity: id, name: names.first { $0.id == id }?.name) }
        }
        func text(_ key: String, _ previous: String?) -> String? {
            change[key] == nil ? previous : change[key] as? String
        }
        var item = AgendaItem(event: id, occurrence: old?.occurrence, startsAt: instant(start), endsAt: instant(end),
                              starts: start.description, ends: end.description, allDay: time["all_day"] as? Bool ?? old?.allDay ?? false,
                              title: text("title", old?.title), place: text("place", old?.place), calendar: old?.calendar,
                              forWhom: people, note: text("note", old?.note), kind: text("kind", old?.kind),
                              status: old?.status, gone: false, madeBy: old?.madeBy,
                              repeats: time["repeats"] == nil ? old?.repeats ?? false : time["repeats"] is String,
                              moved: false, zoneNotKnown: nil)
        item.calendarNotes = old?.calendarNotes
        item.calendarNotesCut = old?.calendarNotesCut
        return item
    }
}
