import EventKit
import XCTest
@testable import Homefellow

/// What the phone's calendar reader sends the core: notes cut to the limit, none from a busy-only calendar, and a
/// big calendar in parts small enough for the core's door.
final class CalendarReaderTests: XCTestCase {
    private func event(_ i: Int, notes: String) -> CalendarReading.Event {
        var e = CalendarReading.Event(sourceId: "EK-\(i)", starts: "2026-12-01T09:00", ends: "2026-12-01T09:30",
                                      startsAt: "2026-12-01T15:00:00.000Z", endsAt: "2026-12-01T15:30:00.000Z", allDay: false)
        e.title = "Meeting \(i)"
        e.notes = notes
        return e
    }

    func testLossOfEventKitAccessDoesNotProduceACompletedEmptyReading() {
        var access: EKAuthorizationStatus = .fullAccess
        let lost = CalendarReader.withReadAccess(status: { access }) {
            access = .denied
            return []
        }
        XCTAssertNil(lost)
        XCTAssertNil(CalendarReader.withReadAccess(status: { .writeOnly }) { XCTFail("Read without permission"); return [] })
        XCTAssertNotNil(CalendarReader.withReadAccess(status: { .fullAccess }) { [] })
    }

    func testBusyOnlyOmitsPrivateFieldsBeforeEncoding() {
        // Unsaved event. No permission prompt, calendar lookup or provider mutation.
        let event = EKEvent(eventStore: EKEventStore())
        event.startDate = Date(timeIntervalSince1970: 1_800_000_000)
        event.endDate = event.startDate.addingTimeInterval(3600)
        event.title = "Dentist"
        event.location = "Office"
        event.notes = "Private note"
        event.url = URL(string: "https://example.invalid/visit")
        let busy = CalendarReader.event(event, sourceId: "visit", detached: [], starts: [], busyOnly: true)
        XCTAssertNil(busy.title)
        XCTAssertNil(busy.place)
        XCTAssertNil(busy.link)
        XCTAssertEqual(busy.notes, "")
        let full = CalendarReader.event(event, sourceId: "visit", detached: [], starts: [], busyOnly: false)
        XCTAssertEqual(full.title, "Dentist")
        XCTAssertEqual(full.place, "Office")
        XCTAssertEqual(full.notes, "Private note")
        XCTAssertEqual(full.startsAt, busy.startsAt)
        XCTAssertEqual(full.endsAt, busy.endsAt)
    }

    func testLongNotesAreCutOnePastTheCoresLimit() {
        let long = String(repeating: "🦷", count: 6_000)
        let sent = CalendarReader.notes(long, busyOnly: false)
        XCTAssertEqual(sent.unicodeScalars.count, CalendarReader.maxNotes)
        XCTAssertEqual(CalendarReader.maxNotes, 4_001, "one more than the core keeps, so it can say they were cut")
        XCTAssertEqual(CalendarReader.notes("Bring insurance card.", busyOnly: false), "Bring insurance card.")
        XCTAssertEqual(CalendarReader.notes(nil, busyOnly: false), "", "none is said as empty, never left out")
    }

    func testABusyOnlyCalendarSendsNoNotes() {
        XCTAssertEqual(CalendarReader.notes("Dial in: +1 555 555 0100", busyOnly: true), "")
        XCTAssertEqual(CalendarReader.notes(nil, busyOnly: true), "")
    }

    func testABigCalendarArrivesWholeInSeveralParts() throws {
        // 330 meetings, each with a 3,100-character video-call invitation in its notes.
        let invitation = String(repeating: "Join the meeting: https://example.org/j/1234567890 ", count: 62).prefix(3_100)
        let events = (0..<330).map { event($0, notes: CalendarReader.notes(String(invitation), busyOnly: false)) }
        let parts = CalendarReader.parts(events)
        XCTAssertGreaterThan(parts.count, 1)
        XCTAssertEqual(parts.flatMap { $0 }.map(\.sourceId), events.map(\.sourceId), "every event, once, in order")
        for part in parts {
            let reading = CalendarReading(calendar: .init(key: "EK-work", name: "Work", colour: nil, account: nil), from: "2026-11-01",
                                          to: "2027-12-31", fromAt: "2026-11-01T05:00:00.000Z", toAt: "2028-01-01T06:00:00.000Z",
                                          permission: true, finished: true, part: .init(pass: "p", last: false), events: part)
            let bytes = try CoreJSON.encoder.encode(reading).count
            XCTAssertLessThan(bytes, 600 * 1024, "well under the core's 1 MiB a command")
        }
        XCTAssertEqual(CalendarReader.parts([]).count, 1, "an empty calendar is still read, in one part")
    }

    func testRuleParsesDateOnlyUntilFromAndroid() {
        let rule = CalendarReader.rule("FREQ=WEEKLY;UNTIL=20261231")
        XCTAssertNotNil(rule)
        XCTAssertEqual(rule?.frequency, .weekly)
        XCTAssertNotNil(rule?.recurrenceEnd?.endDate)
        let utcRule = CalendarReader.rule("FREQ=DAILY;UNTIL=20261231T235959Z")
        XCTAssertNotNil(utcRule?.recurrenceEnd?.endDate)
    }
}
