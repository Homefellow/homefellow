import SwiftUI
import XCTest
@testable import Homefellow

// The hover round: what a click lands on answers the pointer (Design/MacHover.swift), and the sidebar's foot has a
// Settings row.

@MainActor
final class MacHoverTests: XCTestCase {
    func testTheWashIsLighterThanSelectionAndPressedIsSelection() {
        XCTAssertEqual(MacHover.fill(hovering: false, pressed: false), .clear, "at rest, nothing")
        XCTAssertEqual(MacHover.fill(hovering: true, pressed: false), MacHover.wash, "under the pointer, the wash")
        XCTAssertEqual(MacHover.fill(hovering: true, pressed: true), MacPalette.selection, "pressed beats hovered")
        XCTAssertEqual(MacHover.fill(hovering: false, pressed: true), MacPalette.selection)
        // A chosen row keeps its own wash under the pointer; only a press shows on it.
        XCTAssertEqual(MacHover.fill(hovering: true, pressed: false, chosen: true), .clear)
        XCTAssertEqual(MacHover.fill(hovering: true, pressed: true, chosen: true), MacPalette.selection)
        // Half the selection's strength, in both looks.
        for scheme in [ColorScheme.light, .dark] {
            var env = EnvironmentValues()
            env.colorScheme = scheme
            let wash = MacHover.wash.resolve(in: env).opacity
            let selection = MacPalette.selection.resolve(in: env).opacity
            XCTAssertGreaterThan(wash, 0, "\(scheme)")
            XCTAssertEqual(wash, selection / 2, accuracy: 0.01, "\(scheme): the wash is lighter than a chosen row")
        }
    }

    func testTheWashComesQuicklyAndGoesALittleSlowerAndReduceMotionHasNone() {
        XCTAssertEqual(MacHover.inDuration, 0.1)
        XCTAssertEqual(MacHover.outDuration, 0.15)
        XCTAssertNotNil(MacHover.animation(entering: true, reduceMotion: false))
        XCTAssertNotNil(MacHover.animation(entering: false, reduceMotion: false))
        XCTAssertNil(MacHover.animation(entering: true, reduceMotion: true), "with Reduce Motion it's simply there")
        XCTAssertNil(MacHover.animation(entering: false, reduceMotion: true), "and simply gone")
    }

    func testTheSettingsRowKeepsTheRowsEdge() {
        // One sidebar row and the list's room round it, moved in by the disclosure triangle's width when Lists has one.
        XCTAssertEqual(MacShellView.settingsFootHeight, 40)
        XCTAssertEqual(MacShellView.disclosureIndent, 9)
    }
}
