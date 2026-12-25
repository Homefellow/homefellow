import XCTest

// Acts on the real iPhone app as a person would, one step per test, for android/scripts/interop.sh. The script
// passes words through the environment (TEST_RUNNER_HF_TITLE reaches the test as HF_TITLE) and reads what the app
// wrote (the debug build's last-invite.txt) itself.
final class Driver: XCTestCase {
    private let app = XCUIApplication(bundleIdentifier: "org.homefellow.app")
    private var env: [String: String] { ProcessInfo.processInfo.environment }

    override func setUp() {
        continueAfterFailure = false
    }

    private func open(_ place: String) {
        app.launchArguments = ["-HFPlace", place]
        app.launch()
    }

    /// Opens the invite and taps "Show a code to scan": the app makes the invite and keeps its link.
    func testShowInvite() {
        open("invite")
        let show = app.buttons["Show a code to scan"]
        XCTAssertTrue(show.waitForExistence(timeout: 60))
        show.tap()
        XCTAssertTrue(app.images["The invite's code"].waitForExistence(timeout: 60) || app.otherElements["The invite's code"].exists)
    }

    /// Adds a to-do titled HF_TITLE through the new to-do sheet.
    func testAddTodo() throws {
        let title = try XCTUnwrap(env["HF_TITLE"])
        open("newtodo")
        // Wait for the sheet before looking up fields. Today also has an inline grocery field.
        let sheet = app.navigationBars["New to-do"].firstMatch
        XCTAssertTrue(sheet.waitForExistence(timeout: 30))
        let field = app.descendants(matching: .any).matching(identifier: "Title").firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 10), app.debugDescription)
        field.tap()
        field.typeText(title)
        // Today also has an Add to-do button behind the sheet.
        let actions = app.buttons.matching(identifier: "Add to-do")
        XCTAssertTrue(actions.firstMatch.waitForExistence(timeout: 10))
        let add = try XCTUnwrap(actions.allElementsBoundByIndex.first { $0.isHittable && $0.isEnabled })
        add.tap()
        XCTAssertTrue(sheet.waitForNonExistence(timeout: 20))
    }

    /// Opens the to-dos and waits until one titled HF_TITLE is there (the app keeps in step as it opens).
    func testSeesTodo() throws {
        let title = try XCTUnwrap(env["HF_TITLE"])
        for _ in 0..<6 {
            open("todos")
            // The row combines its title, check action and timing in one accessibility label.
            let row = app.descendants(matching: .any)
                .matching(NSPredicate(format: "label CONTAINS %@", title)).firstMatch
            if !row.waitForExistence(timeout: 5) || !row.isHittable {
                app.swipeUp()
            }
            if row.waitForExistence(timeout: 10) { return }
        }
        XCTFail("\(title) never arrived")
    }

    /// Opens Today and waits until text containing HF_TITLE is there.
    func testSeesText() throws {
        let text = try XCTUnwrap(env["HF_TITLE"])
        for _ in 0..<6 {
            open("today")
            let match = app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", text)).firstMatch
            if match.waitForExistence(timeout: 20) { return }
        }
        XCTFail("\(text) never appeared")
    }

    /// Joins with the link in HF_LINK as HF_NAME, someone the household already has, then passes the rest of joining.
    /// (Answering as someone new isn't driven: in these runs "Someone else" was tapped and the name's box never came.)
    func testJoin() throws {
        let link = try XCTUnwrap(env["HF_LINK"].flatMap(URL.init(string:)))
        let name = try XCTUnwrap(env["HF_NAME"])
        app.launchArguments = []
        app.launch()
        app.open(link)
        let face = app.buttons[name].firstMatch
        XCTAssertTrue(face.waitForExistence(timeout: 90), app.debugDescription)
        let hi = app.staticTexts["Hi, \(name)."]
        for _ in 0..<10 where !hi.exists {
            face.tap()
            _ = hi.waitForExistence(timeout: 3)
        }
        XCTAssertTrue(hi.exists, app.debugDescription)
        // The calendar choice can be below the fold, even on a large iPhone.
        // Joining finishes only when the personal tabs are available.
        for label in ["Next", "Not now"] {
            let button = app.buttons[label].firstMatch
            XCTAssertTrue(button.waitForExistence(timeout: 30), "Expected \(label)")
            for _ in 0..<3 where !button.isHittable { app.swipeUp() }
            XCTAssertTrue(button.isHittable)
            button.tap()
        }
        XCTAssertTrue(app.buttons["Apps"].firstMatch.waitForExistence(timeout: 30))
        XCTAssertTrue(app.buttons["Add to-do"].firstMatch.waitForExistence(timeout: 10))
    }

    /// Opens Settings → Devices → Add a device side by side, enters HF_CODE (an Android tablet's hfnear2: code),
    /// chooses "The household's, shared", taps Add, and waits for the household copy to finish sending over iroh.
    func testAdmitNearShared() throws {
        let code = try XCTUnwrap(env["HF_CODE"])
        open("settings-phones")
        // The button combines its title and descriptive sentence in VoiceOver.
        let add = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Add a device side by side")).firstMatch
        XCTAssertTrue(add.waitForExistence(timeout: 30), "Expected the side-by-side action")
        if !add.isHittable { app.swipeUp() }
        add.tap()

        let field = app.descendants(matching: .any)
            .matching(NSPredicate(format: "elementType IN %@", [XCUIElement.ElementType.textView.rawValue, XCUIElement.ElementType.textField.rawValue]))
            .firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 20), "Expected the code field")
        field.tap()
        field.typeText(code)
        let go = app.buttons["Go"].firstMatch
        XCTAssertTrue(go.waitForExistence(timeout: 10), "Expected Go after entering the code")
        if !go.isHittable { app.swipeUp() }
        XCTAssertTrue(go.isEnabled, "Expected to recognize the code shown by the tablet")
        go.tap()

        let shared = app.buttons["The household's, shared"]
        XCTAssertTrue(shared.waitForExistence(timeout: 45), "Expected the shared device choice")
        if !shared.isHittable { app.swipeUp() }
        shared.tap()

        let confirm = app.scrollViews.buttons["Add"].firstMatch
        XCTAssertTrue(confirm.waitForExistence(timeout: 10), "Expected the admission action")
        if !confirm.isHittable { app.swipeUp() }
        XCTAssertTrue(confirm.isEnabled)
        confirm.tap()

        let done = app.scrollViews.buttons["Done"].firstMatch
        XCTAssertTrue(done.waitForExistence(timeout: 90), "Expected a completed transfer")
        if !done.isHittable { app.swipeUp() }
        done.tap()
    }
}
