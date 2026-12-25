import EventKit
import Foundation

// The phone's calendars read and written through EventKit, off the main thread: everything here runs on the
// reader's own serial queue, so a long reading never stutters a screen and two never overlap.

/// EventKit, used from one serial queue only.
final class CalendarReader: @unchecked Sendable {
    /// Its own store; made again once access is given (a store made before sees no calendars).
    private var eventStore = EKEventStore()
    let queue = DispatchQueue(label: "org.homefellow.app.calendars", qos: .utility)

    /// Runs `work` on the reader's queue and hands back its result.
    func run<T: Sendable>(_ work: @escaping @Sendable (CalendarReader) -> T) async -> T {
        await withCheckedContinuation { done in queue.async { done.resume(returning: work(self)) } }
    }

    /// A fresh store, after access is given.
    func renew() { eventStore = EKEventStore() }

    /// Every calendar in a store, grouped by account as Apple Calendar groups them.
    static func list(_ eventStore: EKEventStore) -> [(account: String, calendars: [PhoneCalendar])] {
        let all = eventStore.calendars(for: .event).map {
            PhoneCalendar(key: $0.calendarIdentifier, name: $0.title, account: $0.source?.title ?? "On My \(PlatformDevice.word)",
                          colour: Self.hex($0.cgColor), canAdd: $0.allowsContentModifications)
        }
        let groups = Dictionary(grouping: all, by: \.account)
        return groups.keys.sorted().map { ($0, groups[$0]!.sorted { $0.name < $1.name }) }
    }

    /// The readings of one of this phone's calendars, or nil if it isn't on this phone any more.
    func readings(key: String, from first: Day, to last: Day, zone: TimeZone, busyOnly: Bool = false) -> [CalendarReading]? {
        Self.withReadAccess(status: { EKEventStore.authorizationStatus(for: .event) }) {
            guard let cal = eventStore.calendar(withIdentifier: key) else { return nil }
            return readings(cal, from: first, to: last, zone: zone, busyOnly: busyOnly)
        }
    }

    /// Losing access can produce an empty set of events. Do not let the core
    /// interpret that as a completed reading with all previous events gone.
    static func withReadAccess(
        status: () -> EKAuthorizationStatus, read: () -> [CalendarReading]?
    ) -> [CalendarReading]? {
        guard status() == .fullAccess, let result = read(), status() == .fullAccess else { return nil }
        return result
    }

    /// The most of an event's notes sent, in Unicode scalars: one more than the core keeps, so it can say they
    /// were cut (docs/formats.md section 12).
    static let maxNotes = 4_001
    /// The most JSON one part of a reading carries, in bytes: well under the core's 1 MiB a command.
    static let maxPartBytes = 512 * 1024

    /// An event's notes as sent: cut to `maxNotes`, `""` for none, and always `""` for a calendar shown as busy
    /// only, whose notes never leave the phone.
    static func notes(_ text: String?, busyOnly: Bool) -> String {
        guard !busyOnly, let text else { return "" }
        return String(String.UnicodeScalarView(text.unicodeScalars.prefix(maxNotes)))
    }

    /// Events split into parts of at most `maxBytes` of JSON each, in order; at least one part, empty or not.
    static func parts(_ events: [CalendarReading.Event], maxBytes: Int = maxPartBytes) -> [[CalendarReading.Event]] {
        var out: [[CalendarReading.Event]] = [[]]
        var size = 0
        for e in events {
            let n = (try? CoreJSON.encoder.encode(e).count) ?? maxBytes
            if size + n > maxBytes, !(out.last?.isEmpty ?? true) {
                out.append([])
                size = 0
            }
            out[out.count - 1].append(e)
            size += n + 1
        }
        return out
    }

    /// The calendar's name, for "Is this the same calendar?".
    func name(key: String) -> String? { eventStore.calendar(withIdentifier: key)?.title }

    /// years). Every part gives the pass's whole range; the last says so.
    private func readings(_ cal: EKCalendar, from first: Day, to last: Day, zone: TimeZone, busyOnly: Bool) -> [CalendarReading] {
        let start = first.start(in: zone), end = last.adding(days: 1).start(in: zone)
        let chunk: TimeInterval = 3.5 * 365 * 86_400
        var bounds: [(Date, Date)] = []
        var a = start
        while a < end {
            let b = min(end, a.addingTimeInterval(chunk))
            bounds.append((a, b))
            a = b
        }
        let pass = UUID().uuidString
        let calendar = CalendarReading.Calendar(key: cal.calendarIdentifier, name: cal.title, colour: Self.hex(cal.cgColor), account: cal.source?.title)
        // Each stretch of time, split again by size, so no part nears the core's limit on one command.
        let groups = bounds.flatMap { Self.parts(events(cal, from: $0.0, to: $0.1, busyOnly: busyOnly)) }
        return groups.enumerated().map { i, group in
            CalendarReading(calendar: calendar, from: first.description, to: last.description, fromAt: Moment(start).description,
                            toAt: Moment(end).description, permission: true, finished: true,
                            part: groups.count > 1 ? .init(pass: pass, last: i == groups.count - 1) : nil,
                            events: group)
        }
    }

    /// The events of one calendar overlapping a range: each series once (a changed occurrence belongs to its
    /// series), with every occurrence's original start.
    private func events(_ cal: EKCalendar, from start: Date, to end: Date, busyOnly: Bool) -> [CalendarReading.Event] {
        let found = eventStore.events(matching: eventStore.predicateForEvents(withStart: start, end: end, calendars: [cal]))
        var series: [String: (master: EKEvent, detached: [EKEvent], starts: [Date])] = [:]
        var order: [String] = []
        for e in found {
            let sid = Self.seriesId(e)
            if series[sid] == nil {
                let master = e.isDetached
                    ? eventStore.calendarItems(withExternalIdentifier: sid).compactMap { $0 as? EKEvent }.first { !$0.isDetached && $0.calendar == cal }
                    : eventStore.calendarItem(withIdentifier: e.calendarItemIdentifier) as? EKEvent
                series[sid] = (master ?? e, [], [])
                order.append(sid)
            }
            if e.isDetached { series[sid]?.detached.append(e) }
            // Every occurrence returned, by when it would originally have started.
            if let original = e.occurrenceDate { series[sid]?.starts.append(original) }
        }
        return order.compactMap { sid in
            guard let s = series[sid] else { return nil }
            return Self.event(s.master, sourceId: sid, detached: s.detached, starts: s.starts, busyOnly: busyOnly)
        }
    }

    static func event(_ e: EKEvent, sourceId: String, detached: [EKEvent], starts: [Date], busyOnly: Bool) -> CalendarReading.Event {
        // Every event has a zone: its own, or for an all-day or floating one the phone's.
        let zone = e.isAllDay ? TimeZone.current : (e.timeZone ?? TimeZone.current)
        var j = CalendarReading.Event(
            sourceId: sourceId,
            starts: Self.format(e.startDate, zone, e.isAllDay),
            ends: Self.end(e.endDate, start: e.startDate, zone, e.isAllDay),
            startsAt: Moment(e.startDate).description,
            endsAt: Moment(Self.endMoment(e.endDate, start: e.startDate, zone, e.isAllDay)).description,
            allDay: e.isAllDay,
            timeZone: zone.identifier)
        if !busyOnly {
            if let t = e.title, !t.trimmingCharacters(in: .whitespaces).isEmpty { j.title = t }
            if let l = e.location, !l.trimmingCharacters(in: .whitespaces).isEmpty { j.place = l }
        }
        j.notes = busyOnly ? "" : Self.notes(e.notes, busyOnly: false)
        if let u = e.url?.absoluteString { j.link = AppleChannel.current.eventLink(u, busyOnly: busyOnly) }
        if let m = e.lastModifiedDate { j.changedAt = Moment(m).description }
        if e.status == .canceled { j.cancelled = true }
        if let rule = e.recurrenceRules?.first {
            j.repeats = Self.pattern(rule)
            j.occurrenceStarts = Array(Set(starts.map { Moment($0).description })).sorted()
            var seen = Set<String>()
            j.occurrences = detached.compactMap { d in
                guard let original = d.occurrenceDate else { return nil }
                let key = Self.format(original, zone, e.isAllDay)
                guard seen.insert(key).inserted else { return nil }
                var o = CalendarReading.Occurrence(originalStart: key)
                let starts = Self.format(d.startDate, zone, e.isAllDay)
                if starts != key || d.endDate != e.endDate {
                    o.starts = starts
                    o.ends = Self.end(d.endDate, start: d.startDate, zone, e.isAllDay)
                }
                if !busyOnly {
                    if d.title != e.title, let t = d.title, !t.isEmpty { o.title = t }
                    if d.location != e.location, let l = d.location, !l.isEmpty { o.place = l }
                }
                o.notes = busyOnly ? "" : Self.notes(d.notes != e.notes ? d.notes : nil, busyOnly: false)
                return o
            }
        }
        return j
    }


    // MARK: Writing events added in Homefellow

    /// Writes one event (unless one already carries its link) and returns the calendar's own id for it.
    func write(_ w: EventToWrite) throws -> String {
        let allDay = w.allDay ?? false
        // EventKit keeps an all-day event in the phone's own zone: written there, it lands on its own day wherever
        // the phone is. A timed one keeps its zone.
        let zone = allDay ? .current : (w.timeZone.flatMap(TimeZone.init(identifier:)) ?? .current)
        guard let startsText = w.starts, let endsText = w.ends, let starts = Self.parse(startsText, zone), let endsAt = Self.parse(endsText, zone) else {
            throw CocoaError(.coderInvalidValue)
        }
        guard let cal = eventStore.calendar(withIdentifier: w.calendarKey) else { throw CocoaError(.fileNoSuchFile) }
        let link = AppleChannel.current.eventURL(w.link)
        if let existing = find(link: link, in: cal, around: starts) { return Self.sourceId(existing) }
        let e = EKEvent(eventStore: eventStore)
        e.calendar = cal
        e.title = w.title
        e.location = w.place
        e.isAllDay = allDay
        e.startDate = starts
        // EventKit ends an all-day event on its last day; the core's end is the day after.
        e.endDate = allDay ? endsAt.addingTimeInterval(-1) : endsAt
        e.timeZone = allDay ? nil : zone
        if let pattern = w.repeats, let rule = Self.rule(pattern) { e.recurrenceRules = [rule] }
        e.url = URL(string: link)
        try eventStore.save(e, span: .thisEvent, commit: true)
        return Self.sourceId(e)
    }

    /// An event already carrying the link, in the calendar being written to only: never a calendar the person
    /// hasn't switched on.
    private func find(link: String, in cal: EKCalendar, around: Date) -> EKEvent? {
        let a = around.addingTimeInterval(-366 * 86_400), b = around.addingTimeInterval(366 * 86_400)
        return eventStore.events(matching: eventStore.predicateForEvents(withStart: a, end: b, calendars: [cal])).first { $0.url?.absoluteString == link }
    }


    // MARK: Times as the core writes them

    // MARK: Times as the core writes them

    static func sourceId(_ e: EKEvent) -> String { e.calendarItemExternalIdentifier ?? e.calendarItemIdentifier }

    /// The calendar's own id for the series an event belongs to: a changed occurrence's is the series' with
    /// "/RID=<n>" after it.
    static func seriesId(_ e: EKEvent) -> String {
        let id = sourceId(e)
        return id.components(separatedBy: "/RID=").first ?? id
    }

    static func format(_ date: Date, _ zone: TimeZone, _ allDay: Bool) -> String {
        allDay ? Day(date, in: zone).description : WallTime(date, in: zone).description
    }

    static func end(_ date: Date, start: Date, _ zone: TimeZone, _ allDay: Bool) -> String {
        guard allDay else { return format(max(date, start), zone, false) }
        return Day(max(date, start), in: zone).adding(days: 1).description
    }

    static func endMoment(_ date: Date, start: Date, _ zone: TimeZone, _ allDay: Bool) -> Date {
        guard allDay else { return max(date, start) }
        return Day(max(date, start), in: zone).adding(days: 1).start(in: zone)
    }

    static func parse(_ text: String, _ zone: TimeZone) -> Date? {
        switch EventStart(text) {
        case .day(let d): d.start(in: zone)
        case .at(let w): w.date(in: zone)
        case nil: nil
        }
    }

    static func hex(_ color: CGColor?) -> String? {
        guard let srgb = CGColorSpace(name: CGColorSpace.sRGB),
              let c = color?.converted(to: srgb, intent: .defaultIntent, options: nil),
              let comps = c.components, comps.count >= 3 else { return nil }
        return String(format: "#%02X%02X%02X", Int(comps[0] * 255), Int(comps[1] * 255), Int(comps[2] * 255))
    }

    private static let dayNames = ["", "SU", "MO", "TU", "WE", "TH", "FR", "SA"]

    private static let untilFormat: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "yyyyMMdd'T'HHmmss'Z'"
        f.timeZone = .gmt
        f.locale = Locale(identifier: "en_US_POSIX")
        return f
    }()

    /// RFC 5545 date-only `UNTIL=YYYYMMDD` (emitted by Android CalendarProvider for all-day recurring events).
    private static let untilDateOnlyFormat: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "yyyyMMdd"
        f.timeZone = .gmt
        f.locale = Locale(identifier: "en_US_POSIX")
        return f
    }()

    /// The whole repeat pattern in the calendar standard's form, every part EventKit holds, so nothing the core
    /// might understand is dropped: FREQ, INTERVAL, BYDAY (with positions), BYMONTHDAY, BYMONTH, BYWEEKNO,
    /// BYYEARDAY, BYSETPOS, WKST, and COUNT or UNTIL.
    static func pattern(_ r: EKRecurrenceRule) -> String {
        var parts: [String] = []
        switch r.frequency {
        case .daily: parts.append("FREQ=DAILY")
        case .weekly: parts.append("FREQ=WEEKLY")
        case .monthly: parts.append("FREQ=MONTHLY")
        case .yearly: parts.append("FREQ=YEARLY")
        @unknown default: parts.append("FREQ=DAILY")
        }
        if r.interval > 1 { parts.append("INTERVAL=\(r.interval)") }
        let list = { (n: [NSNumber]?) in n.flatMap { $0.isEmpty ? nil : $0.map(\.stringValue).joined(separator: ",") } }
        if let days = r.daysOfTheWeek, !days.isEmpty {
            parts.append("BYDAY=" + days.map { ($0.weekNumber != 0 ? "\($0.weekNumber)" : "") + dayNames[$0.dayOfTheWeek.rawValue] }.joined(separator: ","))
        }
        if let s = list(r.daysOfTheMonth) { parts.append("BYMONTHDAY=" + s) }
        if let s = list(r.monthsOfTheYear) { parts.append("BYMONTH=" + s) }
        if let s = list(r.weeksOfTheYear) { parts.append("BYWEEKNO=" + s) }
        if let s = list(r.daysOfTheYear) { parts.append("BYYEARDAY=" + s) }
        if let s = list(r.setPositions) { parts.append("BYSETPOS=" + s) }
        if r.firstDayOfTheWeek != 0, r.firstDayOfTheWeek < dayNames.count { parts.append("WKST=" + dayNames[r.firstDayOfTheWeek]) }
        if let end = r.recurrenceEnd {
            if let d = end.endDate { parts.append("UNTIL=" + untilFormat.string(from: d)) } else if end.occurrenceCount > 0 { parts.append("COUNT=\(end.occurrenceCount)") }
        }
        return parts.joined(separator: ";")
    }

    /// A repeat pattern as EventKit takes it; nil for one it can't hold.
    static func rule(_ pattern: String) -> EKRecurrenceRule? {
        var parts: [String: String] = [:]
        for p in pattern.split(separator: ";") {
            let kv = p.split(separator: "=", maxSplits: 1).map(String.init)
            guard kv.count == 2 else { return nil }
            parts[kv[0]] = kv[1]
        }
        let freq: EKRecurrenceFrequency
        switch parts["FREQ"] {
        case "DAILY": freq = .daily
        case "WEEKLY": freq = .weekly
        case "MONTHLY": freq = .monthly
        case "YEARLY": freq = .yearly
        default: return nil
        }
        let names = ["SU": EKWeekday.sunday, "MO": .monday, "TU": .tuesday, "WE": .wednesday, "TH": .thursday, "FR": .friday, "SA": .saturday]
        let days: [EKRecurrenceDayOfWeek]? = parts["BYDAY"].map { list in
            list.split(separator: ",").compactMap { d in
                let s = String(d)
                guard s.count >= 2, let day = names[String(s.suffix(2))] else { return nil }
                let n = Int(s.dropLast(2)) ?? 0
                return n == 0 ? EKRecurrenceDayOfWeek(day) : EKRecurrenceDayOfWeek(day, weekNumber: n)
            }
        }
        let numbers = { (key: String) -> [NSNumber]? in parts[key].map { $0.split(separator: ",").compactMap { Int($0) }.map { NSNumber(value: $0) } } }
        var end: EKRecurrenceEnd?
        if let c = parts["COUNT"].flatMap(Int.init) {
            end = EKRecurrenceEnd(occurrenceCount: c)
        } else if let u = parts["UNTIL"] {
            let parsed = untilFormat.date(from: u)
                ?? untilDateOnlyFormat.date(from: u).map { $0.addingTimeInterval(86_399) }
            guard let d = parsed else { return nil }
            end = EKRecurrenceEnd(end: d)
        }
        return EKRecurrenceRule(recurrenceWith: freq, interval: parts["INTERVAL"].flatMap(Int.init) ?? 1, daysOfTheWeek: days,
                                daysOfTheMonth: numbers("BYMONTHDAY"), monthsOfTheYear: numbers("BYMONTH"),
                                weeksOfTheYear: numbers("BYWEEKNO"), daysOfTheYear: numbers("BYYEARDAY"), setPositions: numbers("BYSETPOS"), end: end)
    }
}
