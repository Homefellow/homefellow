import SwiftUI

// History is attached to the item or pet. Dates refer to work already done and never imply a cadence.
extension ServiceHistory {
    func label(_ key: String) -> String {
        if let known = options.first(where: { $0.id == key })?.label
            ?? records.first(where: { $0.work == key })?.workLabel { return known }
        if key == "air_filter" { return "Engine air filter" }
        return key.replacingOccurrences(of: "_", with: " ").capitalized
    }

    /// Omit retired work and jobs already offered by a supply's Log change button.
    func repeatable(excluding supplies: [HouseholdSupply] = []) -> [ServiceRecord] {
        var seen = Set(supplies.compactMap(\.work))
        return records.filter { record in
            options.contains(where: { $0.id == record.work }) && seen.insert(record.work).inserted
        }
    }

    /// The store orders dated visits first. Never borrow mileage or a date from another job.
    var vehicleHighlights: [ServiceRecord] {
        let recent = highlights
        guard let reading = records.first(where: { $0.hasReading }), !recent.contains(where: { $0.id == reading.id })
        else { return recent }
        // Keep up to two newer jobs and the reading, even when its job was done again without mileage.
        let keep = Set(recent.prefix(2).map(\.id) + [reading.id])
        return records.filter { keep.contains($0.id) }
    }

    /// One recent example of each task, so three oil changes never crowd out the brakes.
    var highlights: [ServiceRecord] {
        var seen = Set<String>()
        var recent: [ServiceRecord] = []
        for record in records where seen.insert(record.work).inserted {
            recent.append(record)
            if recent.count == 3 { break }
        }
        return recent
    }
}

extension ServiceRecord {
    var hasReading: Bool { odometer != nil && (unit == "mi" || unit == "km") }

    var distance: String? {
        guard hasReading, let odometer, let unit else { return nil }
        return "\(odometer.formatted()) \(unit)"
    }

    var summary: String {
        [on.map(HomeWords.partialDate) ?? "Date unknown", distance].compactMap { $0 }.joined(separator: " · ")
    }
}

/// Shared labels and explicit choices in the native iOS and Mac forms.
struct ServiceReminderChoices: View {
    let reminders: [ServiceReminder]
    let today: Day
    @Binding var form: ServiceForm

    var body: some View {
        if let day = form.visitDay(today: today) {
            ForEach(form.available(reminders, today: today)) { reminder in
                let chosen = form.selected.contains(reminder)
                Toggle(isOn: Binding(get: { form.selected.contains(reminder) }, set: { value in
                    if value { form.selected.insert(reminder) } else { form.selected.remove(reminder) }
                })) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(reminder.title).fixedSize(horizontal: false, vertical: true)
                        let target = chosen ? reminder.next(after: day) : reminder.due
                        let prefix = chosen ? "Next target " : "Due "
                        Text(HomeWords.length(reminder.every) + (target.map { " · " + prefix + HomeWords.fullDay($0) } ?? ""))
                            .font(.subheadline).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    }
                }
                .accessibilityIdentifier("service.reminder." + reminder.id)
            }
        } else {
            Text("Choose an exact date to also mark a repeating to-do done.").foregroundStyle(.secondary)
        }
    }
}

/// Show the actual saved choices even when completing one has removed
/// it from the current reminder picker.
struct VisitSummary: View {
    let pending: PendingVisit
    let choices: [Choice]

    var body: some View {
        let visit = pending.service
        VStack(alignment: .leading, spacing: 8) {
            switch pending.outcome {
            case .committed: Text("This visit was saved.").bold()
            case .refused: Text("This visit wasn’t saved. Check the date and to-dos before saving again.").bold()
            case .uncertain: Text("The last save was interrupted. Retry the same visit to check it.").bold()
            }
            Text(visit.work.map { job in choices.first { $0.id == job }?.label ?? job }.joined(separator: ", "))
            if let day = visit.on { Text(HomeWords.partialDate(day)) }
            if let reading = visit.odometer, let unit = visit.unit { Text("\(reading.formatted()) \(unit)") }
            if let note = visit.note { Text(note) }
            ForEach(visit.complete ?? []) { task in Text(task.title) }
        }
        .accessibilityElement(children: .combine)
    }
}
