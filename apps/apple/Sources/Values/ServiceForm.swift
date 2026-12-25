import Foundation

struct ServiceEdit: Identifiable {
    var record: ServiceRecord?
    var repeatWork: String?
    var id: String { record?.id ?? "new-service" }

    var form: ServiceForm {
        if let record { return ServiceForm(record: record) }
        var form = ServiceForm()
        if let repeatWork { form.work.insert(repeatWork) }
        return form
    }
}

struct ServiceForm {
    var work: Set<String> = [] {
        didSet { if work.isEmpty { selected.removeAll() } }
    }
    var date = DateDraft() {
        didSet { if date != oldValue { selected.removeAll() } }
    }
    var selected = Set<ServiceReminder>()

    func visitDay(today: Day) -> Day? {
        guard let on = date.date(.partial), let day = Day(on.description), day <= today else { return nil }
        return day
    }

    func available(_ reminders: [ServiceReminder], today: Day) -> [ServiceReminder] {
        guard let day = visitDay(today: today) else { return [] }
        return reminders.filter { ($0.earliest ?? day) <= day }
    }

    func showsReminders(_ reminders: [ServiceReminder], today: Day) -> Bool {
        guard !work.isEmpty, !reminders.isEmpty else { return false }
        if visitDay(today: today) != nil { return !available(reminders, today: today).isEmpty }
        return date.year != nil && date.day == nil && reminders.contains { ($0.earliest ?? today) <= today }
    }

    func savedMessage(removing: Bool, pet: Bool) -> String {
        if removing { return "Record removed" }
        if selected.isEmpty { return pet ? "Care saved" : "Maintenance saved" }
        return selected.count == 1 ? "Visit saved and to-do completed" : "Visit saved and to-dos completed"
    }

    static let reminderFailure = "Check the date and to-dos. Nothing was saved. Save again for history only or reopen to refresh the to-dos."

    var reading = ""
    var unit = Locale.current.measurementSystem == .us ? "mi" : "km"
    var note = ""

    init(record: ServiceRecord? = nil) {
        guard let record else { return }
        work = [record.work]
        date = DateDraft(record.on)
        reading = record.odometer.map(String.init) ?? ""
        unit = record.unit ?? unit
        note = record.note ?? ""
    }

    init(reviewing draft: ServiceDraft) {
        work = Set(draft.work)
        date = DateDraft(draft.on)
        reading = draft.odometer.map(String.init) ?? ""
        unit = draft.unit ?? unit
        note = draft.note ?? ""
        // A refused choice needs a fresh review against the current page.
        selected = []
    }

    static func previousMonth(_ today: Day) -> DateDraft {
        DateDraft(month: today.month == 1 ? 12 : today.month - 1, year: today.month == 1 ? today.year - 1 : today.year)
    }

    var trimmed: String { note.trimmingCharacters(in: .whitespacesAndNewlines) }

    func issue(today: Day) -> String? {
        if let on = date.date(.partial), on.description > today.description { return "Choose a date that has already passed." }
        if !reading.isEmpty && (!reading.allSatisfy(\.isNumber) || !(0...9_999_999).contains(Int(reading) ?? -1)) {
            return "Use a whole odometer reading up to 9,999,999."
        }
        if work.contains("other") && trimmed.isEmpty { return "Add a note about what happened." }
        if trimmed.utf8.count > 8192 { return "Shorten the note to save it." }
        return nil
    }

    func draft(correcting: Bool, today: Day) -> ServiceDraft? {
        let on = date.date(.partial)
        guard !work.isEmpty, issue(today: today) == nil,
              on != nil || !trimmed.isEmpty || !reading.isEmpty else { return nil }
        let complete = !correcting ? available(Array(selected), today: today).sorted { $0.id < $1.id } : []
        return ServiceDraft(work: work.sorted(), on: on, odometer: Int(reading),
                            unit: reading.isEmpty ? nil : unit, note: trimmed.isEmpty ? nil : trimmed,
                            complete: complete.isEmpty ? nil : complete)
    }
}
