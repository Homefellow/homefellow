import XCTest

extension XCUIApplication {
    /// Change the initial orientation between tests without rotating a previous
    /// test's scene. XCTest can wait a minute for that scene's animation to end.
    /// Rotations under test use turn(to:) on the running app instead.
    static func prepareOrientation(_ orientation: UIDeviceOrientation) {
        guard XCUIDevice.shared.orientation != orientation else { return }
        let previous = XCUIApplication()
        if previous.state != .notRunning {
            previous.terminate()
        } else {
            // A cold simulator can accept a rotation before XCTest can read
            // the active applications. Wait for an accessible system window.
            let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
            guard springboard.windows.firstMatch.waitForExistence(timeout: 10) else {
                XCTFail("SpringBoard did not expose a window before rotation")
                return
            }
        }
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
    func waitForTapTarget(in app: XCUIApplication, onInitialPreview: Bool = false, timeout: TimeInterval = 24,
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
        // A cold preview's first accessibility query can block for longer
        // than the settling window. Start that window after the initial
        // sample so XCTest can still confirm the frame at its normal cadence.
        if onInitialPreview { _ = ready.evaluate(with: nil) }
        let result = XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: ready, object: nil)], timeout: timeout)
        if result != .completed {
            XCTFail("Tap target did not settle. Foreground: \(app.state == .runningForeground), "
                + "exists: \(exists), hittable: \(exists && isHittable), sheets: \(app.sheets.count), "
                + "alerts: \(app.alerts.count), keyboards: \(app.keyboards.count)", file: file, line: line)
        }
    }
}

#if DEBUG && targetEnvironment(simulator)
/// A suite may keep its process while asking for a new preview runner, model and view tree.
/// A failed handoff must fail the test. Never hide a crash by silently launching again.
final class InstalledPreviewSession {
    enum Group: String {
        case groceries = "HF_GROCERY_SESSION"
        case household = "HF_HOUSEHOLD_SESSION"
    }

    private enum Failure: Error {
        case unexpectedExit(String)
        case missingReply(String, Int)
    }

    private let flag: String
    private var active: (app: XCUIApplication, id: String, generation: Int)?
    private var used = false

    init(_ group: Group) { flag = group.rawValue }

    var enabled: Bool { ProcessInfo.processInfo.environment[flag] == "1" }

    func finish(_ run: XCTestRun?) {
        defer { used = false }
        // A skip for the other device didn't launch anything.
        if run?.totalFailureCount != 0 || (!used && run?.skipCount == 0) { end() }
    }

    func end() { active = nil }

    func open(_ configured: XCUIApplication, at place: String,
              verify: (XCUIApplication) throws -> Void = { _ in }) throws -> XCUIApplication {
        let previous = active
        active = nil
        let app = previous?.app ?? configured
        let id = previous?.id ?? UUID().uuidString
        let generation = (previous?.generation ?? -1) + 1
        let name = "org.homefellow.preview.\(id)"
        let center = CFNotificationCenterGetDarwinNotifyCenter()
        let reply = "\(name).ready.\(generation).\(place)"
        // Register before launch. Forward the generation-specific reply to XCTest
        // without passing any Swift object pointers through the C callback.
        let ready = XCTNSNotificationExpectation(name: Notification.Name(reply))
        CFNotificationCenterAddObserver(center, nil, { _, _, key, _, _ in
            guard let key else { return }
            NotificationCenter.default.post(name: Notification.Name(key.rawValue as String), object: nil)
        }, reply as CFString, nil, .deliverImmediately)
        defer { CFNotificationCenterRemoveObserver(center, nil, CFNotificationName(rawValue: reply as CFString), nil) }

        if previous == nil {
            app.launchEnvironment[flag + "_ID"] = id
            app.launch()
        } else {
            guard app.state == .runningForeground else { throw Failure.unexpectedExit(place) }
            let reset = CFNotificationName(rawValue: "\(name).reset.\(place)" as CFString)
            CFNotificationCenterPostNotification(center, reset, nil, nil, true)
        }
        guard XCTWaiter.wait(for: [ready], timeout: 15) == .completed else {
            throw Failure.missingReply(place, generation)
        }
        try verify(app)
        used = true
        active = (app, id, generation)
        print("\(flag) \(generation == 0 ? "boot" : "reset") \(id) \(generation)")
        return app
    }
}
#endif
