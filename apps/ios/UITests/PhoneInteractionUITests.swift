import XCTest

/// Exercise real hit targets, keyboard dismissal and form state on the phone.
final class PhoneInteractionUITests: XCTestCase {
    private func shot(_ name: String) throws {
        guard let folder = ProcessInfo.processInfo.environment["HF_SHOTS"], !folder.isEmpty else { return }
        try XCUIScreen.main.screenshot().pngRepresentation.write(to: URL(fileURLWithPath: folder).appendingPathComponent(name + ".png"))
    }

    private func groceries() throws -> XCUIApplication {
        try XCTSkipUnless(UIDevice.current.userInterfaceIdiom == .phone, "Uses the iPhone tab bar")
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["HFPreviewAtPlace"] = "1"
        app.launchArguments = ["-HFPreview", "YES", "-HFPreviewAllApps", "YES", "-HFPlace", "groceries"]
        app.launch()
        XCTAssertTrue(app.buttons["Milk"].firstMatch.waitForExistence(timeout: 15), app.debugDescription)
        return app
    }

    func testTabBarRemainsLiveDuringUndo() throws {
        let app = try groceries()
        app.buttons["Add Bread"].firstMatch.tap()
        let bread = app.buttons["Bread"].firstMatch
        XCTAssertTrue(bread.waitForExistence(timeout: 4))
        XCTAssertFalse(app.buttons["Undo"].firstMatch.exists)
        bread.swipeLeft()
        app.buttons["Remove"].firstMatch.tap()
        XCTAssertTrue(app.buttons["Undo"].firstMatch.waitForExistence(timeout: 4))
        let drawer = app.buttons["list.ticked"].firstMatch
        XCTAssertTrue(drawer.isHittable)
        XCTAssertLessThanOrEqual(app.buttons["Undo"].firstMatch.frame.maxY, drawer.frame.minY)
        app.tabBars.buttons["Today"].firstMatch.tap()
        XCTAssertTrue(app.buttons["Add"].firstMatch.waitForExistence(timeout: 4))
        app.tabBars.buttons["Apps"].firstMatch.tap()
        XCTAssertTrue(app.buttons["Milk"].firstMatch.waitForExistence(timeout: 4))
        app.tabBars.buttons["Apps"].firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Apps"].firstMatch.waitForExistence(timeout: 4))
    }

    func testTapAnywhereChecksOffAndRestores() throws {
        let app = try groceries()
        let milk = app.buttons["Milk"].firstMatch
        try shot("list")
        milk.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.5)).tap()
        XCTAssertTrue(milk.waitForNonExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Undo"].firstMatch.exists)
        app.buttons["list.ticked"].firstMatch.tap()
        XCTAssertTrue(milk.waitForExistence(timeout: 5))
        try shot("drawer")
        milk.tap()
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label == 'Milk' AND value BEGINSWITH 'To get'")).firstMatch.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Undo"].firstMatch.exists)
    }

    func testCheckedItemSwipeAndUndo() throws {
        let app = try groceries()
        let drawer = app.buttons["list.ticked"].firstMatch
        let milk = app.buttons["Milk"].firstMatch
        milk.tap()
        XCTAssertTrue(milk.waitForNonExistence(timeout: 5))
        drawer.tap()
        let eggs = app.buttons["Eggs"].firstMatch
        XCTAssertTrue(eggs.waitForExistence(timeout: 5))
        eggs.swipeLeft()
        app.buttons["Remove"].firstMatch.tap()
        let undo = app.buttons["Undo"].firstMatch
        XCTAssertTrue(undo.waitForExistence(timeout: 4))
        XCTAssertTrue(eggs.waitForNonExistence(timeout: 4))
        XCTAssertLessThanOrEqual(undo.frame.maxY, drawer.frame.minY)
        try shot("drawer-undo")
        undo.tap()
        XCTAssertTrue(eggs.waitForExistence(timeout: 5))
    }

    func testCenterAskAndApps() throws {
        let app = try groceries()
        let bar = app.tabBars.firstMatch
        XCTAssertEqual(bar.buttons.allElementsBoundByIndex.map(\.label), ["Today", "Planner", "Ask", "Household", "Apps"])
        bar.buttons["Planner"].tap()
        XCTAssertTrue(app.segmentedControls.buttons["Agenda"].firstMatch.waitForExistence(timeout: 5))
        bar.buttons["Ask"].tap()
        XCTAssertTrue(bar.buttons["Ask"].isSelected)
        bar.buttons["Apps"].tap()
        XCTAssertTrue(app.buttons["Milk"].firstMatch.waitForExistence(timeout: 5))
        bar.buttons["Apps"].tap()
        XCTAssertTrue(app.buttons["appLibrary.lists"].firstMatch.waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["appLibrary.contacts"].firstMatch.exists)
        XCTAssertTrue(app.buttons["appLibrary.photos"].firstMatch.exists)
        try shot("apps")
        app.buttons["appLibrary.lists"].firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Lists"].firstMatch.waitForExistence(timeout: 5))
    }

    func testDiscoverHouseholdApps() throws {
        try XCTSkipUnless(UIDevice.current.userInterfaceIdiom == .phone, "Uses the iPhone tab bar")
        continueAfterFailure = false
        let app = XCUIApplication.interactiveToday(allApps: false)
        let tab = app.tabBars.buttons["Apps"].firstMatch
        XCTAssertTrue(tab.waitForExistence(timeout: 15))
        tab.waitForTapTarget(in: app)
        tab.tap()
        let contacts = app.buttons["appSetup.contacts"].firstMatch
        XCTAssertTrue(contacts.waitForExistence(timeout: 5),
                      "Apps selected: \(tab.isSelected), Contacts already active: \(app.buttons["appLibrary.contacts"].firstMatch.exists)")
        XCTAssertTrue(app.buttons["appSetup.photos"].firstMatch.exists)
        XCTAssertFalse(app.buttons["appLibrary.contacts"].firstMatch.exists)
        try shot("discover")
        contacts.tap()
        app.alerts.buttons["Cancel"].firstMatch.tap()
        XCTAssertFalse(app.buttons["appLibrary.contacts"].firstMatch.exists)
        contacts.tap()
        app.alerts.buttons["Turn On"].firstMatch.tap()
        XCTAssertTrue(app.buttons["appLibrary.contacts"].firstMatch.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["appLibrary.photos"].firstMatch.exists)
        try shot("one-app")
        app.buttons["Manage apps"].firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Household apps"].waitForExistence(timeout: 5))
        app.buttons["Done"].firstMatch.tap()
    }

    func testSearchInAppsOpensAListAndKeepsTheIndexInBackHistory() throws {
        let app = try groceries()
        app.tabBars.buttons["Apps"].firstMatch.waitForTapTarget(in: app)
        app.tabBars.buttons["Apps"].firstMatch.tap()
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.waitForExistence(timeout: 5))
        search.tap()
        search.typeText("grocer")
        let result = app.buttons["Groceries"].firstMatch
        XCTAssertTrue(result.waitForExistence(timeout: 5))
        result.tap()
        XCTAssertTrue(app.buttons["Milk"].firstMatch.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Lists"].firstMatch.waitForExistence(timeout: 5))
    }

    func testActiveListShortcutAndContactSearch() throws {
        let app = try groceries()
        let apps = app.tabBars.buttons["Apps"].firstMatch
        XCTAssertTrue(apps.wait(for: \.isHittable, toEqual: true, timeout: 5), app.debugDescription)
        apps.tap()
        XCTAssertTrue(app.buttons["appLibrary.lists"].firstMatch.waitForExistence(timeout: 5), app.debugDescription)
        // The active lists load after the tiles and may start below the fold.
        let shortcut = app.buttons["Costco"].firstMatch
        if !shortcut.isHittable { app.swipeUp() }
        XCTAssertTrue(shortcut.wait(for: \.isHittable, toEqual: true, timeout: 5), app.debugDescription)
        shortcut.tap()
        XCTAssertTrue(app.buttons["Coffee beans"].firstMatch.waitForExistence(timeout: 5))
        apps.tap()
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.waitForExistence(timeout: 5))
        search.tap()
        search.typeText("contacts")
        let contacts = app.buttons["appLibrary.contacts"].firstMatch
        XCTAssertTrue(contacts.waitForExistence(timeout: 4))
        XCTAssertFalse(app.buttons["appLibrary.lists"].firstMatch.exists)
        contacts.tap()
        XCTAssertTrue(app.navigationBars["Address book"].firstMatch.waitForExistence(timeout: 5))
    }

    func testInlineEditPersistsAfterSaving() throws {
        let app = try groceries()
        let milk = app.buttons["Milk"].firstMatch
        XCTAssertGreaterThanOrEqual(milk.frame.height.rounded(), 44)
        milk.swipeLeft()
        XCTAssertTrue(app.buttons["Edit"].firstMatch.waitForExistence(timeout: 4))
        try shot("swipe")
        app.buttons["Edit"].firstMatch.tap()
        let field = app.textFields["list.editItem"].firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.5)).tap()
        field.typeText(" powder")
        app.buttons["Save"].firstMatch.tap()
        XCTAssertTrue(app.buttons["Milk powder"].firstMatch.waitForExistence(timeout: 5))
    }

    func testChangingOnlyTheDayAsksBeforeDiscardingAnEvent() throws {
        try XCTSkipUnless(UIDevice.current.userInterfaceIdiom == .phone, "Uses the iPhone day buttons")
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-HFPreview", "YES", "-HFPlace", "newevent"]
        app.launch()
        let tomorrow = app.buttons["Tomorrow"].firstMatch
        XCTAssertTrue(tomorrow.waitForExistence(timeout: 15))
        tomorrow.tap()
        app.buttons["Cancel"].firstMatch.tap()
        let discard = app.buttons["Discard"].firstMatch
        XCTAssertTrue(discard.waitForExistence(timeout: 5))
        discard.tap()
        XCTAssertTrue(app.navigationBars["New event"].firstMatch.waitForNonExistence(timeout: 5))
    }

    func testKeyboardCanBeDismissedWithoutLosingAnItem() throws {
        let app = try groceries()
        let field = app.textFields.firstMatch
        field.tap()
        field.typeText("Pears")
        let add = app.buttons["Add"].firstMatch
        XCTAssertTrue(add.waitForExistence(timeout: 4))
        XCTAssertGreaterThanOrEqual(add.frame.height.rounded(), 44)
        app.buttons["Hide keyboard"].firstMatch.tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForNonExistence(timeout: 4))
        XCTAssertEqual(field.value as? String, "Pears")
        XCTAssertTrue(app.tabBars.buttons["Household"].firstMatch.isHittable)
    }
}
