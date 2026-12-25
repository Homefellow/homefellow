import SwiftUI
import UIKit

// The iPhone's own compact time picker, in five-minute steps (SwiftUI's DatePicker can't set a minute interval).
// A time that isn't on a step stays as it is until the person changes it (TimeSteps.keep).

/// A compact time picker in five-minute steps, read and written on a fixed day in UTC so no change of clocks
/// touches it.
struct StepTimePicker: UIViewRepresentable {
    let label: String
    @Binding var date: Date

    func makeUIView(context: Context) -> UIDatePicker {
        let picker = UIDatePicker()
        picker.datePickerMode = .time
        picker.preferredDatePickerStyle = .compact
        picker.minuteInterval = TimeSteps.minutes
        picker.timeZone = .gmt
        picker.tintColor = UIColor(Palette.ink)
        picker.accessibilityLabel = label
        picker.setContentHuggingPriority(.required, for: .horizontal)
        picker.addTarget(context.coordinator, action: #selector(Coordinator.changed(_:)), for: .valueChanged)
        picker.date = date
        return picker
    }

    func updateUIView(_ picker: UIDatePicker, context: Context) {
        context.coordinator.date = $date
        if abs(picker.date.timeIntervalSince(date)) >= 60 { picker.date = date }
    }

    /// The compact picker's own size, so it's never squeezed (its time drawn tiny) or stretched.
    func sizeThatFits(_ proposal: ProposedViewSize, uiView: UIDatePicker, context: Context) -> CGSize? {
        // A compact picker has no intrinsic size until laid out: ask Auto Layout what it needs.
        uiView.systemLayoutSizeFitting(UIView.layoutFittingCompressedSize)
    }

    func makeCoordinator() -> Coordinator { Coordinator(date: $date) }

    final class Coordinator: NSObject {
        var date: Binding<Date>
        init(date: Binding<Date>) { self.date = date }
        @objc func changed(_ picker: UIDatePicker) { date.wrappedValue = picker.date }
    }
}
