import XCTest

/// Follow the actual navigation links and pickers, including back and reopening a reviewed area.
final class HouseholdEntryUITests: XCTestCase {
    private func launch(_ place: String, phoneOnly: Bool = true, searchToken: UUID? = nil) throws -> XCUIApplication {
        try XCTSkipUnless(!phoneOnly || UIDevice.current.userInterfaceIdiom == .phone, "Uses the iPhone catalog")
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["HFPreviewAtPlace"] = "1"
        app.launchArguments = ["-HFPreview", "YES", "-HFPlace", place]
        if let searchToken { app.launchEnvironment["HFPreviewSearchToken"] = searchToken.uuidString }
        app.launch()
        if place == "home-empty" {
            // The seeded household also has area buttons. Only interact once
            // the empty list refresh has reached the board.
            let intro = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Pick an area to start.'")).firstMatch
            // A first accessibility snapshot on a busy simulator can take over ten seconds.
            XCTAssertTrue(intro.waitForExistence(timeout: 30), "Empty household introduction did not appear")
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
        let app = try launch("add-dog", phoneOnly: false)
        let born = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Born'")).firstMatch
        XCTAssertTrue(born.waitForExistence(timeout: 10))
        if !born.isHittable { app.swipeUp() }
        born.tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForNonExistence(timeout: 4))
        let month = app.pickerWheels.element(boundBy: 0)
        if !month.waitForExistence(timeout: 2) { app.swipeUp(velocity: .slow) }
        XCTAssertTrue(month.waitForExistence(timeout: 5))
        if !month.isHittable { app.swipeUp() }
        month.adjust(toPickerWheelValue: "March")
        let needYear = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Choose a year'")).firstMatch
        XCTAssertTrue(needYear.waitForExistence(timeout: 5))
        let clear = app.buttons["Clear date"].firstMatch
        if !clear.isHittable { needYear.swipeUp(velocity: .slow) }
        XCTAssertTrue(clear.waitForExistence(timeout: 5))
        clear.tap()
        XCTAssertTrue(needYear.waitForNonExistence(timeout: 5))
        XCTAssertTrue(app.buttons["Add Pepper"].firstMatch.isEnabled)
    }

    func testSolarSetupCanChangeBrandAndSaveOnlyCountAndPower() throws {
        let app = try launch("add-solar-brand", phoneOnly: false)
        let brand = app.buttons["Canadian Solar"].firstMatch
        XCTAssertTrue(brand.waitForExistence(timeout: 12))
        brand.tap()
        let panels = app.buttons["24"].firstMatch
        XCTAssertTrue(panels.waitForExistence(timeout: 6))
        let save = app.buttons["Add the solar panels"].firstMatch
        XCTAssertTrue(save.isEnabled)
        panels.tap()
        XCTAssertTrue(panels.isSelected)
        XCTAssertEqual(app.textFields["energy.panel_count"].firstMatch.value as? String, "24")
        app.buttons["Canadian Solar, change"].firstMatch.tap()
        let other = app.buttons["JA Solar"].firstMatch
        XCTAssertTrue(other.waitForExistence(timeout: 5))
        other.tap()
        XCTAssertTrue(panels.waitForExistence(timeout: 5))
        XCTAssertTrue(panels.isSelected)
        let power = app.buttons["8 kW"].firstMatch
        power.tap()
        XCTAssertTrue(power.isSelected)
        XCTAssertEqual(app.textFields["energy.system_size"].firstMatch.value as? String, "8")
        save.tap()
        XCTAssertTrue(save.waitForNonExistence(timeout: 6))
    }

    func testBatteryAndInverterChoicesCanBeCleared() throws {
        let app = try launch("add-battery-review", phoneOnly: false)
        let capacity = app.buttons["13.5 kWh"].firstMatch
        XCTAssertTrue(capacity.waitForExistence(timeout: 10))
        capacity.tap()
        let input = app.textFields["energy.storage_capacity"].firstMatch
        XCTAssertEqual(input.value as? String, "13.5")
        capacity.tap()
        XCTAssertFalse(capacity.isSelected)
        XCTAssertNotEqual(input.value as? String, "13.5")
        XCTAssertTrue(app.buttons["Add the home battery"].firstMatch.isEnabled)
        app.terminate()

        let inverter = try launch("add-inverter-review", phoneOnly: false)
        let type = inverter.buttons["Microinverter"].firstMatch
        XCTAssertTrue(type.waitForExistence(timeout: 10))
        XCTAssertFalse(type.isSelected)
        type.tap()
        // Allow the selected trait to update after each tap. Never repeat a gesture.
        XCTAssertTrue(type.isSelected || type.wait(for: \.isSelected, toEqual: true, timeout: 5), "Microinverter was not selected")
        type.tap()
        XCTAssertTrue(!type.isSelected || type.wait(for: \.isSelected, toEqual: false, timeout: 5), "Microinverter was not cleared")
        XCTAssertTrue(inverter.buttons["Add the inverter"].firstMatch.isEnabled)
    }

    // Enter through the board so the navigation stack is mounted before presenting a sheet.
    private func openArea(_ id: String, file: StaticString = #filePath, line: UInt = #line) throws -> XCUIApplication {
        let app = try launch("home", phoneOnly: false)
        let tile = app.buttons["household.area." + id].firstMatch
        XCTAssertTrue(tile.waitForExistence(timeout: 12), file: file, line: line)
        if !tile.isHittable { app.swipeUp() }
        tile.waitForTapTarget(in: app, file: file, line: line)
        tile.tap()
        return app
    }

    // The list can expose both actions before the Insurance screen has finished opening.
    private func tapInsuranceAction(_ button: XCUIElement, in app: XCUIApplication,
                                    file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(button.waitForExistence(timeout: 10), file: file, line: line)
        XCTAssertTrue(app.navigationBars["Insurance"].firstMatch.waitForExistence(timeout: 6), file: file, line: line)
        button.waitForTapTarget(in: app, file: file, line: line)
        button.tap()
    }

    func testHealthInsuranceCanStartWithCompanyAndNoPolicyNumber() throws {
        let app = try openArea("insurance")
        let health = app.buttons["household.add.health_insurance"].firstMatch
        tapInsuranceAction(health, in: app)
        let company = app.buttons["Aetna"].firstMatch
        XCTAssertTrue(company.waitForExistence(timeout: 6))
        company.tap()
        let save = app.buttons["Save"].firstMatch
        XCTAssertTrue(save.waitForExistence(timeout: 5))
        XCTAssertTrue(save.isEnabled)
        save.tap()
        XCTAssertTrue(app.navigationBars["Insurance"].firstMatch.waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'Aetna'")).firstMatch.waitForExistence(timeout: 5))
        XCTAssertFalse(health.exists)
    }

    func testCompanyAloneDoesNotAssumeCoverage() throws {
        let app = try openArea("insurance")
        let company = app.buttons["Add by company name"].firstMatch
        tapInsuranceAction(company, in: app)
        let name = app.textFields["provider.name"].firstMatch
        name.expectSheetContent(in: app, after: company)
        name.tap()
        name.typeText("aet")
        app.buttons["Aetna"].firstMatch.tap()
        let save = app.buttons["Save company only"].firstMatch
        XCTAssertTrue(save.waitForExistence(timeout: 5))
        save.tap()
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'Aetna'")).firstMatch.waitForExistence(timeout: 5))
        let health = app.buttons["household.add.health_insurance"].firstMatch
        tapInsuranceAction(health, in: app)
        let existing = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Open to add insurance type'")).firstMatch
        XCTAssertTrue(existing.waitForExistence(timeout: 5))
        existing.tap()
        let choose = app.buttons["Choose coverage"].firstMatch
        XCTAssertTrue(choose.waitForExistence(timeout: 6))
        let number = app.buttons["Add policy number"].firstMatch
        XCTAssertFalse(number.exists)
        choose.tap()
        app.buttons["Health insurance"].firstMatch.tap()
        app.buttons["Save"].firstMatch.tap()
        XCTAssertTrue(number.waitForExistence(timeout: 6))
        number.tap()
        let field = app.textFields["Policy or member number"].firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        field.typeText("RIV-9971")
        app.buttons["Save"].firstMatch.tap()
        let masked = app.buttons.matching(NSPredicate(format: "label CONTAINS '••••9971'")).firstMatch
        let saved = savedPage(in: app, showing: "Undo") { items in
            items.contains { $0.elementType == .button && $0.label.contains("••••9971") }
        }
        let policy = try XCTUnwrap(saved.first { $0.elementType == .button && $0.label.contains("••••9971") })
        XCTAssertFalse(policy.label.contains("RIV"))
        app.buttons["Undo"].firstMatch.tap()
        XCTAssertTrue(number.waitForExistence(timeout: 5))
        XCTAssertFalse(choose.exists)
        XCTAssertFalse(masked.exists)
    }

    func testPolicyNumberRequiresDeviceUnlockBeforeChange() throws {
        continueAfterFailure = false
        let app = try launch("page-policy", phoneOnly: false)
        let original = app.buttons.matching(NSPredicate(format: "label CONTAINS '••••4471'")).firstMatch
        XCTAssertTrue(original.waitForExistence(timeout: 10))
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
        XCTAssertTrue(change.waitForExistence(timeout: 5))
        change.tap()
        let field = app.textFields["Policy or member number"].firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        field.typeText("2")
        app.buttons["Save"].firstMatch.tap()
        let corrected = app.buttons.matching(NSPredicate(format: "label CONTAINS '••••4712'")).firstMatch
        XCTAssertTrue(corrected.waitForExistence(timeout: 5))
        XCTAssertFalse(change.exists)
        app.buttons["Undo"].firstMatch.tap()
        XCTAssertTrue(original.waitForExistence(timeout: 5))
        XCTAssertFalse(change.exists)
    }

    func testPolicyLookupShowsClaimsMonthAndLinkedCarWithoutExposingNumber() throws {
        let app = try launch("page-policy", phoneOnly: false)
        func row(_ text: String) -> XCUIElement {
            app.buttons.matching(NSPredicate(format: "label CONTAINS %@", text)).firstMatch
        }
        let number = row("Policy or member number")
        XCTAssertTrue(number.waitForExistence(timeout: 10))
        XCTAssertTrue(number.label.contains("••••4471"))
        XCTAssertFalse(row("RIV").exists)
        XCTAssertTrue(row("Car insurance").exists)
        XCTAssertTrue(row("April 2027").exists)
        XCTAssertTrue(row("555-0102").exists)
        if app.frame.width >= 760 {
            XCTAssertLessThan(number.frame.minX, row("555-0102").frame.minX)
        } else {
            XCTAssertLessThan(number.frame.minY, row("555-0102").frame.minY)
        }
        XCTAssertTrue(row("The Honda").exists)
        XCTAssertFalse(app.buttons["Add support number"].firstMatch.exists)
        row("April 2027").waitForTapTarget(in: app)
        row("April 2027").tap()
        app.buttons["Cancel"].firstMatch.tap()
        XCTAssertTrue(number.waitForExistence(timeout: 5))
        app.buttons["Link to policy"].firstMatch.tap()
        let all = app.buttons["Show all records"].firstMatch
        XCTAssertTrue(all.waitForExistence(timeout: 6))
        XCTAssertTrue(app.staticTexts["No other matches for this coverage."].firstMatch.exists)
        XCTAssertFalse(row("The whole household").exists)
        all.tap()
        XCTAssertTrue(row("The whole household").waitForExistence(timeout: 5))
        app.buttons["Cancel"].firstMatch.tap()
        row("The Honda").tap()
        XCTAssertTrue(number.waitForNonExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["The Honda"].firstMatch.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(number.waitForExistence(timeout: 6))
    }

    func testPediatricianTakesAnUnlistedClinicAndOnlyOffersPeople() throws {
        let app = try launch("catalog-doctor", phoneOnly: false)
        let name = app.textFields["provider.name"].firstMatch
        XCTAssertTrue(name.waitForExistence(timeout: 10))
        name.tap()
        name.typeText("River Pediatrics\n")
        let patient = app.buttons["Eli"].firstMatch
        XCTAssertTrue(patient.waitForExistence(timeout: 6))
        XCTAssertFalse(app.buttons["Biscuit"].exists)
        XCTAssertFalse(app.buttons["The Honda"].exists)
        let save = app.buttons["Save"].firstMatch
        XCTAssertTrue(save.isEnabled)
        patient.tap()
        XCTAssertTrue(patient.isSelected)
        save.tap()
        XCTAssertTrue(patient.waitForNonExistence(timeout: 6))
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
            var items: [XCUIElementSnapshot] = []
            func visit(_ item: XCUIElementSnapshot) {
                if item.elementType == .button || item.elementType == .staticText { items.append(item) }
                item.children.forEach(visit)
            }
            visit(root)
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
        XCTAssertTrue(part.waitForExistence(timeout: 12))
        XCTAssertTrue(part.label.contains("Add filter size"), part.label)
        XCTAssertFalse(order.exists)
        XCTAssertTrue(place.waitForExistence(timeout: 5))
        XCTAssertEqual(place.label, "Add filter location")
        for _ in 0..<4 where !place.isHittable { app.swipeUp(velocity: .slow) }
        place.waitForTapTarget(in: app)
        XCTAssertTrue(place.isHittable)
        place.tap()
        let choice = app.buttons["Return grille"].firstMatch
        XCTAssertTrue(choice.waitForExistence(timeout: 6))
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
        app.buttons["Undo"].firstMatch.tap()
        let reset = app.buttons.matching(NSPredicate(format: "identifier == 'household.part.location' AND label == 'Add filter location'")).firstMatch
        XCTAssertTrue(reset.waitForExistence(timeout: 6))
        XCTAssertTrue(part.label.contains("Add filter size"))
        XCTAssertFalse(order.exists)
    }

    func testChangingOnlyTheFiltersLocationCanBeCancelledAndUndone() throws {
        let app = try launch("page-furnace", phoneOnly: false)
        let place = app.buttons["household.part.location"].firstMatch
        let size = app.buttons["household.part.filter_size"].firstMatch
        XCTAssertTrue(place.waitForExistence(timeout: 12))
        XCTAssertTrue(place.label.contains("Hall closet"))
        let choice = app.buttons["Return grille"].firstMatch
        place.waitForTapTarget(in: app)
        place.tap()
        XCTAssertTrue(choice.waitForExistence(timeout: 6))
        choice.tap()
        app.buttons["Cancel"].firstMatch.tap()
        XCTAssertTrue(place.waitForExistence(timeout: 6))
        XCTAssertTrue(place.label.contains("Hall closet"))
        place.tap()
        XCTAssertTrue(choice.waitForExistence(timeout: 6))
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
        XCTAssertTrue(original.waitForExistence(timeout: 6))
        XCTAssertTrue(size.label.contains("16 × 25 × 1"))
        XCTAssertTrue(app.staticTexts["Last changed · August 2025"].firstMatch.exists)
    }

    func testFurnaceSupplyRequiresAListAndLogsOnlyAnExplicitChange() throws {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["HFPreviewAtPlace"] = "1"
        app.launchArguments = ["-HFPreview", "YES", "-HFPreviewAllApps", "YES", "-HFPlace", "page-furnace"]
        app.launch()
        let part = app.buttons["household.part.filter_size"].firstMatch
        XCTAssertTrue(part.waitForExistence(timeout: 12))
        XCTAssertTrue(part.label.contains("16 × 25 × 1"))
        let prior = app.staticTexts["Last changed · August 2025"].firstMatch
        XCTAssertTrue(prior.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["service.repeat"].firstMatch.exists)
        XCTAssertTrue(app.buttons["household.part.location"].firstMatch.label.contains("Hall closet"))
        let helper = app.buttons.matching(NSPredicate(format: "label CONTAINS 'River Heating'")).firstMatch
        XCTAssertTrue(helper.waitForExistence(timeout: 6))
        XCTAssertEqual(helper.label.components(separatedBy: "River Heating").count, 2)
        XCTAssertLessThan(helper.frame.minY, app.buttons["service.add"].firstMatch.frame.minY)
        revealAboveBottomBar(helper, in: app)
        helper.tap()
        // The contact row itself contains the provider's name. Require the page transition too.
        XCTAssertTrue(part.waitForNonExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["River Heating"].firstMatch.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(part.waitForExistence(timeout: 6))
        let add = app.buttons["household.restock.filter_size"].firstMatch
        add.tap()
        let list = app.buttons["household.list.11570000000000000000000000000002"].firstMatch
        XCTAssertTrue(list.waitForExistence(timeout: 6))
        app.buttons["Cancel"].firstMatch.tap()
        XCTAssertTrue(list.waitForNonExistence(timeout: 5))
        add.tap()
        XCTAssertTrue(list.waitForExistence(timeout: 5))
        list.tap()
        XCTAssertTrue(list.waitForNonExistence(timeout: 5))
        let log = app.buttons["household.log.filter_size"].firstMatch
        log.tap()
        let filter = app.buttons["service.work.filter"].firstMatch
        XCTAssertTrue(filter.waitForExistence(timeout: 6))
        XCTAssertTrue(filter.isSelected)
        XCTAssertFalse(app.buttons["service.save"].firstMatch.isEnabled)
        app.buttons["service.when"].firstMatch.tap()
        app.buttons["Last month"].firstMatch.tap()
        app.buttons["service.save"].firstMatch.tap()
        XCTAssertTrue(prior.waitForNonExistence(timeout: 6))
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Last changed'")).firstMatch.waitForExistence(timeout: 6))
    }

    func testGroomingCanCompleteAnExistingReminderOnlyWithAnExactDay() throws {
        let app = try launch("page-biscuit-service", phoneOnly: false)
        let grooming = app.buttons["service.work.grooming"].firstMatch
        XCTAssertTrue(grooming.waitForExistence(timeout: 12))
        grooming.tap()
        let when = app.buttons["service.when"].firstMatch
        let reminder = app.switches["service.reminder.70d00000000000000000000000000003"].firstMatch
        when.tap()
        app.buttons["service.when.today"].firstMatch.tap()
        XCTAssertTrue(reminder.waitForExistence(timeout: 6))
        XCTAssertEqual(reminder.value as? String, "0")
        reminder.coordinate(withNormalizedOffset: CGVector(dx: 0.94, dy: 0.5)).tap()
        XCTAssertEqual(reminder.value as? String, "1")
        when.tap()
        app.buttons["Last month"].firstMatch.tap()
        XCTAssertTrue(reminder.waitForNonExistence(timeout: 5))
        when.tap()
        app.buttons["service.when.today"].firstMatch.tap()
        XCTAssertTrue(reminder.waitForExistence(timeout: 5))
        XCTAssertEqual(reminder.value as? String, "0")
        reminder.coordinate(withNormalizedOffset: CGVector(dx: 0.94, dy: 0.5)).tap()
        app.buttons["service.save"].firstMatch.tap()
        XCTAssertTrue(app.buttons["service.add"].firstMatch.waitForExistence(timeout: 8))
        XCTAssertTrue(app.buttons["Undo"].firstMatch.waitForExistence(timeout: 3))
        app.buttons["service.add"].firstMatch.tap()
        XCTAssertTrue(grooming.waitForExistence(timeout: 6))
        grooming.tap()
        when.tap()
        app.buttons["service.when.today"].firstMatch.tap()
        XCTAssertFalse(reminder.exists)
    }

    func testVehicleLookupKeepsTheReadingWithItsVisitAndUndoesOnlyTheYear() throws {
        continueAfterFailure = false
        let app = try launch("page-honda", phoneOnly: false)
        // page-honda has four independent rows, including an older oil change.
        let inspection = app.buttons["service.record.f0050000000000000000000000000001"].firstMatch
        let brakes = app.buttons["service.record.f0050000000000000000000000000003"].firstMatch
        let oil = app.buttons["service.record.f0050000000000000000000000000004"].firstMatch
        XCTAssertTrue(inspection.waitForExistence(timeout: 12))
        XCTAssertTrue(inspection.label.contains("October 2025"))
        XCTAssertFalse(inspection.label.contains("km"))
        XCTAssertTrue(oil.label.contains("March 2025") && oil.label.contains("km"))
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'River Auto'")).firstMatch.exists)
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Harbor Mutual'")).firstMatch.exists)
        let year = app.buttons["Add year"].firstMatch
        year.waitForTapTarget(in: app)
        year.tap()
        app.buttons["2020"].firstMatch.tap()
        app.buttons["Save"].firstMatch.tap()
        _ = savedPage(in: app, showing: "Undo") { items in
            items.contains { $0.elementType == .staticText && $0.label == "2020 Honda Pilot." }
        }
        app.buttons["Undo"].firstMatch.tap()
        XCTAssertTrue(year.waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["Honda Pilot."].firstMatch.exists)
        oil.tap()
        let reading = app.textFields["service.odometer"].firstMatch
        XCTAssertTrue(reading.waitForExistence(timeout: 6))
        XCTAssertEqual(reading.value as? String, "42000")
        app.buttons["Cancel"].firstMatch.tap()
        XCTAssertTrue(inspection.waitForExistence(timeout: 5))
        XCTAssertFalse(brakes.exists)
        let all = app.buttons["All records (4)"].firstMatch
        XCTAssertTrue(all.isHittable)
        XCTAssertLessThan(all.frame.maxY, oil.frame.minY)
        all.tap()
        XCTAssertTrue(brakes.waitForExistence(timeout: 5))
        let interval = app.buttons["service.oilInterval"].firstMatch
        XCTAssertTrue(interval.label.contains("Every 90 days"), interval.label)
        if interval.frame.maxY > app.frame.maxY - 100 {
            inspection.swipeUp(velocity: .slow)
        }
        XCTAssertTrue(interval.isHittable)
        interval.tap()
        XCTAssertTrue(app.buttons["Cancel"].firstMatch.waitForExistence(timeout: 5))
        app.buttons["Cancel"].firstMatch.tap()
        XCTAssertTrue(interval.waitForExistence(timeout: 5))
    }

    func testLargeTextVisitRetainsZeroWithTheKeyboardOpen() throws {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["HFPreviewAtPlace"] = "1"
        app.launchArguments = ["-HFPreview", "YES", "-HFPlace", "page-honda-service",
                               "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityL"]
        app.launch()
        let oil = app.buttons["service.work.oil_change"].firstMatch
        XCTAssertTrue(oil.waitForExistence(timeout: 15))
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
        XCTAssertTrue(app.buttons["service.add"].firstMatch.waitForExistence(timeout: 8))
        XCTAssertTrue(app.buttons["Undo"].firstMatch.waitForExistence(timeout: 4))
    }

    func testOneVisitCanRecordTwoJobsWithOnlyAMonth() throws {
        let app = try launch("page-honda-service", phoneOnly: false)
        let oil = app.buttons["service.work.oil_change"].firstMatch
        XCTAssertTrue(oil.waitForExistence(timeout: 12))
        let save = app.buttons["service.save"].firstMatch
        XCTAssertFalse(save.isEnabled)
        oil.tap()
        app.buttons["service.work.tire_rotation"].firstMatch.tap()
        XCTAssertFalse(save.isEnabled)
        app.buttons["service.when"].firstMatch.tap()
        app.buttons["Last month"].firstMatch.tap()
        XCTAssertTrue(save.isEnabled)
        save.tap()
        XCTAssertTrue(app.buttons["service.add"].firstMatch.waitForExistence(timeout: 8))
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'Oil change'")).firstMatch.waitForExistence(timeout: 5))
        // The save confirmation shares the Log again row. Its expiry can move
        // the menu anchor between the lookup and the tap, especially on iPad.
        XCTAssertTrue(app.buttons["Undo"].firstMatch.waitForNonExistence(timeout: 15))
        let repeatJob = app.buttons["service.repeat"].firstMatch
        XCTAssertTrue(repeatJob.waitForExistence(timeout: 5))
        repeatJob.waitForTapTarget(in: app)
        repeatJob.tap()
        let repeatOil = app.buttons["Oil change"].firstMatch
        XCTAssertTrue(repeatOil.waitForExistence(timeout: 5))
        repeatOil.waitForTapTarget(in: app)
        repeatOil.tap()
        XCTAssertTrue(oil.waitForExistence(timeout: 5))
        XCTAssertTrue(oil.isSelected)
        XCTAssertFalse(save.isEnabled)
    }

    func testCareCanBeLoggedWithoutEquipmentFields() throws {
        let app = try launch("page-biscuit-service", phoneOnly: false)
        let vet = app.buttons["service.work.vet_visit"].firstMatch
        XCTAssertTrue(vet.waitForExistence(timeout: 12))
        XCTAssertFalse(app.textFields["service.odometer"].exists)
        XCTAssertFalse(app.buttons["service.work.oil_change"].exists)
        vet.tap()
        app.buttons["service.when"].firstMatch.tap()
        app.buttons["Today"].firstMatch.tap()
        app.buttons["service.save"].firstMatch.tap()
        XCTAssertTrue(app.buttons["service.add"].firstMatch.waitForExistence(timeout: 8))
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'Vet visit'")).firstMatch.waitForExistence(timeout: 5))
    }

    func testFamilyCanShowEveryoneWithoutSwiping() throws {
        let app = try launch("home")
        let toggle = app.buttons["household.family.all"].firstMatch
        XCTAssertTrue(toggle.waitForExistence(timeout: 12))
        toggle.tap()
        XCTAssertEqual(toggle.label, "Show less")
        let pet = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Biscuit'")).firstMatch
        XCTAssertTrue(pet.waitForExistence(timeout: 5))
        XCTAssertTrue(pet.isHittable)
        toggle.tap()
        XCTAssertTrue(toggle.label.contains("Show all"))
    }

    func testKitchenCanBeReopenedAndFridgeStartsWithBrands() throws {
        let app = try launch("home-empty")
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.waitForExistence(timeout: 12))
        XCTAssertTrue(kitchen.label.contains("Add a fridge or oven"))
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Pick an area to start.'")).firstMatch.exists)
        kitchen.tap()
        let fridge = app.buttons["household.add.fridge"].firstMatch
        XCTAssertTrue(fridge.waitForExistence(timeout: 5))
        app.buttons["Hide suggestions"].firstMatch.tap()
        XCTAssertTrue(fridge.waitForNonExistence(timeout: 4))
        app.buttons["Show suggestions"].firstMatch.tap()
        XCTAssertTrue(fridge.waitForExistence(timeout: 4))
        fridge.tap()
        XCTAssertTrue(app.buttons["LG"].firstMatch.waitForExistence(timeout: 5))
        app.buttons["LG"].firstMatch.tap()
        XCTAssertTrue(app.buttons["Under 5 years"].firstMatch.waitForExistence(timeout: 4))
        app.buttons["Under 5 years"].firstMatch.tap()
        app.buttons["Yes"].firstMatch.tap()
        XCTAssertTrue(app.textFields["Filter code (optional)"].firstMatch.waitForExistence(timeout: 4))
        XCTAssertEqual(app.switches.firstMatch.value as? String, "0")
    }

    private func customApplianceFromKitchen() throws -> (XCUIApplication, XCUIElement) {
        let app = try launch("home", phoneOnly: false)
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.waitForExistence(timeout: 12))
        kitchen.tap()
        let add = app.buttons["Add a kitchen appliance"].firstMatch
        XCTAssertTrue(add.waitForExistence(timeout: 6))
        add.tap()
        let custom = app.descendants(matching: .any).matching(NSPredicate(format: "label == 'Something else'")).firstMatch
        XCTAssertTrue(custom.waitForExistence(timeout: 6))
        custom.tap()
        let name = app.textFields["appliance.custom.name"].firstMatch
        XCTAssertTrue(name.waitForExistence(timeout: 6))
        XCTAssertTrue(app.staticTexts["Find it in Home systems. Choose Kitchen to also see it there."].firstMatch.exists)
        return (app, name)
    }

    func testNameOnlyFromKitchenOffersTheDestinationAndRoomUndo() throws {
        let (app, name) = try customApplianceFromKitchen()
        name.tap()
        name.typeText("Sump pump")
        let save = app.buttons["Add Sump pump"].firstMatch
        XCTAssertTrue(save.waitForExistence(timeout: 5))
        save.tap()
        let open = app.buttons["Open"].firstMatch
        XCTAssertTrue(open.waitForExistence(timeout: 6))
        XCTAssertTrue(app.staticTexts["Added Sump pump in Home systems"].firstMatch.exists)
        open.tap()
        let location = app.buttons["Add location"].firstMatch
        XCTAssertTrue(location.waitForExistence(timeout: 6))
        XCTAssertTrue(app.buttons["Add a detail"].firstMatch.exists)
        XCTAssertFalse(app.staticTexts["Something else."].firstMatch.exists)
        location.tap()
        let basement = app.buttons["Basement"].firstMatch
        XCTAssertTrue(basement.waitForExistence(timeout: 6))
        // The navigation bar underneath the sheet also has a Back button named Kitchen.
        app.buttons.matching(NSPredicate(format: "label == 'Kitchen' AND identifier != 'BackButton'")).firstMatch.tap()
        XCTAssertTrue(app.staticTexts["Find it in Kitchen and Home systems."].firstMatch.waitForExistence(timeout: 4))
        basement.tap()
        app.buttons["Save"].firstMatch.tap()
        _ = savedPage(in: app, showing: "Undo", timeout: 5) { items in
            items.contains { $0.elementType == .staticText && $0.label == "In the basement." }
        }
        app.buttons["Undo"].firstMatch.tap()
        XCTAssertTrue(location.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Kitchen"].firstMatch.waitForExistence(timeout: 5))
    }

    func testCustomApplianceShowsBothDestinationsAndOneBookmark() throws {
        let (app, name) = try customApplianceFromKitchen()
        let room = app.buttons["Kitchen"].firstMatch
        room.tap()
        XCTAssertTrue(app.staticTexts["Find it in Kitchen and Home systems."].firstMatch.waitForExistence(timeout: 5))
        name.tap()
        name.typeText("Coffee maker")
        let save = app.buttons.matching(NSPredicate(format: "label BEGINSWITH[c] 'Add coffee maker'")).firstMatch
        XCTAssertTrue(save.waitForExistence(timeout: 5))
        save.tap()
        let mark = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Revisit Coffee maker'")).firstMatch
        XCTAssertTrue(mark.waitForExistence(timeout: 6))
        mark.tap()
        app.navigationBars.buttons.firstMatch.tap()
        let later = app.buttons["household.later"].firstMatch
        XCTAssertTrue(later.waitForExistence(timeout: 6))
        XCTAssertTrue(later.label.contains("1"), later.label)
        app.buttons["household.area.systems"].firstMatch.tap()
        let unmark = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Remove Coffee maker'")).firstMatch
        XCTAssertTrue(unmark.waitForExistence(timeout: 6))
        unmark.tap()
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(later.waitForNonExistence(timeout: 5))
    }

    func testAreaOpensAtBrandAndCloseRestoresKitchen() throws {
        let app = try launch("home-empty", phoneOnly: false)
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.waitForExistence(timeout: 12))
        kitchen.waitForTapTarget(in: app)
        kitchen.tap()
        let fridge = app.buttons["household.add.fridge"].firstMatch
        XCTAssertTrue(fridge.waitForExistence(timeout: 6))
        fridge.tap()
        let lg = app.buttons["LG"].firstMatch
        XCTAssertTrue(lg.waitForExistence(timeout: 6))
        lg.tap()
        XCTAssertTrue(app.buttons["Under 5 years"].firstMatch.waitForExistence(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(lg.waitForExistence(timeout: 6))
        let close = app.buttons["Close"].firstMatch
        XCTAssertTrue(close.waitForExistence(timeout: 5))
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
        let app = try launch("home", phoneOnly: false)
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.waitForExistence(timeout: 12))
        kitchen.waitForTapTarget(in: app)
        kitchen.tap()
        let fridge = app.buttons["household.add.fridge"].firstMatch
        XCTAssertTrue(fridge.waitForExistence(timeout: 6))
        fridge.tap()
        let close = app.buttons["Close"].firstMatch
        XCTAssertTrue(close.waitForExistence(timeout: 6))
        close.tap()
        XCTAssertTrue(fridge.waitForExistence(timeout: 6))
        fridge.tap()
        app.buttons["Room"].firstMatch.tap()
        let room = app.buttons["Garage"].firstMatch
        XCTAssertTrue(room.waitForExistence(timeout: 5))
        room.tap()
        XCTAssertFalse(app.buttons["Save now"].firstMatch.exists)
        XCTAssertTrue(room.isSelected)
        let water = app.buttons["appliance.review.filter"].firstMatch
        XCTAssertTrue(water.waitForExistence(timeout: 5))
        XCTAssertTrue(water.isHittable)
        water.tap()
        XCTAssertTrue(app.buttons["Yes"].firstMatch.waitForExistence(timeout: 5))
        app.buttons["Next"].firstMatch.tap()
        XCTAssertTrue(room.waitForExistence(timeout: 5))
        XCTAssertTrue(room.isSelected)
        app.buttons["Add the fridge"].firstMatch.tap()
        let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'The fridge'")).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 6))
    }

    private func saveFridgeFromGeneralAdd() throws -> XCUIApplication {
        let app = try launch("catalog-fridge", phoneOnly: false)
        let brand = app.buttons["LG"].firstMatch
        XCTAssertTrue(brand.waitForExistence(timeout: 12))
        brand.tap()
        let save = app.buttons["Save now"].firstMatch
        XCTAssertTrue(save.waitForExistence(timeout: 6))
        save.tap()
        return app
    }

    func testUndoFromNewPageReturnsToHouseholdWithoutTheRecord() throws {
        let app = try saveFridgeFromGeneralAdd()
        let saved = savedPage(in: app, showing: "Edit")
        let undo = app.buttons["Undo"].firstMatch
        let hasUndo = saved.contains { $0.elementType == .button && $0.label == "Undo" }
        XCTAssertTrue(hasUndo || undo.waitForExistence(timeout: 4))
        undo.tap()
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.waitForExistence(timeout: 6))
        XCTAssertTrue(kitchen.label.contains("Add a fridge"), kitchen.label)
        XCTAssertFalse(app.buttons["Edit"].firstMatch.exists)
    }

    func testGeneralAddOpensTheSavedPageAndBackReturnsToHousehold() throws {
        let app = try saveFridgeFromGeneralAdd()
        XCTAssertTrue(app.buttons["Edit"].firstMatch.waitForExistence(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.waitForExistence(timeout: 6))
        XCTAssertTrue(kitchen.label.contains("LG fridge"), kitchen.label)
    }

    func testPartialFridgeSaveUpdatesKitchenAndBackReturnsToBoard() throws {
        let app = try launch("home", phoneOnly: false)
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.waitForExistence(timeout: 12))
        XCTAssertTrue(kitchen.label.contains("Add a fridge"))
        kitchen.tap()
        let fridge = app.buttons["household.add.fridge"].firstMatch
        XCTAssertTrue(fridge.waitForExistence(timeout: 6))
        fridge.tap()
        app.buttons["LG"].firstMatch.tap()
        let save = app.buttons["Save now"].firstMatch
        XCTAssertTrue(save.waitForExistence(timeout: 6))
        save.tap()
        let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'The fridge'")).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 6))
        row.tap()
        XCTAssertTrue(app.buttons["Edit"].firstMatch.waitForExistence(timeout: 6))
        let addModel = app.buttons["Add model number"].firstMatch
        XCTAssertTrue(addModel.waitForExistence(timeout: 5))
        addModel.tap()
        let field = app.textFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        field.typeText("001-A")
        app.buttons["Save"].firstMatch.tap()
        let saved = savedPage(in: app, showing: "Undo", timeout: 5) { items in
            items.contains { $0.elementType == .staticText && $0.label == "LG, model 001-A." }
        }
        XCTAssertTrue(saved.contains { $0.elementType == .button && $0.label == "Add location" })
        app.buttons["Undo"].firstMatch.tap()
        XCTAssertTrue(addModel.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Kitchen"].firstMatch.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(kitchen.waitForExistence(timeout: 5))
        XCTAssertTrue(kitchen.label.contains("1 saved"), kitchen.label)
        XCTAssertTrue(kitchen.label.contains("LG fridge"), kitchen.label)
    }

    func testSavedVehicleReturnsToItsAreaAndKeepsBookmark() throws {
        let app = try launch("home", phoneOnly: false)
        let vehicles = app.buttons["household.area.vehicles"].firstMatch
        XCTAssertTrue(vehicles.waitForExistence(timeout: 12))
        vehicles.tap()
        let bookmark = app.buttons["Revisit The Honda later"].firstMatch
        let remove = app.buttons["Remove The Honda from Later"].firstMatch
        if remove.exists { remove.tap() }
        XCTAssertTrue(bookmark.waitForExistence(timeout: 6))
        bookmark.tap()
        XCTAssertTrue(remove.waitForExistence(timeout: 4))
        XCTAssertFalse(app.buttons["Open The Honda"].firstMatch.exists)
        let honda = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'The Honda'")).firstMatch
        XCTAssertTrue(honda.waitForExistence(timeout: 4))
        honda.tap()
        XCTAssertTrue(app.buttons["Edit"].firstMatch.waitForExistence(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(remove.waitForExistence(timeout: 6))
        XCTAssertTrue(app.navigationBars["Vehicles"].firstMatch.exists)
        app.navigationBars.buttons.firstMatch.tap()
        let later = app.buttons["household.later"].firstMatch
        XCTAssertTrue(later.waitForExistence(timeout: 5))
        later.waitForTapTarget(in: app)
        later.tap()
        let open = app.buttons["Open The Honda"].firstMatch
        XCTAssertTrue(open.waitForExistence(timeout: 5))
        open.tap()
        XCTAssertTrue(app.buttons["Edit"].firstMatch.waitForExistence(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(vehicles.waitForExistence(timeout: 6))
        vehicles.tap()
        remove.tap()
        XCTAssertTrue(bookmark.waitForExistence(timeout: 4))
    }

    func testSuggestionCanBeDeferredHiddenAndRestored() throws {
        let app = try launch("home-empty", phoneOnly: false)
        let kitchen = app.buttons["household.area.kitchen"].firstMatch
        XCTAssertTrue(kitchen.waitForExistence(timeout: 12))
        kitchen.tap()
        let options = app.buttons["Options for Dishwasher"].firstMatch
        XCTAssertTrue(options.waitForExistence(timeout: 6))
        options.tap()
        let later = app.buttons["Later"].firstMatch
        XCTAssertTrue(later.waitForExistence(timeout: 4))
        later.tap()
        XCTAssertTrue(app.staticTexts["Later"].firstMatch.waitForExistence(timeout: 4))
        app.terminate()
        app.launch()
        let boardLater = app.buttons["household.later"].firstMatch
        XCTAssertTrue(boardLater.waitForExistence(timeout: 12))
        boardLater.tap()
        XCTAssertTrue(app.buttons["Add Dishwasher"].firstMatch.waitForExistence(timeout: 4))
        kitchen.tap()
        XCTAssertTrue(options.waitForExistence(timeout: 5))
        options.tap()
        app.buttons["Doesn’t apply"].firstMatch.tap()
        let suggestion = app.buttons["household.add.dishwasher"].firstMatch
        XCTAssertTrue(suggestion.waitForNonExistence(timeout: 5))
        app.buttons["Doesn’t apply (1)"].firstMatch.tap()
        app.buttons["Restore Dishwasher"].firstMatch.tap()
        XCTAssertTrue(suggestion.waitForExistence(timeout: 4))
    }

    func testSearchShowsSavedPracticeBeforeNewAndClearsItOnEdit() throws {
        let app = try launch("add-search-vet", phoneOnly: false)
        let saved = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Paws & Claws' AND label CONTAINS 'Already here'")).firstMatch
        let new = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Vet,'")).firstMatch
        XCTAssertTrue(saved.waitForExistence(timeout: 12))
        XCTAssertTrue(new.waitForExistence(timeout: 5))
        XCTAssertLessThan(saved.frame.minY, new.frame.minY)
        let field = app.searchFields.firstMatch
        field.tap()
        field.typeText("erinarian")
        XCTAssertTrue(saved.waitForExistence(timeout: 5))
        field.typeText("xyz")
        XCTAssertTrue(saved.waitForNonExistence(timeout: 5))
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'at home'")).firstMatch.waitForExistence(timeout: 5))
    }

    func testSearchFindsSavedPracticeInHousehold() throws {
        let app = try launch("home-search", phoneOnly: false)
        let saved = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Paws & Claws'")).firstMatch
        XCTAssertTrue(saved.waitForExistence(timeout: 12))
        saved.tap()
        XCTAssertTrue(app.staticTexts["Paws & Claws"].firstMatch.waitForExistence(timeout: 8))
    }

    func testBothChildrenShowTheSamePracticeAndReturnThroughTheVisitedPages() throws {
        let app = try launch("page-eli", phoneOnly: false)
        let practice = app.buttons.matching(NSPredicate(format: "label CONTAINS 'River Dental' AND label CONTAINS '555-0113'")).firstMatch
        XCTAssertTrue(practice.waitForExistence(timeout: 12))
        XCTAssertTrue(practice.label.localizedCaseInsensitiveContains("dentist"))
        practice.waitForTapTarget(in: app)
        practice.tap()
        let nora = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Nora,'")).firstMatch
        let emergency = app.buttons.matching(NSPredicate(format: "label CONTAINS '555-0114'")).firstMatch
        XCTAssertTrue(nora.waitForExistence(timeout: 6))
        XCTAssertTrue(emergency.exists)
        nora.tap()
        XCTAssertTrue(practice.waitForExistence(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(nora.waitForExistence(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(practice.waitForExistence(timeout: 6))
        XCTAssertTrue(app.staticTexts["Eli"].firstMatch.exists)
    }

    func testAskFromAnItemOffersRecordQuestionsUntilTheChipIsRemoved() throws {
        let app = try launch("page-furnace", phoneOnly: false)
        let ask = app.buttons.matching(NSPredicate(format: "label CONTAINS[c] 'Ask about the furnace'")).firstMatch
        XCTAssertTrue(ask.waitForExistence(timeout: 12))
        ask.tap()
        let subject = app.buttons["About Carrier furnace (Basement)"].firstMatch
        XCTAssertTrue(subject.waitForExistence(timeout: 8))
        let saved = app.buttons["What details have we saved?"].firstMatch
        XCTAssertTrue(saved.waitForExistence(timeout: 6))
        subject.tap()
        XCTAssertTrue(saved.waitForNonExistence(timeout: 5))
        XCTAssertTrue(app.buttons["What's on this weekend?"].firstMatch.waitForExistence(timeout: 5))
    }

    func testFindTheRightFurnaceByRoomAndKeepItWhenChangingRole() throws {
        let app = try launch("page-furnace", phoneOnly: false)
        let provider = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'River Heating'")).firstMatch
        XCTAssertTrue(provider.waitForExistence(timeout: 12))
        provider.waitForTapTarget(in: app)
        provider.tap()
        let link = app.buttons["Link people or items"].firstMatch
        XCTAssertTrue(link.waitForExistence(timeout: 6))
        if !link.isHittable { app.swipeUp() }
        link.tap()
        let field = app.searchFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        field.typeText("attic")
        let unit = app.buttons.matching(NSPredicate(format: "label CONTAINS[c] 'Trane' AND label CONTAINS[c] 'attic'")).firstMatch
        XCTAssertTrue(unit.waitForExistence(timeout: 5))
        XCTAssertEqual(unit.label.components(separatedBy: "The furnace").count, 2)
        unit.tap()
        let role = app.buttons["Change role"].firstMatch
        XCTAssertTrue(role.isEnabled)
        role.tap()
        XCTAssertTrue(app.staticTexts["Trane furnace (Attic)"].firstMatch.waitForExistence(timeout: 5))
        app.buttons["Back"].firstMatch.tap()
        XCTAssertTrue(unit.waitForExistence(timeout: 5))
        XCTAssertTrue(unit.isSelected)
        app.buttons["Add as heating and cooling"].firstMatch.tap()
        XCTAssertTrue(link.waitForExistence(timeout: 6))
        XCTAssertTrue(unit.waitForExistence(timeout: 6))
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

    func testRelatedPageLoopAndCanceledEditReturnToOriginalSearch() throws {
        let app = try launch("home-search-furnace", phoneOnly: false)
        let result = openFurnaceFromSearch(in: app)
        let part = app.buttons["household.part.filter_size"].firstMatch
        let provider = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'River Heating'")).firstMatch
        XCTAssertTrue(part.waitForExistence(timeout: 6))
        XCTAssertTrue(provider.waitForExistence(timeout: 6))
        provider.tap()
        let furnace = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'The furnace,'")).firstMatch
        XCTAssertTrue(furnace.waitForExistence(timeout: 6))
        let phone = app.buttons.matching(NSPredicate(format: "label CONTAINS '555-0101'")).firstMatch
        let email = app.buttons.matching(NSPredicate(format: "label CONTAINS 'service@example.org'")).firstMatch
        XCTAssertTrue(phone.exists && email.exists)
        XCTAssertLessThan(phone.frame.minY, email.frame.minY)
        XCTAssertLessThan(email.frame.minY, furnace.frame.minY)
        app.buttons["Edit"].firstMatch.tap()
        let cancel = app.buttons["Cancel"].firstMatch
        XCTAssertTrue(cancel.waitForExistence(timeout: 5))
        cancel.tap()
        XCTAssertTrue(furnace.waitForExistence(timeout: 5))
        furnace.tap()
        XCTAssertTrue(part.waitForExistence(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(result.waitForExistence(timeout: 6))
        XCTAssertEqual(app.searchFields.firstMatch.value as? String, "basement filter")
    }

    func testSwipeBackFromProviderThenBackRestoresSearch() throws {
        let app = try launch("home-search-furnace")
        let result = openFurnaceFromSearch(in: app)
        let provider = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'River Heating'")).firstMatch
        XCTAssertTrue(provider.waitForExistence(timeout: 6))
        provider.tap()
        XCTAssertTrue(app.staticTexts["River Heating"].firstMatch.waitForExistence(timeout: 6))
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.005, dy: 0.45))
            .press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.92, dy: 0.45)))
        XCTAssertTrue(app.buttons["household.part.filter_size"].firstMatch.waitForExistence(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(result.waitForExistence(timeout: 6))
    }

    // Let a SwiftUI result row appear before starting the first accessibility query.
    // Only the actual Pilot button can pass the check. Both steps share the original timeout.
    private func launchPilotSearch(file: StaticString = #filePath, line: UInt = #line) throws -> (XCUIApplication, XCUIElement) {
        let token = UUID()
        let appeared = XCTDarwinNotificationExpectation(notificationName: "org.homefellow.preview.search.\(token.uuidString)")
        let app = try launch("add-search-pilot", phoneOnly: false, searchToken: token)
        let start = ProcessInfo.processInfo.systemUptime
        let result = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Honda Pilot'")).firstMatch
        let received = XCTWaiter.wait(for: [appeared], timeout: max(0, start + 12 - ProcessInfo.processInfo.systemUptime)) == .completed
        let checked = ProcessInfo.processInfo.systemUptime
        let remaining = start + 12 - checked
        let found = received && remaining > 0 && result.wait(for: \.isHittable, toEqual: true, timeout: remaining)
        let ended = ProcessInfo.processInfo.systemUptime
        print("add-search signal=\(received) wait-ms=\(Int((checked - start) * 1000)) "
            + "hittable=\(found) check-ms=\(Int((ended - checked) * 1000))")
        let reason = !received ? "No search row signal" : remaining <= 0 ? "Search budget exhausted" : "Pilot button not hittable"
        XCTAssertTrue(found, "\(reason). \(searchDiagnostic(app))", file: file, line: line)
        return (app, result)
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

    func testModelShortcutBackRestoresOriginalResults() throws {
        let (app, result) = try launchPilotSearch()
        result.tap()
        XCTAssertTrue(app.buttons["2022"].firstMatch.waitForExistence(timeout: 6))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(result.waitForExistence(timeout: 6))
    }

    func testBackToSearchCanResumeOrDiscardOnlyTheChangedDraft() throws {
        let (app, result) = try launchPilotSearch()
        result.tap()
        let year = app.buttons["2022"].firstMatch
        XCTAssertTrue(year.waitForExistence(timeout: 6))
        year.tap()
        XCTAssertTrue(app.navigationBars["Review"].firstMatch.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(year.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        let keep = app.buttons["Keep editing"].firstMatch
        XCTAssertTrue(keep.waitForExistence(timeout: 5))
        keep.tap()
        XCTAssertTrue(year.waitForExistence(timeout: 5))
        XCTAssertTrue(year.isSelected)
        app.navigationBars.buttons.firstMatch.tap()
        app.buttons["Discard"].firstMatch.tap()
        XCTAssertTrue(result.waitForExistence(timeout: 5))
        result.tap()
        XCTAssertTrue(year.waitForExistence(timeout: 5))
        XCTAssertFalse(year.isSelected)
    }

    func testCarByRecognitionAndBackFromReview() throws {
        let app = try launch("home-empty")
        let area = app.buttons["household.area.vehicles"].firstMatch
        XCTAssertTrue(area.waitForExistence(timeout: 12))
        area.tap()
        let car = app.buttons["household.add.car"].firstMatch
        XCTAssertTrue(car.waitForExistence(timeout: 5))
        car.tap()
        XCTAssertTrue(app.buttons["Honda"].firstMatch.waitForExistence(timeout: 5))
        app.buttons["Honda"].firstMatch.tap()
        let pilot = app.buttons["Pilot"].firstMatch
        XCTAssertTrue(pilot.waitForExistence(timeout: 5))
        revealAboveBottomBar(pilot, in: app)
        pilot.tap()
        let year = app.buttons["2022"].firstMatch
        XCTAssertTrue(year.waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["Save now"].firstMatch.exists)
        year.tap()
        XCTAssertTrue(app.navigationBars["Review"].firstMatch.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Save now"].firstMatch.exists)
        let renewal = app.buttons["Registration renewal (optional)"].firstMatch
        XCTAssertTrue(renewal.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["March"].firstMatch.exists)
        renewal.tap()
        XCTAssertTrue(app.staticTexts["Choosing a month adds a to-do two weeks before the end of that month."].firstMatch.waitForExistence(timeout: 4))
        let march = app.buttons["March"].firstMatch
        XCTAssertTrue(march.waitForExistence(timeout: 5))
        if !march.isHittable { app.swipeUp(velocity: .slow) }
        march.tap()
        let reminder = app.staticTexts["A to-do on March 17, 2027, two weeks before it runs out."].firstMatch
        XCTAssertTrue(reminder.waitForExistence(timeout: 5))
        march.tap()
        XCTAssertTrue(reminder.waitForNonExistence(timeout: 5))
        if !app.buttons["2022, change"].firstMatch.isHittable { app.swipeDown(velocity: .slow) }
        app.buttons["2022, change"].firstMatch.tap()
        XCTAssertTrue(year.waitForExistence(timeout: 5))
        XCTAssertTrue(year.isSelected)
    }

    func testSealedAlarmsNeverSelectATestReminderOrKeepTheBatteryReminder() throws {
        let app = try launch("add-smoke-remind", phoneOnly: false)
        let battery = app.switches["alarms.batteries"].firstMatch
        let test = app.switches["alarms.test"].firstMatch
        XCTAssertTrue(battery.waitForExistence(timeout: 12))
        XCTAssertEqual(battery.value as? String, "1")
        XCTAssertEqual(test.value as? String, "0")
        app.buttons["Sealed, lasts 10 years"].firstMatch.tap()
        XCTAssertTrue(battery.waitForNonExistence(timeout: 4))
        XCTAssertEqual(test.value as? String, "0")
        test.coordinate(withNormalizedOffset: CGVector(dx: 0.92, dy: 0.5)).tap()
        app.buttons["AA"].firstMatch.tap()
        XCTAssertTrue(battery.waitForExistence(timeout: 4))
        XCTAssertEqual(battery.value as? String, "0")
        XCTAssertEqual(test.value as? String, "1")
    }

    func testTanklessHeaterDropsTheTankFlushAnswer() throws {
        let app = try launch("add-water-remind", phoneOnly: false)
        let never = app.buttons["Never"].firstMatch
        let tank = app.buttons["Tank"].firstMatch
        let tankless = app.buttons["Tankless"].firstMatch
        XCTAssertTrue(tank.waitForExistence(timeout: 12))
        XCTAssertTrue(tank.isSelected)
        XCTAssertTrue(never.isSelected)
        tankless.tap()
        XCTAssertTrue(never.waitForNonExistence(timeout: 5))
        XCTAssertTrue(tankless.isSelected)
        tank.tap()
        let toggle = app.switches["tank.remind"].firstMatch
        XCTAssertTrue(toggle.waitForExistence(timeout: 5))
        XCTAssertEqual(toggle.value as? String, "0")
        XCTAssertFalse(never.exists)
        toggle.coordinate(withNormalizedOffset: CGVector(dx: 0.92, dy: 0.5)).tap()
        XCTAssertTrue(never.waitForExistence(timeout: 5))
        XCTAssertFalse(never.isSelected)
        tank.tap()
        XCTAssertTrue(never.waitForNonExistence(timeout: 5))
        XCTAssertFalse(tankless.isSelected)
        XCTAssertFalse(tank.isSelected)
    }

    func testFridgeCanChangeIntervalAndRemoveTheReminder() throws {
        let app = try launch("add-fridge-remind", phoneOnly: false)
        let repeatMenu = app.buttons["filter.interval"].firstMatch
        XCTAssertTrue(repeatMenu.waitForExistence(timeout: 10))
        revealAboveBottomBar(repeatMenu, in: app)
        repeatMenu.tap()
        let four = app.buttons["Every 4 months"].firstMatch
        XCTAssertTrue(four.waitForExistence(timeout: 4))
        // The interval row also exists behind the open menu.
        let other = app.buttons["Every 5 months"].firstMatch
        XCTAssertTrue(other.exists)
        four.tap()
        XCTAssertTrue(other.waitForNonExistence(timeout: 4))
        XCTAssertTrue(repeatMenu.waitForExistence(timeout: 4))
        let selected = NSPredicate(format: "label CONTAINS %@", "Every 4 months")
        let interval = XCTNSPredicateExpectation(predicate: selected, object: repeatMenu)
        XCTAssertEqual(XCTWaiter.wait(for: [interval], timeout: 4), .completed, "Four months was not selected")
        let toggle = app.switches["filter.remind"].firstMatch
        XCTAssertTrue(toggle.waitForExistence(timeout: 4))
        XCTAssertEqual(toggle.value as? String, "1")
        // SwiftUI exposes both the row and its control as switches. Wait for
        // the control to settle after the menu closes, then tap its on thumb.
        let control = toggle.descendants(matching: .switch).firstMatch
        control.waitForTapTarget(in: app)
        control.coordinate(withNormalizedOffset: CGVector(dx: 0.75, dy: 0.5)).tap()
        XCTAssertTrue(repeatMenu.waitForNonExistence(timeout: 4),
                      "Interval still visible. Switch on \(toggle.exists && toggle.value as? String == "1"), "
                          + "menu open \(other.exists), control hittable \(control.exists && control.isHittable)")
        XCTAssertEqual(toggle.value as? String, "0")
        XCTAssertTrue(app.textFields["Filter code (optional)"].firstMatch.exists)
        app.buttons["No"].firstMatch.tap()
        XCTAssertFalse(app.textFields["Filter code (optional)"].firstMatch.exists)
        app.buttons["Yes"].firstMatch.tap()
        XCTAssertTrue(toggle.waitForExistence(timeout: 4))
        XCTAssertEqual(toggle.value as? String, "0")
    }

    func testAnAirFilterNeedsAnExplicitUnitAndNoAutomaticRoutine() throws {
        let app = try launch("home-filter")
        let unit = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Add a furnace'")).firstMatch
        XCTAssertTrue(unit.waitForExistence(timeout: 12))
        unit.tap()
        let brand = app.buttons["Carrier"].firstMatch
        XCTAssertTrue(brand.waitForExistence(timeout: 6))
        brand.tap()
        app.buttons["Under 5 years"].firstMatch.tap()
        let size = app.buttons["16 × 25 × 1"].firstMatch
        XCTAssertTrue(size.waitForExistence(timeout: 5))
        size.tap()
        XCTAssertTrue(size.isSelected)
        XCTAssertEqual(app.switches.firstMatch.value as? String, "0")
    }

    func testChoosingASavedPracticeFromGeneralAddLinksNobodyByDefault() throws {
        let app = try launch("catalog-vet", phoneOnly: false)
        let clinic = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Paws & Claws'")).firstMatch
        XCTAssertTrue(clinic.waitForExistence(timeout: 10))
        clinic.waitForTapTarget(in: app)
        clinic.tap()
        let pet = app.buttons["Biscuit"].firstMatch
        XCTAssertTrue(pet.waitForExistence(timeout: 5))
        XCTAssertFalse(pet.isSelected)
        let link = app.buttons["Link provider"].firstMatch
        XCTAssertFalse(link.isEnabled)
        pet.tap()
        XCTAssertTrue(app.staticTexts["Vet for Biscuit"].firstMatch.waitForExistence(timeout: 4))
        XCTAssertTrue(link.isEnabled)
    }

    func testPetCareLinksOnlyTheSelectedPet() throws {
        let app = try openArea("pets")
        let vet = app.buttons["household.add.vet"].firstMatch
        XCTAssertTrue(vet.waitForExistence(timeout: 12))
        XCTAssertTrue(app.navigationBars["Pets"].firstMatch.waitForExistence(timeout: 6))
        vet.waitForTapTarget(in: app)
        vet.tap()
        // The practice name alone cannot tell us whether the sheet is ready.
        XCTAssertTrue(app.navigationBars["Vet"].firstMatch.waitForExistence(timeout: 6))
        let clinic = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Paws & Claws'")).firstMatch
        XCTAssertTrue(clinic.waitForExistence(timeout: 5))
        clinic.waitForTapTarget(in: app)
        clinic.tap()
        let pet = app.buttons["Biscuit"].firstMatch
        XCTAssertTrue(pet.waitForExistence(timeout: 5))
        XCTAssertTrue(pet.isSelected)
        let link = app.buttons["Link provider"].firstMatch
        XCTAssertTrue(app.staticTexts["Vet for Biscuit"].firstMatch.exists)
        XCTAssertTrue(link.isEnabled)
        pet.tap()
        XCTAssertFalse(link.isEnabled)
        pet.tap()
        link.tap()
        XCTAssertTrue(link.waitForNonExistence(timeout: 6))
        XCTAssertFalse(vet.exists)
        let saved = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Paws & Claws'")).firstMatch
        XCTAssertTrue(saved.waitForExistence(timeout: 5))
        saved.tap()
        let manage = app.buttons["Manage links with Biscuit"].firstMatch
        XCTAssertTrue(manage.waitForExistence(timeout: 5))
        // Linking and unlinking both offer Undo. Let the first offer finish
        // before opening the menu so we can only act on the removal.
        let undo = app.buttons["Undo"].firstMatch
        XCTAssertTrue(undo.waitForNonExistence(timeout: 10))
        manage.tap()
        let unlink = app.buttons["Remove vet link"].firstMatch
        XCTAssertTrue(unlink.wait(for: \.isHittable, toEqual: true, timeout: 5))
        unlink.tap()
        XCTAssertTrue(manage.waitForNonExistence(timeout: 5))
        XCTAssertTrue(undo.wait(for: \.isHittable, toEqual: true, timeout: 4))
        undo.tap()
        XCTAssertTrue(manage.waitForExistence(timeout: 5))
    }
}
