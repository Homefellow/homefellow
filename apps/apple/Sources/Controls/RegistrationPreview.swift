import SwiftUI

/// Keep the pickers mounted while an expiry changes. Only show a due date
/// from this exact request, and discard every choice on a day or owner change.
struct RegistrationPreview<Content: View>: View {
    let store: HomeStore
    let expires: PartialDate?
    @ViewBuilder let content: (RegistrationPlan, Day?) -> Content
    @State private var result: (Input, RegistrationPlan)?
    @State private var failed: Input?
    @State private var retry = 0

    private struct Input: Equatable, Sendable {
        let access: Int
        let today: Day
        let expires: PartialDate?
        let retry: Int
    }

    var body: some View {
        let input = Input(access: store.accessGeneration, today: store.today, expires: expires, retry: retry)
        VStack(alignment: .leading, spacing: 6) {
            if failed == input {
                Button("Try registration dates again") { retry += 1 }
            } else if let (previous, plan) = result, previous.access == input.access, previous.today == input.today {
                content(plan, previous == input ? plan.due : nil)
            } else {
                ProgressView("Checking registration dates")
            }
        }
        .task(id: input) {
            do {
                let plan = try await store.read { try await $0.planRegistration(today: input.today, expires: input.expires) }
                guard !Task.isCancelled, store.accessGeneration == input.access else { return }
                failed = nil
                result = (input, plan)
            } catch {
                if !Task.isCancelled, store.accessGeneration == input.access { failed = input }
            }
        }
    }
}

extension HomeDetailValue {
    /// Preserve the exact day on read. Only a deliberate picker change
    /// replaces it with a month.
    var registrationExpiry: PartialDate? {
        switch self {
        case .partial(let date): date
        case .day(let d): PartialDate(year: d.year, month: d.month, day: d.day)
        default: nil
        }
    }
}

/// Add and Edit take different actions. Picking the current month again
/// in Add clears it. Edit has an explicit Not said option.
struct RegistrationEditor: View {
    let label: String
    @Binding var value: HomeDetailValue
    let store: HomeStore

    var body: some View {
        let current = value.registrationExpiry
        let year = current?.year ?? store.today.year
        RegistrationPreview(store: store, expires: current) { plan, due in
            #if os(macOS)
            LabeledContent(label) {
                choices(plan, current: current, year: year).labelsHidden().fixedSize()
            }
            #else
            Text(label).font(.hf(.item)).foregroundStyle(Palette.ink)
            choices(plan, current: current, year: year).tint(Palette.ink)
            #endif
            if let due {
                Text("Renewal to-do on \(HomeWords.fullDay(due)).")
                    .font(.subheadline).foregroundStyle(.secondary)
            } else if current?.month == nil {
                Text("Choose a month to see the renewal to-do.")
                    .font(.subheadline).foregroundStyle(.secondary)
            }
        }
    }

    private func choices(_ plan: RegistrationPlan, current: PartialDate?, year: Int) -> some View {
        HStack {
            Picker("Month", selection: Binding<Int?>(get: { current?.month }, set: { month in
                value = plan.choice(month)?.selection(in: year).map(HomeDetailValue.partial) ?? .clear
            })) {
                Text("Not said").tag(Int?.none)
                ForEach(plan.months, id: \.month) { option in
                    Text(HomeWords.monthName(option.month)).tag(Int?.some(option.month))
                }
            }
            Picker("Year", selection: Binding<Int>(get: { year }, set: { next in
                if let date = plan.choice(current?.month)?.selection(in: next) { value = .partial(date) }
            })) {
                ForEach(plan.years, id: \.self) { y in Text(String(y)).tag(y) }
            }
            .disabled(current?.month == nil)
        }
    }
}
