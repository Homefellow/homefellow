import SwiftUI
import UIKit

// docs/app.md section 11, "Adding an event": a large sheet, Cancel and "New event"; the title field (Onest 22,
// "Dentist") with the keyboard up; Day as taps (Today, Tomorrow, the next two days, Another day with the iPhone's
// calendar picker in place); Starts and Ends (compact time pickers, the next hour, an hour long); All day; Repeats;
// Who's it for?; Place; one line saying where it goes; and Add to Thursday (sun) pinned above the keyboard. After
// adding: the sheet closes, Today scrolls to the day, the title flashes, and "Added to Thursday" with Undo.
// Swiping down with something typed asks "Discard this event?" first.
//
// The same form changes an event kept in Homefellow only (section 10's Edit), with Remove event in plain red.

struct NewEventSheet: View {
    let day: Day?
    let review: EventView?
    let appointment: AppointmentDraft?
    private var editing: AgendaItem? { review?.item }
    @State private var delivery = EventDelivery()

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var typeSize
    @FocusState private var titleFocused: Bool
    @State private var draft = EventDraft()
    @State private var original: EventDraft?
    @State private var anotherDay = false
    @State private var askDiscard = false
    @State private var askRemove = false
    @State private var failure: String?
    @State private var saving = false
    private var model: TodayModel { .shared }

    init(day: Day?, editing: EventView? = nil, appointment: AppointmentDraft? = nil) {
        self.day = day
        self.review = editing
        self.appointment = appointment
    }

    private var dirty: Bool { original != nil && original != draft }
    private var missing: String? { draft.missing(editing) }

    var body: some View {
        let today = store.today
        NavigationStack {
            Form {
                Section {
                    TextField("Dentist", text: $draft.title, prompt: FieldPrompt.of("Dentist"), axis: .vertical)
                        .lineLimit(1...4)
                        .font(.onest(21, .medium, follows: .title3))
                        .padding(.vertical, Space.xs)
                        .foregroundStyle(Palette.ink)
                        .focused($titleFocused)
                        .submitLabel(.done)
                        .accessibilityLabel("Title")
                        // A title keeps sentence capitals and what was typed (no autocorrect changing a name).
                        .autocorrectionDisabled()
                        .textInputAutocapitalization(.sentences)
                        .listRowBackground(Palette.row)
                } footer: { FormWaitingLine() }
                Section {
                    dayTaps(today)
                    if anotherDay {
                        DatePicker("Day", selection: dayBinding, displayedComponents: .date)
                            .datePickerStyle(.graphical)
                            .environment(\.timeZone, store.zone)
                            .tint(Palette.ink)
                    }
                } header: { FormHeading("Day") }
                .listRowBackground(Palette.row)
                Section {
                    if !draft.allDay {
                        LabeledContent("Starts") { StepTimePicker(label: "Starts", date: timeBinding(start: true)) }
                        LabeledContent("Ends") { StepTimePicker(label: "Ends", date: timeBinding(start: false)) }
                    }
                    Toggle("All day", isOn: $draft.allDay).tint(Palette.ink)
                    if appointment == nil {
                        Picker("Repeats", selection: $draft.repeats) {
                            if draft.repeats == nil { Text("Choose").tag(EventRepeat?.none) }
                            ForEach(EventRepeat.allCases) { Text($0.rawValue).tag(EventRepeat?.some($0)) }
                        }
                        .pickerStyle(.menu)
                        .tint(Palette.ink2)
                    }
                } footer: {
                    // An event of several days keeps its own end day, which this line doesn't say.
                    if !draft.allDay, draft.crossesMidnight, draft.extraDays == 0 { Text("Ends the next day.").hfText(.small).foregroundStyle(Palette.ink2) }
                }
                // The rows' labels (Starts, Ends, All day, Repeats) in Onest ink, as every other row's, never the
                // system's black SF.
                .font(.hf(.item))
                .foregroundStyle(Palette.ink)
                .listRowBackground(Palette.row)
                Section {
                    FaceToggles(selected: $draft.forWhom)
                } header: { FormHeading("Who's it for?") } footer: {
                    if let editing, editing.forWhomFromCalendar == true, draft.forWhom == Set(editing.forWhom.map(\.entity)) {
                        Text("From the calendar").hfText(.small).foregroundStyle(Palette.ink2)
                    }
                }
                .listRowBackground(Palette.row)
                Section {
                    TextField("Optional", text: $draft.place, prompt: FieldPrompt.of("Optional")).accessibilityLabel("Place")
                        .autocorrectionDisabled()
                        .textInputAutocapitalization(.words).listRowBackground(Palette.row)
                } header: {
                    FormHeading("Place")
                } footer: {
                    VStack(alignment: .leading, spacing: Space.xs) {
                        if let line = whereItGoes { Text(line).hfText(.small).foregroundStyle(Palette.ink2) }
                        if let failure { FailedLine(text: failure) }
                    }
                }
                if editing != nil {
                    Section {
                        Button("Remove event", role: .destructive) { askRemove = true }
                            .plainWords()
                            .frame(maxWidth: .infinity)
                            .listRowBackground(Color.clear)
                    }
                }
            }
            .personalForm()
            // Room under the last row, clear of the main button's fade.
            .contentMargins(.bottom, Space.l, for: .scrollContent)
            .navigationTitle(editing == nil ? "New event" : "Edit event")
            .navigationBarTitleDisplayMode(.large)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { if dirty { askDiscard = true } else { dismiss() } }.disabled(saving)
                }
            }
            .formMainAction(editing == nil ? "Add to \(TodayWords.dayName(draft.day, today: today))" : "Save",
                            waiting: missing, enabled: missing == nil && !saving) {
                Task { await save() }
            }
            .confirmationDialog("Discard this event?", isPresented: $askDiscard, titleVisibility: .visible) {
                Button("Discard", role: .destructive) { dismiss() }
                Button("Keep editing", role: .cancel) {}
            }
            .confirmationDialog(RemoveWords.event(draft.title), isPresented: $askRemove, titleVisibility: .visible) {
                Button("Remove event", role: .destructive) { Task { await remove() } }
                Button("Cancel", role: .cancel) {}
            }
        }
        .presentationDetents([.large])
        .interactiveDismissDisabled(dirty || saving)
        .background(AttemptedDismiss { if !saving { askDiscard = true } })
        .onAppear { if original == nil { fillIn(today) } }
    }

    // MARK: Day taps

    @ViewBuilder
    private func dayTaps(_ today: Day) -> some View {
        let taps = EventTimes.dayTaps(today: today)
        let words = { (d: Day) in d == today ? "Today" : d == today.adding(days: 1) ? "Tomorrow" : TodayWords.shortDay(d) }
        // Names the day only once it's one without its own tap, so no day ever shows twice.
        let another = anotherDay && !taps.contains(draft.day) ? TodayWords.shortDay(draft.day) : "Another day"
        if Idiom.pad && typeSize <= .xLarge {
            // An iPad's form: the days as one segmented control, Another day revealing the date below.
            Picker("Day", selection: Binding<Day?>(get: { anotherDay ? nil : draft.day }, set: { d in
                Haptics.selection()
                if let d { anotherDay = false; draft.day = d } else { anotherDay = true }
            })) {
                ForEach(taps, id: \.self) { d in Text(words(d)).tag(Day?.some(d)) }
                Text(another).tag(Day?.none)
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .listRowInsets(EdgeInsets(top: Space.s, leading: Space.m, bottom: Space.s, trailing: Space.m))
        } else {
            // One line that never wraps a day onto a line of its own: it scrolls sideways when it's wider than the
            // card.
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: Space.xs) {
                    ForEach(taps, id: \.self) { d in
                        DayTap(words: words(d), on: !anotherDay && draft.day == d) {
                            anotherDay = false
                            draft.day = d
                        }
                    }
                    DayTap(words: another, on: anotherDay) { anotherDay = true }
                }
                .padding(.vertical, Space.xxs)
            }
            .contentMargins(.horizontal, Space.m, for: .scrollContent)
            // The chip cut by the card's edge fades out there, rather than being sliced flat.
            .overflowFade()
            .listRowInsets(EdgeInsets(top: Space.xs, leading: 0, bottom: Space.xs, trailing: 0))
        }
    }

    private var dayBinding: Binding<Date> {
        Binding(get: { TodayDays.noon(draft.day, in: store.zone) },
                set: {
                    draft.day = Day($0, in: store.zone)
                    // A day that has its own tap is chosen there, so it never shows twice.
                    if EventTimes.dayTaps(today: store.today).contains(draft.day) { anotherDay = false }
                    Haptics.selection()
                })
    }

    /// A time picker bound to an hour and minute, on a fixed day in UTC so no change of clocks touches it.
    private func timeBinding(start isStart: Bool) -> Binding<Date> {
        return Binding(get: {
            let t = isStart ? draft.start : draft.end
            return WallTime(day: Day(year: 2001, month: 1, day: 1)!, hour: t.hour, minute: t.minute)!.date(in: .gmt)
        }, set: { date in
            // The picker steps by five minutes: a time it can't show stays as it was until it's really changed.
            let picked = WallTime(date, in: .gmt)
            let kept = TimeSteps.keep(current: isStart ? draft.start : draft.end, picked: (picked.hour, picked.minute))
            guard let w = WallTime(day: picked.day, hour: kept.hour, minute: kept.minute) else { return }
            if isStart {
                draft.moveStart(to: (w.hour, w.minute))
            } else {
                draft.end = (w.hour, w.minute)
            }
        })
    }

    /// "Goes on Family.", "Stays in Homefellow. This iPhone doesn't have Family."
    private var whereItGoes: String? {
        guard editing == nil else { return "Kept in Homefellow" }
        let go = model.newEventsGo(store.household)
        if let name = go.writesTo { return "Goes on \(name)." }
        if let wanted = go.wanted { return "Stays in Homefellow. This \(PlatformDevice.word) doesn't have \(wanted)." }
        return "Stays in Homefellow."
    }

    private func fillIn(_ today: Day) {
        draft = EventDraft(day: day ?? today, now: WallTime(.now, in: store.zone), editing: editing, appointment: appointment)
        original = draft
        anotherDay = !EventTimes.dayTaps(today: today).contains(draft.day)
        if editing == nil { titleFocused = true }
    }

    private func save() async {
        guard !saving, !store.cannotChange,
              let submission = draft.submission(review, appointment: appointment, delivery: &delivery) else { return }
        let today = store.today, day = draft.day
        saving = true
        defer { saving = false }
        do {
            let saved = try await store.change { try await submission.save($0) }
            if let added = saved.added {
                dismiss()
                Haptics.success()
                model.added(added, day: day)
                router.show("Added to \(TodayWords.dayName(day, today: today))", undo: { await store.undo(saved.entry) })
            } else {
                dismiss()
                router.show("Saved", undo: { await store.undo(saved.entry) })
            }
        } catch {
            // The sheet stays, with everything typed, and says what happened.
            failure = TodayModel.failure(error)
        }
    }

    private func remove() async {
        guard let review, !saving else { return }
        saving = true
        defer { saving = false }
        do {
            let saved = try await store.change { try await $0.removeOwnEvent(review.item.event, revision: review.editRevision) }
            dismiss()
            router.show("Removed", undo: { await store.undo(saved.entry) })
        } catch {
            // The sheet stays, with everything typed, and says what happened.
            failure = TodayModel.failure(error)
        }
    }
}

/// One of New event's day taps: plain, or filled in ink when chosen.
struct DayTap: View {
    let words: String
    let on: Bool
    let action: () -> Void

    var body: some View {
        Button {
            Haptics.selection()
            action()
        } label: {
            // The add sheets' one chip (HomeChoiceTap's): Onest 16 medium, a 35% ink outline, 12 pt in, 44 pt tall.
            Text(words)
                .font(.onest(16, .medium, follows: .body))
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
                .foregroundStyle(on ? Palette.sheet : Palette.ink)
                .padding(.horizontal, Space.s)
                .frame(minHeight: Space.tapTarget)
                .background(Capsule().fill(on ? Palette.ink : .clear))
                .overlay(Capsule().strokeBorder(Palette.ink.opacity(on ? 0 : 0.35), lineWidth: 1))
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// The household's faces in one row, tapped on and off (New event's "Who's it for?").
struct FaceToggles: View {
    @Binding var selected: Set<RowID>
    @Environment(HomeStore.self) private var store

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(alignment: .top, spacing: Space.s) {
                ForEach(store.lists.people + store.lists.animals) { e in
                    let on = selected.contains(e.id)
                    Button {
                        Haptics.selection()
                        if on { selected.remove(e.id) } else { selected.insert(e.id) }
                    } label: {
                        VStack(spacing: Space.xxs) {
                            PictureView(picture: e.picture, name: e.name, id: e.id, size: .picker)
                                .personChoice(e.colour, selected: on)
                            Text(e.name).hfText(.small).foregroundStyle(on ? Palette.ink : Palette.ink2).lineLimit(1)
                        }
                        .frame(minWidth: 56)
                    }
                    .buttonStyle(.padRow)
                    .accessibilityLabel(e.name)
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
            .padding(.vertical, Space.xs)
        }
    }
}

/// Swiping a sheet down while it can't be dismissed (something typed) asks first. SwiftUI only refuses the swipe;
/// this tells the sheet the swipe was tried, keeping SwiftUI's own handling of everything else.
struct AttemptedDismiss: UIViewControllerRepresentable {
    let attempted: () -> Void

    func makeUIViewController(context: Context) -> Finder { Finder(attempted: attempted) }
    func updateUIViewController(_ vc: Finder, context: Context) { vc.attempted = attempted }

    final class Finder: UIViewController, UIAdaptivePresentationControllerDelegate {
        var attempted: () -> Void
        private weak var original: UIAdaptivePresentationControllerDelegate?
        private weak var controller: UIPresentationController?

        init(attempted: @escaping () -> Void) {
            self.attempted = attempted
            super.init(nibName: nil, bundle: nil)
        }
        required init?(coder: NSCoder) { nil }

        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            var vc: UIViewController? = self
            while let v = vc, v.presentationController == nil || v.presentingViewController == nil { vc = v.parent }
            guard let pc = vc?.presentationController, pc.delegate !== self else { return }
            original = pc.delegate
            controller = pc
            pc.delegate = self
        }

        func presentationControllerDidAttemptToDismiss(_ presentationController: UIPresentationController) { attempted() }

        // Everything else goes to SwiftUI's own delegate.
        override func responds(to aSelector: Selector!) -> Bool {
            super.responds(to: aSelector) || (original?.responds(to: aSelector) ?? false)
        }
        override func forwardingTarget(for aSelector: Selector!) -> Any? {
            original?.responds(to: aSelector) == true ? original : super.forwardingTarget(for: aSelector)
        }
        func presentationControllerShouldDismiss(_ presentationController: UIPresentationController) -> Bool {
            original?.presentationControllerShouldDismiss?(presentationController) ?? true
        }
        func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
            original?.presentationControllerDidDismiss?(presentationController)
        }
        func presentationControllerWillDismiss(_ presentationController: UIPresentationController) {
            original?.presentationControllerWillDismiss?(presentationController)
        }
    }
}
