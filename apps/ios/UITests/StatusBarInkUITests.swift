import XCTest

// The status bar's clock as drawn, on the phone (App/StatusBarInk.swift sets its ink through the app's own root
// controller): dark on cream pages in the light look. Read from the screen's own pixels under the clock.
final class StatusBarInkUITests: XCTestCase {
    /// The simulator's own look, given back after.
    private var look: XCUIDevice.Appearance = .unspecified

    override func setUp() {
        continueAfterFailure = false
    }

    override func tearDown() {
        if look != .unspecified { XCUIDevice.shared.appearance = look }
    }

    /// Pixels under the clock that are near white and near black.
    private func clockInk() -> (light: Int, dark: Int) {
        let shot = XCUIScreen.main.screenshot().image
        guard let cg = shot.cgImage else { return (0, 0) }
        let scale = CGFloat(cg.width) / shot.size.width
        // In portrait the 16:9 phones (including SE) center the clock in a 20 pt status bar.
        // On taller phones the clock is on the leading side of the camera cutout.
        let centered = shot.size.height < 2 * shot.size.width
        let region = centered
            ? CGRect(x: shot.size.width / 2 - 42, y: 0, width: 84, height: 20)
            : CGRect(x: 24, y: 12, width: 96, height: 38)
        let box = region.applying(CGAffineTransform(scaleX: scale, y: scale)).integral
        let w = Int(box.width), h = Int(box.height)
        var px = [UInt8](repeating: 0, count: w * h * 4)
        let drawn = px.withUnsafeMutableBytes { buf -> Bool in
            guard let ctx = CGContext(data: buf.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
                  let crop = cg.cropping(to: box) else { return false }
            ctx.draw(crop, in: CGRect(x: 0, y: 0, width: w, height: h))
            return true
        }
        guard drawn else { return (0, 0) }
        var light = 0, dark = 0
        for i in stride(from: 0, to: px.count, by: 4) {
            let (r, g, b) = (px[i], px[i + 1], px[i + 2])
            if r > 225, g > 225, b > 225 { light += 1 }
            if r < 70, g < 70, b < 70 { dark += 1 }
        }
        return (light, dark)
    }

    // Sample the actual clock after the destination appears. Require two
    // dark readings so a single frame of the old page cannot pass the test.
    private func checkClock(on page: String, file: StaticString = #filePath, line: UInt = #line) {
        var previousDark = false
        var reading = (light: 0, dark: 0)
        let stable = NSPredicate { _, _ in
            reading = self.clockInk()
            let dark = reading.dark > 150
            defer { previousDark = dark }
            return dark && previousDark
        }
        let ready = XCTNSPredicateExpectation(predicate: stable, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [ready], timeout: 5), .completed,
                       "Expected dark clock ink on \(page) (light \(reading.light), dark \(reading.dark))",
                       file: file, line: line)
    }

    func testTheClockIsDarkOnTodayAndLists() throws {
        try XCTSkipIf(UIDevice.current.userInterfaceIdiom == .pad, "the phone's tabs name the ink; a large screen keeps its own")
        look = XCUIDevice.shared.appearance
        XCUIDevice.shared.appearance = .light
        let app = XCUIApplication()
        // The light paper on Today stays the same at every hour.
        for hour in ["18", "22"] {
            app.launchArguments = ["-HFPreview", "YES", "-HFPlace", "today", "-HFPreviewAllApps", "YES", "-HFHour", hour]
            app.launch()
            XCTAssertTrue(app.buttons["Add"].firstMatch.existsOrWait(timeout: 60), app.debugDescription)
            XCTAssertTrue(app.buttons["Customize Today"].firstMatch.existsOrWait(timeout: 10))
            checkClock(on: "Today at \(hour):00")
        }

        let home = app.tabBars.buttons["Household"].firstMatch
        XCTAssertTrue(home.existsOrWait(timeout: 10))
        home.tap()
        XCTAssertTrue(app.buttons["Add to Household"].firstMatch.existsOrWait(timeout: 10))
        checkClock(on: "Home")

        // Lists: a cream page in the light look.
        let lists = app.tabBars.buttons["Apps"].firstMatch
        XCTAssertTrue(lists.existsOrWait(timeout: 10), app.debugDescription)
        lists.tap()
        app.buttons["appLibrary.lists"].firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Lists"].firstMatch.existsOrWait(timeout: 10))
        // The cream under it is light itself: the clock's own ink is what tells.
        checkClock(on: "Lists")
    }
}
