import XCTest
@testable import Homefellow

/// A tab tapped while showing goes back to its start; a tab switched to keeps where it was.
@MainActor
final class TabTapTests: XCTestCase {
    func testTheDecision() {
        XCTAssertTrue(TabTap.isReselect(current: .home, tapped: .home))
        XCTAssertFalse(TabTap.isReselect(current: .today, tapped: .home))
    }

    func testTappedAgainPopsItsPagesAndAsksForTheTop() {
        let r = Router()
        r.place = .home
        r.homePath.append(EntityRoute(id: "b"))
        r.todayPath.append(EntityRoute(id: "t"))
        r.tapTab(.home)
        XCTAssertEqual(r.homePath.count, 0)
        XCTAssertEqual(r.todayPath.count, 1, "another tab's pages stay")
        XCTAssertEqual(r.toTop[.home], 1)
        XCTAssertEqual(r.place, .home)
    }

    func testSwitchingKeepsThePages() {
        let r = Router()
        r.place = .today
        r.homePath.append(EntityRoute(id: "b"))
        r.tapTab(.home)
        XCTAssertEqual(r.place, .home)
        XCTAssertEqual(r.homePath.count, 1)
        XCTAssertNil(r.toTop[.home])
    }

    func testAskToo() {
        let r = Router()
        r.place = .ask
        r.askPath.append(EntityRoute(id: "x"))
        r.tapTab(.ask)
        XCTAssertEqual(r.askPath.count, 0)
        XCTAssertEqual(r.toTop[.ask], 1)
    }

    /// Biscuit's page, the groomer's, then Biscuit from the groomer's Looks after: back to Biscuit's page, not a
    /// third page; on every tab, from a link or from `open` (Ask's chips, the notes).
    func testOpeningAPageAlreadyThereGoesBackToIt() {
        for tab in Place.allCases {
            let r = Router()
            r.place = tab
            r.open("biscuit")
            r.open("groomer")
            r.open("biscuit")
            let stack = r.stack(tab)
            XCTAssertEqual(stack.wrappedValue, [.page("biscuit")], "\(tab)")
            // A NavigationLink pushes by setting the stack.
            r.open("groomer")
            stack.wrappedValue = stack.wrappedValue + [.page("biscuit")]
            XCTAssertEqual(stack.wrappedValue, [.page("biscuit")], "\(tab)")
            // A page not yet there is pushed; Back (the swipe) stands.
            stack.wrappedValue = [.page("biscuit"), .page("vet")]
            XCTAssertEqual(stack.wrappedValue.count, 2)
            stack.wrappedValue = [.page("biscuit")]
            XCTAssertEqual(stack.wrappedValue, [.page("biscuit")])
        }
        var today: [Pushed] = [.day(DayRoute(day: Day(year: 2026, month: 12, day: 1)!)), .page("biscuit")]
        today.append(DayRoute(day: Day(year: 2026, month: 12, day: 1)!))
        XCTAssertEqual(today.count, 1, "a day already there too")
        today.append(TodosRoute())
        XCTAssertEqual(today.count, 2)
    }

    /// Something deleted: its page, and what was pushed from it, leaves every tab.
    func testADeletedThingsPageLeavesEveryTab() {
        let r = Router()
        r.homePath = [.page("biscuit"), .page("groomer"), .page("vet")]
        r.todayPath = [.todos(TodosRoute()), .page("groomer")]
        r.askPath = [.page("biscuit")]
        r.dropPages(of: "groomer")
        XCTAssertEqual(r.homePath, [.page("biscuit")])
        XCTAssertEqual(r.todayPath, [.todos(TodosRoute())])
        XCTAssertEqual(r.askPath, [.page("biscuit")])
    }

    func testMembershipResetDropsHouseholdPagesAcrossTabs() {
        let r = Router()
        r.homePath = [.householdArea(.systems), .page("furnace")]
        r.todayPath = [.calendar, .page("heating")]
        r.askPath = [.page("furnace")]
        r.resetHousehold()
        XCTAssertTrue(r.homePath.isEmpty)
        XCTAssertEqual(r.todayPath, [.calendar])
        XCTAssertTrue(r.askPath.isEmpty)
        XCTAssertEqual(r.toTop[.home], 1)
    }

    func testSyncRemovalSkipsOnlyMissingRecordsAndKeepsTheAreaOnBack() {
        let r = Router()
        r.homePath = [.householdArea(.systems), .page("basement"), .page("heating")]
        r.askPath = [.page("heating"), .page("basement")]
        r.removeMissingPages(["basement"])
        XCTAssertEqual(r.homePath, [.householdArea(.systems), .page("heating")])
        XCTAssertEqual(r.askPath, [.page("heating")])
        r.removeMissingPages(["heating"])
        XCTAssertEqual(r.homePath, [.householdArea(.systems)])
        XCTAssertTrue(r.askPath.isEmpty)
    }

    func testNoLongerHereStaysReachableAndAnIdenticalNameDoesNotReplaceAnID() {
        var before = HomeLists.empty
        let unit = EntitySummary(id: "first", name: "Furnace", picture: nil, kind: "furnace", kindLabel: "Furnace")
        before.appliances = [unit]
        var after = HomeLists.empty
        after.gone = [unit]
        XCTAssertTrue(after.removedPages(since: before).isEmpty)
        after.gone = []
        after.appliances = [EntitySummary(id: "second", name: "Furnace", picture: nil, kind: "furnace", kindLabel: "Furnace")]
        XCTAssertEqual(after.removedPages(since: before), ["first"])
        XCTAssertEqual(after.area(containing: "second", preferring: .kitchen), .systems)
    }

    /// The note after an answer is a link: tapped, it opens the page the answer went to, on Home.
    func testTheNoteOpensWhereTheAnswerWent() {
        let r = Router()
        r.place = .home
        r.show("Riverside Vets is Biscuit's vet.", undo: {}, open: { [r] in r.open("vets") })
        XCTAssertNotNil(r.note?.open)
        r.note?.open?()
        XCTAssertEqual(r.homePath.count, 1)
    }

    /// Seven taps, each within a second and a half of the last, show For testing; slow or fewer taps don't.
    func testSevenQuickTapsShowForTesting() {
        let start = Date(timeIntervalSince1970: 1_000)
        var taps: [Date] = []
        for n in 0..<6 {
            let r = ForTesting.tap(at: start.addingTimeInterval(Double(n) * 0.3), after: taps)
            XCTAssertFalse(r.shows)
            taps = r.taps
        }
        XCTAssertTrue(ForTesting.tap(at: start.addingTimeInterval(1.8), after: taps).shows)
        var slow: [Date] = []
        for n in 0..<7 {
            let r = ForTesting.tap(at: start.addingTimeInterval(Double(n) * 2), after: slow)
            XCTAssertFalse(r.shows)
            slow = r.taps
        }
    }

    /// The meter says which screen: the tab, a page in, or the sheet over it.
    func testTheMeterNamesTheScreen() {
        XCTAssertEqual(ForTesting.screenName(place: .home, pagesIn: 0, sheet: nil), "Household")
        XCTAssertEqual(ForTesting.screenName(place: .today, pagesIn: 1, sheet: nil), "Today › page")
        XCTAssertEqual(ForTesting.screenName(place: .home, pagesIn: 2, sheet: nil), "Household › 2 pages in")
        XCTAssertEqual(ForTesting.screenName(place: .today, pagesIn: 0, sheet: .settings), "Settings")
    }
}
