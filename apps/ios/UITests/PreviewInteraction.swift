import XCTest

extension XCUIElement {
    /// Preview navigation can publish a destination before the first tap reaches it.
    /// Require two matching, interactive snapshots. Never send the gesture twice.
    func waitForTapTarget(in app: XCUIApplication, file: StaticString = #filePath, line: UInt = #line) {
        var previous: CGRect?
        let ready = NSPredicate { _, _ in
            guard app.state == .runningForeground, self.exists, self.isEnabled, self.isHittable else {
                previous = nil
                return false
            }
            let current = self.frame
            defer { previous = current }
            return !current.isEmpty && current == previous
        }
        let result = XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: ready, object: nil)], timeout: 12)
        if result != .completed {
            XCTFail("Tap target did not settle. Foreground: \(app.state == .runningForeground), "
                + "exists: \(exists), hittable: \(exists && isHittable), sheets: \(app.sheets.count), "
                + "alerts: \(app.alerts.count), keyboards: \(app.keyboards.count)", file: file, line: line)
        }
    }
}
