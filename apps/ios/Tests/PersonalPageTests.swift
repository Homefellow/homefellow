import SwiftUI
import XCTest
@testable import Homefellow

@MainActor
final class PersonalPageTests: XCTestCase {
    func testAChangedEquipmentTypeKeepsTheJobLabelButCannotRepeatIt() {
        let record = ServiceRecord(id: "visit", work: "vent", on: nil, odometer: nil, unit: nil,
                                   note: "Done", workLabel: "Vent cleaning")
        let history = ServiceHistory(options: [], records: [record])
        XCTAssertEqual(history.label(record.work), "Vent cleaning")
        XCTAssertTrue(history.repeatable().isEmpty)
    }

    func testProviderExtrasKeepTheirEditKeyAndMaskOlderNumbers() {
        let extras = [FreeDetail(name: "office_door", value: .text("East"), label: "Office door"),
                      FreeDetail(name: "member_id", value: .text("Rivera-test"), label: "Member ID", requiresUnlock: true)]
        let clinic = EntityPage(id: "vet", entityType: .provider, name: "Juniper Paws", picture: nil, left: nil,
                                columns: [], typed: [], typedUnfilled: [], free: extras, otherNames: [],
                                providers: [], looksAfter: [], notes: [], todos: [], events: [])
        let facts = PageFacts.groups(clinic).flatMap(\.facts)
        XCTAssertEqual(facts.map(\.value), ["East", "••••"])
        XCTAssertEqual(facts.map(\.label), ["Office door", "Member ID"])
        XCTAssertEqual(HomeDetails.saveFree(name: "Entrance", value: "East", previousName: "office_door"),
                       .free(name: "Entrance", value: "East", previousName: "office_door"))
    }

    func testIndexLeavesSpaceForTheDetailAndFoldsAtLargeType() {
        XCTAssertFalse(PersonalLayout.showsIndex(width: 600, typeSize: .large))
        XCTAssertTrue(PersonalLayout.showsIndex(width: 640, typeSize: .large))
        XCTAssertFalse(PersonalLayout.showsIndex(width: 834, typeSize: .accessibility3))
        XCTAssertTrue(PersonalLayout.showsIndex(width: 1024, typeSize: .accessibility3))
        XCTAssertEqual(PersonalLayout.indexWidth(in: 640), 248)
        XCTAssertEqual(PersonalLayout.indexWidth(in: 834), 300)
        XCTAssertEqual(PersonalLayout.indexWidth(in: 1300), 344)
    }

    func testChoreCardsRespectContentWidthAndNumberOfChildren() {
        XCTAssertEqual(PersonalLayout.columns(width: 0, count: 3, minimum: 300), 1)
        XCTAssertEqual(PersonalLayout.columns(width: 615, count: 3, minimum: 300), 1)
        XCTAssertEqual(PersonalLayout.columns(width: 616, count: 3, minimum: 300), 2)
        XCTAssertEqual(PersonalLayout.columns(width: 1000, count: 4, minimum: 300), 3)
        XCTAssertEqual(PersonalLayout.columns(width: 1000, count: 4, minimum: 440), 2)
        XCTAssertEqual(PersonalLayout.columns(width: 1200, count: 1, minimum: 300), 1)
    }

    func testComingUpUsesOnlyTheFollowingSixDaysEvenAcrossAYear() throws {
        let start = try XCTUnwrap(Day("2026-12-30"))
        let active = [0, 1, 4, 6, 7].map { start.adding(days: $0) }
        let shown = CalendarPlanning.following(start) { active.contains($0) }
        XCTAssertEqual(shown.map(\.description), ["2026-12-31", "2027-01-03", "2027-01-05"])
        XCTAssertTrue(CalendarPlanning.following(start) { _ in false }.isEmpty)
    }

    func testWeekendFollowsDatesRegardlessOfWeekStart() throws {
        let saturday = try XCTUnwrap(Day("2026-12-12"))
        for first in ["monday", "sunday"] {
            let week = TodayDays.week(of: saturday, weekStarts: first)
            XCTAssertEqual(week.filter(CalendarPlanning.weekend).count, 2)
        }
        XCTAssertTrue(CalendarPlanning.weekend(saturday))
        XCTAssertTrue(CalendarPlanning.weekend(saturday.adding(days: 1)))
        XCTAssertFalse(CalendarPlanning.weekend(saturday.adding(days: 2)))
    }
}
