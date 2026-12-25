import SwiftUI

/// Browsing moves the picker only. Keep the draft's reviewed round for both actions.
struct BookingWeek<Row: View>: View {
    let draft: AppointmentDraft
    let store: HomeStore
    @ViewBuilder let row: (AgendaItem) -> Row
    @State private var selected: Day?

    var body: some View {
        let today = store.today
        let weekStarts = TodayModel.shared.weekStarts
        let start = Booking.week(draft.due, today: today, weekStarts: weekStarts, selected: selected)
        HStack {
            arrow("Previous week", "chevron.left") { selected = start.adding(days: -7) }
                .disabled(start <= today)
            Spacer()
            Text("Week of \(TodayWords.monthDay(start)), \(String(start.year))")
                .font(.subheadline.weight(.medium)).multilineTextAlignment(.center)
                .accessibilityAddTraits(.isHeader)
            Spacer()
            arrow("Next week", "chevron.right") { selected = start.adding(days: 7) }
                .disabled(start.adding(days: 13).year > 9999)
        }
        .labelStyle(.iconOnly)
        .buttonStyle(.borderless)
        BookingChoices(store: store, start: start, today: today, row: row)
            .id("\(start)|\(today)|\(store.accessGeneration)|\(store.revision)")
    }

    private func arrow(_ words: String, _ symbol: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Label(words, systemImage: symbol)
                #if os(iOS)
                .frame(minWidth: Space.tapTarget, minHeight: Space.tapTarget)
                .contentShape(Rectangle())
                #endif
        }
    }
}

/// Read just this week, including weeks outside Today's window. A new week
/// or access revision removes the previous rows before the next read.
private struct BookingChoices<Row: View>: View {
    let store: HomeStore
    let start: Day
    let today: Day
    let row: (AgendaItem) -> Row
    @State private var agenda: Agenda?
    @State private var failed = false

    var body: some View {
        if let agenda {
            let events = Booking.events(agenda.items, week: start, today: today)
            ForEach(events, content: row)
            if agenda.cutShort || !agenda.notWorkedOut.isEmpty {
                Text("Some events may be missing. Check the calendar.").foregroundStyle(.secondary)
            } else if events.isEmpty {
                Text("No appointments to choose this week.").foregroundStyle(.secondary)
            }
        } else if failed {
            Text("Couldn’t read this week. Reopen the calendar and try again.").foregroundStyle(.secondary)
        } else {
            ProgressView().task {
                let from = Moment(max(start, today).start(in: store.zone))
                let to = Moment(start.adding(days: 7).start(in: store.zone))
                do {
                    let result = try await store.read { try await $0.agenda(from: from, to: to) }
                    if !Task.isCancelled { agenda = result }
                } catch {
                    if !Task.isCancelled { failed = true }
                }
            }
        }
    }
}

/// Bookings outside Today's cached range still have a reviewed event ID.
/// A first due day alone does not prove the event is still available.
struct BookingLabel: View {
    let sheet: TodoSheet
    let store: HomeStore
    @State private var outside: AgendaItem?

    var body: some View {
        if let id = sheet.appointment, sheet.due?.target == false {
            let item = TodayModel.shared.item(id, occurrence: nil) ?? outside
            if let words = Booking.summary(item, due: sheet.due?.due) {
                #if os(macOS)
                Text(words).macText(.item).foregroundStyle(MacPalette.ink).monospacedDigit()
                #else
                Text(words).hfText(.item).foregroundStyle(Palette.ink)
                #endif
            } else {
                secondary("Appointment unavailable").task {
                    guard item == nil else { return }
                    let read = try? await store.read { try await $0.event(id).item }
                    if !Task.isCancelled { outside = read }
                }
            }
        } else {
            secondary("Not booked yet")
        }
    }

    private func secondary(_ words: String) -> some View {
        #if os(macOS)
        Text(words).macText(.body).foregroundStyle(MacPalette.ink2)
        #else
        Text(words).hfText(.body).foregroundStyle(Palette.ink2)
        #endif
    }
}
