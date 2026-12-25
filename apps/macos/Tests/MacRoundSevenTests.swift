import XCTest
@testable import Homefellow

// Round seven: a day with nothing pinned opens its hour below the toolbar; a board's change of
// columns is one cross-fade with no empty frame.

@MainActor
final class MacRoundSevenTests: XCTestCase {
    func testADayWithNothingPinnedPlacesItsHourBelowTheToolbar() {
        let row = MacDayView.hourHeight
        // At 1280 x 800 with nothing pinned: the scroll's frame starts under the 52 pt toolbar, 748 tall, but what it
        // scrolls runs up under the toolbar, and scrollTo lines its anchor up over that whole run.
        let frame = MacHourScrollFrame(height: 748, under: 52)
        let anchor = frame.anchor(row: row)
        let run = frame.height + frame.under
        let rowTop = anchor.y * run - anchor.y * row
        XCTAssertEqual(rowTop, 52 + MacHourAnchors.room, accuracy: 0.001, "the hour's row room below the toolbar, its label whole")
        // Under pinned rows nothing runs under: as before.
        let pinned = MacHourScrollFrame(height: 696, under: 0)
        let a = pinned.anchor(row: row)
        XCTAssertEqual(a.y * 696 - a.y * row, MacHourAnchors.room, accuracy: 0.001)
    }

    func testTheColumnsCrossFadeWithNoEmptyFrame() {
        for reduce in [false, true] {
            // Narrowing the wider arrangement goes as the narrower comes in; widening, the reverse.
            for (going, coming) in [(true, false), (false, true)] {
                let old = BoardFade.timing(reduceMotion: reduce, wider: going)
                let new = BoardFade.timing(reduceMotion: reduce, wider: coming)
                // The old arrangement is held whole until the new one has all but covered it (an ease-out at 80% of
                // its time is well past 90%), and is gone by the time the new one is whole: never an empty frame.
                XCTAssertGreaterThanOrEqual(old.hold, new.wait + new.into * 0.8, "reduce \(reduce), wider going \(going)")
                XCTAssertLessThanOrEqual(old.hold + old.out, new.wait + new.into + 0.02)
            }
        }
    }

    func testTheWiderArrangementWaitsForItsColumn() {
        // The columns move on the settle curve over 0.4 s; by the wider arrangement's wait they're within the gutter
        // (16 pt) of where they end across the inspector's 320, so it's never cut by the column's edge.
        let wait = BoardFade.timing(reduceMotion: false, wider: true).wait
        XCTAssertGreaterThan(MacSettleCurveProbe.progress(at: wait / MacMotion.layoutDuration), 1 - MacTodayBoard.gutter / 320)
        XCTAssertEqual(BoardFade.timing(reduceMotion: false, wider: false).wait, 0, "the narrower comes in at once")
    }

    func testAnUnpinnedDayOpensNoLaterThanItsScrollCanShowWhole() {
        let row = MacDayView.hourHeight
        // The hour asked for is placed in what shows below the toolbar (the frame's height), as under pinned rows.
        let latest = MacHourAnchors.latest(first: 6, bottom: MacSpace.xxl, viewport: 748, row: row)
        let content = MacHourAnchors.room + 18 * row + MacSpace.xxl
        XCTAssertLessThanOrEqual(CGFloat(latest - 6) * row, content - 748)
    }
}

/// The settle curve (.3, .7, .2, 1) as a function of time, for checking timings against it.
enum MacSettleCurveProbe {
    static func progress(at x: Double) -> Double {
        func bezier(_ p1: Double, _ p2: Double, _ s: Double) -> Double { 3 * (1 - s) * (1 - s) * s * p1 + 3 * (1 - s) * s * s * p2 + s * s * s }
        var lo = 0.0, hi = 1.0
        for _ in 0..<60 {
            let mid = (lo + hi) / 2
            if bezier(0.3, 0.2, mid) < x { lo = mid } else { hi = mid }
        }
        return bezier(0.7, 1, lo)
    }
}
