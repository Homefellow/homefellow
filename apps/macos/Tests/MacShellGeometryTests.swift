import XCTest
@testable import Homefellow

/// The shell's navigation column and what stands beside it (docs/app.md, The shell and On a Mac): the rail holds the
/// window's three buttons, a place's page starts in one spot with the sidebar and with the rail, and the words the
/// places say while they hold nothing.
@MainActor
final class MacShellGeometryTests: XCTestCase {
    /// Where the system's compact toolbar puts the window's three buttons, from the window's leading edge
    /// (measured on macOS 26: 12 to 72 pt), and the band under which a click never reaches the place.
    private let buttons: ClosedRange<CGFloat> = 12...72
    private let toolbarBand: CGFloat = 40

    func testTheRailHoldsTheWindowsButtonsInItsMiddle() {
        XCTAssertEqual(MacShellView.iconRailWidth, 84)
        XCTAssertGreaterThan(MacShellView.iconRailWidth, buttons.upperBound, "the rail's edge is clear of the last button")
        XCTAssertEqual(buttons.lowerBound, MacShellView.iconRailWidth - buttons.upperBound, "as much room after the buttons as before them")
        XCTAssertEqual(MacShellView.navInset, buttons.lowerBound, "the rows and tiles start on the buttons' edge")
        XCTAssertEqual(MacShellView.sidebarWidth, 220)
    }

    func testAPageStartsInOneSpotWithTheSidebarAndWithTheRail() {
        XCTAssertEqual(MacShellView.pageTop(sidebarShown: true), MacShellView.pageTop(sidebarShown: false), "nothing moves when one becomes the other")
        // A header's controls stand on its centre line: they must start under the band that takes the clicks.
        let controlsTop = MacShellView.pageTop(sidebarShown: false) + (MacPage.header - MacHeaderControl.height) / 2
        XCTAssertGreaterThanOrEqual(controlsTop, toolbarBand)
        XCTAssertLessThanOrEqual(MacShellView.pageTop(sidebarShown: false), 32, "no empty band over the place's name")
    }

    func testTheShellsSidebarCommandIsOnlyForTheHouseholdsWindow() {
        XCTAssertTrue(MacRootView.showsShell(phase: .member, underway: false, personNeeded: false))
        XCTAssertFalse(MacRootView.showsShell(phase: .member, underway: true, personNeeded: false), "setup has no sidebar")
        XCTAssertFalse(MacRootView.showsShell(phase: .notSetUp, underway: false, personNeeded: false))
        XCTAssertFalse(MacRootView.showsShell(phase: .opening, underway: false, personNeeded: false))
    }

    // MARK: The split (Lists, Photos, the Address book, All to-dos)

    func testASplitsTopControlsStartUnderTheToolbarBand() {
        // The index's + stands on the centre line of the place's name and its line, with the name where every
        // place's name stands.
        XCTAssertEqual(MacSplit.actionTop, 41)
        XCTAssertGreaterThan(MacSplit.actionTop, toolbarBand)
        // The open pane's head: its controls on its centre line.
        let paneControlsTop = MacSplit.paneTop + (MacSplit.paneHead - MacHeaderControl.height) / 2
        XCTAssertEqual(paneControlsTop, 41)
        XCTAssertEqual(MacSplit.indexLeading, MacPage.margin, "a place's name starts in one spot, split or not")
    }

    func testEachCollectionPlaceHasItsIndexWidth() {
        XCTAssertEqual(MacListsView.directoryWidth, 268)
        XCTAssertEqual(MacPhotosView.indexWidth, 284)
        XCTAssertEqual(MacContactsView.indexWidth, 300)
        XCTAssertEqual(MacAllTodosView.indexWidth, 340)
        // The Address book keeps both columns in a narrow window: its index gives way so the household keeps 420 pt.
        XCTAssertEqual(MacColumnsWidth.list(preferred: MacContactsView.indexWidth, available: 1196), 300)
        XCTAssertEqual(MacColumnsWidth.list(preferred: MacContactsView.indexWidth, available: 676), 255)
        XCTAssertEqual(MacContactsPane.cardsLine([]), "Nobody on the list yet")
    }

    // MARK: Faces, fields, the list's form and the Calendar's line

    func testAFacesRingAndItsWhiteBandGrowWithTheFace() {
        XCTAssertEqual([18, 28, 76].map { MacAvatarLook.ringWidth($0) }, [1.5, 2, 2.5])
        XCTAssertEqual([18, 28, 76].map { MacAvatarLook.gapWidth($0) }, [1, 1.5, 2])
        // The wash under a letter in its own colour: deeper on the navy, where the colours are lighter.
        XCTAssertEqual(MacAvatarLook.wash(dark: false), 0.18)
        XCTAssertEqual(MacAvatarLook.wash(dark: true), 0.28)
    }

    func testAFieldsBoxHasMoreRoomRoundLead() {
        XCTAssertEqual(MacFieldBox.vertical(lead: false), 7)
        XCTAssertEqual(MacFieldBox.vertical(lead: true), 9)
        XCTAssertGreaterThan(MacFieldBox.typingEdge, MacFieldBox.edge, "the edge deepens while typing")
    }

    func testTheListsFormIsAsWideAsItsSevenPictures() {
        XCTAssertEqual(ListsWords.icons.count, 7)
        XCTAssertEqual(MacListIconGrid.width, 322)
        XCTAssertEqual(MacListForm.width, 370)
    }

    func testTheCalendarsLineCountsWhatsInView() {
        XCTAssertEqual(MacCalendarSummary.line(events: 5, todos: 2), "5 events · 2 to-dos")
        XCTAssertEqual(MacCalendarSummary.line(events: 1, todos: 1), "1 event · 1 to-do")
        XCTAssertEqual(MacCalendarSummary.line(events: 0, todos: 3), "3 to-dos")
        XCTAssertEqual(MacCalendarSummary.line(events: 0, todos: 0), "Nothing on the calendar")
    }

    func testSaturdayAndSundayAreTheWeekend() throws {
        // December 11, 12 and 13, 2026: a Friday, a Saturday and a Sunday.
        XCTAssertFalse(MacWeekend.isWeekend(try XCTUnwrap(Day(year: 2026, month: 12, day: 11))))
        XCTAssertTrue(MacWeekend.isWeekend(try XCTUnwrap(Day(year: 2026, month: 12, day: 12))))
        XCTAssertTrue(MacWeekend.isWeekend(try XCTUnwrap(Day(year: 2026, month: 12, day: 13))))
    }

    // MARK: Modals (every sheet, and a popover that asks)

    func testAModalsHeadMiddleAndFootStandOnOneEdge() {
        XCTAssertEqual(MacModal.margin, MacPage.margin, "a modal's words start where a place's do")
        XCTAssertEqual(MacListForm.margin, MacModal.margin, "New list's popover is a modal too")
        // The close: smaller than a header's control, the same room from the top as from the side.
        XCTAssertEqual(MacModal.closeSide, 28)
        XCTAssertLessThan(MacModal.closeSide, MacHeaderControl.height)
        XCTAssertEqual(MacModal.headHeight, 54, "the close, its room above and the room under it")
    }

    func testAModalsFootHoldsCancelAndTheSunAtOneHeight() {
        XCTAssertEqual(MacPushButtonStyle.height, MacHeaderControl.height, "the quiet capsule stands at the sun's height")
        XCTAssertEqual(MacModal.footHeight, 60)
        // A to-do's or an event's sheet, a person's Edit, a device's: as tall as what it holds, up to 680 in all.
        XCTAssertEqual(MacSheetMetrics.editorScroll + MacModal.headHeight + MacModal.footHeight, 680)
    }

    func testEveryPictureToChooseIsOneTile() {
        XCTAssertEqual(MacIconTile.side, 40)
        XCTAssertEqual(MacListIconGrid.tile, MacIconTile.side, "a list's pictures are the kit's tile")
        XCTAssertEqual(MacListIconGrid.gap, MacIconTile.gap)
        // A card's row is tall enough for the quiet capsule inside it.
        XCTAssertGreaterThanOrEqual(MacModal.rowHeight, MacPushButtonStyle.height)
    }

    // MARK: What the places say while they hold nothing

    func testAListWithNothingToGetSaysWhichKindOfEmptyItIs() {
        let cleared = FamilyList(id: "g", name: "Groceries", icon: nil, groceries: true, made: false, toGet: [],
                                 ticked: [ListItem(id: "1", text: "Eggs", ticked: true, added: nil)], chips: ["Bread"])
        XCTAssertEqual(MacListPage.emptyState(cleared, canChange: true, offersAgain: true),
                       MacListPage.Empty(cleared: true, title: "All clear", line: "Type above, or add something again with one click."))
        XCTAssertEqual(MacListPage.emptyState(cleared, canChange: true, offersAgain: false).line, "Type above to add the next thing.")
        XCTAssertNil(MacListPage.emptyState(cleared, canChange: false, offersAgain: true).line, "nothing to do for someone who can't add")

        let fresh = FamilyList(id: "c", name: "Camping", icon: "bag", groceries: false, made: true, toGet: [], ticked: [], chips: [])
        XCTAssertEqual(MacListPage.emptyState(fresh, canChange: true, offersAgain: false),
                       MacListPage.Empty(cleared: false, title: "Nothing on this list yet", line: "Type above to add the first thing."))
    }

    func testAsksWelcomeGreetsTheHouseholdByName() {
        XCTAssertEqual(MacAskWelcomeHead.greeting("The Riveras"), "Ask about the Riveras")
        XCTAssertEqual(MacAskWelcomeHead.greeting("Riverside House"), "Ask about Riverside House")
        XCTAssertEqual(MacAskWelcomeHead.greeting(nil), "Ask about your home")
        XCTAssertEqual(MacAskWelcomeHead.greeting("  "), "Ask about your home")
        XCTAssertEqual(MacAskWelcomeHead.line(hub: false), "Your calendars, to-dos and the family's pages. Chats stay on this Mac.")
        XCTAssertEqual(MacAskWelcomeHead.line(hub: true), "Your calendars, to-dos and the family's pages. \(HubAskWords.emptyFooter)")
    }

    func testAnHoursLabelStepsAsideOnlyWhereNowsPillStandsOnIt() {
        // 52 pt an hour: the pill and a label touch within about 19 minutes of the hour.
        XCTAssertTrue(MacHourLabel.meets(hour: 18, nowMinutes: 17 * 60 + 49, hourHeight: 52), "5:49: the pill stands on 6 pm")
        XCTAssertTrue(MacHourLabel.meets(hour: 18, nowMinutes: 18 * 60 + 10, hourHeight: 52))
        XCTAssertFalse(MacHourLabel.meets(hour: 18, nowMinutes: 17 * 60 + 30, hourHeight: 52), "half past: both labels show")
        XCTAssertFalse(MacHourLabel.meets(hour: 17, nowMinutes: 17 * 60 + 30, hourHeight: 52))
    }

    func testTheEmptyPlacesSayWhatBelongsThereAndOnlyOfferWhatSomeoneCanDo() {
        XCTAssertTrue(MacContactsPane.zeroLine(canChange: true).hasSuffix("bring a whole list in from a spreadsheet."))
        XCTAssertFalse(MacContactsPane.zeroLine(canChange: false).contains("Add them"))
        XCTAssertFalse(MacPhotosZero.line(onlyFrames: false, canManage: false).contains("Start with"))
        XCTAssertFalse(MacChoresRules.noRewardsLine(grownUp: false).contains("Set one"))
        XCTAssertEqual(MacAllTodosView.caughtUpLine(canChange: false), "Nothing needs you right now.")
    }
}
