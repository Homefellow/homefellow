import Foundation
import Testing
@testable import HouseholdValues

@Suite("A reviewed visit")
struct VisitTests {
    @Test func aChangeToTheDateOrWorkDropsTheSelection() throws {
        let today = try #require(Day("2024-08-30"))
        let step = ServiceReminder(id: "oil", title: "Oil change",
                                   every: try #require(Length("P6M")), due: today, earliest: nil)
        var form = ServiceEdit(repeatWork: "oil_change").form
        form.date = DateDraft(PartialDate("2024-08-30"))
        form.reading = "0"
        form.unit = "mi"
        form.selected.insert(step)
        let visit = try #require(form.draft(correcting: false, today: today))
        #expect(visit.odometer == 0)
        #expect(visit.complete == [step])
        #expect(form.draft(correcting: true, today: today)?.complete == nil)
        #expect(step.next(after: today)?.description == "2025-02-28")
        form.date.day = nil
        #expect(form.selected.isEmpty)
        let partial = try #require(form.draft(correcting: false, today: today))
        #expect(partial.on?.description == "2024-08")
        #expect(partial.complete == nil)
        form.date.day = 30
        form.selected.insert(step)
        form.work.removeAll()
        #expect(form.selected.isEmpty)
        #expect(form.draft(correcting: false, today: today) == nil)
    }

    @Test func editorsKeepIndependentNotesAndNeverInheritAReadingFromARepeat() throws {
        let record = ServiceRecord(id: "first", work: "oil_change", on: PartialDate("2024-06"),
                                   odometer: 43000, unit: "km", note: "Oil")
        var left = ServiceEdit(record: record).form
        let right = ServiceEdit(repeatWork: record.work).form
        left.note = "Corrected"
        left.reading = ""
        let today = try #require(Day("2024-08-30"))
        let draft = try #require(left.draft(correcting: true, today: today))
        #expect(draft.unit == nil && draft.odometer == nil)
        #expect(draft.note == "Corrected")
        #expect(right.reading.isEmpty && right.note.isEmpty)
        #expect(right.date == DateDraft())
        #expect(right.work == [record.work])
    }
}
