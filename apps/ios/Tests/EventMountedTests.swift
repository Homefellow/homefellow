import UIKit
import XCTest
@testable import Homefellow

@MainActor
final class EventMountedTests: XCTestCase {
    /// Editing the end sets the duration to preserve across changes to the start.
    /// Exercise both picker bindings, including replacement of the controls by All day.
    func testMovingAnOvernightEventKeepsTheEditedDurationAfterAllDayIsTurnedOff() async throws {
        try await MountedScreen.withContent(width: 375, height: 1100, compact: true, content: {
            NewEventSheet(day: nil)
        }) { screen in
            @MainActor func picker(_ label: String) -> UIDatePicker? {
                screen.control(UIDatePicker.self) { $0.accessibilityLabel == label }
            }
            @MainActor func choose(_ label: String, hour: Int, minute: Int) throws {
                let field = try XCTUnwrap(picker(label))
                XCTAssertEqual(field.minuteInterval, 5)
                XCTAssertEqual(field.timeZone, .gmt)
                // The app represents clock readings on a fixed UTC day.
                field.date = Date(timeIntervalSinceReferenceDate: TimeInterval((hour * 60 + minute) * 60))
                field.sendActions(for: .valueChanged)
            }
            @MainActor func shows(_ label: String, _ hour: Int, _ minute: Int) -> Bool {
                guard let field = picker(label) else { return false }
                let time = WallTime(field.date, in: .gmt)
                return time.hour == hour && time.minute == minute
            }

            try await screen.wait(for: "Missing event times") {
                picker("Starts") != nil && picker("Ends") != nil && screen.control(UISwitch.self) != nil
            }
            try choose("Starts", hour: 23, minute: 35)
            try await screen.wait(for: "The initial hour did not wrap through midnight") {
                shows("Ends", 0, 35)
            }
            try choose("Ends", hour: 0, minute: 20)
            let allDay = try XCTUnwrap(screen.control(UISwitch.self))
            allDay.setOn(true, animated: false)
            allDay.sendActions(for: .valueChanged)
            try await screen.wait(for: "All-day events still show time pickers") {
                picker("Starts") == nil && picker("Ends") == nil
            }
            screen.resize(width: 760, height: 1100, compact: false)
            try await screen.wait(for: "Resizing reset All day") { screen.control(UISwitch.self)?.isOn == true }
            let restored = try XCTUnwrap(screen.control(UISwitch.self))
            restored.setOn(false, animated: false)
            restored.sendActions(for: .valueChanged)
            try await screen.wait(for: "Recreated pickers lost the overnight times") {
                shows("Starts", 23, 35) && shows("Ends", 0, 20)
            }
            try choose("Starts", hour: 8, minute: 30)
            try await screen.wait(for: "Moving the event discarded its edited 45-minute duration") {
                shows("Ends", 9, 15)
            }
        }
    }
}
