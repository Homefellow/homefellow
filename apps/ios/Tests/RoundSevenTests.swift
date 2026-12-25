import XCTest
import SwiftUI
import UIKit
@testable import Homefellow

// Polish round seven: the status bar's own ink, the veil behind the clock
// and the iPad board, as small pure functions.

@MainActor
final class RoundSevenTests: XCTestCase {

    // MARK: The status bar's ink (App/StatusBarInk.swift)

    func testTheLaunchStillAlwaysHasTheLightClock() {
        // The navy still, whatever the tabs under it ask (the dark clock flashed between the launch screen and Today).
        XCTAssertEqual(StatusBarInk.style(launch: true, tabs: .darkContent), .lightContent)
        XCTAssertEqual(StatusBarInk.style(launch: true, tabs: nil), .lightContent)
        // Then the tabs', or the screen's own (setup, a large screen) when they name none.
        XCTAssertEqual(StatusBarInk.style(launch: false, tabs: .darkContent), .darkContent)
        XCTAssertNil(StatusBarInk.style(launch: false, tabs: nil))
    }

    func testTheTabsNameTheirInkOutright() {
        // Over a painting: light in either look. Off it: the look's own, never left to the system between two tabs.
        XCTAssertEqual(TabsInk.style(paintingUnder: true, colorScheme: .light), .lightContent)
        XCTAssertEqual(TabsInk.style(paintingUnder: true, colorScheme: .dark), .lightContent)
        XCTAssertEqual(TabsInk.style(paintingUnder: false, colorScheme: .light), .darkContent)
        XCTAssertEqual(TabsInk.style(paintingUnder: false, colorScheme: .dark), .lightContent)
    }

    func testOnlyAnActualPaintingChangesTheClock() {
        let bars = PaintingBars()
        for tab in [Place.today, .calendar, .home, .lists, .ask] {
            XCTAssertFalse(bars.paintingUnder(tab, pages: 0))
        }
        bars.set(.home, over: true)
        XCTAssertTrue(bars.paintingUnder(.home, pages: 0))
        XCTAssertFalse(bars.paintingUnder(.home, pages: 1))
        XCTAssertFalse(bars.paintingUnder(.today, pages: 0))
        bars.set(.home, over: false)
        XCTAssertFalse(bars.paintingUnder(.home, pages: 0))
    }

    // MARK: The veil behind the clock (Design/Paintings.swift)

    func testTheClockReadsOverTheBrightestSky() {
        // The 6 pm sky behind the clock (sampled from the simulator), the brightest of the six; the clock's middle sits
        // about a third of the way down the veil.
        let sky = (r: 245.0, g: 153.0, b: 88.0)
        let night = (r: 0x1A * 1.0, g: 0x21 * 1.0, b: 0x50 * 1.0)
        let a = 0.42
        func lum(_ c: Double) -> Double { let v = c / 255; return v <= 0.03928 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4) }
        let mixed = (r: sky.r * (1 - a) + night.r * a, g: sky.g * (1 - a) + night.g * a, b: sky.b * (1 - a) + night.b * a)
        let l = 0.2126 * lum(mixed.r) + 0.7152 * lum(mixed.g) + 0.0722 * lum(mixed.b)
        XCTAssertGreaterThanOrEqual(1.05 / (l + 0.05), 4.5, "white on the veiled 6 pm sky")
        XCTAssertEqual(ClockVeil.stops.count, 3)
        XCTAssertEqual(ClockVeil.stops[1].location, 0.4)
    }

    func testLargeTextMakesTheBoardScrollAsOneStack() {
        let cards = ResolvedTodayBoard.fallback().activeWidgets
        let plan = BentoPlan(cards, width: 1100, height: 720, largeText: true)
        XCTAssertTrue(plan.stack)
        XCTAssertNil(plan.leading)
        XCTAssertEqual(plan.rows, cards.map { [$0] })
    }
}
