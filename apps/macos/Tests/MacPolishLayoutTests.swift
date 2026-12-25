import XCTest
@testable import Homefellow

/// The layout rules the polish pass added: a list column giving way in a narrow window, Home's board columns, a page's
/// two columns, the paintings' framing (the roof clear of the toolbar, the house whole in setup's column), the agenda's
/// unbroken second line, the address book's two-line year summary, a device's glyph, Reminders' time words, and the
/// reward moment's stars kept off the words.
@MainActor
final class MacPolishLayoutTests: XCTestCase {

    func testAListColumnGivesWayBeforeTheDetailRunsOffTheWindow() {
        XCTAssertEqual(MacColumnsWidth.list(preferred: 280, available: 1060), 280)
        // 900 less a 220 sidebar: the detail keeps 420.
        XCTAssertEqual(MacColumnsWidth.list(preferred: 280, available: 680), 259)
        XCTAssertEqual(MacColumnsWidth.list(preferred: 280, available: 500), 220, "never below 220")
    }

    func testHomesBoardIsThreeAcrossTwoOrOne() {
        XCTAssertEqual(MacHomeBoard.columns(width: 1052), 3)
        XCTAssertEqual(MacHomeBoard.columns(width: 672), 2)
        XCTAssertEqual(MacHomeBoard.columns(width: 600), 1)
        XCTAssertEqual(MacHomeBoard.columns(width: 2400), 3, "never more than three")
    }

    func testHomesPortraitsSitInTheSheetBelowThePainting() {
        // As on iPad and Android: a row at the top of the sheet, none of it over the painting's foot.
        XCTAssertGreaterThan(MacHomeBoard.portraitsTop, 0)
    }

    func testAPageIsTwoColumnsFrom760() {
        XCTAssertTrue(MacPageLayout.twoColumns(width: 760))
        XCTAssertFalse(MacPageLayout.twoColumns(width: 759))
    }

    func testTodaysPaintingKeepsTheRoofUnderTheToolbarAndFillsItsFrame() {
        let image = CGSize(width: 1536, height: 1024)
        let area = CGSize(width: 1052, height: 262)
        let f = MacTodayPainting.frame(image: image, in: area, topInset: 52)
        XCTAssertGreaterThanOrEqual(f.width, area.width)
        XCTAssertLessThanOrEqual(f.minY, 0, "no gap at the top")
        XCTAssertGreaterThanOrEqual(f.maxY, area.height, "no gap at the foot")
        XCTAssertGreaterThanOrEqual(f.minY + f.height * MacTodayPainting.roofTop, 52 - 0.5, "the roof starts under the toolbar's row")
    }

    func testSetupsPaintingHoldsTheWholeHouseInItsColumn() {
        let f = MacSetupPainting.frame(image: CGSize(width: 1536, height: 1024), in: CGSize(width: 360, height: 720))
        let houseLeft = f.minX + f.width * 0.53, houseRight = f.minX + f.width * 0.96
        XCTAssertGreaterThanOrEqual(houseLeft, 0)
        XCTAssertLessThanOrEqual(houseRight, 360)
        XCTAssertEqual(f.maxY, 720, accuracy: 0.5, "its ground reaches the column's foot")
    }

    func testTheAgendasSecondLineNeverBreaksAfterAMiddleDot() {
        XCTAssertEqual(MacAgendaEventRow.unbroken("Biscuit \u{00B7} Paws & Claws"), "Biscuit\u{00A0}\u{00B7}\u{00A0}Paws & Claws")
        XCTAssertEqual(MacAgendaEventRow.unbroken("Nora"), "Nora")
    }

    func testTheYearsSummaryIsTwoLinesChosenOnPurpose() {
        XCTAssertEqual(MacContactsPane.summaryLines("6 on the list \u{00B7} 1 missing an address \u{00B7} 3 sent \u{00B7} 3 received"),
                       ["6 on the list \u{00B7} 1 missing an address", "3 sent \u{00B7} 3 received"])
        XCTAssertEqual(MacContactsPane.summaryLines("2 on the list \u{00B7} 0 sent"), ["2 on the list \u{00B7} 0 sent"])
    }

    func testRemindersTimesAreInTheAppsOwnStyle() {
        XCTAssertEqual(MacRemindersWords.time(8 * 60), "8:00 am")
        XCTAssertEqual(MacRemindersWords.time(12 * 60 + 15), "12:15 pm")
        XCTAssertEqual(MacRemindersWords.time(0), "12:00 am")
        // The whole day is offered, not only the morning, and a time set between quarter hours keeps its place.
        let times = MacRemindersWords.times(including: 8 * 60)
        XCTAssertEqual(times.first, 0)
        XCTAssertEqual(times.last, 23 * 60 + 45)
        XCTAssertEqual(times.count, 96)
        XCTAssertTrue(times.contains(4 * 60 + 30))
        XCTAssertTrue(times.contains(12 * 60))
        let between = MacRemindersWords.times(including: 8 * 60 + 10)
        XCTAssertEqual(between.count, 97)
        XCTAssertEqual(between[between.firstIndex(of: 8 * 60 + 10)! - 1], 8 * 60)
    }

    func testTheRewardMomentsStarsFallClearOfTheWords() {
        for i in 0..<14 {
            XCTAssertGreaterThanOrEqual(abs(MacRewardMomentView.starX(i)), 160, "star \(i)")
            XCTAssertLessThanOrEqual(abs(MacRewardMomentView.starX(i)), 260, "star \(i) stays in the window")
        }
    }

    func testTheCalendarsBackToTodayButtonIsAlwaysThere() {
        XCTAssertEqual(MacCalendarView.todayWord(.day), "Today")
        XCTAssertEqual(MacCalendarView.todayWord(.week), "This week")
        XCTAssertEqual(MacCalendarView.todayWord(.month), "This month")
    }

    func testTheCalendarsViewsFoldIntoOnePopUpBelowLarge() {
        // Below Large, Day, Week and Month fold into one pop-up so the week's title is never cut short.
        XCTAssertEqual(MacCalendarView.modeControl(.large), .segmented)
        XCTAssertEqual(MacCalendarView.modeControl(.medium), .popUp)
        XCTAssertEqual(MacCalendarView.modeControl(.of(MacWindowBounds.least.width)), .popUp)
    }

    func testADeviceHasItsGlyph() {
        func device(_ type: String?, this: Bool = false) -> DeviceInfo {
            var d = DeviceInfo(device: "d", thisDevice: this, name: nil, person: nil, adult: true, joinedAt: 1, removedAt: nil, lastEntryAt: nil)
            d.deviceType = type
            return d
        }
        XCTAssertEqual(MacDeviceRows.symbol(device("phone")), "iphone")
        XCTAssertEqual(MacDeviceRows.symbol(device("tablet")), "ipad.landscape")
        XCTAssertEqual(MacDeviceRows.symbol(device("computer", this: true)), "laptopcomputer")
        XCTAssertEqual(MacDeviceRows.symbol(device("frame")), "photo.artframe")
    }

    func testALicenceIsSetAsParagraphsWithoutItsRulesAndKeepsItsHeadings() {
        let text = "Copyright 2022\nThe Authors\n\n-----------------------------\nSIL OPEN FONT LICENSE\n-----------\n\nPREAMBLE\nThe goals\nof it"
            + "\n\nDISCLAIMER\nTHE FONT SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND,\nEXPRESS OR IMPLIED."
        XCTAssertEqual(MacLicencesSheet.paragraphs(text), ["Copyright 2022 The Authors", "SIL OPEN FONT LICENSE", "PREAMBLE", "The goals of it", "DISCLAIMER",
                                                           "THE FONT SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED."])
        XCTAssertTrue(MacLicencesSheet.isHeading("PERMISSION & CONDITIONS"))
        XCTAssertFalse(MacLicencesSheet.isHeading("1) Neither the Font Software nor any of its individual components,"))
    }
}
