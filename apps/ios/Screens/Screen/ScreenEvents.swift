import Foundation

/// The day grid can clip an overnight event and filter out people. Edit the full first
/// occurrence, including the exact rule and the revision the grown-up will approve.
struct ScreenEventReview: Equatable, Sendable {
    let view: EventView
    let original: ScreenEventDraft

    init?(_ view: EventView) {
        let item = view.item
        guard view.own, view.canChange, item.calendar == nil,
              !view.skipped, !item.gone, item.status != "cancelled",
              !view.editRevision.isEmpty, let title = item.title,
              let start = item.startTime, let end = item.endTime,
              item.repeats == (view.ownRepeat?.isEmpty == false) else { return nil }
        self.view = view
        let times: (DayMinute, DayMinute)
        switch (start, end) {
        case (.at(let s), .at(let e)) where !item.allDay:
            times = (DayMinute(s.hour, s.minute), DayMinute(e.hour, e.minute))
        case (.day, .day) where item.allDay:
            times = (DayMinute(9), DayMinute(10))
        default: return nil
        }
        original = ScreenEventDraft(title: title, day: start.day, allDay: item.allDay,
                                    start: times.0, end: times.1, place: item.place ?? "", whom: item.forWhom.map(\.entity))
    }

    func edit(_ draft: ScreenEventDraft, zone: TimeZone) throws -> OwnEventEdit {
        let new = try draft.event(keeping: self, zone: zone)
        return EventClock.update(view, new, repeats: nil, whom: Set(draft.whom))
    }
}

extension ScreenEventDraft {
    func times(keeping review: ScreenEventReview?) -> (starts: EventStart, ends: EventStart)? {
        let item = review?.view.item
        let extra = EventTimes.extraDays(starts: item?.startTime, ends: item?.endTime)
        return EventTimes.times(day: day, allDay: allDay, start: (start.minutes / 60, start.minutes % 60),
                                end: (end.minutes / 60, end.minutes % 60), extraDays: extra)
    }

    func lastDay(keeping review: ScreenEventReview?) -> Day? {
        guard let end = times(keeping: review)?.ends.day else { return nil }
        return allDay ? end.adding(days: -1) : end
    }

    func event(keeping review: ScreenEventReview? = nil, zone: TimeZone) throws -> NewEvent {
        guard let times = times(keeping: review) else {
            throw CoreRefusal(code: .unreadable, message: "Check the time.", mailboxSaid: nil, looksLike: nil)
        }
        let here = place.trimmingCharacters(in: .whitespacesAndNewlines)
        return NewEvent(title: title.trimmingCharacters(in: .whitespacesAndNewlines),
                        starts: times.starts, ends: times.ends, allDay: allDay, timeZone: zone.identifier,
                        repeats: review?.view.ownRepeat, place: here.isEmpty ? nil : here)
    }
}
