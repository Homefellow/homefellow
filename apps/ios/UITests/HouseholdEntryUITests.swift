import XCTest

/// Follow the actual navigation links and pickers, including back and reopening a reviewed area.
final class HouseholdEntryUITests: XCTestCase {
    private var isPad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    // Share the catalog journeys across devices. Keep layout-sensitive cases on both.
    private enum Device { case phone, tablet, both }

    private func launch(_ place: String, on device: Device, allApps: Bool = false) throws -> XCUIApplication {
        try XCTSkipIf(device == .phone && isPad, "Covered on iPhone")
        try XCTSkipIf(device == .tablet && !isPad, "Covered on iPad")
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["HFPreviewAtPlace"] = "1"
        app.launchArguments = ["-HFPreview", "YES", "-HFPlace", place]
        if allApps { app.launchArguments += ["-HFPreviewAllApps", "YES"] }
        app.launch()
        if place == "home-empty" {
            // The seeded household also has area buttons. Only interact once
            // the empty list refresh has reached the board.
            let intro = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Pick an area to start.'")).firstMatch
            // A first accessibility snapshot on a busy simulator can take over ten seconds.
            XCTAssertTrue(intro.existsOrWait(timeout: 30), "Empty household introduction did not appear")
        }
        return app
    }

    // XCTest reports a partly visible row as hittable even when a tap goes to the fixed action below it.
    private func revealAboveBottomBar(_ element: XCUIElement, in app: XCUIApplication,
                                      file: StaticString = #filePath, line: UInt = #line) {
        if element.frame.maxY > app.frame.maxY - 100 {
            app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.68))
                .press(forDuration: 0.1, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.38)),
                       withVelocity: .slow, thenHoldForDuration: 0.2)
        }
        element.waitForTapTarget(in: app, file: file, line: line)
        XCTAssertTrue(element.isHittable, file: file, line: line)
    }

    func testPartialBirthDateNeedsAYearOrExplicitClear() throws {
        let app = try launch("add-dog", on: .both)
        let born = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Born'")).firstMatch
        XCTAssertTrue(born.existsOrWait(timeout: 10))
        if !born.isHittable { app.swipeUp() }
        born.tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForNonExistence(timeout: 4))
        let month = app.pickerWheels.element(boundBy: 0)
        if !month.existsOrWait(timeout: 2) { app.swipeUp(velocity: .slow) }
        XCTAssertTrue(month.existsOrWait(timeout: 5))
        if !month.isHittable { app.swipeUp() }
        month.adjust(toPickerWheelValue: "March")
        let needYear = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Choose a year'")).firstMatch
        XCTAssertTrue(needYear.existsOrWait(timeout: 5))
        let clear = app.buttons["Clear date"].firstMatch
        if !clear.isHittable { needYear.swipeUp(velocity: .slow) }
        XCTAssertTrue(clear.existsOrWait(timeout: 5))
        clear.tap()
        XCTAssertTrue(needYear.waitForDismissal(timeout: 5))
        XCTAssertTrue(app.buttons["Add Pepper"].firstMatch.isEnabled)
    }

    func testSolarPowerChoiceUpdatesAndClearsTheDecimalField() throws {
        let app = try launch("add-solar-review", on: .phone)
        let save = app.buttons["Add the solar panels"].firstMatch
        let power = app.buttons["8 kW"].firstMatch
        let input = app.textFields["energy.system_size"].firstMatch
        XCTAssertTrue(power.existsOrWait(timeout: 12))
        power.tap()
        XCTAssertTrue(power.isSelected || power.wait(for: \.isSelected, toEqual: true, timeout: 5))
        XCTAssertEqual(input.value as? String, "8")
        // Capacity and power share the same decimal field and quick choices.
        power.tap()
        XCTAssertTrue(!power.isSelected || power.wait(for: \.isSelected, toEqual: false, timeout: 5))
        XCTAssertNotEqual(input.value as? String, "8")
        XCTAssertTrue(save.isEnabled || save.wait(for: \.isEnabled, toEqual: true, timeout: 5))
    }

    func testInverterChoiceCanBeCleared() throws {
        let inverter = try launch("add-inverter-review", on: .tablet)
        let type = inverter.buttons["Microinverter"].firstMatch
        XCTAssertTrue(type.existsOrWait(timeout: 10))
        XCTAssertFalse(type.isSelected)
        type.tap()
        // Allow the selected trait to update after each tap. Never repeat a gesture.
        XCTAssertTrue(type.isSelected || type.wait(for: \.isSelected, toEqual: true, timeout: 5), "Microinverter was not selected")
        type.tap()
        XCTAssertTrue(!type.isSelected || type.wait(for: \.isSelected, toEqual: false, timeout: 5), "Microinverter was not cleared")
        XCTAssertTrue(inverter.buttons["Add the inverter"].firstMatch.isEnabled)
    }

    // Enter through the board so the navigation stack is mounted before presenting a sheet.
    private func openArea(_ id: String, on device: Device, file: StaticString = #filePath, line: UInt = #line) throws -> XCUIApplication {
        let app = try launch("home", on: device)
        let tile = app.buttons["household.area." + id].firstMatch
        XCTAssertTrue(tile.existsOrWait(timeout: 12), file: file, line: line)
        let initiallyVisible = tile.isHittable
        if !initiallyVisible { app.swipeUp() }
        tile.waitForTapTarget(in: app, onInitialPreview: initiallyVisible, file: file, line: line)
        tile.tap()
        return app
    }

    // The list can expose both actions before the Insurance screen has finished opening.
    private func tapInsuranceAction(_ button: XCUIElement, in app: XCUIApplication,
                                    file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(button.existsOrWait(timeout: 10), file: file, line: line)
        XCTAssertTrue(app.navigationBars["Insurance"].firstMatch.existsOrWait(timeout: 6), file: file, line: line)
        button.waitForTapTarget(in: app, file: file, line: line)
        button.tap()
    }

    func testCompanyAloneDoesNotAssumeCoverage() throws {
        let app = try openArea("insurance", on: .phone)
        let company = app.buttons["Add by company name"].firstMatch
        tapInsuranceAction(company, in: app)
        let name = app.textFields["provider.name"].firstMatch
        name.expectSheetContent(in: app, after: company)
        name.tap()
        name.typeText("aet")
        app.buttons["Aetna"].firstMatch.tap()
        let save = app.buttons["Save company only"].firstMatch
        XCTAssertTrue(save.existsOrWait(timeout: 5))
        save.tap()
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'Aetna'")).firstMatch.waitForExistence(timeout: 5))
        let health = app.buttons["household.add.health_insurance"].firstMatch
        tapInsuranceAction(health, in: app)
        let existing = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Open to add insurance type'")).firstMatch
        XCTAssertTrue(existing.existsOrWait(timeout: 5))
        existing.tap()
        let choose = app.buttons["Choose coverage"].firstMatch
        XCTAssertTrue(choose.existsOrWait(timeout: 6))
        let number = app.buttons["Add policy number"].firstMatch
        XCTAssertFalse(number.exists)
        choose.tap()
        app.buttons["Health insurance"].firstMatch.tap()
        app.buttons["Save"].firstMatch.tap()
        XCTAssertTrue(number.existsOrWait(timeout: 6))

        // Exercise first entry with the phone keyboard. Policy lookup checks masking on both layouts.
        number.tap()
        let field = app.textFields["Policy or member number"].firstMatch
        XCTAssertTrue(field.existsOrWait(timeout: 5))
        field.tap()
        field.typeText("RIV-9971")
        app.buttons["Save"].firstMatch.tap()
        let saved = savedPage(in: app, showing: "Undo") { items in
            items.contains { $0.elementType == .button && $0.label.contains("••••9971") }
        }
        let policy = try XCTUnwrap(saved.first { $0.elementType == .button && $0.label.contains("••••9971") })
        XCTAssertFalse(policy.label.contains("RIV"))
        app.buttons["Undo"].firstMatch.tap()
        XCTAssertTrue(number.existsOrWait(timeout: 5))
        XCTAssertFalse(app.buttons.matching(NSPredicate(format: "label CONTAINS '••••9971'")).firstMatch.exists)
    }

    private func checkPolicyNumberRequiresDeviceUnlock(in app: XCUIApplication) {
        let original = app.buttons.matching(NSPredicate(format: "label CONTAINS '••••4471'")).firstMatch
        XCTAssertTrue(original.existsOrWait(timeout: 10))
        original.waitForTapTarget(in: app)
        original.tap()
        let change = app.buttons["Change policy or member number"].firstMatch
        // Never enter a device credential. Check the mask under the system challenge.
        let system = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        if system.wait(for: .runningForeground, timeout: 3) {
            XCTAssertTrue(original.exists)
            XCTAssertFalse(change.exists)
            XCTAssertFalse(app.buttons.matching(NSPredicate(format: "label CONTAINS 'RIV-4471'")).firstMatch.exists)
            return
        }
        // Devices with no passcode can complete the correction here.
        XCTAssertTrue(change.existsOrWait(timeout: 5))
        change.tap()
        let field = app.textFields["Policy or member number"].firstMatch
        XCTAssertTrue(field.existsOrWait(timeout: 5))
        field.tap()
        field.typeText("2")
        app.buttons["Save"].firstMatch.tap()
        let corrected = app.buttons.matching(NSPredicate(format: "label CONTAINS '••••4712'")).firstMatch
        XCTAssertTrue(corrected.existsOrWait(timeout: 5))
        XCTAssertFalse(change.exists)
        app.buttons["Undo"].firstMatch.tap()
        XCTAssertTrue(original.existsOrWait(timeout: 5))
        XCTAssertFalse(change.exists)
    }

    func testPolicyLookupShowsClaimsMonthAndLinkedCarWithoutExposingNumber() throws {
        let app = try launch("page-policy", on: .both)
        func row(_ text: String) -> XCUIElement {
            app.buttons.matching(NSPredicate(format: "label CONTAINS %@", text)).firstMatch
        }
        let number = row("Policy or member number")
        XCTAssertTrue(number.existsOrWait(timeout: 10))
        // Compare the mask, contacts and their positions in the same layout.
        let screen = try app.snapshot()
        let buttons = pageContent(screen).filter { $0.elementType == .button }
        let masked = try XCTUnwrap(buttons.first { $0.label.contains("Policy or member number") })
        XCTAssertTrue(masked.label.contains("••••4471"))
        XCTAssertFalse(buttons.contains { $0.label.contains("RIV") })
        XCTAssertTrue(buttons.contains { $0.label.contains("Car insurance") })
        XCTAssertTrue(buttons.contains { $0.label.contains("April 2027") })
        let phone = try XCTUnwrap(buttons.first { $0.label.contains("555-0102") })
        if screen.frame.width >= 760 {
            XCTAssertLessThan(masked.frame.minX, phone.frame.minX)
        } else {
            XCTAssertLessThan(masked.frame.minY, phone.frame.minY)
        }
        XCTAssertTrue(buttons.contains { $0.label.contains("The Honda") })
        XCTAssertFalse(app.buttons["Add support number"].firstMatch.exists)
        row("April 2027").waitForTapTarget(in: app, onInitialPreview: true)
        row("April 2027").tap()
        app.buttons["Cancel"].firstMatch.tap()
        XCTAssertTrue(number.waitForExistence(timeout: 5))
        app.buttons["Link to policy"].firstMatch.tap()
        let all = app.buttons["Show all records"].firstMatch
        XCTAssertTrue(all.existsOrWait(timeout: 6))
        XCTAssertTrue(app.staticTexts["No other matches for this coverage."].firstMatch.exists)
        XCTAssertFalse(row("The whole household").exists)
        all.tap()
        XCTAssertTrue(row("The whole household").existsOrWait(timeout: 5))
        app.buttons["Cancel"].firstMatch.tap()
        row("The Honda").tap()
        XCTAssertTrue(number.waitForDismissal(timeout: 5))
        XCTAssertTrue(app.staticTexts["The Honda"].firstMatch.existsOrWait(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(number.existsOrWait(timeout: 6))

        // Both edits were cancelled. Check the unchanged policy after Back,
        // leaving the system challenge last because it may take the foreground.
        checkPolicyNumberRequiresDeviceUnlock(in: app)
    }

    // Read related assertions from one accessibility tree. Always query the
    // live controls for gestures and take a new snapshot after a change.
    private func pageContent(_ root: XCUIElementSnapshot) -> [XCUIElementSnapshot] {
        var items: [XCUIElementSnapshot] = []
        func visit(_ item: XCUIElementSnapshot) {
            if item.elementType == .button || item.elementType == .staticText { items.append(item) }
            item.children.forEach(visit)
        }
        visit(root)
        return items
    }

    // Separate accessibility queries can use up the eight seconds available
    // to tap Undo. Read the page once when the expected button appears.
    // Undo can appear just before the page reloads, so callers can wait for the new value.
    private func savedPage(in app: XCUIApplication, showing button: String,
                           timeout: TimeInterval = 6, file: StaticString = #filePath, line: UInt = #line,
                           until reloaded: @escaping ([XCUIElementSnapshot]) -> Bool = { _ in true }) -> [XCUIElementSnapshot] {
        var saved: [XCUIElementSnapshot] = []
        var snapshotAvailable = false
        let ready = NSPredicate { _, _ in
            guard let root = try? app.snapshot() else { return false }
            snapshotAvailable = true
            let items = self.pageContent(root)
            guard items.contains(where: { $0.elementType == .button && $0.label == button }), reloaded(items) else { return false }
            saved = items
            return true
        }
        // Check immediately. The first scheduled poll can cost a second.
        let deadline = ProcessInfo.processInfo.systemUptime + timeout
        if ready.evaluate(with: nil) { return saved }
        let page = XCTNSPredicateExpectation(predicate: ready, object: nil)
        let remaining = max(0, deadline - ProcessInfo.processInfo.systemUptime)
        let result = XCTWaiter.wait(for: [page], timeout: remaining)
        XCTAssertEqual(result, .completed, snapshotAvailable ? "The saved page with \(button) did not appear" : "Could not read the saved page",
                       file: file, line: line)
        return saved
    }

    func testUnknownFilterSizeStillOffersTheLocation() throws {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["HFPreviewAtPlace"] = "1"
        app.launchArguments = ["-HFPreview", "YES", "-HFPreviewAllApps", "YES", "-HFPlace", "page-furnace",
                               "-HFPreviewBlankFilter", "YES", "-AppleInterfaceStyle", "Dark",
                               "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityL"]
        app.launch()
        let part = app.buttons["household.part.filter_size"].firstMatch
        let place = app.buttons["household.part.location"].firstMatch
        let order = app.buttons["household.restock.filter_size"].firstMatch
        XCTAssertTrue(part.existsOrWait(timeout: 12))
        XCTAssertTrue(part.label.contains("Add filter size"), part.label)
        XCTAssertFalse(order.exists)
        XCTAssertTrue(place.existsOrWait(timeout: 5))
        XCTAssertEqual(place.label, "Add filter location")
        for _ in 0..<4 where !place.isHittable { app.swipeUp(velocity: .slow) }
        place.waitForTapTarget(in: app)
        XCTAssertTrue(place.isHittable)
        place.tap()
        let choice = app.buttons["Return grille"].firstMatch
        XCTAssertTrue(choice.existsOrWait(timeout: 6))
        choice.tap()
        app.buttons["Save"].firstMatch.tap()
        let saved = savedPage(in: app, showing: "Undo") { items in
            items.contains { $0.elementType == .button && $0.identifier == "household.part.location" && $0.label.contains("Return grille") }
        }
        let location = try XCTUnwrap(saved.first { $0.elementType == .button && $0.identifier == "household.part.location" })
        let size = try XCTUnwrap(saved.first { $0.elementType == .button && $0.identifier == "household.part.filter_size" })
        XCTAssertTrue(location.label.contains("Return grille"), location.label)
        XCTAssertTrue(size.label.contains("Add filter size"))
        XCTAssertFalse(saved.contains { $0.elementType == .button && $0.identifier == "household.restock.filter_size" })
    }

    private func checkFurnaceProviderPosition(in app: XCUIApplication) {
        let helper = app.buttons.matching(NSPredicate(format: "label CONTAINS 'River Heating'")).firstMatch
        XCTAssertTrue(helper.existsOrWait(timeout: 6))
        XCTAssertEqual(helper.label.components(separatedBy: "River Heating").count, 2)
        XCTAssertLessThan(helper.frame.minY, app.buttons["service.add"].firstMatch.frame.minY)
    }

    func testChangingOnlyTheFiltersLocationCanBeCancelledAndUndone() throws {
        let app = try launch("page-furnace", on: .tablet)
        let place = app.buttons["household.part.location"].firstMatch
        let size = app.buttons["household.part.filter_size"].firstMatch
        XCTAssertTrue(place.existsOrWait(timeout: 12))
        XCTAssertTrue(place.label.contains("Hall closet"))
        checkFurnaceProviderPosition(in: app)
        let choice = app.buttons["Return grille"].firstMatch
        place.waitForTapTarget(in: app, onInitialPreview: true)
        place.tap()
        XCTAssertTrue(choice.existsOrWait(timeout: 6))
        choice.tap()
        app.buttons["Cancel"].firstMatch.tap()
        XCTAssertTrue(place.waitForExistence(timeout: 6))
        XCTAssertTrue(place.label.contains("Hall closet"))
        place.tap()
        XCTAssertTrue(choice.existsOrWait(timeout: 6))
        choice.tap()
        app.buttons["Save"].firstMatch.tap()
        let saved = savedPage(in: app, showing: "Undo") { items in
            items.contains { $0.elementType == .button && $0.identifier == "household.part.location" && $0.label.contains("Return grille") }
        }
        let location = try XCTUnwrap(saved.first { $0.elementType == .button && $0.identifier == "household.part.location" })
        let filterSize = try XCTUnwrap(saved.first { $0.elementType == .button && $0.identifier == "household.part.filter_size" })
        XCTAssertTrue(location.label.contains("Return grille"))
        XCTAssertTrue(filterSize.label.contains("16 × 25 × 1"))
        XCTAssertTrue(saved.contains { $0.elementType == .staticText && $0.label == "Carrier, in the basement." })
        app.buttons["Undo"].firstMatch.tap()
        let original = app.buttons.matching(NSPredicate(format: "identifier == 'household.part.location' AND label CONTAINS 'Hall closet'")).firstMatch
        XCTAssertTrue(original.existsOrWait(timeout: 6))
        XCTAssertTrue(size.label.contains("16 × 25 × 1"))
        XCTAssertTrue(app.staticTexts["Last changed · August 2025"].firstMatch.exists)
    }

    func testFurnaceSupplyRequiresAListAndLogsOnlyAnExplicitChange() throws {
        let app = try launch("page-furnace", on: .phone, allApps: true)
        let part = app.buttons["household.part.filter_size"].firstMatch
        XCTAssertTrue(part.existsOrWait(timeout: 12))
        XCTAssertTrue(part.label.contains("16 × 25 × 1"))
        let prior = app.staticTexts["Last changed · August 2025"].firstMatch
        XCTAssertTrue(prior.existsOrWait(timeout: 5))
        XCTAssertFalse(app.buttons["service.repeat"].firstMatch.exists)
        XCTAssertTrue(app.buttons["household.part.location"].firstMatch.label.contains("Hall closet"))
        checkFurnaceProviderPosition(in: app)
        let add = app.buttons["household.restock.filter_size"].firstMatch
        revealAboveBottomBar(add, in: app)
        add.tap()
        let list = app.buttons["household.list.11570000000000000000000000000002"].firstMatch
        XCTAssertTrue(list.existsOrWait(timeout: 6))
        app.buttons["Cancel"].firstMatch.tap()
        XCTAssertTrue(list.waitForDismissal(timeout: 5))
        add.tap()
        XCTAssertTrue(list.existsOrWait(timeout: 5))
        list.tap()
        XCTAssertTrue(list.waitForDismissal(timeout: 5))
        XCTAssertTrue(prior.existsOrWait(timeout: 5))
        let log = app.buttons["household.log.filter_size"].firstMatch
        log.tap()
        let filter = app.buttons["service.work.filter"].firstMatch
        XCTAssertTrue(filter.existsOrWait(timeout: 6))
        XCTAssertTrue(filter.isSelected)
        XCTAssertFalse(app.buttons["service.save"].firstMatch.isEnabled)
        app.buttons["service.when"].firstMatch.tap()
        app.buttons["Last month"].firstMatch.tap()
        app.buttons["service.save"].firstMatch.tap()
        XCTAssertTrue(prior.waitForDismissal(timeout: 6))
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Last changed'")).firstMatch.existsOrWait(timeout: 6))
    }

    func testGroomingCompletesTheSelectedReminderAndReopensWithoutIt() throws {
        let app = try launch("page-biscuit-service", on: .phone)
        let grooming = app.buttons["service.work.grooming"].firstMatch
        XCTAssertTrue(grooming.existsOrWait(timeout: 12))
        XCTAssertTrue(app.buttons["service.work.vet_visit"].firstMatch.exists)
        XCTAssertFalse(app.textFields["service.odometer"].exists)
        XCTAssertFalse(app.buttons["service.work.oil_change"].exists)
        grooming.tap()
        let when = app.buttons["service.when"].firstMatch
        let reminder = app.switches["service.reminder.70d00000000000000000000000000003"].firstMatch
        when.tap()
        app.buttons["service.when.today"].firstMatch.tap()
        XCTAssertTrue(reminder.existsOrWait(timeout: 6))
        XCTAssertEqual(reminder.value as? String, "0")
        reminder.coordinate(withNormalizedOffset: CGVector(dx: 0.94, dy: 0.5)).tap()
        XCTAssertEqual(reminder.value as? String, "1")
        app.buttons["service.save"].firstMatch.tap()
        XCTAssertTrue(app.buttons["service.add"].firstMatch.existsOrWait(timeout: 8))
        XCTAssertTrue(app.buttons["Undo"].firstMatch.existsOrWait(timeout: 3))
        app.buttons["service.add"].firstMatch.tap()
        XCTAssertTrue(grooming.existsOrWait(timeout: 6))
        grooming.tap()
        when.tap()
        app.buttons["service.when.today"].firstMatch.tap()
        XCTAssertFalse(reminder.exists)
    }

    func testVehicleLookupKeepsTheReadingWithItsVisitAndUndoesOnlyTheYear() throws {
        continueAfterFailure = false
        let app = try launch("page-honda", on: .both)
        // page-honda has four independent rows, including an older oil change.
        let inspectionID = "service.record.f0050000000000000000000000000001"
        let oilID = "service.record.f0050000000000000000000000000004"
        let inspection = app.buttons[inspectionID].firstMatch
        let brakes = app.buttons["service.record.f0050000000000000000000000000003"].firstMatch
        let oil = app.buttons[oilID].firstMatch
        XCTAssertTrue(inspection.existsOrWait(timeout: 12))
        let buttons = pageContent(try app.snapshot()).filter { $0.elementType == .button }
        let inspectionLabel = try XCTUnwrap(buttons.first { $0.identifier == inspectionID }).label
        let oilLabel = try XCTUnwrap(buttons.first { $0.identifier == oilID }).label
        XCTAssertTrue(inspectionLabel.contains("October 2025"))
        XCTAssertFalse(inspectionLabel.contains("km"))
        XCTAssertTrue(oilLabel.contains("March 2025") && oilLabel.contains("km"))
        XCTAssertTrue(buttons.contains { $0.label.hasPrefix("River Auto") })
        XCTAssertTrue(buttons.contains { $0.label.hasPrefix("Harbor Mutual") })
        let year = app.buttons["Add year"].firstMatch
        year.waitForTapTarget(in: app, onInitialPreview: true)
        year.tap()
        app.buttons["2020"].firstMatch.tap()
        app.buttons["Save"].firstMatch.tap()
        _ = savedPage(in: app, showing: "Undo") { items in
            items.contains { $0.elementType == .staticText && $0.label == "2020 Honda Pilot." }
        }
        app.buttons["Undo"].firstMatch.tap()
        XCTAssertTrue(year.existsOrWait(timeout: 5))
        XCTAssertTrue(app.staticTexts["Honda Pilot."].firstMatch.exists)
        // Undo restores the title before the service rows finish moving.
        oil.waitForTapTarget(in: app)
        oil.tap()
        let reading = app.textFields["service.odometer"].firstMatch
        XCTAssertTrue(reading.existsOrWait(timeout: 6))
        XCTAssertEqual(reading.value as? String, "42000")
        app.buttons["Cancel"].firstMatch.tap()
        XCTAssertTrue(inspection.waitForExistence(timeout: 5))
        XCTAssertFalse(brakes.exists)
        let all = app.buttons["All records (4)"].firstMatch
        XCTAssertTrue(all.isHittable)
        XCTAssertLessThan(all.frame.maxY, oil.frame.minY)
        all.tap()
        XCTAssertTrue(brakes.existsOrWait(timeout: 5))
        let interval = app.buttons["service.oilInterval"].firstMatch
        XCTAssertTrue(interval.label.contains("Every 90 days"), interval.label)
        if interval.frame.maxY > app.frame.maxY - 100 {
            inspection.swipeUp(velocity: .slow)
        }
        XCTAssertTrue(interval.isHittable)

        // After checking the visit history on both sizes, cover the interval
        // sheet on iPad and scrolling to the repeat menu on the smaller phone.
        if isPad {
            interval.tap()
            let cancel = app.buttons["Cancel"].firstMatch
            XCTAssertTrue(cancel.existsOrWait(timeout: 5))
            cancel.tap()
            XCTAssertTrue(interval.waitForExistence(timeout: 5))
            return
        }

        // The repeat menu is just below the interval. Scroll from that known
        // row, not from an older visit that can start outside the viewport.
        let repeatJob = app.buttons["service.repeat"].firstMatch
        if repeatJob.frame.maxY > app.frame.maxY - 100 {
            interval.swipeUp(velocity: .slow)
        }
        repeatJob.waitForTapTarget(in: app)
        repeatJob.tap()
        let repeatOil = app.buttons["Oil change"].firstMatch
        XCTAssertTrue(repeatOil.existsOrWait(timeout: 5))
        repeatOil.tap()
        let choice = app.buttons["service.work.oil_change"].firstMatch
        XCTAssertTrue(choice.existsOrWait(timeout: 5))
        XCTAssertTrue(choice.isSelected)
        XCTAssertFalse(app.buttons["service.work.brakes"].firstMatch.isSelected)
        XCTAssertFalse(app.buttons["service.save"].firstMatch.isEnabled)
    }

    func testLargeTextVisitRetainsZeroWithTheKeyboardOpen() throws {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["HFPreviewAtPlace"] = "1"
        app.launchArguments = ["-HFPreview", "YES", "-HFPlace", "page-honda-service",
                               "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityL"]
        app.launch()
        let oil = app.buttons["service.work.oil_change"].firstMatch
        XCTAssertTrue(oil.existsOrWait(timeout: 15))
        oil.tap()
        let save = app.buttons["service.save"].firstMatch
        XCTAssertFalse(save.isEnabled)
        let reading = app.textFields["service.odometer"].firstMatch
        for _ in 0..<6 where !reading.isHittable { app.swipeUp(velocity: .slow) }
        XCTAssertTrue(reading.isHittable)
        reading.tap()
        reading.typeText("0")
        XCTAssertEqual(reading.value as? String, "0")
        XCTAssertTrue(save.isEnabled && save.isHittable)
        if app.keyboards.firstMatch.exists {
            XCTAssertLessThan(save.frame.maxY, app.keyboards.firstMatch.frame.minY)
        }
        save.tap()
        XCTAssertTrue(app.buttons["service.add"].firstMatch.existsOrWait(timeout: 8))
        XCTAssertTrue(app.buttons["Undo"].firstMatch.existsOrWait(timeout: 4))
    }

    func testFamilyCanShowEveryoneWithoutSwiping() throws {
        let app = try launch("home", on: .phone)
        let toggle = app.buttons["household.family.all"].firstMatch
        XCTAssertTrue(toggle.existsOrWait(timeout: 12))
        toggle.tap()
        XCTAssertEqual(toggle.label, "Show less")
        let pet = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Biscuit'")).firstMatch
        XCTAssertTrue(pet.existsOrWait(timeout: 5))
        XCTAssertTrue(pet.isHittable)
        toggle.tap()
        XCTAssertTrue(toggle.label.contains("Show all"))
    }

    private func customApplianceFromKitchen() throws -> (XCUIApplication, XCUIElement) {
        let app = try openArea("kitchen", on: .phone)
        let add = app.buttons["Add a kitchen appliance"].firstMatch
        XCTAssertTrue(add.existsOrWait(timeout: 6))
        XCTAssertTrue(app.navigationBars["Kitchen"].firstMatch.existsOrWait(timeout: 6))
        add.waitForTapTarget(in: app)
        add.tap()
        let custom = app.descendants(matching: .any).matching(NSPredicate(format: "label == 'Something else'")).firstMatch
        XCTAssertTrue(custom.existsOrWait(timeout: 6))
        custom.tap()
        let name = app.textFields["appliance.custom.name"].firstMatch
        XCTAssertTrue(name.existsOrWait(timeout: 6))
        XCTAssertTrue(app.staticTexts["Find it in Home systems. Choose Kitchen to also see it there."].firstMatch.exists)
        return (app, name)
    }

    func testNameOnlyFromKitchenOffersTheDestinationAndRoomUndo() throws {
        let (app, name) = try customApplianceFromKitchen()
        name.tap()
        name.typeText("Sump pump")
        let save = app.buttons["Add Sump pump"].firstMatch
        XCTAssertTrue(save.existsOrWait(timeout: 5))
        save.tap()
        let open = app.buttons["Open"].firstMatch
        XCTAssertTrue(open.existsOrWait(timeout: 6))
        XCTAssertTrue(app.staticTexts["Added Sump pump in Home systems"].firstMatch.exists)
        open.tap()
        let location = app.buttons["Add location"].firstMatch
        XCTAssertTrue(location.existsOrWait(timeout: 6))
        XCTAssertTrue(app.buttons["Add a detail"].firstMatch.exists)
        XCTAssertFalse(app.staticTexts["Something else."].firstMatch.exists)
        location.tap()
        let basement = app.buttons["Basement"].firstMatch
        XCTAssertTrue(basement.existsOrWait(timeout: 6))
        // The navigation bar underneath the sheet also has a Back button named Kitchen.
        app.buttons.matching(NSPredicate(format: "label == 'Kitchen' AND identifier != 'BackButton'")).firstMatch.tap()
        XCTAssertTrue(app.staticTexts["Find it in Kitchen and Home systems."].firstMatch.existsOrWait(timeout: 4))
        basement.tap()
        app.buttons["Save"].firstMatch.tap()
        _ = savedPage(in: app, showing: "Undo", timeout: 5) { items in
            items.contains { $0.elementType == .staticText && $0.label == "In the basement." }
        }
        app.buttons["Undo"].firstMatch.tap()
        XCTAssertTrue(location.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Kitchen"].firstMatch.existsOrWait(timeout: 5))
    }

    func testAreaOpensAtBrandAndCloseRestoresKitchen() throws {
        let app = try launch("home-empty", on: .phone)
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.existsOrWait(timeout: 12))
        XCTAssertTrue(kitchen.label.contains("Add a fridge or oven"))
        kitchen.waitForTapTarget(in: app, onInitialPreview: true)
        kitchen.tap()
        let fridge = app.buttons["household.add.fridge"].firstMatch
        XCTAssertTrue(fridge.waitForExistence(timeout: 6))
        app.buttons["Hide suggestions"].firstMatch.tap()
        XCTAssertTrue(fridge.waitForDismissal(timeout: 4))
        let show = app.buttons["Show suggestions"].firstMatch
        XCTAssertTrue(show.existsOrWait(timeout: 4))
        show.tap()
        XCTAssertTrue(fridge.existsOrWait(timeout: 4))
        fridge.tap()
        let lg = app.buttons["LG"].firstMatch
        XCTAssertTrue(lg.existsOrWait(timeout: 6))
        lg.tap()
        XCTAssertTrue(app.buttons["Under 5 years"].firstMatch.existsOrWait(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(lg.existsOrWait(timeout: 6))
        let close = app.buttons["Close"].firstMatch
        XCTAssertTrue(close.existsOrWait(timeout: 5))
        close.tap()
        app.buttons["Keep editing"].firstMatch.tap()
        XCTAssertTrue(lg.waitForExistence(timeout: 4))
        XCTAssertTrue(lg.isSelected)
        close.tap()
        app.buttons["Discard"].firstMatch.tap()
        XCTAssertTrue(fridge.waitForExistence(timeout: 6))
        XCTAssertTrue(app.navigationBars["Kitchen"].firstMatch.exists)
    }

    func testRoomAloneCanBeSavedAndAnUntouchedDraftClosesImmediately() throws {
        let app = try launch("home", on: .tablet)
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.existsOrWait(timeout: 12))
        kitchen.waitForTapTarget(in: app, onInitialPreview: true)
        kitchen.tap()
        let fridge = app.buttons["household.add.fridge"].firstMatch
        XCTAssertTrue(fridge.waitForExistence(timeout: 6))
        fridge.tap()
        let close = app.buttons["Close"].firstMatch
        XCTAssertTrue(close.existsOrWait(timeout: 6))
        close.tap()
        XCTAssertTrue(fridge.waitForExistence(timeout: 6))
        fridge.tap()
        app.buttons["Room"].firstMatch.tap()
        let room = app.buttons["Garage"].firstMatch
        XCTAssertTrue(room.existsOrWait(timeout: 5))
        room.tap()
        XCTAssertFalse(app.buttons["Save now"].firstMatch.exists)
        XCTAssertTrue(room.isSelected)
        let water = app.buttons["appliance.review.filter"].firstMatch
        XCTAssertTrue(water.existsOrWait(timeout: 5))
        XCTAssertTrue(water.isHittable)
        water.tap()
        XCTAssertTrue(app.buttons["Yes"].firstMatch.existsOrWait(timeout: 5))
        app.buttons["Next"].firstMatch.tap()
        XCTAssertTrue(room.existsOrWait(timeout: 5))
        XCTAssertTrue(room.isSelected)
        app.buttons["Add the fridge"].firstMatch.tap()
        let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'The fridge'")).firstMatch
        XCTAssertTrue(row.existsOrWait(timeout: 6))
    }

    private func saveFridgeFromGeneralAdd(on device: Device) throws -> XCUIApplication {
        let app = try launch("catalog-fridge", on: device)
        let brand = app.buttons["LG"].firstMatch
        XCTAssertTrue(brand.existsOrWait(timeout: 12))
        brand.tap()
        let save = app.buttons["Save now"].firstMatch
        XCTAssertTrue(save.existsOrWait(timeout: 6))
        save.tap()
        return app
    }

    func testUndoFromNewPageReturnsToHouseholdWithoutTheRecord() throws {
        let app = try saveFridgeFromGeneralAdd(on: .phone)
        let saved = savedPage(in: app, showing: "Edit")
        let undo = app.buttons["Undo"].firstMatch
        let hasUndo = saved.contains { $0.elementType == .button && $0.label == "Undo" }
        XCTAssertTrue(hasUndo || undo.waitForExistence(timeout: 4))
        undo.tap()
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.existsOrWait(timeout: 6))
        XCTAssertTrue(kitchen.label.contains("Add a fridge"), kitchen.label)
        XCTAssertFalse(app.buttons["Edit"].firstMatch.exists)
    }

    func testGeneralAddOpensTheSavedPageAndBackReturnsToHousehold() throws {
        let app = try saveFridgeFromGeneralAdd(on: .tablet)
        XCTAssertTrue(app.buttons["Edit"].firstMatch.existsOrWait(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.existsOrWait(timeout: 6))
        XCTAssertTrue(kitchen.label.contains("LG fridge"), kitchen.label)
    }

    func testPartialFridgeSaveUpdatesKitchenAndBackReturnsToBoard() throws {
        let app = try launch("home", on: .both)
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.existsOrWait(timeout: 12))
        XCTAssertTrue(kitchen.label.contains("Add a fridge"))
        kitchen.tap()
        let fridge = app.buttons["household.add.fridge"].firstMatch
        XCTAssertTrue(fridge.waitForExistence(timeout: 6))
        fridge.tap()
        app.buttons["LG"].firstMatch.tap()
        let save = app.buttons["Save now"].firstMatch
        XCTAssertTrue(save.existsOrWait(timeout: 6))
        save.tap()
        let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'The fridge'")).firstMatch
        XCTAssertTrue(row.existsOrWait(timeout: 6))
        row.tap()
        XCTAssertTrue(app.buttons["Edit"].firstMatch.existsOrWait(timeout: 6))
        let addModel = app.buttons["Add model number"].firstMatch
        XCTAssertTrue(addModel.existsOrWait(timeout: 5))
        // Check Back directly after a partial save on iPad, and after editing
        // and undoing the model with the phone keyboard.
        if !isPad { enterAndUndoModel(addModel, in: app) }
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Kitchen"].firstMatch.existsOrWait(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(kitchen.waitForExistence(timeout: 5))
        let summary = kitchen.label
        XCTAssertTrue(summary.contains("1 saved"), summary)
        XCTAssertTrue(summary.contains("LG fridge"), summary)
    }

    private func enterAndUndoModel(_ addModel: XCUIElement, in app: XCUIApplication) {
        addModel.tap()
        let field = app.textFields.firstMatch
        XCTAssertTrue(field.existsOrWait(timeout: 5))
        // The sheet opens with the keyboard moving into place. Check the
        // entire edit before tapping Save, which enables on the first digit.
        field.waitForTapTarget(in: app)
        field.tap()
        field.typeText("001-A")
        XCTAssertEqual(field.value as? String, "001-A")
        let save = app.buttons["Save"].firstMatch
        save.waitForTapTarget(in: app)
        save.tap()
        let saved = savedPage(in: app, showing: "Undo", timeout: 5) { items in
            items.contains { $0.elementType == .staticText && $0.label == "LG, model 001-A." }
        }
        XCTAssertTrue(saved.contains { $0.elementType == .button && $0.label == "Add location" })
        app.buttons["Undo"].firstMatch.tap()
        XCTAssertTrue(addModel.existsOrWait(timeout: 5))
    }

    func testSavedVehicleReturnsToItsAreaAndKeepsBookmark() throws {
        let app = try launch("home", on: .both)
        let vehicles = app.buttons["household.area.vehicles"].firstMatch
        XCTAssertTrue(vehicles.existsOrWait(timeout: 12))
        vehicles.tap()
        let bookmark = app.buttons["Revisit The Honda later"].firstMatch
        let remove = app.buttons["Remove The Honda from Later"].firstMatch
        if remove.exists { remove.tap() }
        XCTAssertTrue(bookmark.existsOrWait(timeout: 6))
        bookmark.tap()
        XCTAssertTrue(remove.existsOrWait(timeout: 4))
        XCTAssertFalse(app.buttons["Open The Honda"].firstMatch.exists)
        let honda = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'The Honda'")).firstMatch
        XCTAssertTrue(honda.existsOrWait(timeout: 4))
        honda.tap()
        XCTAssertTrue(app.buttons["Edit"].firstMatch.existsOrWait(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(remove.existsOrWait(timeout: 6))
        XCTAssertTrue(app.navigationBars["Vehicles"].firstMatch.exists)
        app.navigationBars.buttons.firstMatch.tap()
        let later = app.buttons["household.later"].firstMatch
        XCTAssertTrue(later.existsOrWait(timeout: 5))
        later.waitForTapTarget(in: app)
        later.tap()
        let open = app.buttons["Open The Honda"].firstMatch
        XCTAssertTrue(open.existsOrWait(timeout: 5))
        open.tap()
        XCTAssertTrue(app.buttons["Edit"].firstMatch.existsOrWait(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(vehicles.waitForExistence(timeout: 6))
        vehicles.tap()
        remove.tap()
        XCTAssertTrue(bookmark.existsOrWait(timeout: 4))
    }

    func testSuggestionCanBeDeferredHiddenAndRestored() throws {
        let app = try launch("home-empty", on: .tablet)
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.existsOrWait(timeout: 12))
        kitchen.tap()
        let options = app.buttons["Options for Dishwasher"].firstMatch
        XCTAssertTrue(options.waitForExistence(timeout: 6))
        options.tap()
        let later = app.buttons["Later"].firstMatch
        XCTAssertTrue(later.existsOrWait(timeout: 4))
        later.tap()
        XCTAssertTrue(app.staticTexts["Later"].firstMatch.existsOrWait(timeout: 4))
        app.terminate()
        app.launch()
        let boardLater = app.buttons["household.later"].firstMatch
        XCTAssertTrue(boardLater.existsOrWait(timeout: 12))
        boardLater.tap()
        XCTAssertTrue(app.buttons["Add Dishwasher"].firstMatch.existsOrWait(timeout: 4))
        kitchen.tap()
        XCTAssertTrue(options.existsOrWait(timeout: 5))
        options.tap()
        app.buttons["Doesn’t apply"].firstMatch.tap()
        let suggestion = app.buttons["household.add.dishwasher"].firstMatch
        XCTAssertTrue(suggestion.waitForNonExistence(timeout: 5))
        app.buttons["Doesn’t apply (1)"].firstMatch.tap()
        app.buttons["Restore Dishwasher"].firstMatch.tap()
        XCTAssertTrue(suggestion.existsOrWait(timeout: 4))
    }

    func testSearchShowsSavedPracticeBeforeNewAndClearsItOnEdit() throws {
        let app = try launch("add-search-vet", on: .phone)
        let saved = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Paws & Claws' AND label CONTAINS 'Already here'")).firstMatch
        let new = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Vet,'")).firstMatch
        XCTAssertTrue(saved.existsOrWait(timeout: 12))
        XCTAssertTrue(new.existsOrWait(timeout: 5))
        XCTAssertLessThan(saved.frame.minY, new.frame.minY)
        let field = app.searchFields.firstMatch
        field.tap()
        field.typeText("erinarian")
        XCTAssertTrue(saved.waitForExistence(timeout: 5))
        field.typeText("xyz")
        XCTAssertTrue(saved.waitForDismissal(timeout: 5))
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'at home'")).firstMatch.existsOrWait(timeout: 5))
    }

    func testBothChildrenShowTheSamePracticeAndReturnThroughTheVisitedPages() throws {
        let app = try launch("page-eli", on: .tablet)
        let practice = app.buttons.matching(NSPredicate(format: "label CONTAINS 'River Dental' AND label CONTAINS '555-0113'")).firstMatch
        XCTAssertTrue(practice.existsOrWait(timeout: 12))
        XCTAssertTrue(practice.label.localizedCaseInsensitiveContains("dentist"))
        practice.waitForTapTarget(in: app, onInitialPreview: true)
        practice.tap()
        let nora = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Nora,'")).firstMatch
        let emergency = app.buttons.matching(NSPredicate(format: "label CONTAINS '555-0114'")).firstMatch
        XCTAssertTrue(nora.existsOrWait(timeout: 6))
        XCTAssertTrue(emergency.exists)
        nora.tap()
        XCTAssertTrue(practice.existsOrWait(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(nora.existsOrWait(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(practice.existsOrWait(timeout: 6))
        XCTAssertTrue(app.staticTexts["Eli"].firstMatch.exists)
    }

    func testAskFromAnItemOffersRecordQuestionsUntilTheChipIsRemoved() throws {
        let app = try launch("page-furnace", on: .phone)
        let ask = app.buttons.matching(NSPredicate(format: "label CONTAINS[c] 'Ask about the furnace'")).firstMatch
        XCTAssertTrue(ask.existsOrWait(timeout: 12))
        ask.tap()
        let subject = app.buttons["About Carrier furnace (Basement)"].firstMatch
        XCTAssertTrue(subject.existsOrWait(timeout: 8))
        let saved = app.buttons["What details have we saved?"].firstMatch
        XCTAssertTrue(saved.existsOrWait(timeout: 6))
        subject.tap()
        XCTAssertTrue(saved.waitForDismissal(timeout: 5))
        XCTAssertTrue(app.buttons["What's on this weekend?"].firstMatch.existsOrWait(timeout: 5))
    }

    func testFindTheRightFurnaceByRoomAndKeepItWhenChangingRole() throws {
        let app = try launch("page-furnace", on: .tablet)
        let provider = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'River Heating'")).firstMatch
        XCTAssertTrue(provider.existsOrWait(timeout: 12))
        provider.waitForTapTarget(in: app, onInitialPreview: true)
        provider.tap()
        let link = app.buttons["Link people or items"].firstMatch
        XCTAssertTrue(link.existsOrWait(timeout: 6))
        if !link.isHittable { app.swipeUp() }
        link.tap()
        let field = app.searchFields.firstMatch
        XCTAssertTrue(field.existsOrWait(timeout: 5))
        field.tap()
        // Focusing search moves the navigation bar and opens the keyboard.
        // Type once the field settles and check the query before using a result.
        field.waitForTapTarget(in: app)
        field.typeText("attic")
        XCTAssertEqual(field.value as? String, "attic")
        let unit = app.buttons.matching(NSPredicate(format: "label CONTAINS[c] 'Trane' AND label CONTAINS[c] 'attic'")).firstMatch
        XCTAssertTrue(unit.existsOrWait(timeout: 5))
        XCTAssertEqual(unit.label.components(separatedBy: "The furnace").count, 2)
        unit.tap()
        let role = app.buttons["Change role"].firstMatch
        XCTAssertTrue(role.isEnabled)
        role.tap()
        XCTAssertTrue(app.staticTexts["Trane furnace (Attic)"].firstMatch.existsOrWait(timeout: 5))
        app.buttons["Back"].firstMatch.tap()
        XCTAssertTrue(unit.waitForExistence(timeout: 5))
        XCTAssertTrue(unit.isSelected)
        app.buttons["Add as heating and cooling"].firstMatch.tap()
        XCTAssertTrue(link.waitForExistence(timeout: 6))
        XCTAssertTrue(unit.existsOrWait(timeout: 6))
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS[c] 'Carrier' AND label CONTAINS[c] 'basement'")).firstMatch.exists)
    }

    private func openFurnaceFromSearch(in app: XCUIApplication) -> XCUIElement {
        // Home presents search on appear. The row can exist before the search field settles.
        let field = app.searchFields.firstMatch
        XCTAssertTrue(field.wait(for: \.isHittable, toEqual: true, timeout: 12))
        XCTAssertEqual(field.value as? String, "basement filter")
        let result = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Basement filter'")).firstMatch
        XCTAssertTrue(result.wait(for: \.isHittable, toEqual: true, timeout: 12))
        result.tap()
        return result
    }

    private func checkProviderDetails(in app: XCUIApplication) throws -> XCUIElement {
        let furnace = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'The furnace,'")).firstMatch
        XCTAssertTrue(furnace.existsOrWait(timeout: 6))
        let buttons = pageContent(try app.snapshot()).filter { $0.elementType == .button }
        let phone = try XCTUnwrap(buttons.first { $0.label.contains("555-0101") })
        let email = try XCTUnwrap(buttons.first { $0.label.contains("service@example.org") })
        let linked = try XCTUnwrap(buttons.first { $0.label.hasPrefix("The furnace,") })
        XCTAssertLessThan(phone.frame.minY, email.frame.minY)
        XCTAssertLessThan(email.frame.minY, linked.frame.minY)
        return furnace
    }

    func testRelatedPageLoopAndCanceledEditReturnToOriginalSearch() throws {
        let app = try launch("home-search-furnace", on: .tablet)
        let result = openFurnaceFromSearch(in: app)
        let part = app.buttons["household.part.filter_size"].firstMatch
        let provider = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'River Heating'")).firstMatch
        // Search dismissal can outlast the first snapshot of the detail page.
        XCTAssertTrue(part.waitForExistence(timeout: 6))
        XCTAssertTrue(provider.existsOrWait(timeout: 6))
        provider.tap()
        let furnace = try checkProviderDetails(in: app)
        app.buttons["Edit"].firstMatch.tap()
        let cancel = app.buttons["Cancel"].firstMatch
        XCTAssertTrue(cancel.existsOrWait(timeout: 5))
        cancel.tap()
        XCTAssertTrue(furnace.waitForExistence(timeout: 5))
        furnace.tap()
        XCTAssertTrue(part.existsOrWait(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(result.existsOrWait(timeout: 6))
        XCTAssertEqual(app.searchFields.firstMatch.value as? String, "basement filter")
    }

    func testSwipeBackFromProviderThenBackRestoresSearch() throws {
        let app = try launch("home-search-furnace", on: .phone)
        let result = openFurnaceFromSearch(in: app)
        let provider = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'River Heating'")).firstMatch
        XCTAssertTrue(provider.waitForExistence(timeout: 6))
        provider.tap()
        XCTAssertTrue(app.staticTexts["River Heating"].firstMatch.waitForExistence(timeout: 6))
        _ = try checkProviderDetails(in: app)
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.005, dy: 0.45))
            .press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.92, dy: 0.45)))
        XCTAssertTrue(app.buttons["household.part.filter_size"].firstMatch.existsOrWait(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(result.existsOrWait(timeout: 6))
    }

    // Read one snapshot only after failure. Report fixed states without printing screen content.
    private func searchDiagnostic(_ app: XCUIApplication) -> String {
        guard let root = try? app.snapshot() else { return "snapshot=unavailable" }
        var states = Set<String>()
        func visit(_ element: XCUIElementSnapshot) {
            let label = element.label
            if element.elementType == .navigationBar && label == "Add to Household" { states.insert("sheet") }
            if label.hasPrefix("Searching Household") { states.insert("searching") }
            if label.hasPrefix("Couldn’t search saved items") { states.insert("error") }
            if element.elementType == .button {
                if label.hasPrefix("Someone who helps") { states.insert("start") }
                if label.hasPrefix("Honda Pilot") { states.insert("result") }
            }
            element.children.forEach(visit)
        }
        visit(root)
        return "snapshot=" + (states.isEmpty ? "unknown" : states.sorted().joined(separator: ","))
    }

    func testBackToSearchCanResumeOrDiscardOnlyTheChangedDraft() throws {
        let app = try launch("add-search-pilot", on: .both)
        let result = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Honda Pilot'")).firstMatch
        XCTAssertTrue(result.wait(for: \.isHittable, toEqual: true, timeout: 12),
                      "Pilot button not hittable. \(searchDiagnostic(app))")
        result.tap()
        let year = app.buttons["2022"].firstMatch
        XCTAssertTrue(year.existsOrWait(timeout: 6))
        year.tap()
        XCTAssertTrue(app.navigationBars["Review"].firstMatch.existsOrWait(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(year.existsOrWait(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        let keep = app.buttons["Keep editing"].firstMatch
        XCTAssertTrue(keep.existsOrWait(timeout: 5))
        keep.tap()
        XCTAssertTrue(year.waitForExistence(timeout: 5))
        XCTAssertTrue(year.isSelected)
        app.navigationBars.buttons.firstMatch.tap()
        app.buttons["Discard"].firstMatch.tap()
        XCTAssertTrue(result.waitForExistence(timeout: 5))
        result.tap()
        XCTAssertTrue(year.existsOrWait(timeout: 5))
        XCTAssertFalse(year.isSelected)
        // An untouched shortcut goes straight back to the same results without a discard alert.
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(result.existsOrWait(timeout: 6))
    }

    func testCarByRecognitionAndBackFromReview() throws {
        let app = try launch("home-empty", on: .phone)
        let area = app.buttons["household.area.vehicles"].firstMatch
        XCTAssertTrue(area.existsOrWait(timeout: 12))
        area.tap()
        let car = app.buttons["household.add.car"].firstMatch
        XCTAssertTrue(car.waitForExistence(timeout: 5))
        car.tap()
        XCTAssertTrue(app.buttons["Honda"].firstMatch.existsOrWait(timeout: 5))
        app.buttons["Honda"].firstMatch.tap()
        let pilot = app.buttons["Pilot"].firstMatch
        XCTAssertTrue(pilot.existsOrWait(timeout: 5))
        revealAboveBottomBar(pilot, in: app)
        pilot.tap()
        let year = app.buttons["2022"].firstMatch
        XCTAssertTrue(year.existsOrWait(timeout: 5))
        XCTAssertTrue(app.buttons["Save now"].firstMatch.exists)
        year.tap()
        XCTAssertTrue(app.navigationBars["Review"].firstMatch.existsOrWait(timeout: 5))
        XCTAssertFalse(app.buttons["Save now"].firstMatch.exists)
        let renewal = app.buttons["Registration renewal (optional)"].firstMatch
        XCTAssertTrue(renewal.existsOrWait(timeout: 5))
        XCTAssertFalse(app.buttons["March"].firstMatch.exists)
        renewal.tap()
        XCTAssertTrue(app.staticTexts["Choosing a month adds a to-do two weeks before the end of that month."].firstMatch.existsOrWait(timeout: 4))
        let march = app.buttons["March"].firstMatch
        XCTAssertTrue(march.existsOrWait(timeout: 5))
        if !march.isHittable { app.swipeUp(velocity: .slow) }
        march.tap()
        let reminder = app.staticTexts["A to-do on March 17, 2027, two weeks before it runs out."].firstMatch
        XCTAssertTrue(reminder.existsOrWait(timeout: 5))
        march.tap()
        XCTAssertTrue(reminder.waitForDismissal(timeout: 5))
        if !app.buttons["2022, change"].firstMatch.isHittable { app.swipeDown(velocity: .slow) }
        app.buttons["2022, change"].firstMatch.tap()
        XCTAssertTrue(year.existsOrWait(timeout: 5))
        XCTAssertTrue(year.isSelected)
    }

    func testFridgeCanChangeIntervalAndRemoveTheReminder() throws {
        let app = try launch("add-fridge-remind", on: .both)
        let repeatMenu = app.buttons["filter.interval"].firstMatch
        let toggle = app.switches["filter.remind"].firstMatch
        let code = app.textFields["Filter code (optional)"].firstMatch
        // The first accessibility snapshot can consume most of a ten-second wait.
        // Allow for sheet startup only. Menu and switch changes still have four seconds.
        XCTAssertTrue(repeatMenu.existsOrWait(timeout: 30),
                      "Missing initial interval. Filter code visible: \(code.exists), reminder present: \(toggle.exists)")
        revealAboveBottomBar(repeatMenu, in: app)
        repeatMenu.tap()
        let four = app.buttons["Every 4 months"].firstMatch
        XCTAssertTrue(four.existsOrWait(timeout: 4))
        // The interval row also exists behind the open menu.
        let other = app.buttons["Every 5 months"].firstMatch
        XCTAssertTrue(other.exists)
        four.tap()
        XCTAssertTrue(other.waitForNonExistence(timeout: 4))
        XCTAssertTrue(repeatMenu.existsOrWait(timeout: 4))
        let selected = NSPredicate(format: "label CONTAINS %@", "Every 4 months")
        let interval = XCTNSPredicateExpectation(predicate: selected, object: repeatMenu)
        XCTAssertEqual(XCTWaiter.wait(for: [interval], timeout: 4), .completed, "Four months was not selected")
        XCTAssertTrue(toggle.existsOrWait(timeout: 4))
        XCTAssertEqual(toggle.value as? String, "1")
        // SwiftUI exposes both the row and its control as switches. Drag the
        // inner thumb to off once. A tap can leave it on even after the menu closes.
        let control = toggle.descendants(matching: .switch).firstMatch
        control.waitForTapTarget(in: app)
        let on = control.coordinate(withNormalizedOffset: CGVector(dx: 0.75, dy: 0.5))
        let off = control.coordinate(withNormalizedOffset: CGVector(dx: 0.25, dy: 0.5))
        on.press(forDuration: 0.1, thenDragTo: off, withVelocity: .slow, thenHoldForDuration: 0.1)
        XCTAssertTrue(repeatMenu.waitForNonExistence(timeout: 4),
                      "Interval still visible. Switch on \(toggle.exists && toggle.value as? String == "1"), "
                          + "menu open \(other.exists), control hittable \(control.exists && control.isHittable)")
        XCTAssertEqual(toggle.value as? String, "0")
        XCTAssertTrue(code.exists)
        app.buttons["No"].firstMatch.tap()
        XCTAssertFalse(code.exists)
        app.buttons["Yes"].firstMatch.tap()
        XCTAssertTrue(toggle.existsOrWait(timeout: 4))
        XCTAssertEqual(toggle.value as? String, "0")
    }

    func testAirFilterAsksForTheUnitBeforeShowingBrands() throws {
        let app = try launch("home-filter", on: .phone)
        let unit = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Add a furnace'")).firstMatch
        let brand = app.buttons["Carrier"].firstMatch
        XCTAssertTrue(unit.existsOrWait(timeout: 12))
        unit.waitForTapTarget(in: app, onInitialPreview: true)
        XCTAssertFalse(brand.exists, "Brands appeared before a unit was chosen")
        unit.tap()
        // Choosing the unit replaces the Air filter sheet. Carrier also sells air conditioners.
        let furnace = app.navigationBars["Furnace"].firstMatch
        XCTAssertTrue(furnace.existsOrWait(timeout: 12), "Furnace did not open. Unit picker still visible: \(unit.exists)")
        XCTAssertTrue(brand.existsOrWait(timeout: 6))
    }

    func testPetCareLinksOnlyTheSelectedPet() throws {
        let app = try openArea("pets", on: .tablet)
        let vet = app.buttons["household.add.vet"].firstMatch
        XCTAssertTrue(vet.existsOrWait(timeout: 12))
        XCTAssertTrue(app.navigationBars["Pets"].firstMatch.existsOrWait(timeout: 6))
        vet.waitForTapTarget(in: app)
        vet.tap()
        // The practice name alone cannot tell us whether the sheet is ready.
        XCTAssertTrue(app.navigationBars["Vet"].firstMatch.existsOrWait(timeout: 6))
        let clinic = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Paws & Claws'")).firstMatch
        XCTAssertTrue(clinic.existsOrWait(timeout: 5))
        clinic.waitForTapTarget(in: app)
        clinic.tap()
        let pet = app.buttons["Biscuit"].firstMatch
        XCTAssertTrue(pet.existsOrWait(timeout: 5))
        XCTAssertTrue(pet.isSelected)
        let link = app.buttons["Link provider"].firstMatch
        XCTAssertTrue(app.staticTexts["Vet for Biscuit"].firstMatch.exists)
        XCTAssertTrue(link.isEnabled)
        link.tap()
        XCTAssertTrue(link.waitForDismissal(timeout: 6))
        XCTAssertFalse(vet.exists)
        let saved = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Paws & Claws'")).firstMatch
        XCTAssertTrue(saved.waitForExistence(timeout: 5))
        saved.tap()
        let manage = app.buttons["Manage links with Biscuit"].firstMatch
        XCTAssertTrue(manage.existsOrWait(timeout: 5))

        // Linking and unlinking both offer Undo. Let the first offer finish
        // before opening the menu so we can only act on the removal.
        let undo = app.buttons["Undo"].firstMatch
        XCTAssertTrue(undo.waitForNonExistence(timeout: 10))
        manage.tap()
        let unlink = app.buttons["Remove vet link"].firstMatch
        XCTAssertTrue(unlink.wait(for: \.isHittable, toEqual: true, timeout: 5))
        unlink.tap()
        XCTAssertTrue(manage.waitForDismissal(timeout: 5))
        XCTAssertTrue(undo.wait(for: \.isHittable, toEqual: true, timeout: 4))
        undo.tap()
        XCTAssertTrue(manage.existsOrWait(timeout: 5))
    }
}
