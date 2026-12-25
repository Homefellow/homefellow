import AppKit
import SwiftUI
import XCTest
@testable import Homefellow

// Native-first: the Mac's own controls, themed with the app's tokens. The system's own controls
// (checkboxes, radio buttons, switches, the sidebar's selection, focus rings) take the app's accent from the asset
// catalog, which is the app's control colour in both looks.

@MainActor
final class MacNativeControlsTests: XCTestCase {
    func testInitialsRemainLegibleOnTheWashOfEveryPersonColour() {
        func brightness(_ channels: [Double]) -> Double {
            let linear = channels.map { $0 <= 0.04045 ? $0 / 12.92 : pow(($0 + 0.055) / 1.055, 2.4) }
            return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
        }
        XCTAssertGreaterThanOrEqual(DesignTokens.people.count, 10)
        for dark in [false, true] {
            var env = EnvironmentValues()
            env.colorScheme = dark ? .dark : .light
            func rgb(_ colour: Color) -> [Double] {
                let c = colour.resolve(in: env)
                return [Double(c.red), Double(c.green), Double(c.blue)]
            }
            let wash = MacAvatarLook.wash(dark: dark)
            let row = rgb(MacPalette.row)
            for key in DesignTokens.people.keys {
                let tint = MacPalette.person(key)
                let ink = brightness(rgb(MacAvatarLook.initialInk(tint, dark: dark)))
                let paper = brightness(zip(rgb(tint), row).map { $0 * wash + $1 * (1 - wash) })
                let ratio = (max(ink, paper) + 0.05) / (min(ink, paper) + 0.05)
                XCTAssertGreaterThanOrEqual(ratio, 4.5, key + (dark ? " dark" : " light"))
            }
        }
    }

    func testTheAppsAccentIsTheControlColourInBothLooks() throws {
        let accent = try XCTUnwrap(NSColor(named: "AccentColor"), "the asset catalog carries the app's accent")
        for (name, scheme) in [(NSAppearance.Name.aqua, ColorScheme.light), (.darkAqua, .dark)] {
            var env = EnvironmentValues()
            env.colorScheme = scheme
            let want = MacPalette.controlOn.resolve(in: env)
            var got: NSColor?
            NSAppearance(named: name)?.performAsCurrentDrawingAppearance { got = accent.usingColorSpace(.sRGB) }
            let rgb = try XCTUnwrap(got)
            XCTAssertEqual(Float(rgb.redComponent), want.red, accuracy: 0.01, "\(name.rawValue)")
            XCTAssertEqual(Float(rgb.greenComponent), want.green, accuracy: 0.01, "\(name.rawValue)")
            XCTAssertEqual(Float(rgb.blueComponent), want.blue, accuracy: 0.01, "\(name.rawValue)")
        }
    }
}
