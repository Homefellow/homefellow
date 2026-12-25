import XCTest
@testable import Homefellow

/// The large-screen layout's own logic: the window's width tiers and how an event or a to-do
/// opens at each, the sidebar's choice of a place or a list, Today's board by width, a list's page by width, and
/// the Settings window's section groups.
@MainActor
final class MacLargeLayoutTests: XCTestCase {

    func testTheWindowsWidthTiers() {
        XCTAssertEqual(MacWidthTier.of(900), .medium)
        XCTAssertEqual(MacWidthTier.of(1100), .medium)
        XCTAssertEqual(MacWidthTier.of(1199), .medium)
        XCTAssertEqual(MacWidthTier.of(1200), .large)
        XCTAssertEqual(MacWidthTier.of(1600), .large)
        XCTAssertFalse(MacWidthTier.medium.inspects)
        XCTAssertTrue(MacWidthTier.large.inspects)
    }

    func testTheWindowsBoundsAreTheTiersOwn() {
        // The least a window goes is the medium tier's edge (there is no narrower shape), and a new window opens
        // in the large one, short enough for a 13-inch MacBook's screen under its menu bar and over its Dock.
        XCTAssertEqual(MacWindowBounds.least, CGSize(width: 900, height: 640))
        XCTAssertEqual(MacWindowBounds.opens, CGSize(width: 1240, height: 800))
        XCTAssertEqual(MacWindowBounds.band, 40)
        XCTAssertEqual(MacWidthTier.of(MacWindowBounds.least.width), .medium)
        XCTAssertEqual(MacWidthTier.of(MacWindowBounds.opens.width), .large)
        XCTAssertLessThanOrEqual(MacWindowBounds.opens.height, 900 - 25 - 75, "a 1440 by 900 screen, less the menu bar and the Dock")
        // At its least, with the sidebar open, a place still has room for the bento's two columns and a split's pane.
        let place = MacWindowBounds.least.width - MacShellView.sidebarWidth
        XCTAssertGreaterThanOrEqual(place - 2 * MacPage.margin, MacBento.stacksUnder.width)
        XCTAssertLessThan(MacBento.stacksUnder.width, MacBento.fullFrom)
        XCTAssertLessThanOrEqual(MacBento.stacksUnder.height, 2 * 160 + MacPage.gutter + 4, "two rows of a card's least height")
    }

    func testAWideWindowKeepsItsMeasures() {
        // A glance place's page has a widest; a split's pane keeps what's read to a measure; a page's card too.
        XCTAssertEqual(MacPage.widest, 1560)
        XCTAssertGreaterThan(MacPage.widest + 2 * MacPage.margin + MacShellView.iconRailWidth, 1512, "wider than a 14-inch MacBook's whole screen")
        XCTAssertEqual(MacSplit.measure, 680)
        XCTAssertEqual(MacPageLayout.maxWidth, 1000)
        // A day's hours have the days after beside them once there's room for both cards.
        XCTAssertFalse(MacDayColumn.shows(width: 768), "900 with the rail")
        XCTAssertFalse(MacDayColumn.shows(width: 632), "900 with the sidebar")
        XCTAssertTrue(MacDayColumn.shows(width: 972), "a new window with the sidebar")
        XCTAssertFalse(MacDayColumn.shows(width: 652), "a new window with the sidebar and the inspector open")
        XCTAssertEqual(MacDayColumn.days, 6)
        // Tiles in equal columns: a shorter last row shares the width where the grid says so.
        XCTAssertEqual(MacEqualGrid.columns(width: 940, minimum: MacChoresRules.rewardMinWidth, spacing: 12, count: 3), 3, "three rewards across in a new window")
        XCTAssertEqual(MacEqualGrid.columns(width: 600, minimum: MacChoresRules.rewardMinWidth, spacing: 12, count: 3), 2)
        let third = MacEqualGrid.row(1, count: 3, columns: 2, width: 600, spacing: 12, fillsLastRow: true)
        XCTAssertEqual(third.tiles, 1)
        XCTAssertEqual(third.tile, 600, "the third runs the card's width")
        XCTAssertEqual(MacEqualGrid.row(1, count: 3, columns: 2, width: 600, spacing: 12, fillsLastRow: false).tile, 294)
        XCTAssertEqual(MacEqualGrid.row(0, count: 3, columns: 2, width: 600, spacing: 12, fillsLastRow: true).tile, 294)
    }

    func testAnEventOrAToDoOpensInTheInspectorAtLargeAndInAPopoverBelow() {
        let router = MacRouter()
        router.windowWidth = 1280
        router.openEvent("e1", occurrence: "2026-12-01")
        XCTAssertEqual(router.inspected, .event("e1", occurrence: "2026-12-01"))
        XCTAssertNil(router.popped)
        XCTAssertNil(router.activeSheet)
        router.openTodo("t1")
        XCTAssertEqual(router.inspected, .todo("t1"))
        XCTAssertEqual(router.opened, .todo("t1"))

        router.inspected = nil
        router.windowWidth = 1000
        let now = Date()
        router.lastClick = MacClick(point: CGPoint(x: 600, y: 240), inContent: true, at: now)
        router.openTodo("t1", now: now.addingTimeInterval(0.2))
        XCTAssertNil(router.inspected, "a medium window keeps its board whole")
        XCTAssertNil(router.activeSheet, "never a sheet for reading")
        XCTAssertEqual(router.popped?.item, .todo("t1"))
        XCTAssertEqual(router.popped?.at, CGPoint(x: 600, y: 240), "it hangs from the row clicked")
        XCTAssertEqual(router.opened, .todo("t1"))

        // A to-do of the event, clicked inside its popover: the same popover shows it, where it was.
        router.windowWidth = 800
        router.openEvent("e1", occurrence: nil, now: now.addingTimeInterval(1))
        let shown = router.popped
        router.lastClick = MacClick(point: .zero, inContent: false, at: now.addingTimeInterval(2))
        router.openTodo("t2", now: now.addingTimeInterval(2.1))
        XCTAssertEqual(router.popped?.item, .todo("t2"))
        XCTAssertEqual(router.popped?.id, shown?.id)
        XCTAssertEqual(router.popped?.at, shown?.at)
        XCTAssertNil(router.activeSheet)
    }

    func testAPopoverHangsFromTheClickElseTheToolbarsEdge() {
        let now = Date()
        let click = MacClick(point: CGPoint(x: 120, y: 80), inContent: true, at: now)
        XCTAssertEqual(MacPopAnchor.point(click, now: now.addingTimeInterval(1)), CGPoint(x: 120, y: 80))
        XCTAssertEqual(MacPopAnchor.point(click, now: now.addingTimeInterval(6)), CGPoint(x: 120, y: 80), "a right-click's menu, chosen from a moment later")
        XCTAssertNil(MacPopAnchor.point(click, now: now.addingTimeInterval(30)), "a notification, long after any click")
        XCTAssertNil(MacPopAnchor.point(MacClick(point: .zero, inContent: false, at: now), now: now))
        XCTAssertNil(MacPopAnchor.point(nil, now: now))
    }

    func testLeavingAPlaceClosesItsInspector() {
        let router = MacRouter()
        router.openTodo("t1")
        router.section = .today
        XCTAssertEqual(router.inspected, .todo("t1"), "staying on the place keeps it")
        router.section = .calendar
        XCTAssertNil(router.inspected)

        router.windowWidth = 900
        router.openTodo("t1")
        XCTAssertNotNil(router.popped)
        router.section = .home
        XCTAssertNil(router.popped, "a popover goes with its place too")
    }

    func testTheSidebarChoosesAPlaceOrAList() {
        XCTAssertEqual(MacSidebarItem.chosen(section: .today, list: "l1"), .place(.today))
        XCTAssertEqual(MacSidebarItem.chosen(section: .lists, list: nil), .place(.lists))
        XCTAssertEqual(MacSidebarItem.chosen(section: .lists, list: "l1"), .list("l1"))

        let router = MacRouter()
        router.choose(.list("l2"))
        XCTAssertEqual(router.section, .lists)
        XCTAssertEqual(router.selectedListID, "l2")
        // Lists itself, while a list is open, keeps that list.
        router.choose(.place(.lists))
        XCTAssertEqual(router.selectedListID, "l2")
        router.choose(.place(.home))
        XCTAssertEqual(router.section, .home)
    }

    func testAPlaceClickedAgainGoesBackToItsStartButNotTheClickThatChoseIt() {
        let router = MacRouter()
        router.section = .calendar
        router.calendarMode = .month
        // The sidebar chose it on the press; the release a moment later is the same click.
        router.sidebarClicked(.calendar, now: router.sectionChangedAt.addingTimeInterval(0.1))
        XCTAssertEqual(router.calendarMode, .month, "the click that chose it doesn't send it back")
        router.sidebarClicked(.calendar, now: router.sectionChangedAt.addingTimeInterval(1))
        XCTAssertEqual(router.calendarMode, .week, "clicked again, back to its start")
        // Another place's row clicked isn't a second click on this one.
        router.calendarMode = .month
        router.sidebarClicked(.home, now: router.sectionChangedAt.addingTimeInterval(1))
        XCTAssertEqual(router.calendarMode, .month)
        // Lists with one of its lists open keeps the list.
        router.choose(.list("l1"))
        router.sidebarClicked(.lists, now: router.sectionChangedAt.addingTimeInterval(1))
        XCTAssertEqual(router.selectedListID, "l1")
    }

    func testTodaysBoardByWidth() {
        // Large (1280 less the sidebar): What needs you two across beside a 340 pt This week.
        XCTAssertEqual(MacTodayBoard.layout(width: 1060), .init(leftColumns: 2, agendaBeside: true, agendaWidth: 340))
        // Large with the inspector open (1280 less the sidebar and the inspector), medium (900 less the sidebar) and
        // small (760, the sidebar folded): one column of panels beside a 300 pt This week, so the day's events are on
        // the first screen at every width.
        XCTAssertEqual(MacTodayBoard.layout(width: 708), .init(leftColumns: 1, agendaBeside: true, agendaWidth: 300))
        XCTAssertEqual(MacTodayBoard.layout(width: 672), .init(leftColumns: 1, agendaBeside: true, agendaWidth: 300))
        XCTAssertEqual(MacTodayBoard.layout(width: 760), .init(leftColumns: 1, agendaBeside: true, agendaWidth: 300))
        // Narrower than two readable columns: one column in the phone's order, the week under the panels.
        XCTAssertEqual(MacTodayBoard.layout(width: 560), .init(leftColumns: 1, agendaBeside: false, agendaWidth: 0))
    }

    func testThisWeekOnTodayReachesSevenDays() {
        let today = Day(year: 2026, month: 12, day: 1)!
        func heading(_ d: Day) -> AgendaRows.Row { AgendaRows.Row(.heading(d, title: "\(d.day)")) }
        let rows = [heading(today), heading(today.adding(days: 6)), heading(today.adding(days: 7)), AgendaRows.Row(.later),
                    heading(today.adding(days: 20))]
        let shown = MacTodayBoard.agendaShown(rows, today: today)
        XCTAssertEqual(shown.rows.map(\.day), [today, today.adding(days: 6)], "today and the six days after it")
        XCTAssertTrue(shown.more)
        // A quiet week shows nothing there (the panel says "Nothing coming up."), with the rest in the Calendar.
        let far = MacTodayBoard.agendaShown([heading(today.adding(days: 30))], today: today)
        XCTAssertTrue(far.rows.isEmpty)
        XCTAssertTrue(far.more)
        XCTAssertEqual(MacTodayBoard.agendaDays, 7)
    }

    func testAListsPageByWidth() {
        XCTAssertTrue(MacListPage.besideColumn(width: 1000))
        XCTAssertTrue(MacListPage.besideColumn(width: 640))
        XCTAssertFalse(MacListPage.besideColumn(width: 639))
        XCTAssertEqual(MacListPage.subtitle(toGet: 7, ticked: 3), "7 to get · 3 ticked off")
        XCTAssertEqual(MacListPage.subtitle(toGet: 2, ticked: 0), "2 to get")
        XCTAssertEqual(MacListPage.subtitle(toGet: 0, ticked: 1), "Nothing to get · 1 ticked off")
    }

    func testTheSettingsWindowsSectionGroups() {
        XCTAssertEqual(MacSettingsTabs.groups(MacSettingsTabs.all),
                       [["household"], ["calendars", "people"], ["safe"], ["reminders", "ask", "about"]])
        XCTAssertEqual(MacSettingsTabs.groups(MacSettingsTabs.shown(removed: false, child: true)),
                       [["household"], ["calendars", "people"], ["reminders", "ask", "about"]])
        XCTAssertEqual(MacSettingsTabs.groups(MacSettingsTabs.shown(removed: true, child: false)), [["about"]])
    }

    func testTheSettingsWindowHoldsItsSectionColumnAndAForm() {
        XCTAssertGreaterThanOrEqual(MacSettingsView.sidebarWidth, 215)
        XCTAssertLessThanOrEqual(MacSettingsView.sidebarWidth, 240)
        XCTAssertGreaterThanOrEqual(MacSettingsView.minWindowWidth - MacSettingsView.sidebarWidth, 560)
        XCTAssertGreaterThanOrEqual(MacSettingsView.windowWidth, MacSettingsView.minWindowWidth)
    }
}
