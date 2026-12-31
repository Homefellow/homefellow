import XCTest

extension XCUIApplication {
    /// Change the initial orientation between tests without rotating a previous
    /// test's scene. XCTest can wait a minute for that scene's animation to end.
    /// Rotations under test use turn(to:) on the running app instead.
    static func prepareOrientation(_ orientation: UIDeviceOrientation) {
        guard XCUIDevice.shared.orientation != orientation else { return }
        let previous = XCUIApplication()
        if previous.state != .notRunning { previous.terminate() }
        XCUIDevice.shared.orientation = orientation
    }

    /// An interactive Today fixture starts with its route and enabled apps in place.
    /// Startup appearance tests deliberately exercise an ordinary launch instead.
    static func interactiveToday(allApps: Bool, weather: String? = nil) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchEnvironment["HFPreviewAtPlace"] = "1"
        app.launchArguments = ["-HFPreview", "YES", "-HFPlace", "today",
                               "-HFPreviewAllApps", allApps ? "YES" : "NO"]
        if let weather { app.launchArguments += ["-HFPreviewWeather", weather] }
        app.launch()
        return app
    }

    func turn(to orientation: UIDeviceOrientation, file: StaticString = #filePath, line: UInt = #line) {
        if XCUIDevice.shared.orientation != orientation {
            XCUIDevice.shared.orientation = orientation
        }
        // Window rotation can trail the simulated device, particularly on a cold launch.
        let rotated = NSPredicate { _, _ in
            let frame = self.windows.firstMatch.frame
            return !frame.isEmpty && (frame.width > frame.height) == orientation.isLandscape
        }
        let ready = XCTNSPredicateExpectation(predicate: rotated, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [ready], timeout: 10), .completed,
                       "The app window did not rotate to \(orientation)", file: file, line: line)
    }
}

extension XCUIElement {
    /// For persistent content, check now before XCTest's first polling delay.
    /// Keep separate waits for transitions and for a target to be ready to tap.
    func existsOrWait(timeout: TimeInterval) -> Bool {
        exists || waitForExistence(timeout: timeout)
    }

    /// Only for a previously visible element, followed by a check of the new UI.
    /// Confirm absence across two snapshots and back off during slow transitions.
    func waitForDismissal(timeout: TimeInterval) -> Bool {
        Self.confirmDismissal(timeout: timeout) { !self.exists }
    }

    static func confirmDismissal(timeout: TimeInterval, absentInSnapshot: () throws -> Bool) rethrows -> Bool {
        let deadline = ProcessInfo.processInfo.systemUptime + timeout
        var delay = 0.2
        var wasAbsent = false
        while true {
            let absent = try absentInSnapshot()
            if absent && wasAbsent { return true }
            wasAbsent = absent
            let remaining = deadline - ProcessInfo.processInfo.systemUptime
            guard remaining > 0 else { return false }
            if absent { delay = 0.2 }
            RunLoop.current.run(until: Date(timeIntervalSinceNow: min(delay, remaining)))
            delay = min(delay * 2, 1)
        }
    }

    /// On failure record the presentation state without dumping household content.
    func expectSheetContent(in app: XCUIApplication, after sender: XCUIElement,
                            file: StaticString = #filePath, line: UInt = #line) {
        guard !waitForExistence(timeout: 5) else { return }
        XCTFail("Sheet content missing after tap. Foreground: \(app.state == .runningForeground), "
            + "sender visible: \(sender.exists && sender.isHittable), sheets: \(app.sheets.count), "
            + "alerts: \(app.alerts.count), keyboards: \(app.keyboards.count), "
            + "windows: \(app.windows.count), orientation: \(XCUIDevice.shared.orientation.rawValue)",
            file: file, line: line)
    }

    /// Preview navigation can publish a destination before the first tap reaches it.
    /// Require two matching, interactive snapshots. Never send the gesture twice.
    func waitForTapTarget(in app: XCUIApplication, onInitialPreview: Bool = false,
                          file: StaticString = #filePath, line: UInt = #line) {
        var previous: CGRect?
        let ready = NSPredicate { _, _ in
            // Reading each attribute separately can span multiple layouts. On a busy
            // simulator even one accessibility lookup can take several seconds.
            guard app.state == .runningForeground, let target = try? self.snapshot(),
                  target.isEnabled, self.isHittable else {
                previous = nil
                return false
            }
            let current = target.frame
            defer { previous = current }
            return !current.isEmpty && current == previous
        }
        // A directly launched preview can supply the first sample immediately.
        // Always let XCTest take the next sample at its normal cadence. After
        // any interaction or scroll, leave both samples on that schedule.
        let deadline = ProcessInfo.processInfo.systemUptime + 24
        if onInitialPreview { _ = ready.evaluate(with: nil) }
        let remaining = max(0, deadline - ProcessInfo.processInfo.systemUptime)
        let result = XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: ready, object: nil)], timeout: remaining)
        if result != .completed {
            XCTFail("Tap target did not settle. Foreground: \(app.state == .runningForeground), "
                + "exists: \(exists), hittable: \(exists && isHittable), sheets: \(app.sheets.count), "
                + "alerts: \(app.alerts.count), keyboards: \(app.keyboards.count)", file: file, line: line)
        }
    }
}
