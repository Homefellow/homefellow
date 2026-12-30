import XCTest

/// Exercises the real setup flow on an empty simulator against the local test mailbox.
/// TEST_RUNNER_HF_SETUP_PORT is supplied by the simulator harness.
final class NewHouseholdUITests: XCTestCase {
    private let app = XCUIApplication()
    private var pad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    private func shot(_ name: String) throws {
        guard let folder = ProcessInfo.processInfo.environment["HF_SHOTS"], !folder.isEmpty else { return }
        try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true)
        let file = URL(fileURLWithPath: folder).appendingPathComponent("\(pad ? "pad" : "phone")-\(name).png")
        Thread.sleep(forTimeInterval: 0.5)
        try XCUIScreen.main.screenshot().pngRepresentation.write(to: file)
    }

    private func tap(_ title: String, onCurrentPage: Bool = false, file: StaticString = #filePath, line: UInt = #line) {
        let button = app.buttons[title].firstMatch
        // Keep the normal wait during page transitions and while text input settles.
        let found = onCurrentPage ? button.existsOrWait(timeout: 10) : button.waitForExistence(timeout: 10)
        XCTAssertTrue(found, "Expected \(title)", file: file, line: line)
        if !button.isHittable { app.swipeUp() }
        button.tap()
    }

    func testStartingWithoutCalendarAccess() throws {
        #if targetEnvironment(simulator)
        continueAfterFailure = false
        let env = ProcessInfo.processInfo.environment
        guard let value = env["HF_SETUP_PORT"], let port = UInt16(value), port > 0 else {
            throw XCTSkip("Requires an empty simulator and the local setup mailbox")
        }
        app.launchArguments = ["-HFMailbox", "http://127.0.0.1:\(port)", "-ApplePersistenceIgnoreState", "YES"]
        app.launch()
        defer { try? shot("finish") }
        let title = app.textFields["Household name"].firstMatch
        XCTAssertTrue(title.waitForExistence(timeout: 15))
        try shot("welcome")
        title.tap()
        title.typeText("The Riveras")
        try shot("typing")
        tap("Start a household")
        try shot("meet")
        tap("You")
        let name = app.textFields["Your name"].firstMatch
        XCTAssertTrue(name.waitForExistence(timeout: 4))
        name.typeText("Sam")
        try shot("name")
        tap("Add")
        if app.buttons["Cancel"].firstMatch.isHittable { tap("Cancel", onCurrentPage: true) }
        tap("Back")
        XCTAssertEqual(title.value as? String, "The Riveras")
        tap("Start a household")
        XCTAssertTrue(app.buttons["It's just me"].firstMatch.waitForExistence(timeout: 5))
        let family = env["HF_SETUP_FAMILY"] == "1"
        if family {
            for (action, value) in [("Add a grown-up", "Jo"), ("Add a child", "Eli"), ("Add a pet", "Biscuit")] {
                tap(action, onCurrentPage: true)
                let field = app.textFields[action].firstMatch
                XCTAssertTrue(field.waitForExistence(timeout: 5))
                field.typeText(value)
                tap("Add")
                if app.buttons["Cancel"].firstMatch.isHittable { tap("Cancel", onCurrentPage: true) }
            }
        }
        try shot("family")
        tap(family ? "That's everyone" : "It's just me")
        XCTAssertTrue(app.buttons["Not now"].firstMatch.waitForExistence(timeout: 30))
        try shot("week")
        tap("Not now", onCurrentPage: true)
        let invitation = family ? "Invite Jo" : "Add another device"
        XCTAssertTrue(app.staticTexts[invitation].firstMatch.existsOrWait(timeout: 10))
        try shot("bring")
        tap("Go to Today")
        XCTAssertTrue(app.buttons["Apps"].firstMatch.waitForExistence(timeout: 25))
        XCTAssertTrue(app.buttons["Add an event"].firstMatch.existsOrWait(timeout: 5))
        XCTAssertTrue(app.buttons["Add a to-do"].firstMatch.isHittable)
        try shot("today")
        #endif
    }
}
