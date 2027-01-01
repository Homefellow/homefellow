import XCTest

final class PersonalPagesUITests: XCTestCase {
    override func setUp() { continueAfterFailure = false }
    override func tearDown() {
        if pad { XCUIApplication.prepareOrientation(.portrait) }
    }

    private var pad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    private func launch(_ place: String, voice: Bool = false) -> XCUIApplication {
        let app = XCUIApplication()
        // Start on the requested page so the initial tab transition cannot
        // overlap the voice stage or the first rail tap.
        app.launchEnvironment["HFPreviewAtPlace"] = "1"
        app.launchArguments = ["-HFPreview", "YES", "-HFPreviewAllApps", "YES", "-HFPlace", place]
        if voice {
            app.launchArguments += ["-HFVoiceStage", "YES"]
        }
        app.launch()
        return app
    }

    private func shot(_ name: String) throws {
        guard let folder = ProcessInfo.processInfo.environment["HF_SHOTS"], !folder.isEmpty else { return }
        try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true)
        let file = URL(fileURLWithPath: folder).appendingPathComponent("\(pad ? "pad" : "phone")-\(name).png")
        Thread.sleep(forTimeInterval: 0.8)
        try XCUIScreen.main.screenshot().pngRepresentation.write(to: file)
    }

    func testVoiceStageReturnsToTheSameChat() throws {
        let app = launch("ask", voice: true)
        let back = app.buttons["ask:back-to-chat"].firstMatch
        XCTAssertTrue(back.existsOrWait(timeout: 25))
        XCTAssertTrue(app.staticTexts["Tomorrow at 10 am, at Paws & Claws."].existsOrWait(timeout: 5))
        try shot("voice")
        back.waitForTapTarget(in: app)
        back.tap()
        XCTAssertTrue(back.waitForDismissal(timeout: 5))
        XCTAssertTrue(app.staticTexts["Ask about the Riveras"].firstMatch.existsOrWait(timeout: 8))
        try shot("ask")
    }

    func testTodayForecast() throws {
        let app = XCUIApplication.interactiveToday(allApps: true, weather: "day")
        let forecast = app.buttons["today.weather"].firstMatch
        XCTAssertTrue(forecast.existsOrWait(timeout: 15))
        if pad {
            // The header can still be moving when its weather button first
            // appears. Rotate the loaded board, then recheck before the tap.
            forecast.waitForTapTarget(in: app)
            app.turn(to: .landscapeLeft)
            app.turn(to: .portrait)
            XCTAssertFalse(app.tabBars.firstMatch.isHittable, "The dock is the only tablet navigation bar")
        }
        try shot("today")
        forecast.waitForTapTarget(in: app)
        forecast.tap()
        app.staticTexts["Daily forecast"].firstMatch.expectSheetContent(in: app, after: forecast)
        try shot("weather")
        app.buttons["Done"].firstMatch.tap()
        XCTAssertTrue(forecast.existsOrWait(timeout: 5))
    }

    func testCalendarModesAndRotation() throws {
        // A direct preview launch can leave Today selected. Open Planner from
        // the visible dock or tab bar within the same 25-second budget.
        let app = XCUIApplication.interactiveToday(allApps: true)
        let deadline = ProcessInfo.processInfo.systemUptime + 25
        // Both the dock and tab bar can appear while Today is still loading.
        // TodayBoard enables Customize when the first board is available.
        let customize = app.buttons["Customize Today"].firstMatch
        let loaded = customize.wait(for: \.isEnabled, toEqual: true, timeout: 24)
        XCTAssertTrue(loaded, "Today did not load. " + calendarSelectorDiagnostic(app))

        let planner = (pad ? app.buttons["Planner"] : app.tabBars.buttons["Planner"]).firstMatch
        let timeout = max(0, deadline - 1 - ProcessInfo.processInfo.systemUptime)
        if pad {
            // After an unavailable check, require two tappable checks in a row
            // before the only tap. Log the timing without exposing screen content.
            let started = ProcessInfo.processInfo.systemUptime
            var previouslyUnavailable = false
            let ready = NSPredicate { _, _ in
                let hittable = planner.isHittable
                let elapsed = Int((ProcessInfo.processInfo.systemUptime - started) * 1_000)
                print("calendar-selector dock-hittable=\(hittable) elapsed-ms=\(elapsed)")
                defer { previouslyUnavailable = !hittable }
                return hittable && !previouslyUnavailable
            }
            let target = XCTNSPredicateExpectation(predicate: ready, object: nil)
            XCTAssertEqual(XCTWaiter.wait(for: [target], timeout: timeout), .completed, calendarSelectorDiagnostic(app))
        } else {
            XCTAssertTrue(planner.wait(for: \.isHittable, toEqual: true, timeout: timeout), calendarSelectorDiagnostic(app))
        }
        planner.tap()
        let modes = app.segmentedControls.firstMatch
        let remaining = max(0, deadline - ProcessInfo.processInfo.systemUptime)
        XCTAssertTrue(modes.waitForExistence(timeout: remaining), calendarSelectorDiagnostic(app))
        if pad {
            app.turn(to: .landscapeLeft)
        }
        // The toolbar can expose its segments before the phone's navigation
        // transition or the tablet's rotation has settled. Tap Week only once.
        modes.buttons["Week"].waitForTapTarget(in: app)
        // Check all modes before rotating back. XCTest can spend a minute
        // waiting for each subsequent tap to settle after iPad rotation.
        for label in (pad ? ["Week", "Agenda", "Month"] : ["Week", "Month", "Agenda"]) {
            let tab = modes.buttons[label]
            tab.tap()
            XCTAssertTrue(tab.wait(for: \.isSelected, toEqual: true, timeout: 5),
                          "Expected \(label). " + calendarSelectorDiagnostic(app))
            try shot("calendar-\(label.lowercased())")
            if pad && label == "Month" {
                // Let the mode change finish before starting another rotation.
                tab.waitForTapTarget(in: app)
                app.turn(to: .portrait)
                XCTAssertTrue(tab.wait(for: \.isSelected, toEqual: true, timeout: 5))
                try shot("month-upright")
            }
        }
    }

    // XCTest evaluates the message only on failure. Read one snapshot and report only fixed tokens.
    private func calendarSelectorDiagnostic(_ app: XCUIApplication) -> String {
        print("calendar-selector snapshot=requested")
        guard let root = try? app.snapshot() else {
            return "calendar-selector snapshot=unavailable destination=unknown shell=unknown segmented=unknown"
        }
        let destinations = ["Today": "today", "Planner": "planner", "Ask": "ask", "Household": "household", "Apps": "apps"]
        var tabs = Set<String>(), selected = Set<String>()
        var planners = 0, enabledOnScreen = 0
        var keyboard = false
        var segmented = false
        var selectedMode = "none"
        func visit(_ element: XCUIElementSnapshot) {
            if element.elementType == .keyboard { keyboard = true }
            if element.elementType == .segmentedControl {
                segmented = true
                for button in element.children where button.isSelected {
                    if ["Agenda", "Week", "Month"].contains(button.label) { selectedMode = button.label }
                }
            }
            if element.elementType == .button, let tab = destinations[element.label] {
                tabs.insert(tab)
                if element.isSelected { selected.insert(tab) }
                if tab == "planner" {
                    planners += 1
                    if element.isEnabled && root.frame.intersects(element.frame) { enabledOnScreen += 1 }
                }
            }
            element.children.forEach(visit)
        }
        visit(root)

        // This fixture enables all tabs. Partial matches can be buttons in the page itself.
        let navigation: String
        if tabs.isEmpty {
            navigation = "destination=none shell=no"
        } else if tabs.count == destinations.count {
            let destination = selected.count == 1 ? selected.first : nil
            navigation = "destination=\(destination ?? "unknown") shell=yes"
        } else {
            navigation = "destination=unknown shell=unknown"
        }
        return "calendar-selector snapshot=answered \(navigation) segmented=\(segmented ? "yes" : "no") mode=\(selectedMode) "
            + "planner-enabled-in-frame=\(enabledOnScreen)/\(planners) keyboard=\(keyboard)"
    }

    func testTheTabletRailStaysAvailableAcrossApps() throws {
        try XCTSkipUnless(pad, "The tablet has a navigation rail")
        // Rotating a live scene can leave XCTest waiting a minute before
        // and after every tap. Exercise the rail before the live resize.
        XCUIApplication.prepareOrientation(.landscapeLeft)
        let app = launch("home")
        let apps = app.buttons["Apps"].firstMatch
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.existsOrWait(timeout: 25))
        XCTAssertTrue(apps.exists)
        XCTAssertGreaterThan(app.frame.width, app.frame.height)
        XCTAssertLessThan(apps.frame.midX, app.frame.width * 0.2, "Apps should be in the leading rail")
        try shot("wide-home")
        for (name, file) in [("Lists", "lists"), ("Chores", "chores"), ("Address book", "contacts"), ("Photos", "photos")] {
            apps.tap()
            let option = app.buttons["appLibrary.\(file)"].firstMatch
            XCTAssertTrue(option.existsOrWait(timeout: 8), app.debugDescription)
            XCTAssertEqual(option.label, name)
            option.tap()
            // The rail can stay hittable while the library hands off to the new column.
            XCTAssertTrue(option.waitForDismissal(timeout: 8), app.debugDescription)
            // The two-pane address book puts the title in its list column.
            let title = file == "contacts" ? app.staticTexts[name] : app.navigationBars[name]
            XCTAssertTrue(title.firstMatch.existsOrWait(timeout: 8), app.debugDescription)
            XCTAssertTrue(apps.wait(for: \.isHittable, toEqual: true, timeout: 8))
            XCTAssertLessThan(apps.frame.midX, app.frame.width * 0.2, "Apps should stay in the leading rail in \(name)")
            try shot("wide-\(file)")
        }

        app.buttons["Household"].firstMatch.tap()
        XCTAssertTrue(kitchen.existsOrWait(timeout: 8))
        app.turn(to: .portrait)
        XCTAssertTrue(kitchen.exists)
        XCTAssertGreaterThan(apps.frame.midY, app.frame.height * 0.8, "Apps should move to the dock")
        app.turn(to: .landscapeLeft)
        XCTAssertTrue(kitchen.exists)
        XCTAssertTrue(apps.isHittable)
        XCTAssertLessThan(apps.frame.midX, app.frame.width * 0.2, "Apps should return to the leading rail")
    }
}
