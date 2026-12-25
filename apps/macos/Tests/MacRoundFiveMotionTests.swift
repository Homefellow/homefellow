import XCTest
@testable import Homefellow

// Round five's motion rules: the inspector as one movement with the board laid out for where it's
// going, Today kept as it was left, what's open coming back after a drag across Large, the launch window held over
// the first place, pages that appear whole once read, a note that waits for the strike, and the round-four audit's
// Mac items (four panels two by two, the chips' fade, two sentences on their own lines).

@MainActor
final class MacRoundFiveMotionTests: XCTestCase {

    // MARK: The place's width, as the inspector and the sidebar are going to leave it

    func testThePlaceIsLaidOutForWhereTheSidebarAndThePaneAreGoing() {
        let rooms = MacPlaceRooms(sidebar: 228)
        XCTAssertEqual(rooms.placeWidth(window: 1280, sidebar: true, pane: 0, measured: 732), 1052, "shutting: laid out for the whole room")
        XCTAssertEqual(rooms.placeWidth(window: 1280, sidebar: true, pane: 320, measured: 1052), 732, "opening: laid out beside the pane")
        XCTAssertEqual(rooms.placeWidth(window: 760, sidebar: false, pane: 0, measured: 532), 760, "the sidebar folding")
    }

    func testUntilTheSidebarIsMeasuredThePlaceTakesItsOwnWidth() {
        XCTAssertEqual(MacPlaceRooms().placeWidth(window: 1280, sidebar: true, pane: 0, measured: 1052), 1052)
    }

    func testTheSidebarsRoomIsNotedFromTheDetailColumn() {
        let rooms = MacPlaceRooms().noting(detail: 1052, window: 1280, sidebar: true)
        XCTAssertEqual(rooms, MacPlaceRooms(sidebar: 228))
        // Nothing to learn with the sidebar folded, or from a column not yet laid out.
        XCTAssertEqual(rooms.noting(detail: 0, window: 1280, sidebar: true), rooms)
        XCTAssertEqual(rooms.noting(detail: 1280, window: 1280, sidebar: false), rooms)
    }

    func testAtRestThePlaceIsAsWideAsItIs() {
        let router = MacRouter()
        router.windowWidth = 1280
        XCTAssertEqual(router.placeWidth(measured: 700), 700, "nothing moving: its own width, whatever the rooms say")
    }

    // MARK: The inspector

    func testTheInspectorsPaneIsOneWidthInBothLooks() {
        XCTAssertEqual(MacShellView.paneWidth(.event("e1", occurrence: nil)), 320)
        XCTAssertEqual(MacShellView.paneWidth(.todo("t1")), 320)
        XCTAssertEqual(MacShellView.paneWidth(.ask("Biscuit")), 360)
    }

    func testTheInspectorOpensAndShutsWithTheBoardInOneChange() {
        let router = MacRouter()
        router.windowWidth = 1280
        router.inspect(.event("e1", occurrence: nil))
        XCTAssertEqual(router.inspected, .event("e1", occurrence: nil))
        XCTAssertFalse(router.paneOpen, "laid out unseen until what it shows has been read")
        XCTAssertFalse(router.inspecting)
        router.paneReady(.todo("t9"))
        XCTAssertFalse(router.paneOpen, "another item's read doesn't open it")
        router.paneReady(.event("e1", occurrence: nil))
        XCTAssertTrue(router.paneOpen)
        XCTAssertTrue(router.inspecting, "the board lays out for the pane in the pane's own transaction")
        XCTAssertTrue(router.layoutMoving)
        router.inspect(nil)
        XCTAssertNil(router.inspected)
        XCTAssertFalse(router.inspecting, "shut: the board takes the room back in the same movement")
    }

    func testAnOpeningPaneWaitsNoLongerThanItsWait() async throws {
        let router = MacRouter()
        router.windowWidth = 1280
        router.inspect(.todo("t1"))
        XCTAssertFalse(router.paneOpen)
        try await Task.sleep(for: .seconds(MacRouter.paneWait + 0.2))
        XCTAssertTrue(router.paneOpen, "opens even when the read never lands")
    }

    func testOpenedAtOnceThePaneIsAlreadyInPlace() {
        let router = MacRouter()
        router.windowWidth = 1280
        router.inspect(.todo("t1"), animated: false)
        XCTAssertTrue(router.inspecting)
    }

    func testTodayComesBackAsItWasLeft() {
        let router = MacRouter()
        router.windowWidth = 1280
        router.inspect(.event("e1", occurrence: "2026-12-02"), animated: false)
        router.section = .home
        XCTAssertNil(router.inspected, "the inspector belonged to the place left")
        XCTAssertFalse(router.inspecting, "Home is laid out at its whole width in its first frame")
        router.section = .today
        XCTAssertEqual(router.inspected, .event("e1", occurrence: "2026-12-02"))
        XCTAssertTrue(router.inspecting, "already in place, with no animation")

        // Shut by hand, Today comes back shut.
        router.inspect(nil)
        router.section = .calendar
        router.section = .today
        XCTAssertNil(router.inspected)
    }

    func testADragAcrossLargeKeepsWhatsOpenForWhenItEnds() async throws {
        let router = MacRouter()
        router.windowWidth = 1280
        router.inspect(.event("e1", occurrence: nil), animated: false)
        router.liveResizing = true
        router.windowWidth = 800
        router.tierChanged()
        XCTAssertNil(router.inspected, "goes quietly while the window moves")
        XCTAssertNil(router.popped, "never a popover hanging from a moving window")
        router.windowWidth = 1280
        router.tierChanged()
        XCTAssertNil(router.inspected, "back only once the drag ends")
        router.liveResizeEnded()
        XCTAssertEqual(router.inspected, .event("e1", occurrence: nil))

        // Ended below Large, it comes back in a popover, once the sidebar has folded.
        router.liveResizing = true
        router.windowWidth = 800
        router.tierChanged()
        router.liveResizeEnded()
        XCTAssertNil(router.inspected)
        XCTAssertNil(router.popped, "not while the sidebar folds")
        try await Task.sleep(for: .seconds(MacMotion.layoutDuration + 0.4))
        XCTAssertEqual(router.popped?.item, .event("e1", occurrence: nil))
    }

    func testNarrowedAtOnceTheInspectorBecomesAPopoverFromItsRow() {
        let router = MacRouter()
        router.windowWidth = 1280
        router.inspect(.event("e1", occurrence: nil), animated: false)
        router.placeSize = CGSize(width: 700, height: 600)
        router.popRows["event:e1::2026-12-02#a"] = CGRect(x: 420, y: 200, width: 250, height: 44)
        router.windowWidth = 900
        router.tierChanged()
        XCTAssertNil(router.inspected)
        XCTAssertEqual(router.popped?.item, .event("e1", occurrence: nil))
        XCTAssertEqual(router.popped?.opensLeading, true, "from a row in the trailing half, toward the leading side")
        XCTAssertEqual(router.popped?.at?.x, 420, "from the row's leading edge")
    }

    func testARowsKeyNamesItsItem() {
        XCTAssertTrue(MacPopAnchor.names(.event("e1", occurrence: "o1"), key: "event:e1:o1:2026-12-02#x"))
        XCTAssertFalse(MacPopAnchor.names(.event("e1", occurrence: nil), key: "event:e1:o1:2026-12-02#x"))
        XCTAssertFalse(MacPopAnchor.names(.event("e1", occurrence: nil), key: "event:e10::2026-12-02#x"))
        XCTAssertTrue(MacPopAnchor.names(.todo("t1"), key: "todo:needs:t1#x"))
        XCTAssertTrue(MacPopAnchor.names(.todo("t1"), key: "todo:day-2026-12-02:t1#y"))
        XCTAssertFalse(MacPopAnchor.names(.todo("t1"), key: "todo:needs:t11#x"))
        XCTAssertFalse(MacPopAnchor.names(.ask("Biscuit"), key: "todo:needs:t1#x"))
    }

    // MARK: Loading: nothing wrong or empty while the first read is on its way

    func testTheLaunchWindowWaitsForTheFirstPlace() {
        XCTAssertTrue(MacRootView.holdsLaunch(phase: .opening, setup: false, placeReady: false))
        XCTAssertTrue(MacRootView.holdsLaunch(phase: .member, setup: false, placeReady: false), "Today's first read not in yet")
        XCTAssertFalse(MacRootView.holdsLaunch(phase: .member, setup: false, placeReady: true))
        XCTAssertFalse(MacRootView.holdsLaunch(phase: .member, setup: true, placeReady: false), "setup shows itself")
        XCTAssertFalse(MacRootView.holdsLaunch(phase: .removed, setup: false, placeReady: false))
    }

    func testHomeStaysUntilTheChosenPageIsRead() {
        XCTAssertFalse(MacHomeShows.page(chosen: nil, page: nil, readFor: nil))
        XCTAssertFalse(MacHomeShows.page(chosen: "biscuit", page: nil, readFor: nil), "never the empty pane for the moment before the page")
        XCTAssertFalse(MacHomeShows.page(chosen: "biscuit", page: nil, readFor: "honda"))
        XCTAssertTrue(MacHomeShows.page(chosen: "biscuit", page: "biscuit", readFor: "biscuit"))
        XCTAssertTrue(MacHomeShows.page(chosen: "biscuit", page: "honda", readFor: "honda"), "the last page stays while the next is on its way")
        XCTAssertTrue(MacHomeShows.page(chosen: "biscuit", page: nil, readFor: "biscuit"), "read and not found: its pane says so")
    }

    func testASettingsPageThatReadsIsLaidOutUnderTheLastUntilItsRead() {
        XCTAssertEqual(MacSettingsPages.layers(onScreen: "household", chosen: "household"), ["household"])
        XCTAssertEqual(MacSettingsPages.layers(onScreen: "household", chosen: "calendars"), ["household", "calendars"])
        XCTAssertTrue(MacSettingsPages.readsFirst.contains("calendars"))
        XCTAssertTrue(MacSettingsPages.readsFirst.contains("people"))
        XCTAssertFalse(MacSettingsPages.readsFirst.contains("household"))
    }

    // MARK: One moment at a time

    func testTheNoteWaitsForTheStrike() async throws {
        let router = MacRouter()
        router.holdToasts(for: 0.3)
        router.showToast("Done")
        XCTAssertNil(router.toast, "not over the strike")
        try await Task.sleep(for: .milliseconds(600))
        XCTAssertEqual(router.toast?.message, "Done")

        // With nothing playing it shows at once.
        let later = MacRouter()
        later.showToast("Ticked off milk")
        XCTAssertEqual(later.toast?.message, "Ticked off milk")
    }

    // MARK: The audit's Mac items

    func testFourPanelsSitTwoByTwo() {
        XCTAssertEqual(MacMasonry.columns(3, panels: 4), 2)
        XCTAssertEqual(MacMasonry.columns(3, panels: 5), 3)
        XCTAssertEqual(MacMasonry.columns(3, panels: 3), 3)
        XCTAssertEqual(MacMasonry.columns(2, panels: 4), 2)
        XCTAssertEqual(MacMasonry.columns(0, panels: 2), 1)
    }

    func testTheChipsFadeOnlyWhereMoreLiesBeyond() {
        XCTAssertEqual(MacChipOverflow.of(offset: 0, width: 300, content: 280), MacChipOverflow(before: false, after: false), "all fit: whole, full strength")
        XCTAssertEqual(MacChipOverflow.of(offset: 0, width: 300, content: 500), MacChipOverflow(before: false, after: true))
        XCTAssertEqual(MacChipOverflow.of(offset: 80, width: 300, content: 500), MacChipOverflow(before: true, after: true))
        XCTAssertEqual(MacChipOverflow.of(offset: 200, width: 300, content: 500), MacChipOverflow(before: true, after: false))
    }

    func testTwoSentencesBreakBetweenThem() {
        XCTAssertEqual(MacSentenceLines.sentences(AskWording.emptyLine),
                       ["Your calendars, to-dos and the family's pages.", "It looks things up and tells you where it looked."])
        XCTAssertEqual(MacSentenceLines.sentences("One sentence only."), ["One sentence only."])
        XCTAssertEqual(MacSentenceLines.sentences("Chats stay on this Mac. Ask works offline!"), ["Chats stay on this Mac.", "Ask works offline!"])
        XCTAssertEqual(MacSentenceLines.sentences("no stop at the end"), ["no stop at the end"])
    }
}
