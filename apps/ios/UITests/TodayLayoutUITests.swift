import XCTest

// Today's + and the iPad's inspector, tapped and looked at as a finger would, on the preview household. With
// HF_SHOTS set in the test runner's environment (TEST_RUNNER_HF_SHOTS=<folder> on xcodebuild's line), each test also
// saves what it saw there, for looking at.
final class TodayLayoutUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    override func tearDown() {
        if isPad { XCUIApplication.prepareOrientation(.portrait) }
    }

    private func launch(_ place: String, allApps: Bool = false) -> XCUIApplication {
        if place == "today" { return XCUIApplication.interactiveToday(allApps: allApps) }
        let app = XCUIApplication()
        app.launchArguments = ["-HFPreview", "YES", "-HFPlace", place] + (allApps ? ["-HFPreviewAllApps", "YES"] : [])
        app.launch()
        return app
    }

    private var isPad: Bool { UIDevice.current.userInterfaceIdiom == .pad }
    private var shotsFolder: String? {
        guard let folder = ProcessInfo.processInfo.environment["HF_SHOTS"], !folder.isEmpty else { return nil }
        return folder
    }

    // Read related layout measurements from one accessibility tree. A separate
    // query for each edge can put the dock and the inspector in different frames.
    private static func button(_ name: String, in root: XCUIElementSnapshot) -> XCUIElementSnapshot? {
        if root.elementType == .button, root.label == name || root.identifier == name { return root }
        for child in root.children {
            if let found = button(name, in: child) { return found }
        }
        return nil
    }

    /// Saves the screen as <name>.png in HF_SHOTS, when it's set.
    private func shot(_ name: String, after delay: TimeInterval = 0) {
        guard let folder = shotsFolder else { return }
        if delay > 0 { Thread.sleep(forTimeInterval: delay) }
        try? FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true)
        let device = isPad ? "ipad" : "iphone"
        try? XCUIScreen.main.screenshot().pngRepresentation.write(to: URL(fileURLWithPath: folder).appendingPathComponent("\(device)-\(name).png"))
    }

    /// Today's +: its menu opens, and New event and New to-do each open their form (on the phone's Today and on the
    /// iPad's board, whichever this runs on).
    func testTodayPlusOpensNewEventAndNewTodo() {
        let app = launch("today")
        for (choice, title) in [("New event", "New event"), ("New to-do", "New to-do")] {
            let add = app.buttons["Add"].firstMatch
            XCTAssertTrue(add.existsOrWait(timeout: 60), app.debugDescription)
            add.tap()
            let item = app.buttons[choice].firstMatch
            let opened = item.existsOrWait(timeout: 10)
            if choice == "New event" { shot("today-plus-menu") }
            XCTAssertTrue(opened, "+ opened no menu: \(app.debugDescription)")
            item.tap()
            XCTAssertTrue(app.navigationBars[title].existsOrWait(timeout: 10), "\(choice) opened no form: \(app.debugDescription)")
            app.buttons["Cancel"].firstMatch.tap()
            XCTAssertTrue(app.navigationBars[title].waitForDismissal(timeout: 10))
        }
    }

    func testTodayCardsAndLayout() {
        let app = launch("today", allApps: true)
        let edit = app.buttons["Customize Today"].firstMatch
        XCTAssertTrue(edit.existsOrWait(timeout: 40), app.debugDescription)
        XCTAssertTrue(app.staticTexts["Today’s schedule"].firstMatch.existsOrWait(timeout: 10), app.debugDescription)
        shot("today", after: 1)
        checkPersonFilter(in: app)
        if isPad {
            app.turn(to: .landscapeLeft)
            edit.waitForTapTarget(in: app)
            shot("today-wide")
        } else {
            app.swipeUp()
            shot("lists-and-stars", after: 1)
            app.swipeDown()
            edit.waitForTapTarget(in: app)
        }
        edit.tap()
        // TodayMountedTests checks both saved boards and rendered schedules.
        // Keep one physical save from the scrolled phone or rotated tablet.
        if shotsFolder != nil {
            let byPerson = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'By person'")).firstMatch
            XCTAssertTrue(byPerson.existsOrWait(timeout: 12), app.debugDescription)
            shot("layout")
            byPerson.tap()
            app.buttons["Save"].firstMatch.tap()
            XCTAssertTrue(byPerson.waitForDismissal(timeout: 10))
            shot("by-person", after: 1)
            edit.waitForTapTarget(in: app)
            edit.tap()
        }
        let next = app.buttons.matching(NSPredicate(format: "label BEGINSWITH '3-day'")).firstMatch
        XCTAssertTrue(next.existsOrWait(timeout: 10))
        next.tap()
        app.buttons["Save"].firstMatch.tap()
        XCTAssertTrue(app.staticTexts["Next 3 days"].existsOrWait(timeout: 10), app.debugDescription)
        shot("three-day")
    }

    private func checkPersonFilter(in app: XCUIApplication) {
        let eli = app.buttons["Eli"].firstMatch
        XCTAssertTrue(eli.existsOrWait(timeout: 30), app.debugDescription)
        let soccer = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Soccer'")).firstMatch
        XCTAssertTrue(soccer.existsOrWait(timeout: 10))
        eli.waitForTapTarget(in: app, onInitialPreview: true)
        eli.tap()
        XCTAssertTrue(eli.isSelected)
        XCTAssertTrue(soccer.waitForDismissal(timeout: 5))
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'Dentist'")).firstMatch.exists)
        XCTAssertTrue(app.staticTexts["Pack swim bag"].firstMatch.existsOrWait(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.staticTexts["Book Biscuit's grooming"].firstMatch.exists)
        shot("filtered")
        if !isPad {
            let calendar = app.buttons["Calendar"].firstMatch
            XCTAssertTrue(calendar.existsOrWait(timeout: 30), app.debugDescription)
            calendar.tap()
            let back = app.tabBars.buttons["Today"].firstMatch
            XCTAssertTrue(app.tabBars.buttons["Planner"].firstMatch.isSelected, app.debugDescription)
            XCTAssertTrue(app.segmentedControls.buttons["Agenda"].firstMatch.isSelected)
            let dentist = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'Dentist'")).firstMatch
            XCTAssertTrue(dentist.existsOrWait(timeout: 10))
            shot("calendar")
            back.tap()
            XCTAssertTrue(app.staticTexts["Today’s schedule"].firstMatch.existsOrWait(timeout: 10))
            XCTAssertTrue(eli.isSelected, "Back should restore the same filter")
            checkAppsRoundTrip(in: app)
            XCTAssertTrue(eli.isSelected)
        }
        eli.tap()
        XCTAssertTrue(soccer.existsOrWait(timeout: 5))
    }

    func testSharedTodayBoard() throws {
        try XCTSkipUnless(isPad, "Uses Family Screen")
        let app = XCUIApplication()
        let previewCode = "1234"
        app.launchArguments = ["-HFPreview", "YES", "-HFPlace", "screen-today", "-HFPreviewAllApps", "YES",
                               "-HFPreviewScreenCode", previewCode]
        app.launch()
        XCTAssertTrue(app.staticTexts["Today’s schedule"].firstMatch.existsOrWait(timeout: 40), app.debugDescription)
        XCTAssertFalse(app.buttons["Ask"].exists)
        shot("wall", after: 1)
        app.turn(to: .landscapeLeft)
        let edit = app.buttons["Customize Today"].firstMatch
        edit.waitForTapTarget(in: app)
        shot("wall-wide")

        edit.tap()
        let code = app.secureTextFields["Grown-up code"].firstMatch
        XCTAssertTrue(code.existsOrWait(timeout: 10), app.debugDescription)
        let save = app.buttons["Save"].firstMatch
        XCTAssertFalse(save.isEnabled)
        let next = app.buttons.matching(NSPredicate(format: "label BEGINSWITH '3-day'")).firstMatch
        next.tap()
        code.tap()
        code.typeText(previewCode)
        XCTAssertTrue(save.isEnabled)
        // The keyboard can still be moving the sheet when Save becomes enabled.
        save.waitForTapTarget(in: app)
        save.tap()
        XCTAssertTrue(app.staticTexts["Next 3 days"].firstMatch.existsOrWait(timeout: 10), app.debugDescription)
    }

    // Exercise the actual tab controls on both devices. WindowTransitionTests
    // also checks the value and identity of a restored editor in both layouts.
    private func checkAppsRoundTrip(in app: XCUIApplication) {
        let tabs = isPad ? app.buttons : app.tabBars.buttons
        let apps = tabs["Apps"].firstMatch
        let today = tabs["Today"].firstMatch
        XCTAssertTrue(today.isSelected)
        apps.tap()
        XCTAssertTrue(apps.isSelected)
        XCTAssertTrue(app.navigationBars["Apps"].existsOrWait(timeout: 5))
        XCTAssertFalse(app.sheets.firstMatch.exists)
        today.tap()
        XCTAssertTrue(today.isSelected, app.debugDescription)
        XCTAssertTrue(app.buttons["Add"].firstMatch.exists)
    }

    func testAppsOpensAnUnpinnedPlace() {
        let app = launch("today", allApps: true)
        let apps = app.buttons["Apps"].firstMatch
        XCTAssertTrue(apps.existsOrWait(timeout: 45), app.debugDescription)
        XCTAssertTrue(app.buttons["Today"].firstMatch.isSelected)
        if isPad { checkAppsRoundTrip(in: app) }
        apps.tap()
        let photos = app.buttons["appLibrary.photos"].firstMatch
        XCTAssertTrue(photos.existsOrWait(timeout: 10), app.debugDescription)
        shot("apps")
        photos.tap()
        XCTAssertTrue(photos.waitForDismissal(timeout: 10))
        XCTAssertTrue(app.navigationBars["Photos"].existsOrWait(timeout: 10), app.debugDescription)
        if isPad {
            XCTAssertTrue(apps.isSelected)
            app.turn(to: .landscapeLeft)
            XCTAssertTrue(apps.isSelected)
            XCTAssertTrue(app.navigationBars["Photos"].exists)
        }
        shot("photos-from-apps")
        if !isPad {
            XCTAssertTrue(apps.isSelected)
            app.navigationBars.buttons.firstMatch.tap()
            XCTAssertTrue(photos.existsOrWait(timeout: 5))
            app.buttons["appLibrary.chores"].firstMatch.tap()
            XCTAssertTrue(app.navigationBars["Chores"].existsOrWait(timeout: 5))
            apps.tap()
            XCTAssertTrue(photos.existsOrWait(timeout: 5))
            checkListReturn(in: app, apps: apps)
        }
    }

    func testTabletPickerEditsOnlyTheChosenShortcut() throws {
        try XCTSkipUnless(isPad, "Uses the tablet's shortcuts")
        XCUIApplication.prepareOrientation(.landscapeLeft)
        let app = launch("today", allApps: true)
        let apps = app.buttons["Apps"].firstMatch
        XCTAssertTrue(apps.existsOrWait(timeout: 45), "Apps did not appear")
        apps.waitForTapTarget(in: app, onInitialPreview: true)
        apps.tap()
        let shortcuts = app.navigationBars["Apps"].buttons["Shortcuts"].firstMatch
        func replace(_ old: String, with next: String) throws {
            // TabView keeps the other stacks alive. Stay on Apps across the
            // rotation and use the button in its navigation bar each time.
            XCTAssertTrue(apps.isSelected || apps.wait(for: \.isSelected, toEqual: true, timeout: 5))
            shortcuts.waitForTapTarget(in: app)
            shortcuts.tap()
            let edit = app.buttons["Edit shortcuts"].firstMatch
            XCTAssertTrue(edit.existsOrWait(timeout: 10),
                          "Edit shortcuts missing. Apps selected: \(apps.isSelected), "
                          + "toolbar button visible: \(shortcuts.isHittable), close button: \(app.buttons["Close"].exists)")
            edit.tap()
            // The Apps grid always contains Photos and Lists. Check the actual
            // pinned positions in the reopened picker after rotating as well.
            let picker = try app.snapshot()
            XCTAssertEqual(Self.button("appPicker.lists", in: picker)?.value as? String, "Shortcut 1")
            XCTAssertEqual(Self.button("appPicker.\(old)", in: picker)?.value as? String, "Shortcut 2")
            app.buttons["appPicker.\(next)"].firstMatch.tap()
            app.buttons["replaceShortcut.\(old)"].firstMatch.tap()
            XCTAssertTrue(edit.existsOrWait(timeout: 10))
            app.buttons["Close"].firstMatch.tap()
            XCTAssertTrue(edit.waitForDismissal(timeout: 10))
        }
        try replace("chores", with: "photos")
        // The grid can disappear before its popover finishes dismissing.
        // Let the anchor settle before rotating the live scene.
        shortcuts.waitForTapTarget(in: app)
        XCTAssertTrue(app.buttons["Photos"].firstMatch.existsOrWait(timeout: 10))
        XCTAssertTrue(app.buttons["Lists"].firstMatch.exists)
        shot("photos-pinned")
        app.turn(to: .portrait)
        XCTAssertTrue(app.buttons["Photos"].firstMatch.existsOrWait(timeout: 10))
        try replace("photos", with: "chores")
    }

    func testFamilyScreenPickerOnlyOffersWallApps() throws {
        try XCTSkipUnless(isPad, "Uses Family Screen")
        let app = launch("screen-today", allApps: true)
        let apps = app.buttons["Apps"].firstMatch
        XCTAssertTrue(apps.existsOrWait(timeout: 45), app.debugDescription)
        apps.tap()
        let lists = app.buttons["appPicker.lists"].firstMatch
        XCTAssertTrue(lists.existsOrWait(timeout: 10), app.debugDescription)
        let picker = try app.snapshot()
        XCTAssertNotNil(Self.button("appPicker.lists", in: picker))
        XCTAssertNotNil(Self.button("appPicker.chores", in: picker))
        XCTAssertNil(Self.button("appPicker.contacts", in: picker))
        XCTAssertNil(Self.button("appPicker.photos", in: picker))
        XCTAssertNil(Self.button("Edit shortcuts", in: picker))
        shot("wall-apps")
        lists.tap()
        XCTAssertTrue(lists.waitForDismissal(timeout: 10))
        XCTAssertTrue(app.buttons["Lists"].firstMatch.isSelected)
        let bread = app.buttons["Add Bread"].firstMatch
        XCTAssertTrue(bread.existsOrWait(timeout: 10))
        XCTAssertFalse(app.buttons["Add Rice"].exists)
        shot("wall-lists")
        bread.tap()
        XCTAssertTrue(bread.waitForDismissal(timeout: 10))
        XCTAssertTrue(app.buttons["Add Rice"].firstMatch.existsOrWait(timeout: 10))
        XCTAssertFalse(app.buttons["Undo"].exists)
    }

    func testTypingOnTodayKeepsTheGroceryField() {
        let app = launch("today", allApps: true)
        XCTAssertTrue(app.buttons["Apps"].firstMatch.existsOrWait(timeout: 45))
        if isPad { app.turn(to: .landscapeLeft) }
        let field = app.textFields["today.groceries.add"].firstMatch
        for _ in 0..<4 {
            if field.existsOrWait(timeout: 2) && field.isHittable { break }
            app.swipeUp()
        }
        XCTAssertTrue(field.isHittable, app.debugDescription)
        field.tap()
        let item = "Apricots"
        field.typeText(item)
        shot("grocery-typing")
        var typed = field.value as? String
        // On either screen size, typeText can return before UIKit delivers the last key.
        // Wait only for a nonempty prefix. Fail on any other mismatch as observed.
        if let first = typed, !first.isEmpty, first != item, item.hasPrefix(first) {
            print("Grocery field received \(first.count) of \(item.count) letters before the first read")
            let entered = NSPredicate(format: "value == %@", item)
            let typing = XCTNSPredicateExpectation(predicate: entered, object: field)
            let result = XCTWaiter.wait(for: [typing], timeout: 2)
            typed = field.value as? String
            XCTAssertEqual(result, .completed, "Grocery field started at \(first) and now reads \(typed ?? "nothing")")
        }
        XCTAssertEqual(typed, item)
        XCTAssertTrue(field.isHittable)
        if isPad {
            // Today shows this button while the field has focus. The keyboard has its own dismiss key.
            let hide = app.scrollViews.buttons["Hide keyboard"].firstMatch
            XCTAssertTrue(hide.isHittable)
            hide.tap()
            let deadline = ProcessInfo.processInfo.systemUptime + 5
            XCTAssertTrue(hide.waitForDismissal(timeout: 5), groceryKeyboard(in: app, expecting: item).detail)
            XCTAssertEqual(field.value as? String, item)
            // The button can disappear without dismissing the keyboard. Share the same five seconds.
            var state = groceryKeyboard(in: app, expecting: item)
            while state.kept && !state.hidden {
                let remaining = deadline - ProcessInfo.processInfo.systemUptime
                guard remaining > 0 else { break }
                RunLoop.current.run(until: Date(timeIntervalSinceNow: min(remaining, 0.1)))
                state = groceryKeyboard(in: app, expecting: item)
            }
            XCTAssertTrue(state.hidden && state.kept, state.detail)
        } else {
            app.buttons["Hide keyboard"].firstMatch.tap()
            XCTAssertTrue(app.keyboards.firstMatch.waitForDismissal(timeout: 5))
            XCTAssertEqual(field.value as? String, item)
            app.tabBars.buttons["Apps"].firstMatch.tap()
            app.buttons["appLibrary.lists"].firstMatch.tap()
            let row = app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH 'Groceries'")).firstMatch
            XCTAssertTrue(row.existsOrWait(timeout: 10))
            row.tap()
            let shared = app.textFields.firstMatch
            XCTAssertTrue(shared.existsOrWait(timeout: 5))
            XCTAssertEqual(shared.value as? String, item)
        }
    }

    // The docked keyboard may still be in the tree below the window after it slides out.
    // Inspect one screen at a time and keep the actual text out of the failure report.
    private func groceryKeyboard(in app: XCUIApplication, expecting item: String) -> (hidden: Bool, kept: Bool, detail: String) {
        guard let screen = try? app.snapshot() else { return (false, false, "Screen unavailable.") }
        var draft = "unavailable"
        var buttons = 0
        var keyboardInView = false
        func visit(_ element: XCUIElementSnapshot, inScrollView: Bool) {
            if element.elementType == .textField, element.identifier == "today.groceries.add",
               let value = element.value as? String {
                draft = value == item ? "matched" : "different"
            }
            if inScrollView, element.elementType == .button, element.label == "Hide keyboard" { buttons += 1 }
            if element.elementType == .keyboard, !element.frame.intersection(screen.frame).isEmpty {
                keyboardInView = true
            }
            for child in element.children {
                visit(child, inScrollView: inScrollView || element.elementType == .scrollView)
            }
        }
        visit(screen, inScrollView: false)
        let detail = "Snapshot found \(buttons) matching buttons, keyboard in view \(keyboardInView), draft \(draft)."
        return (!keyboardInView && buttons == 0, draft == "matched", detail)
    }

    // Keep this trip separate on iPad. A tab change immediately before
    // rotating the board can leave XCTest waiting for an animation.
    func testReturningToListsKeepsGroceries() throws {
        try XCTSkipUnless(isPad, "The phone checks this from the unpinned Apps journey")
        let app = launch("today", allApps: true)
        let apps = app.buttons["Apps"].firstMatch
        XCTAssertTrue(apps.existsOrWait(timeout: 45), app.debugDescription)
        apps.waitForTapTarget(in: app, onInitialPreview: true)
        apps.tap()
        checkListReturn(in: app, apps: apps)
        // Reselecting Apps from the resumed list must show the library again.
        apps.tap()
        XCTAssertTrue(app.buttons["appLibrary.chores"].firstMatch.existsOrWait(timeout: 8))
    }

    // The tablet opens the selected list alongside the index. The phone
    // pushes a detail and can return to the index with Back.
    private func checkListReturn(in app: XCUIApplication, apps: XCUIElement) {
        let listsTile = app.buttons["appLibrary.lists"].firstMatch
        listsTile.waitForTapTarget(in: app)
        listsTile.tap()
        if !isPad {
            XCTAssertTrue(app.tabBars.buttons["Apps"].firstMatch.isSelected)
            XCTAssertTrue(app.navigationBars["Lists"].firstMatch.existsOrWait(timeout: 5))
            let row = app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH 'Groceries'")).firstMatch
            XCTAssertTrue(row.existsOrWait(timeout: 10), app.debugDescription)
            row.tap()
        }
        let add = app.textFields.matching(NSPredicate(format: "placeholderValue == 'Add to Groceries'")).firstMatch
        XCTAssertTrue(add.existsOrWait(timeout: 10), app.debugDescription)
        // Only the phone pushes a detail page. Switching tabs mid-push can
        // leave XCTest waiting a minute for the navigation animation.
        if !isPad { add.waitForTapTarget(in: app) }
        shot("groceries")
        app.buttons["Household"].firstMatch.tap()
        XCTAssertTrue(app.buttons["Add to Household"].firstMatch.existsOrWait(timeout: 10))
        shot("home")
        apps.tap()
        XCTAssertTrue(add.existsOrWait(timeout: 10), app.debugDescription)
        XCTAssertTrue(apps.isSelected)
        shot("groceries-back")
        if !isPad {
            app.navigationBars.buttons.firstMatch.tap()
            XCTAssertTrue(app.navigationBars["Lists"].existsOrWait(timeout: 10))
        }
    }

    func testTabletTurnsWithAnEventOpen() throws {
        try XCTSkipUnless(isPad, "Uses the tablet's Calendar")
        XCUIApplication.prepareOrientation(.landscapeLeft)
        let app = launch("today", allApps: true)
        let calendar = app.buttons["Planner"].firstMatch
        XCTAssertTrue(calendar.existsOrWait(timeout: 45), app.debugDescription)
        let frame = calendar.frame
        XCTAssertFalse(frame.isEmpty)
        XCTAssertLessThan(frame.maxX, 240)
        shot("landscape-today")
        calendar.tap()
        let appointment = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'Dentist'")).firstMatch
        XCTAssertTrue(appointment.existsOrWait(timeout: 10), app.debugDescription)
        appointment.tap()
        let close = app.buttons["Close"].firstMatch
        XCTAssertTrue(close.existsOrWait(timeout: 10), app.debugDescription)
        shot("landscape-event")
        app.turn(to: .portrait)
        XCTAssertTrue(close.existsOrWait(timeout: 10))
        let window = try app.windows.firstMatch.snapshot()
        let planner = try XCTUnwrap(Self.button("Planner", in: window))
        XCTAssertTrue(planner.isSelected)
        XCTAssertGreaterThan(planner.frame.minY, window.frame.height * 0.75)
        shot("portrait-event")
        close.tap()
        XCTAssertTrue(close.waitForDismissal(timeout: 10))
        XCTAssertTrue(calendar.isSelected)
    }

    func testTurningTheTabletKeepsAnUnsavedEventEdit() throws {
        try XCTSkipUnless(isPad, "Uses the tablet's inspector")
        XCUIApplication.prepareOrientation(.landscapeLeft)
        let app = launch("event-own", allApps: true)
        let edit = app.buttons["Edit"].firstMatch
        XCTAssertTrue(edit.existsOrWait(timeout: 45), app.debugDescription)
        // The inspector exposes Edit while it is still sliding into place.
        edit.waitForTapTarget(in: app, onInitialPreview: true)
        edit.tap()
        let field = app.textFields["Title"].firstMatch
        XCTAssertTrue(field.existsOrWait(timeout: 10), app.debugDescription)
        field.tap()
        field.typeText(" visit")
        let draft = try XCTUnwrap(field.value as? String)
        XCTAssertTrue(draft.contains("visit"))
        app.turn(to: .portrait)
        XCTAssertTrue(field.existsOrWait(timeout: 10))
        XCTAssertEqual(field.value as? String, draft)
        XCTAssertTrue(app.buttons["Save"].firstMatch.isHittable)
    }

    /// Open in each orientation so both layouts reflow as the inspector slides in.
    /// The landscape test also checks the column after closing this same inspector.
    private func checkInspector(_ orientation: UIDeviceOrientation) throws -> XCUIApplication {
        XCUIApplication.prepareOrientation(orientation)
        let app = launch("todo", allApps: true)
        let done = app.buttons["Done"].firstMatch
        XCTAssertTrue(done.existsOrWait(timeout: 60), app.debugDescription)
        let renew = app.staticTexts["Renew the Honda's registration"].firstMatch
        XCTAssertTrue(renew.existsOrWait(timeout: 10), app.debugDescription)
        // This layout check needs Done's position. XCTest can report a
        // stable frame even when the button isn't tappable in portrait.
        // Take the first sample now. Require the same edge again on a scheduled
        // poll, then measure the board and dock in that confirming snapshot.
        var previous = try? done.snapshot().frame
        var layout: XCUIElementSnapshot?
        let stationary = NSPredicate { _, _ in
            guard let screen = try? app.snapshot(),
                  let frame = Self.button("Done", in: screen)?.frame, !frame.isEmpty else {
                previous = nil
                return false
            }
            defer { previous = frame }
            guard frame == previous else { return false }
            layout = screen
            return true
        }
        let settled = XCTNSPredicateExpectation(predicate: stationary, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [settled], timeout: 10), .completed,
                       "The inspector's leading edge did not settle")
        let way = orientation.isLandscape ? "landscape" : "portrait"
        shot("\(way)-todo")
        let screen = try XCTUnwrap(layout)
        let edge = try XCTUnwrap(previous).minX - 20
        // The dock spans the window below the inspector. Only content beside it must narrow.
        let bottom = orientation == .portrait ? try XCTUnwrap(Self.button("Planner", in: screen)).frame.minY : screen.frame.maxY
        // Measure every label in one layout, without a simulator query for each frame.
        var measured = 0
        func check(_ text: XCUIElementSnapshot) {
            text.children.forEach(check)
            guard text.elementType == .staticText else { return }
            let box = text.frame
            guard box.minX > 0, box.minX < edge, box.width > 0, box.minY < bottom else { return }
            measured += 1
            XCTAssertLessThanOrEqual(box.maxX, edge + 21, "\(way): “\(text.label)” runs under the inspector")
        }
        check(screen)
        XCTAssertGreaterThan(measured, 0, "\(way): no board text beside the inspector")
        return app
    }

    func testInspectorSitsBesideTheBoard() throws {
        try XCTSkipUnless(isPad, "the inspector is the iPad's")
        _ = try checkInspector(.portrait)
    }

    /// A to-do opened beside Today and closed, then Chores opened through Apps: Chores fills its whole column, with
    /// nothing kept back for the inspector that was open on Today (ipad-nc-008).
    func testAColumnIsWholeAfterAnInspectorCloses() throws {
        try XCTSkipUnless(isPad, "the inspector is the iPad's")
        let app = try checkInspector(.landscapeLeft)
        let close = app.buttons["Close"].firstMatch
        XCTAssertTrue(close.existsOrWait(timeout: 60), app.debugDescription)
        close.tap()
        XCTAssertTrue(close.waitForDismissal(timeout: 10), app.debugDescription)
        let apps = app.buttons["Apps"].firstMatch
        apps.waitForTapTarget(in: app)
        apps.tap()
        let chores = app.buttons["appLibrary.chores"].firstMatch
        XCTAssertTrue(chores.existsOrWait(timeout: 10), app.debugDescription)
        chores.tap()
        let bar = app.navigationBars["Chores"].firstMatch
        XCTAssertTrue(bar.existsOrWait(timeout: 10), app.debugDescription)
        let window = app.windows.firstMatch.frame
        let filled = NSPredicate { _, _ in bar.frame.maxX >= window.maxX - 1 }
        let reflow = XCTNSPredicateExpectation(predicate: filled, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [reflow], timeout: 5), .completed)
        shot("landscape-chores-after-inspector", after: 1)
        XCTAssertGreaterThanOrEqual(bar.frame.maxX, window.maxX - 1, "Chores is narrowed by \(window.maxX - bar.frame.maxX) pt with no inspector open")
    }
}
