import XCTest

// Links handed to the app by the system, through the app's own scene delegate (App/HomefellowApp.swift, then
// App/Incoming.swift): an invite link while the app is running in a household, the app's own and the web's. Runs the
// preview household (no mailbox).
final class LinksUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    /// The banner lasts eight seconds. A SpringBoard lookup can block longer
    /// than that, so watch for direct delivery first and only then check for Open.
    private func open(_ link: String, in app: XCUIApplication, expecting note: XCUIElement,
                      file: StaticString = #filePath, line: UInt = #line) {
        app.open(URL(string: link)!)
        if !note.existsOrWait(timeout: 8) {
            let ask = XCUIApplication(bundleIdentifier: "com.apple.springboard").buttons["Open"]
            if ask.waitForExistence(timeout: 3) { ask.tap() }
            XCTAssertTrue(note.existsOrWait(timeout: 12), "Missing existing-household banner after opening the invite.",
                          file: file, line: line)
        }
    }

    /// Someone already in the household is told so, for the app's own link and the web's.
    func testAnInviteInAHouseholdSaysYoureAlreadyIn() {
        let app = XCUIApplication()
        app.launchArguments = ["-HFPreview", "YES", "-HFPlace", "today", "-setup.underway", "NO"]
        app.launch()
        XCTAssertTrue(app.buttons["Add"].firstMatch.waitForExistence(timeout: 60), app.debugDescription)
        let note = app.staticTexts["You're already in the Riveras."]
        XCTAssertFalse(note.exists)
        open("homefellow://join?invite=hf1-abc123-def456-mailbox", in: app, expecting: note)
        // Wait out the first banner so it cannot satisfy the web link assertion.
        XCTAssertTrue(note.waitForNonExistence(timeout: 15), app.debugDescription)
        open("https://homefellow.org/join#hf1-abc123-def456-mailbox", in: app, expecting: note)
    }
}
