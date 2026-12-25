import SwiftUI

// The family screen's Month grid and wall event editor: a full 7-column wall calendar respecting the household's
// week start, with colour-coded person event pills, prev/next month controls, and large touch-friendly sheets for
// adding or changing Homefellow-owned events directly from the kitchen display.

struct ScreenMonthView: View {
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        let s = model.snapshot
        let ym = model.monthYear
        let headers = ScreenMonthGrid.headers(weekStartsMonday: s.weekStartsMonday)
        let gridDays = model.monthDays.isEmpty
            ? ScreenMonthGrid.days(year: ym.year, month: ym.month, weekStartsMonday: s.weekStartsMonday).map { ($0, [ScreenEvent]()) }
            : model.monthDays
        let weeks = stride(from: 0, to: gridDays.count, by: 7).map { Array(gridDays[$0..<min($0 + 7, gridDays.count)]) }
        let heading = ScreenMonthGrid.title(year: ym.year, month: ym.month, todayYear: model.today.year)

        ScreenFrame(title: heading) {
            VStack(spacing: m.p(14)) {
                // Month navigation bar + Add event button
                HStack(spacing: m.p(14)) {
                    Button { model.shiftMonth(by: -1) } label: {
                        Image(systemName: "chevron.left")
                            .font(.system(size: m.f(24), weight: .semibold))
                    }
                    .buttonStyle(.screenRound)
                    .accessibilityLabel("Previous month")

                    Button("Today") { model.goTodayMonth() }
                        .buttonStyle(.screen)

                    Button { model.shiftMonth(by: 1) } label: {
                        Image(systemName: "chevron.right")
                            .font(.system(size: m.f(24), weight: .semibold))
                    }
                    .buttonStyle(.screenRound)
                    .accessibilityLabel("Next month")

                    Spacer(minLength: m.p(12))

                    // Compact face filter pills so the month can be filtered to one family member.
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: m.p(10)) {
                            ForEach(s.people.filter { $0.kind != .animal }) { p in
                                let dim = model.filter != nil && model.filter != p.id
                                Button { model.tapFace(p.id) } label: {
                                    ScreenFace(person: p, side: m.p(50), ringed: true)
                                        .opacity(dim ? 0.35 : 1)
                                        .scaleEffect(dim ? 0.9 : 1)
                                }
                                .buttonStyle(.plain)
                                .accessibilityLabel(p.name)
                            }
                        }
                    }
                    .frame(maxWidth: m.p(380))

                    if model.canAddEvents {
                        Button {
                            model.touched()
                            let defaultDay = (ym.year == model.today.year && ym.month == model.today.month)
                                ? model.today
                                : (Day(year: ym.year, month: ym.month, day: 1) ?? model.today)
                            model.sheet = .addEvent(defaultDay)
                        } label: {
                            Label("Add event", systemImage: "plus")
                        }
                        .buttonStyle(.screenMain)
                    }
                }

                // Weekday headers
                HStack(spacing: 0) {
                    ForEach(headers, id: \.self) { label in
                        Text(label)
                            .font(.screen(20, .semibold, m))
                            .foregroundStyle(Palette.ink2)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, m.p(10))
                    }
                }

                Rectangle().fill(Palette.hairline).frame(height: 1.5)

                // Month grid rows
                VStack(spacing: 0) {
                    ForEach(Array(weeks.enumerated()), id: \.offset) { wi, week in
                        if wi > 0 { Rectangle().fill(Palette.hairline).frame(height: 1) }
                        HStack(spacing: 0) {
                            ForEach(Array(week.enumerated()), id: \.element.day) { di, entry in
                                if di > 0 { Rectangle().fill(Palette.hairline).frame(width: 1) }
                                MonthCell(
                                    day: entry.day,
                                    inMonth: entry.day.month == ym.month && entry.day.year == ym.year,
                                    isToday: entry.day == model.today,
                                    events: entry.events.filter { e in model.filter.map { e.involves($0) } ?? true },
                                    snapshot: s,
                                    maxPills: weeks.count >= 6 ? 2 : 3
                                )
                            }
                        }
                        .frame(maxHeight: .infinity)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
    }
}

private struct MonthCell: View {
    let day: Day
    let inMonth: Bool
    let isToday: Bool
    let events: [ScreenEvent]
    let snapshot: ScreenSnapshot
    let maxPills: Int
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    private func pills(_ count: Int, lines: Int) -> some View {
        VStack(alignment: .leading, spacing: m.p(4)) {
            ForEach(events.prefix(count)) { e in
                MonthEventPill(event: e, snapshot: snapshot, lines: lines)
            }
            if events.count > count {
                Text(count == 0 ? "\(events.count) \(events.count == 1 ? "event" : "events")" : "+\(events.count - count) more")
                    .font(.screen(15, .semibold, m)).foregroundStyle(Palette.ink2)
                    .padding(.leading, m.p(4)).lineLimit(1)
            }
        }.fixedSize(horizontal: false, vertical: true)
    }

    var body: some View {
        Button {
            model.touched()
            model.sheet = .day(day)
        } label: {
            VStack(alignment: .leading, spacing: m.p(5)) {
                Text("\(day.day)")
                    .font(.screen(22, isToday ? .bold : .semibold, m))
                    .foregroundStyle(isToday ? Palette.sheet : (inMonth ? Palette.ink : Palette.ink3))
                    .frame(minWidth: m.p(38), minHeight: m.p(38))
                    .background { if isToday { Circle().fill(Palette.ink) } }

                if !events.isEmpty {
                    // Use a second line only if the same events and overflow count fit at full size.
                    ViewThatFits(in: .vertical) {
                        pills(maxPills, lines: 2)
                        pills(maxPills, lines: 1)
                        if maxPills > 2 { pills(2, lines: 1) }
                        pills(1, lines: 1)
                        pills(0, lines: 1)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(m.p(8))
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .opacity(inMonth ? 1 : 0.45)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(Wording.longDay(day)), \(events.count) events")
    }
}

private struct MonthEventPill: View {
    let event: ScreenEvent
    let snapshot: ScreenSnapshot
    let lines: Int
    @Environment(\.screenMetrics) private var m

    var body: some View {
        let c = colour
        HStack(spacing: m.p(5)) {
            Text(label)
                .font(.screen(16, event.busy == nil ? .semibold : .medium, m))
                .foregroundStyle(event.busy == nil ? Palette.ink : Palette.ink2)
                .lineLimit(lines)
        }
        .padding(.leading, m.p(9))
        .padding(.trailing, m.p(4))
        .padding(.vertical, m.p(3))
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 6).fill(c.opacity(event.busy == nil ? 0.16 : 0.1)))
        .overlay(alignment: .leading) { Capsule().fill(c).frame(width: m.p(4)) }
    }

    private var label: String {
        let name = event.busy.map { ScreenWords.busy($0, in: snapshot) } ?? event.title ?? "Event"
        if let s = event.start {
            return "\(ScreenWords.time(s, half: false)) \(name)"
        }
        return name
    }

    private var colour: Color {
        if let b = event.busy { return snapshot.person(b)?.colour.colour ?? Palette.ink3 }
        if let first = event.whom.first, let p = snapshot.person(first) { return p.colour.colour }
        return event.isHomefellows ? Palette.gold : Palette.ink2
    }
}

// MARK: Adding or changing an event on the Family Screen

/// A read lives only as long as the tapped tile's sheet. A reload may update the grid,
/// but never replaces a draft or the version waiting for a code.
struct ScreenEventOpening: View {
    let event: ScreenEvent
    @State private var review: ScreenEventReview?
    private var model: ScreenModel { .shared }

    var body: some View {
        if let review {
            ScreenEventEditorSheet(initialDay: review.original.day, editing: review)
        } else {
            ProgressView("Opening event")
                .task {
                    guard let source = model.source else { return }
                    do {
                        let result = try await source.reviewEvent(event.eventId)
                        guard !Task.isCancelled, model.source === source, model.sheet == .editEvent(event) else { return }
                        guard model.canAddEvents else { model.sheet = nil; return }
                        review = result
                    } catch {
                        guard !Task.isCancelled, model.source === source, model.sheet == .editEvent(event) else { return }
                        model.sheet = nil
                        model.show(ScreenWords.refusal(error))
                    }
                }
        }
    }
}

struct ScreenEventEditorSheet: View {
    let editing: ScreenEventReview?
    @Environment(\.screenMetrics) private var m
    @State private var title: String
    @State private var day: Day
    @State private var allDay: Bool
    @State private var start: DayMinute
    @State private var end: DayMinute
    @State private var place: String
    @State private var whom: Set<RowID>
    @FocusState private var titleFocused: Bool
    private var model: ScreenModel { .shared }

    init(initialDay: Day, editing: ScreenEventReview? = nil) {
        self.editing = editing
        let original = editing?.original
        _title = State(initialValue: original?.title ?? "")
        _day = State(initialValue: original?.day ?? initialDay)
        _allDay = State(initialValue: original?.allDay ?? false)
        _start = State(initialValue: original?.start ?? DayMinute(9))
        _end = State(initialValue: original?.end ?? DayMinute(10))
        _place = State(initialValue: original?.place ?? "")
        _whom = State(initialValue: Set(original?.whom ?? []))
    }

    private var draft: ScreenEventDraft {
        ScreenEventDraft(title: title, day: day, allDay: allDay, start: start, end: end, place: place, whom: whom.sorted())
    }

    var body: some View {
        let s = model.snapshot
        let canSave = model.canAddEvents && !title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        ScreenSheetFrame(title: editing == nil ? "New event" : "Change event", display: true, width: min(m.p(1000), m.size.width - m.p(60))) {
            ScrollView {
                VStack(alignment: .leading, spacing: m.p(22)) {
                    // Title field
                    TextField("What's on?", text: $title)
                        .font(.screen(32, .semibold, m))
                        .foregroundStyle(Palette.ink)
                        .padding(.horizontal, m.p(20))
                        .padding(.vertical, m.p(16))
                        .background(RoundedRectangle(cornerRadius: 16).fill(Palette.row))
                        .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(Palette.hairline, lineWidth: 1.5))
                        .focused($titleFocused)
                        .submitLabel(.done)

                    // Day + All-day toggle
                    HStack(spacing: m.p(16)) {
                        Button { day = day.adding(days: -1) } label: {
                            Image(systemName: "chevron.left").font(.system(size: m.f(22), weight: .semibold))
                        }
                        .buttonStyle(.screenRound)
                        .accessibilityLabel("Previous day")

                        Text(Wording.longDay(day))
                            .font(.screen(26, .semibold, m))
                            .foregroundStyle(Palette.ink)
                            .frame(maxWidth: .infinity)

                        Button { day = day.adding(days: 1) } label: {
                            Image(systemName: "chevron.right").font(.system(size: m.f(22), weight: .semibold))
                        }
                        .buttonStyle(.screenRound)
                        .accessibilityLabel("Next day")

                        Button { allDay.toggle() } label: {
                            Text(allDay ? "All day" : "Timed")
                                .font(.screen(22, .semibold, m))
                                .foregroundStyle(allDay ? Palette.sheet : Palette.ink)
                                .padding(.horizontal, m.p(22))
                                .frame(minHeight: m.p(64))
                                .background(Capsule().fill(allDay ? Palette.ink : Palette.row))
                                .overlay(Capsule().strokeBorder(Palette.hairline, lineWidth: 1.5))
                        }
                        .buttonStyle(.plain)
                    }

                    // Start and end time steppers (15-minute increments)
                    if !allDay {
                        HStack(spacing: m.p(20)) {
                            timeStepper("Starts", value: start) { delta in
                                let next = max(0, min(1439, start.minutes + delta))
                                end = DayMinute(0, end.minutes + next - start.minutes)
                                start = DayMinute(0, next)
                            }
                            timeStepper("Ends", value: end) { delta in
                                end = DayMinute(0, end.minutes + delta)
                            }
                        }
                    }
                    if let last = draft.lastDay(keeping: editing), last > day {
                        Text("Ends \(TodayWords.shortDay(last)).").font(.screen(20, .regular, m)).foregroundStyle(Palette.ink2)
                    }
                    if editing?.view.item.repeats == true {
                        Text("Changes apply to the whole series.").font(.screen(20, .regular, m)).foregroundStyle(Palette.ink2)
                    }

                    // Place field
                    TextField("Where? (optional)", text: $place)
                        .font(.screen(24, .regular, m))
                        .foregroundStyle(Palette.ink)
                        .padding(.horizontal, m.p(20))
                        .padding(.vertical, m.p(14))
                        .background(RoundedRectangle(cornerRadius: 16).fill(Palette.row))
                        .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(Palette.hairline, lineWidth: 1.5))

                    // Who's it for?
                    VStack(alignment: .leading, spacing: m.p(12)) {
                        Text("Who's it for?")
                            .font(.screen(22, .semibold, m))
                            .foregroundStyle(Palette.ink2)
                        ScreenFlow(spacing: m.p(16)) {
                            ForEach(s.people) { p in
                                let picked = whom.contains(p.id)
                                Button {
                                    if picked { whom.remove(p.id) } else { whom.insert(p.id) }
                                } label: {
                                    HStack(spacing: m.p(10)) {
                                        ScreenFace(person: p, side: m.p(44), ringed: true)
                                        Text(p.name).font(.screen(22, .semibold, m))
                                            .foregroundStyle(picked ? Palette.sheet : Palette.ink)
                                    }
                                    .padding(.leading, m.p(8))
                                    .padding(.trailing, m.p(18))
                                    .padding(.vertical, m.p(8))
                                    .background(Capsule().fill(picked ? Palette.ink : Palette.row))
                                    .overlay(Capsule().strokeBorder(picked ? Palette.ink : Palette.hairline, lineWidth: 1.5))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }

                    // Actions
                    HStack(spacing: m.p(16)) {
                        if let editing {
                            Button {
                                model.requestRemoveEvent(editing)
                            } label: {
                                Text("Remove event")
                                    .font(.screen(22, .semibold, m))
                                    .foregroundStyle(Palette.error)
                                    .padding(.horizontal, m.p(22))
                                    .frame(minHeight: m.p(64))
                                    .background(Capsule().strokeBorder(Palette.error.opacity(0.45), lineWidth: 2))
                            }
                            .buttonStyle(.plain)
                        }
                        Spacer()
                        Button("Cancel") { model.sheet = nil }.buttonStyle(.screen)
                        Button(editing == nil ? "Add event" : "Save") {
                            if let editing {
                                model.saveEditedEvent(editing, draft)
                            } else {
                                model.saveNewEvent(draft)
                            }
                        }
                        .buttonStyle(.screenMain)
                        .disabled(!canSave)
                        .opacity(canSave ? 1 : 0.45)
                    }
                    .padding(.top, m.p(6))
                }
            }
            .scrollIndicators(.hidden)
        }
        .onAppear {
            if editing == nil { titleFocused = true }
        }
    }

    private func timeStepper(_ label: String, value: DayMinute, step: @escaping (Int) -> Void) -> some View {
        HStack(spacing: m.p(12)) {
            Text(label).font(.screen(20, .semibold, m)).foregroundStyle(Palette.ink2)
            Spacer(minLength: 4)
            Button { step(-15) } label: {
                Image(systemName: "minus").font(.system(size: m.f(20), weight: .semibold))
            }
            .buttonStyle(.screenRound)
            .accessibilityLabel("Earlier \(label.lowercased())")

            Text(ScreenWords.time(value))
                .font(.screen(24, .semibold, m))
                .foregroundStyle(Palette.ink)
                .monospacedDigit()
                .frame(minWidth: m.p(110))

            Button { step(15) } label: {
                Image(systemName: "plus").font(.system(size: m.f(20), weight: .semibold))
            }
            .buttonStyle(.screenRound)
            .accessibilityLabel("Later \(label.lowercased())")
        }
        .padding(.horizontal, m.p(16))
        .padding(.vertical, m.p(10))
        .frame(maxWidth: .infinity)
        .background(RoundedRectangle(cornerRadius: 16).fill(Palette.row))
    }
}
