import SwiftUI
import UIKit
import XCTest
@testable import Homefellow

@MainActor
final class HouseholdFormMountedTests: XCTestCase {
    #if DEBUG
    func testSolarPowerChoiceUpdatesAndClearsTheDecimalField() async throws {
        try await checkChoice("8 kW", at: "add-solar-review", save: "Add the solar panels", decimal: "8")
    }

    func testInverterChoiceCanBeCleared() async throws {
        try await checkChoice("Microinverter", at: "add-inverter-review", save: "Add the inverter")
    }

    private func checkChoice(_ label: String, at place: String, save: String, decimal: String? = nil) async throws {
        let previous = AddDebug.setup
        defer { AddDebug.setup = previous }
        // Use the same preview as the installed journey. The whole sheet owns
        // the task that verifies each edited draft before enabling its Add button.
        let width: CGFloat = UIDevice.current.userInterfaceIdiom == .pad ? 540 : 390
        try await MountedScreen.withContent(width: width, height: 1400, compact: true, prepare: { _, router in
            AddPlaces.open(place, router: router)
        }, content: { AddSheet(start: .appliance) }) { screen in
            @MainActor func selected() -> Bool? {
                screen.button(label)?.accessibilityTraits.contains(.selected)
            }
            @MainActor func power() -> String? {
                return screen.control(UITextField.self) { $0.keyboardType == .decimalPad }?.text
            }
            try await screen.wait(for: "Missing initial choice at \(place)") {
                selected() == false && (decimal == nil || power() == "7.25")
            }
            for pick in [true, false] {
                let button = try XCTUnwrap(screen.button(label))
                XCTAssertTrue(button.accessibilityActivate(), label)
                try await screen.wait(for: "\(label) failed to update its selection or field") {
                    guard selected() == pick else { return false }
                    guard let decimal else { return true }
                    return power() == (pick ? decimal : "")
                }
            }
            try await screen.wait(for: "\(save) unavailable after clearing \(label)") {
                screen.button(save)?.accessibilityTraits.contains(.notEnabled) == false
            }
        }
    }

    func testAirFilterAsksForTheUnitBeforeShowingBrands() async throws {
        let opened = PageWarming.personOpened
        defer { PageWarming.personOpened = opened }
        try await MountedScreen.withTabs(width: 390, compact: true, prepare: { _, router in
            router.go(to: "home-filter")
        }) { screen in
            // Carrier makes both furnaces and air conditioners. Confirm the
            // actual navigation title of the replacement sheet as well.
            @MainActor func showing(_ expected: String) -> Bool {
                guard let sheet = screen.window.rootViewController?.presentedViewController,
                      sheet.transitionCoordinator == nil else { return false }
                return screen.control(UINavigationBar.self) { $0.topItem?.title == expected } != nil
            }

            try await screen.wait(for: "Missing unit picker") {
                showing("Air filter") && screen.button(prefix: "Add a furnace") != nil
            }
            XCTAssertNil(screen.button("Carrier"), "Brands appeared before a unit was chosen")
            let furnace = try XCTUnwrap(screen.button(prefix: "Add a furnace"))
            XCTAssertTrue(furnace.accessibilityActivate())
            try await screen.wait(for: "Furnace brands did not replace the unit picker") {
                showing("Furnace") && screen.button("Carrier") != nil
            }
            XCTAssertEqual(screen.router.sheet, .catalog(.appliance(kind: "furnace", brand: nil), subject: nil))
        }
    }
    #endif

    func testFilterSwitchOptsInOnlyForTheDisplayedAppliance() async throws {
        let model = AddModel(start: .search)
        model.draft = AddDraft(root: .applianceRemind)
        model.draft.appliance.kind = "furnace"
        try await MountedScreen.withContent(width: 390, height: 1100, compact: true, content: {
            ApplianceRemindPage().environment(model)
        }) { screen in
            // Each of these pages offers a single filter switch. Send the same
            // control event a tap would send, including after the form changes kind.
            for kind in ["furnace", "air_conditioner", "fridge"] {
                let water = kind == "fridge"
                let location = "Shelf by the \(kind)"
                var appliance = ApplianceDraft(kind: kind)
                if water {
                    appliance.waterFilter = true
                    appliance.waterFilterModel = "001A"
                } else {
                    appliance.filterSize = ""
                }
                appliance.filterLocation = location
                model.draft.appliance = appliance
                try await screen.wait(for: "Missing location or reminder for \(kind)") {
                    screen.editor(text: location) != nil && screen.control(UISwitch.self) != nil &&
                        (!water || screen.editor(text: "001A") != nil)
                }
                let toggle = try XCTUnwrap(screen.control(UISwitch.self))
                XCTAssertFalse(toggle.isOn, kind)
                toggle.setOn(true, animated: false)
                toggle.sendActions(for: .valueChanged)
                try await screen.wait(for: "Reminder did not reach the \(kind) draft") {
                    model.draft.appliance.filterChange == .dontKnow
                }
                XCTAssertNil(water ? model.draft.appliance.filterLast : model.draft.appliance.waterFilterLast)
                model.draft.appliance.filterChange = .threeToSix
                toggle.setOn(false, animated: false)
                toggle.sendActions(for: .valueChanged)
                try await screen.wait(for: "Disabling the reminder changed other \(kind) details") {
                    model.draft.appliance == appliance
                }
            }
            model.draft.appliance.waterFilter = false
            try await screen.wait(for: "Filter controls remained after choosing No") {
                screen.control(UISwitch.self) == nil && screen.editor(text: "001A") == nil
            }
            model.draft.appliance.waterFilter = true
            try await screen.wait(for: "Restored filter unexpectedly opted into reminders") {
                screen.control(UISwitch.self)?.isOn == false
            }
            XCTAssertNil(screen.editor(text: "001A"))
        }
    }

    func testPanelCountEditsDoNotOverwriteFractionalPowerOrTheMonitoringApp() async throws {
        let model = AddModel(start: .search)
        model.draft.start(.appliance(kind: "solar_panels", brand: ""), direct: true)
        model.draft.appliance.energy[.panels] = "18"
        model.draft.appliance.energy[.power] = "6,25"
        model.draft.appliance.energy[.app] = "Roof watch"
        try await MountedScreen.withContent(width: 390, height: 1400, compact: true, content: {
            ApplianceReviewPage().environment(model)
        }) { screen in
            try await screen.wait(for: "Missing solar panel review fields") {
                ["18", "6,25", "Roof watch"].allSatisfy { screen.editor(text: $0) != nil }
            }
            XCTAssertEqual((screen.editor(text: "6,25") as? UITextField)?.keyboardType, .decimalPad)
            XCTAssertEqual((screen.editor(text: "18") as? UITextField)?.keyboardType, .numberPad)
            var previous = "18"
            for (text, valid) in [("0", false), ("2.5", false), ("24", true), ("", true)] {
                let count = try XCTUnwrap(screen.editor(text: previous) as? UITextField)
                count.text = text
                count.sendActions(for: .editingChanged)
                try await screen.wait(for: "Panel count edit did not reach the draft") {
                    model.draft.appliance.energy[.panels] == text
                }
                XCTAssertEqual(model.draft.canSave, valid, text)
                XCTAssertEqual(model.draft.appliance.energy[.power], "6,25")
                XCTAssertEqual(model.draft.appliance.energy[.app], "Roof watch")
                previous = text
            }
        }
    }

    func testCoverageChangeClearsThePolicyAndKeepsContactsAcrossLargeTextReflow() async throws {
        let model = AddModel(start: .search)
        model.draft.start(.profile(job: "insurer", focus: "health_insurance", company: "Rivera Mutual"))
        model.draft.push(.helperReview)
        model.draft.helper.phone = "555-0100"
        model.draft.helper.email = "claims@example.org"
        model.draft.helper.account = "RIV-0017"
        // Use a tall host so the list keeps the lower fields mounted at both sizes.
        try await MountedScreen.withContent(width: 375, height: 1800, compact: true, content: {
            HelperReviewPage().environment(model)
        }) { screen in
            @MainActor func contactWidth(at size: UIContentSizeCategory, account: String) async throws -> CGFloat {
                screen.window.traitOverrides.preferredContentSizeCategory = size
                try await screen.wait(for: "Contact fields missing at \(size.rawValue)") {
                    ["555-0100", "claims@example.org", account].allSatisfy {
                        screen.editor(text: $0)?.traitCollection.preferredContentSizeCategory == size
                    }
                }
                screen.view.layoutIfNeeded()
                return try XCTUnwrap(screen.editor(text: "claims@example.org")).bounds.width
            }
            let normal = try await contactWidth(at: .large, account: "RIV-0017")
            let large = try await contactWidth(at: .accessibilityExtraLarge, account: "RIV-0017")
            XCTAssertGreaterThan(large, normal, "Stack the label above the contact field at accessibility sizes")
            model.draft.helper.setFocus("dental_insurance")
            XCTAssertTrue(model.draft.helper.account.isEmpty)
            try await screen.wait(for: "The prior policy number is still displayed") {
                screen.editor(text: "RIV-0017") == nil
            }
            model.draft.helper.account = "DNT-0088"
            _ = try await contactWidth(at: .large, account: "DNT-0088")
            XCTAssertNil(screen.editor(text: "RIV-0017"))
        }
    }
}
