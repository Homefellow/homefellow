import EventKit
import EventKitUI
import SwiftUI

// docs/app.md section 10, "An event": a sheet at medium height, draggable to large. The calendar's dot and name; the
// title in Gloock; "Thursday, November 26, 9 to 10 am", the place; Who's it for? (tapping opens the picker); To-dos
// for this, then Add a to-do before this; the family's note; and at the foot where it came from. Edit, when this
// iPhone has the event's calendar, opens Apple's own event editor; for an event kept in Homefellow only it opens the
// New event form filled in, with Remove event. A busy event shows only "Jo is busy" and the time.

struct EventSheet: View {
    let event: RowID
    let occurrence: String?
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    /// In the iPad's inspector (App/WideShell.swift): Close shuts it.
    @Environment(\.inInspector) private var inInspector
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var choosing: EventView?
    @State private var newTodo = false
    @State private var editingOwn: EventView?
    @State private var phoneEvent: PhoneEvent?
    @State private var kindLabels: [String: String] = [:]
    @State private var writingNote: EventView?
    @State private var editingPhone: PhoneEvent?
    /// The event as the core gives it by id; until it arrives, the agenda's copy.
    @State private var view: EventView?
    @State private var tied: [DueTodo] = []
    @State private var read = false
    /// "Sam, November 23", under the family's note.
    @State private var noteBy: String?
    private var model: TodayModel { .shared }

    var body: some View {
        let item = view?.item ?? model.item(event, occurrence: occurrence, today: store.today)
        NavigationStack {
            ScrollView {
                // The foot's line sits under the last group, inside the scroll, with room under it at medium height.
                if let item {
                    if item.isBusyOnly { busy(item) } else { details(item) }
                } else if read {
                    EmptyLine(text: "This event isn't on the calendar any more.").sideMargins().padding(.top, Space.l)
                }
            }
            .contentMargins(.bottom, Space.xl, for: .scrollContent)
            // In the iPad's inspector the foot's line stands at the inspector's foot, where provenance belongs,
            // whatever the inspector's height; the groups scroll above it.
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if inInspector, let item, !item.isBusyOnly {
                    Text(foot(item, calendar: model.calendar(item.calendar?.id))).hfText(.small).foregroundStyle(Palette.ink2)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .sideMargins()
                        .padding(.top, Space.s)
                        .padding(.bottom, Space.m)
                        .background(Palette.row)
                }
            }
            .background(Palette.row.ignoresSafeArea()).pane()
            .toolbar {
                if inInspector {
                    ToolbarItem(placement: .topBarLeading) {
                        Button("Close", systemImage: "xmark") { router.closeBeside() }
                    }
                }
                if let item, !item.isBusyOnly, !store.cannotChange {
                    if view?.own ?? item.isHomefellows, view?.canChange ?? (item.madeBy == nil) {
                        ToolbarItem(placement: .topBarTrailing) {
                            Button("Edit") {
                                if inInspector { router.inspectorEdit = view }
                                else { editingOwn = view }
                            }
                            .disabled(view == nil)
                        }
                    } else if let found = phoneEvent {
                        ToolbarItem(placement: .topBarTrailing) { Button("Edit") { editingPhone = found } }
                    }
                }
            }
        }
        // A busy event says only who and when: a short sheet.
        .presentationDetents(typeSize.isAccessibilitySize ? [.large] :
            (item?.isBusyOnly == true ? [.fraction(0.28), .medium] : [.medium, .large]))
        .presentationDragIndicator(.visible)
        .task(id: store.revision) {
            // The event by id, and the to-dos tied to it (those about someone no longer here left out).
            let today = store.today
            if let read = try? await store.read({ [event, occurrence] in try await $0.event(event, occurrence: occurrence) }) { view = read }
            let occ = view?.item.occurrence ?? occurrence
            if let list = try? await store.read({ [event] in try await $0.eventTodos(event, occurrence: occ, today: today) }) {
                tied = list.map(\.todo).filter { $0.aboutGone != true && $0.open && !$0.done }
            }
            read = true
            if let setBy = try? await store.read({ [event] in try await $0.whoSet(table: "event", row: event, column: "note") }) ?? nil,
               let name = setBy.by?.name ?? setBy.by.flatMap({ store.entity($0.entity)?.name }) {
                noteBy = setBy.on.map { "\(name), \(Wording.monthDay($0))" } ?? name
            } else {
                noteBy = nil
            }
            await model.load(store)
            if EventKinds.shown, kindLabels.isEmpty {
                for k in EventKinds.all { if let l = try? await store.read({ try await $0.label(k) }) { kindLabels[k] = l } }
            }
        }
        .task(id: view?.item.id) {
            // Looked for once per event, off the main thread, in one shared store: by the phone calendar's own id
            // when the core has it, else by the link, start and title.
            guard let item = view?.item ?? model.item(event, occurrence: occurrence, today: store.today),
                  !item.isBusyOnly, let key = view?.calendarKey ?? model.calendar(item.calendar?.id)?.key else { return }
            let source = view?.sourceId
            phoneEvent = await Task.detached { PhoneEvent.find(item, key: key, sourceId: source) }.value
        }
        .sheet(item: $choosing) { review in
            ForWhomPicker(title: "Who's it for?", chosen: Set(review.item.forWhom.map(\.entity))) { picked in
                Task { await setFor(review, picked) }
            }
        }
        .sheet(item: $writingNote) { review in
            EventNoteSheet(event: review, note: review.item.note ?? "")
        }
        .sheet(isPresented: $newTodo) { NewTodoSheet(beforeEvent: event, occurrence: occurrence) }
        .sheet(item: $editingOwn) { review in
            NewEventSheet(day: review.item.startTime?.day, editing: review)
        }
        .sheet(item: $editingPhone) { found in
            PhoneEventEditor(found: found).ignoresSafeArea()
        }
    }

    // MARK: Busy

    private func busy(_ item: AgendaItem) -> some View {
        VStack(alignment: .leading, spacing: Space.s) {
            Text(TodayWords.busy(item)).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
            Text(TodayWords.when(item)).hfText(.body).foregroundStyle(Palette.ink2)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .sideMargins()
        .padding(.top, Space.l)
    }

    // MARK: Details

    private func details(_ item: AgendaItem) -> some View {
        let calendar = model.calendar(item.calendar?.id)
        let todos = tied
        return VStack(alignment: .leading, spacing: Space.l) {
            VStack(alignment: .leading, spacing: Space.xs) {
                if let cal = item.calendar {
                    HStack(spacing: Space.xs) {
                        CalendarDot(colour: Palette.calendar(cal.colour))
                        Text(cal.name ?? "").hfText(.small).foregroundStyle(Palette.ink2)
                    }
                }
                HStack(alignment: .top, spacing: Space.s) {
                    PersonRule(colours: AgendaEventRow.ruleColours(item))
                    Text(item.title ?? "")
                        .hfText(.title).foregroundStyle(Palette.ink)
                        .accessibilityAddTraits(.isHeader)
                }
                .fixedSize(horizontal: false, vertical: true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(TodayWords.when(item)).hfText(.body).foregroundStyle(Palette.ink)
                    if let place = item.place {
                        let layout = typeSize.isAccessibilitySize
                            ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xs))
                            : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: Space.s))
                        layout {
                            Text(place).hfText(.body).foregroundStyle(Palette.ink2)
                            // Directions to the place, in Apple Maps.
                            if let maps = EventDirections.url(place) {
                                if !typeSize.isAccessibilitySize { Spacer(minLength: Space.xs) }
                                Link(destination: maps) {
                                    Label("Directions", systemImage: "arrow.triangle.turn.up.right.diamond")
                                        .hfText(.body).foregroundStyle(Palette.ink)
                                }
                                .accessibilityHint("Opens Maps")
                            }
                        }
                    }
                    // The calendar's own notes ("Bring the retainer case"), apart from Homefellow's note below.
                    if let notes = (view?.item ?? item).calendarNotes, !notes.isEmpty {
                        CalendarNotes(text: notes, cut: (view?.item ?? item).calendarNotesCut == true)
                            .padding(.top, Space.xs)
                    }
                    if item.repeats {
                        Text(item.repeatRule.map { RepeatWords.words($0, weekStarts: model.weekStarts) } ?? "Repeats")
                            .hfText(.body).foregroundStyle(Palette.ink2)
                    }
                }
            }

            VStack(alignment: .leading, spacing: 0) {
                groupHeading("Who's it for?")
                if item.forWhomFromCalendar == true {
                    Text("From the calendar").hfText(.small).foregroundStyle(Palette.ink2)
                }
                Button { choosing = view } label: {
                    HStack {
                        FacesLine(ids: item.forWhom.map(\.entity), none: "Nobody yet")
                        Spacer(minLength: 0)
                        if !store.cannotChange {
                            Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                        }
                    }
                    .frame(minHeight: Space.tapTarget)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
                .disabled(store.cannotChange)
                .accessibilityLabel("Who's it for? " + (item.forWhom.isEmpty ? "Nobody yet" : item.forWhom.compactMap(\.name).joined(separator: ", ")))
            }

            VStack(alignment: .leading, spacing: 0) {
                groupHeading("To-dos for this")
                ForEach(todos) { t in
                    Button { router.present(.todo(t.id)) } label: {
                        TodoRow(title: t.title, line: model.line(t, today: store.today), who: store.face(t.who),
                                onCheck: store.cannotChange ? nil : { Task { await model.done(t, store: store, router: router) } })
                    }
                    .buttonStyle(.padRow)
                    Hairline()
                }
                if !store.cannotChange {
                    Button { newTodo = true } label: {
                        addLabel("Add a to-do before this")
                    }
                    .plainWords()
                }
            }

            noteGroup(item)

            // (In the iPad's inspector the foot's line is pinned at its foot instead: body.)
            if !inInspector {
                Text(foot(item, calendar: calendar)).hfText(.small).foregroundStyle(Palette.ink2)
                    .padding(.top, Space.s)
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .sideMargins()
        .padding(.top, Space.m)
        // Room under the foot's line, so the sheet's rounded bottom never cuts it (the inspector has no rounded foot).
        .padding(.bottom, inInspector ? Space.l : Space.xxxl + Space.l)
    }

    /// A group's heading over a hairline, the same for every group on the sheet, with 4 pt to the first row.
    private func groupHeading(_ words: String) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(words).hfText(.heading).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader).padding(.bottom, Space.xs)
            Hairline()
        }
        .padding(.bottom, Space.xxs)
    }

    /// The note's group: headed and ruled like the others, so "Add a note" is never an orphan.
    @ViewBuilder
    private func noteGroup(_ item: AgendaItem) -> some View {
        let child = store.cannotChange
        if !child || (item.note?.isEmpty == false) || (EventKinds.shown && item.kind != nil) {
            VStack(alignment: .leading, spacing: 0) {
                groupHeading("Note")
                kindAndNote(item)
            }
        }
    }

    /// Its kind ("Appointment", a menu) and the family's note, set on any event.
    @ViewBuilder
    private func kindAndNote(_ item: AgendaItem) -> some View {
        let child = store.cannotChange
        if EventKinds.shown, !child || item.kind != nil {
            Menu {
                if let view {
                    Button("None") { Task { await model.save(store, router, note: "Saved", entry: { $0.entry }) { try await $0.setEventKind(view, nil) } } }
                    ForEach(EventKinds.all, id: \.self) { k in
                        Button(kindLabels[k] ?? k) { Task { await model.save(store, router, note: "Saved", entry: { $0.entry }) { try await $0.setEventKind(view, k) } } }
                    }
                }
            } label: {
                HStack {
                    Text("Kind").hfText(.item).foregroundStyle(Palette.ink)
                    Spacer()
                    Text(item.kind.map { kindLabels[$0] ?? $0 } ?? "None").hfText(.body).foregroundStyle(Palette.ink2)
                }
                .frame(minHeight: Space.tapTarget)
                .contentShape(Rectangle())
            }
            .disabled(child)
        }
        if let note = item.note, !note.isEmpty {
            Button { writingNote = view } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text(note).hfText(.body).foregroundStyle(Palette.ink).multilineTextAlignment(.leading)
                    // Who wrote it and when: "Sam, November 23".
                    if let noteBy { Text(noteBy).hfText(.small).foregroundStyle(Palette.ink2) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .buttonStyle(.padRow)
            .disabled(child)
        } else if !child {
            Button { writingNote = view } label: {
                addLabel("Add a note")
            }
            .plainWords()
        }
    }

    /// An add button's words: an inline "+ Add …" row in ink at the foot of its group, on the phone as in the iPad's
    /// inspector.
    private func addLabel(_ words: String) -> some View {
        Label(words, systemImage: "plus").frame(maxWidth: .infinity, alignment: .leading)
    }

    /// "From the Family calendar. Sam's iPhone keeps it up to date." (and, when this iPhone can't change it, "To
    /// change it, use Apple Calendar on Sam's iPhone."), or "Kept in Homefellow".
    private func foot(_ item: AgendaItem, calendar: CalendarInfo?) -> String {
        let sender = calendar.flatMap { $0.sentHere ? "This \(PlatformDevice.word)" : model.deviceName($0.sentBy) }
        return EventFoot.line(calendarName: item.calendar?.name, onCalendar: item.calendar != nil,
                              sender: sender, editableHere: phoneEvent != nil, addedBy: view?.addedBy?.name)
    }

    /// Who it's for, as picked, against what it was.
    private func setFor(_ review: EventView, _ picked: Set<RowID>) async {
        let item = review.item
        let before = Set(item.forWhom.map(\.entity))
        guard picked != before else { return }
        let whom = Array(picked).sorted()
        await model.save(store, router, note: "Saved", entry: { $0.entry }) { try await $0.setEventFor(review, whom: whom) }
    }
}

// MARK: Apple's own editor

/// An event in one of this iPhone's own calendars, found for Apple's editor: by the link Homefellow writes, else by
/// its start and title.
final class PhoneEvent: Identifiable, @unchecked Sendable {
    /// One store for looking events up, made once, off the main thread (it's first used from a detached task).
    nonisolated(unsafe) private static let shared = EKEventStore()

    let id = UUID()
    let store: EKEventStore
    let event: EKEvent

    init(store: EKEventStore, event: EKEvent) {
        self.store = store
        self.event = event
    }

    /// The event in this iPhone's calendar `key`, if this iPhone has that calendar, can change it, and has the event.
    static func find(_ item: AgendaItem, key: String, sourceId: String? = nil) -> PhoneEvent? {
        guard EKEventStore.authorizationStatus(for: .event) == .fullAccess else { return nil }
        let store = shared
        guard let cal = store.calendar(withIdentifier: key), cal.allowsContentModifications else { return nil }
        let found = store.events(matching: store.predicateForEvents(withStart: item.startsAt.date.addingTimeInterval(-60),
                                                                    end: item.endsAt.date.addingTimeInterval(60), calendars: [cal]))
        let link = "\(AppleChannel.current.scheme)://event/\(item.event)"
        // The phone calendar's own id for the series comes first; a changed occurrence's id carries "/RID=".
        let bySource = sourceId.flatMap { id in found.first { CalendarReader.seriesId($0) == id || CalendarReader.sourceId($0) == id } }
        let match = bySource ?? found.first { $0.url?.absoluteString == link }
            ?? found.first { abs($0.startDate.timeIntervalSince(item.startsAt.date)) < 1 && $0.title == item.title }
        return match.map { PhoneEvent(store: store, event: $0) }
    }
}

/// Apple's event editor. What's changed goes to Apple Calendar and comes back into Homefellow from there.
struct PhoneEventEditor: UIViewControllerRepresentable {
    let found: PhoneEvent
    @Environment(\.dismiss) private var dismiss

    func makeUIViewController(context: Context) -> EKEventEditViewController {
        let vc = EKEventEditViewController()
        vc.eventStore = found.store
        vc.event = found.event
        vc.editViewDelegate = context.coordinator
        return vc
    }

    func updateUIViewController(_ vc: EKEventEditViewController, context: Context) {}

    func makeCoordinator() -> Coordinator { Coordinator { dismiss() } }

    final class Coordinator: NSObject, EKEventEditViewDelegate {
        let done: () -> Void
        init(done: @escaping () -> Void) { self.done = done }
        func eventEditViewController(_ controller: EKEventEditViewController, didCompleteWith action: EKEventEditViewAction) { done() }
    }
}

/// The family's note on an event: a field and Save at the top right.
struct EventNoteSheet: View {
    let event: EventView
    @State var note: String
    @State private var failure: String?
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @FocusState private var focused: Bool

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Note", text: $note, prompt: FieldPrompt.of("Note"), axis: .vertical)
                        .lineLimit(3...10)
                        .focused($focused)
                        .accessibilityLabel("Note")
                        .listRowBackground(Palette.row)
                } footer: {
                    if let failure { FailedLine(text: failure) }
                }
            }
            .personalForm()
            .navigationTitle("Note")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") {
                        let text = note.trimmingCharacters(in: .whitespacesAndNewlines)
                        Task {
                            // A failed save keeps the sheet and what was typed, and says so.
                            do {
                                let saved = try await store.change { [event] in try await $0.setEventNote(event, text.isEmpty ? nil : text) }
                                dismiss()
                                router.show("Saved", undo: { await store.undo(saved.entry) })
                            } catch {
                                failure = TodayModel.failure(error)
                            }
                        }
                    }
                }
            }
        }
        .presentationDetents([.medium])
        .onAppear { focused = true }
    }
}

/// A calendar event's own notes, as Apple Calendar keeps them: under "From the calendar", plain text with links and
/// phone numbers tappable; when the core cut them short, "…" and where the rest is.
struct CalendarNotes: View {
    let text: String
    let cut: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: Space.xxs) {
            Text("From the calendar").hfText(.heading).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
            Text(CalendarNotesText.linked(text, cut: cut))
                .hfText(.body).foregroundStyle(Palette.ink)
                .tint(Palette.ink)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
            if cut { Text(CalendarNotesText.rest).hfText(.small).foregroundStyle(Palette.ink2) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
