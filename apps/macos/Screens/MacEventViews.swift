import AppKit
import EventKit
import SwiftUI

// An event on a Mac (docs/app.md sections 10 and 11; EventSheet.swift and NewEventSheet.swift on the iPhone).
//
// Its sheet: the calendar's dot and name; the title in Gloock (a gold rule beside one kept in Homefellow); "Thursday,
// November 26, 9 to 10 am"; the place with Directions (Apple Maps); the calendar's own notes under "From the
// calendar" (links and numbers clickable; "The rest is in Apple Calendar." when cut); how it repeats; Who's it for?
// (faces, or "Nobody yet"; the picker, saved once with Done); To-dos for this, then Add a to-do before this; the
// family's note with who wrote it and when, or Add a note; and at the foot where it came from. Edit, when this Mac has
// the event's calendar, opens it in Apple Calendar on this Mac; for one kept in Homefellow it opens the New event form
// filled in, with Remove event. A busy event shows only "Jo is busy" and when; one that's gone says so.
//
// New event: the title ("Dentist"), Day (Today, Tomorrow, the next two days, Another day with the calendar in place),
// Starts and Ends in five-minute steps from the next hour, All day, Repeats, Who's it for?, Place ("Optional"), where
// it goes, and Add to Thursday (sun). Cancel with something typed asks "Discard this event?".

struct MacEventSheet: View {
    let event: RowID
    let occurrence: String?
    let store: HomeStore
    let router: MacRouter
    /// What to show when the store answers no single event (the preview home).
    var standIn: EventView? = nil
    /// Set when it's shown in the inspector or a popover: closes it there (else it's a sheet, and closes itself).
    var onClose: (() -> Void)? = nil
    /// Shown in a popover from the row (below Large): its Edit and More at its top, as the window's toolbar isn't
    /// over it.
    var inPopover = false

    /// The inspector's pane is sliding out: its toolbar items go at once.
    @Environment(\.macPaneLeaving) private var paneLeaving
    @Environment(\.dismiss) private var dismissSheet
    /// Beside the place (the inspector or a popover), not a sheet: Lead title, no foot.
    private var inInspector: Bool { onClose != nil }
    /// A sheet or a popover: on the paper, with its own round buttons at its top trailing corner.
    private var modal: Bool { !inInspector || inPopover }
    /// The room those buttons take at the head's trailing side (up to three of them), so its words never run under them.
    private var buttonsRoom: CGFloat { modal ? 3 * MacModal.closeSide + 2 * MacSpace.xs : 0 }
    private func dismiss() { if let onClose { onClose() } else { dismissSheet() } }
    @State private var view: EventView?
    @State private var tied: [DueTodo] = []
    @State private var read = false
    @State private var noteBy: String?
    /// This Mac's own copy of the event, for Edit in Apple Calendar.
    @State private var phoneEventID: String?
    @State private var choosing: EventView?
    @State private var writingNote: EventView?
    @State private var newTodo = false
    @State private var editingOwn: EventView?
    private var model: TodayModel { .shared }

    private var item: AgendaItem? { view?.item ?? model.item(event, occurrence: occurrence, today: store.today) ?? standIn?.item }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            MacSheetScroll(fitsUpTo: inPopover ? MacPoppedItem.scrollHeight : nil) {
                if let item {
                    if item.isBusyOnly { busy(item) } else { details(item) }
                } else if read {
                    Text("This event isn't on the calendar any more.").macText(.lead).foregroundStyle(MacPalette.ink)
                        .padding(MacSpace.l)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            // In the inspector, where it came from stands at the column's foot, under the details (as a Mac's
            // inspector closes on its provenance), rather than trailing them halfway down the column.
            if footPinned, let item, !item.isBusyOnly { pinnedFoot(item) }
        }
        // A sheet's and a popover's own buttons, round at its top trailing corner as every modal's close is: Edit and
        // More where there's something to change, then (a sheet's) the close, which takes Escape.
        .overlay(alignment: .topTrailing) {
            if modal {
                HStack(spacing: MacSpace.xs) {
                    if let item, !item.isBusyOnly, !store.cannotChange { actions(item, round: true) }
                    if !inInspector { MacModalClose(escapes: true) { dismiss() } }
                }
                .padding(.top, MacModal.closeInset)
                .padding(.trailing, MacModal.closeInset)
            }
        }
        // In the inspector, Edit, More and the close are the window's toolbar's, over it (as Mail and Calendar).
        .toolbar {
            if inInspector && !inPopover && !paneLeaving {
                ToolbarItemGroup(placement: .automatic) {
                    if let item, !item.isBusyOnly, !store.cannotChange { actions(item, round: false) }
                    MacInspectorClose { dismiss() }
                }
            }
        }
        .frame(width: inPopover ? MacPoppedItem.width : (inInspector ? nil : 520))
        .frame(maxHeight: inPopover ? MacPoppedItem.maxHeight : (inInspector ? nil : (item?.isBusyOnly == true ? 240 : 620)))
        .frame(maxWidth: inInspector && !inPopover ? .infinity : nil, maxHeight: inInspector && !inPopover ? .infinity : nil, alignment: .top)
        // A modal (a sheet, a popover) stands on the paper; the inspector is the window's own pane.
        .background(modal ? MacPalette.paper : MacPalette.sheet)
        .task(id: store.revision) { await load() }
        // Read: the inspector's pane may slide in, already filled.
        .onChange(of: read, initial: true) { _, read in if read, inInspector, !inPopover { router.paneReady(.event(event, occurrence: occurrence)) } }
        .task(id: item?.id) { await findPhoneEvent() }
        .sheet(item: $writingNote) { review in
            MacEventNoteSheet(event: review, note: review.item.note ?? "", store: store, router: router)
        }
        .sheet(isPresented: $newTodo) {
            MacTodoEditorSheet(store: store, router: router, initialAbout: nil, beforeEvent: event, occurrence: item?.occurrence ?? occurrence)
        }
        .sheet(item: $editingOwn) { review in
            MacEventEditorSheet(store: store, router: router, initialDay: review.item.startTime?.day ?? store.today, editing: review) { _ in dismiss() }
        }
    }

    // A popover can't hold a sheet: there, the popover closes and the window shows the sheet.

    private func editOwn() {
        guard let v = view ?? standIn else { return }
        guard inPopover else { editingOwn = v; return }
        router.popped = nil
        router.activeSheet = .editEvent(v)
    }

    private func addTodo() {
        guard inPopover else { newTodo = true; return }
        router.popped = nil
        router.activeSheet = .newTodoBefore(event, occurrence: item?.occurrence ?? occurrence)
    }

    private func writeNote() {
        guard let review = view ?? standIn else { return }
        guard inPopover else { writingNote = review; return }
        router.popped = nil
        router.activeSheet = .eventNote(review)
    }

    /// Edit and More: in the window's toolbar over the inspector; round (`MacModalClose`'s size) at the top of a sheet
    /// or a popover.
    @ViewBuilder
    private func actions(_ item: AgendaItem, round: Bool) -> some View {
        Group {
            if (view ?? standIn)?.own ?? item.isHomefellows, (view ?? standIn)?.canChange ?? (item.madeBy == nil) {
                Button { editOwn() } label: { Image(systemName: "pencil") }
                    .help("Edit").accessibilityLabel("Edit")
            } else if let id = phoneEventID {
                Button { MacPhoneEvent.openInCalendar(id) } label: { Image(systemName: "pencil") }
                    .help("Opens it in Apple Calendar on this Mac").accessibilityLabel("Edit")
            }
            let more = Menu {
                Button("Add a to-do before this") { addTodo() }
                Button(item.note?.isEmpty == false ? "Edit the note" : "Add a note") { writeNote() }
            } label: { Image(systemName: "ellipsis") }
                .menuIndicator(.hidden).help("More").accessibilityLabel("More")
                .fixedSize()
            if round { more.menuStyle(.button) } else { more.tint(.primary) }
        }
        .modifier(MacRoundActions(round: round))
    }

    private func load() async {
        let today = store.today
        if let got = try? await store.read({ [event, occurrence] in try await $0.event(event, occurrence: occurrence) }) { view = got }
        let occ = view?.item.occurrence ?? occurrence
        if let list = try? await store.read({ [event] in try await $0.eventTodos(event, occurrence: occ, today: today) }) {
            tied = list.map(\.todo).filter { $0.aboutGone != true && $0.open && !$0.done }
        }
        read = true
        if let setBy = try? await store.read({ [event] in try await $0.whoSet(table: "event", row: event, column: "note") }) ?? nil,
           let name = setBy.by?.name ?? setBy.by.flatMap({ store.entity($0.entity)?.name }) {
            noteBy = setBy.on.map { "\(name), \(TodayWords.monthDay($0))" } ?? name
        } else {
            noteBy = nil
        }
        await model.load(store)
    }

    private func findPhoneEvent() async {
        guard let item, let key = view?.calendarKey ?? model.calendar(item.calendar?.id)?.key else { phoneEventID = nil; return }
        let source = view?.sourceId
        phoneEventID = await Task.detached { MacPhoneEvent.find(item, key: key, sourceId: source) }.value
    }

    // MARK: Busy

    private func busy(_ item: AgendaItem) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            Text(TodayWords.busy(item)).macText(inInspector ? .lead : .title).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                .padding(.trailing, modal ? MacModal.closeSide + MacSpace.xs : 0)
            Text(TodayWords.when(item)).macText(.body).foregroundStyle(MacPalette.ink2).monospacedDigit()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, MacSpace.l)
        .padding(.top, inInspector ? MacSpace.l : MacModal.closeInset + 1)
        .padding(.bottom, MacSpace.l)
    }

    // MARK: Details

    private func details(_ item: AgendaItem) -> some View {
        let child = store.cannotChange
        let whole = view?.item ?? item
        return VStack(alignment: .leading, spacing: MacSpace.l) {
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                if let cal = item.calendar {
                    HStack(spacing: MacSpace.xs) {
                        Circle().fill(MacPalette.calendar(cal.colour)).frame(width: 8, height: 8)
                        Text(cal.name ?? "").macText(.small).foregroundStyle(MacPalette.ink2).lineLimit(1)
                    }
                    .padding(.trailing, buttonsRoom)
                }
                HStack(alignment: .top, spacing: MacSpace.s) {
                    if item.isHomefellows { RoundedRectangle(cornerRadius: 1.5).fill(MacPalette.gold).frame(width: 3) }
                    // Gloock in a sheet; Onest Lead in the inspector. Homefellow's own is marked by its gold rule
                    // alone: the pale ground is for rows, never behind a title.
                    Text(item.title ?? "")
                        .macText(inInspector ? .lead : .title).foregroundStyle(MacPalette.ink)
                        .accessibilityAddTraits(.isHeader)
                }
                .fixedSize(horizontal: false, vertical: true)
                // With no calendar's line over it, the title itself stands beside the buttons.
                .padding(.trailing, item.calendar == nil ? buttonsRoom : 0)
                VStack(alignment: .leading, spacing: 2) {
                    Text(TodayWords.when(item)).macText(.body).foregroundStyle(MacPalette.ink).monospacedDigit()
                    if let place = item.place {
                        HStack(alignment: .firstTextBaseline, spacing: MacSpace.s) {
                            Text(place).macText(.body).foregroundStyle(MacPalette.ink2).textSelection(.enabled)
                            if let maps = EventDirections.url(place) {
                                Spacer(minLength: MacSpace.xs)
                                Link(destination: maps) {
                                    Label("Directions", systemImage: "arrow.triangle.turn.up.right.diamond").macText(.body).foregroundStyle(MacPalette.ink)
                                }
                                .help("Opens Maps")
                            }
                        }
                    }
                    if let notes = whole.calendarNotes, !notes.isEmpty {
                        VStack(alignment: .leading, spacing: MacSpace.xxs) {
                            MacFormHeading("From the calendar")
                            Text(CalendarNotesText.linked(notes, cut: whole.calendarNotesCut == true))
                                .macText(.body).foregroundStyle(MacPalette.ink).tint(MacPalette.ink)
                                .textSelection(.enabled)
                                .fixedSize(horizontal: false, vertical: true)
                            if whole.calendarNotesCut == true { Text(CalendarNotesText.rest).macText(.small).foregroundStyle(MacPalette.ink2) }
                        }
                        .padding(.top, MacSpace.xs)
                    }
                    if item.repeats {
                        Text(item.repeatRule.map { RepeatWords.words($0, weekStarts: model.weekStarts) } ?? "Repeats")
                            .macText(.body).foregroundStyle(MacPalette.ink2)
                    }
                }
            }

            MacGroup("Who's it for?") {
                Button { choosing = view ?? standIn } label: {
                    HStack {
                        MacFacesLine(ids: item.forWhom.map(\.entity), none: "Nobody yet", store: store)
                        Spacer(minLength: 0)
                        if !child { Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3) }
                    }
                    .frame(minHeight: 36)
                    .padding(.top, MacSpace.xxs)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
                .disabled(child)
                .popover(item: $choosing, arrowEdge: .trailing) { review in
                    MacForWhomPicker(title: "Who's it for?", chosen: Set(review.item.forWhom.map(\.entity)), store: store) { picked in
                        choosing = nil
                        Task { await setFor(review, picked) }
                    }
                }
            }

            // A child's Mac with nothing tied to it shows no group at all (never an empty heading or new words).
            if !(child && tied.isEmpty) {
            MacGroup("To-dos for this") {
                ForEach(tied) { t in
                    HStack(spacing: MacSpace.xs) {
                        if !child {
                            Button { Task { await model.done(t, store: store, router: router) } } label: { MacCheck() }
                                .buttonStyle(.macGlyphHover).accessibilityLabel("Done")
                        }
                        Button { router.openTodo(t.id) } label: {
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(t.title).macText(.item).foregroundStyle(MacPalette.ink)
                                    if let line = model.line(t, today: store.today) { Text(line).macText(.body).foregroundStyle(MacPalette.ink2) }
                                }
                                Spacer()
                                if let who = store.entity(t.who) { MacAvatarView(store: store, id: who.id, name: who.name, picture: who.picture, size: 24) }
                            }
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(MacPressDim())
                    }
                    // The whole row, its check too, takes the hover wash (MacHover).
                    .macHover(.row)
                    .macRow()
                }
                if !child {
                    MacAddRow("Add a to-do before this") { addTodo() }
                }
            }
            }

            if let note = item.note, !note.isEmpty {
                MacGroup("Note") {
                    Button { writeNote() } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(note).macText(.body).foregroundStyle(MacPalette.ink).multilineTextAlignment(.leading)
                            if let noteBy { Text(noteBy).macText(.small).foregroundStyle(MacPalette.ink2) }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.vertical, MacSpace.xs)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover)
                    .disabled(child)
                }
            } else if !child {
                MacGroup("Note") {
                    MacAddRow("Add a note") { writeNote() }
                }
            }

            if !footPinned {
                Text(foot(item)).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, inInspector ? MacSpace.m : MacSpace.l)
        // A sheet's calendar line stands on its buttons' centre line.
        .padding(.top, inInspector ? (inPopover ? MacModal.closeInset + 6 : MacSpace.s) : MacModal.closeInset + 6)
        .padding(.bottom, inInspector ? MacSpace.xl : MacSpace.l)
    }

    /// The inspector beside the place (not a popover, not a sheet): its provenance at the column's foot.
    private var footPinned: Bool { inInspector && !inPopover }

    private func pinnedFoot(_ item: AgendaItem) -> some View {
        // Not fixed to its ideal height: the window works out its least size with no width, where the words standing
        // a letter to a line would hold the whole window taller than the screen. It takes its height before the
        // scrolling details do.
        Text(foot(item)).macText(.small).foregroundStyle(MacPalette.ink2)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, MacSpace.m)
            .padding(.top, MacSpace.s)
            .padding(.bottom, MacSpace.m)
            .layoutPriority(1)
    }

    private func foot(_ item: AgendaItem) -> String {
        let calendar = model.calendar(item.calendar?.id)
        let sender = calendar.flatMap { $0.sentHere ? "This \(PlatformDevice.word)" : model.deviceName($0.sentBy) }
        return EventFoot.line(calendarName: item.calendar?.name, onCalendar: item.calendar != nil, sender: sender,
                              editableHere: phoneEventID != nil, addedBy: (view ?? standIn)?.addedBy?.name)
    }

    private func setFor(_ review: EventView, _ picked: Set<RowID>) async {
        let item = review.item
        guard picked != Set(item.forWhom.map(\.entity)) else { return }
        let whom = Array(picked).sorted()
        await model.save(store, router, note: "Saved", entry: { $0.entry }) { try await $0.setEventFor(review, whom: whom) }
    }
}

/// The event's sheet from an event already read (Home's search, a page's events): the same sheet.
struct MacEventDetailPopover: View {
    let eventView: EventView
    let store: HomeStore
    @Bindable var router: MacRouter
    let onDismiss: () -> Void

    var body: some View {
        MacEventSheet(event: eventView.item.event, occurrence: eventView.item.occurrence, store: store, router: router, standIn: eventView)
    }
}

/// This Mac's own copy of an event in one of its calendars (EventSheet.swift's PhoneEvent): by the calendar's own id
/// for the series when the core has it, else by Homefellow's link, else by start and title.
enum MacPhoneEvent {
    nonisolated(unsafe) private static let shared = EKEventStore()

    static func find(_ item: AgendaItem, key: String, sourceId: String? = nil) -> String? {
        guard EKEventStore.authorizationStatus(for: .event) == .fullAccess else { return nil }
        let store = shared
        guard let cal = store.calendar(withIdentifier: key), cal.allowsContentModifications else { return nil }
        let found = store.events(matching: store.predicateForEvents(withStart: item.startsAt.date.addingTimeInterval(-60),
                                                                    end: item.endsAt.date.addingTimeInterval(60), calendars: [cal]))
        let link = "\(AppleChannel.current.scheme)://event/\(item.event)"
        let bySource = sourceId.flatMap { id in found.first { CalendarReader.seriesId($0) == id || CalendarReader.sourceId($0) == id } }
        let match = bySource ?? found.first { $0.url?.absoluteString == link }
            ?? found.first { abs($0.startDate.timeIntervalSince(item.startsAt.date)) < 1 && $0.title == item.title }
        return match?.eventIdentifier
    }

    /// Apple Calendar on this Mac, open on the event: what's changed there comes back into Homefellow.
    @MainActor
    static func openInCalendar(_ id: String) {
        let escaped = id.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? id
        if let url = URL(string: "ical://ekevent/\(escaped)?method=show&options=more") { NSWorkspace.shared.open(url) }
    }
}

/// The family's note on an event: a field, Cancel and Save (EventSheet.swift's EventNoteSheet). A failed save keeps
/// what was typed and says so.
struct MacEventNoteSheet: View {
    let event: EventView
    @State var note: String
    let store: HomeStore
    let router: MacRouter
    @State private var failure: String?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        MacModalSheet("Note", width: 440, close: { dismiss() }) {
            MacNoteEditor(text: $note, name: "Note")
        } foot: {
            MacSheetFoot(failure: failure, cancel: { dismiss() }) {
                ("Save", true, { Task { await save() } })
            }
        }
    }

    private func save() async {
        let text = note.trimmingCharacters(in: .whitespacesAndNewlines)
        do {
            let saved = try await store.change { [event] in try await $0.setEventNote(event, text.isEmpty ? nil : text) }
            dismiss()
            router.show("Saved", undo: { await store.undo(saved.entry) })
        } catch {
            failure = MacWords.failure(error)
        }
    }
}

// MARK: New event, and editing one kept in Homefellow

struct MacEventEditorSheet: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    let initialDay: Day
    let editing: EventView?
    let appointment: AppointmentDraft?
    var onRemoved: ((RowID) -> Void)? = nil
    @State private var delivery = EventDelivery()

    @Environment(\.dismiss) private var dismiss
    @FocusState private var titleFocused: Bool
    @State private var draft = EventDraft()
    @State private var original: EventDraft?
    @State private var anotherDay = false
    @State private var askDiscard = false
    @State private var askRemove = false
    @State private var failure: String?
    @State private var saving = false
    /// The times the menus keep that aren't on a five-minute step (from an event being edited).
    @State private var oddStart: (hour: Int, minute: Int)?
    @State private var oddEnd: (hour: Int, minute: Int)?
    private var model: TodayModel { .shared }

    init(store: HomeStore, router: MacRouter, initialDay: Day, editing: EventView?, appointment: AppointmentDraft? = nil,
         onRemoved: ((RowID) -> Void)? = nil) {
        self.store = store
        self.router = router
        self.initialDay = initialDay
        self.editing = editing
        self.appointment = appointment
        self.onRemoved = onRemoved
    }

    private var dirty: Bool { original != nil && original != draft }

    var body: some View {
        let today = store.today
        return MacModalSheet(editing == nil ? "New event" : "Edit event", width: 580, scroll: .fits(MacSheetMetrics.editorScroll),
                             spacing: MacSpace.l, close: { cancel() }) {
            MacField("Title", text: $draft.title, prompt: "Dentist", style: .lead)
                .focused($titleFocused)

            // The Mac's columns form: ink 2 labels right-aligned in their column, one control family each.
            Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: MacSpace.s, verticalSpacing: MacSpace.m) {
                GridRow {
                    MacFormLabel("Day")
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        HStack(spacing: MacSpace.xs) {
                            ForEach(EventTimes.dayTaps(today: today), id: \.self) { d in
                                let words = d == today ? "Today" : d == today.adding(days: 1) ? "Tomorrow" : TodayWords.shortDay(d)
                                Button(words) { anotherDay = false; draft.day = d }
                                    .buttonStyle(.macCapsule(chosen: !anotherDay && draft.day == d))
                            }
                            Button("Another day") { anotherDay = true }
                                .buttonStyle(.macCapsule(chosen: anotherDay))
                        }
                        if anotherDay {
                            MacDayField("Day", date: dayBinding, zone: store.zone)
                        }
                    }
                }
                if !draft.allDay {
                    GridRow {
                        MacFormLabel("Starts")
                        HStack(spacing: MacSpace.s) {
                            timeMenu("Starts", value: draft.start, odd: oddStart) { picked in
                                draft.moveStart(to: picked)
                            }
                            Text("Ends").macText(.item).foregroundStyle(MacPalette.ink2)
                            timeMenu("Ends", value: draft.end, odd: oddEnd) { draft.end = $0 }
                        }
                    }
                    if draft.crossesMidnight, draft.extraDays == 0 {
                        GridRow {
                            Color.clear.gridCellUnsizedAxes([.horizontal, .vertical])
                            Text("Ends the next day.").macText(.small).foregroundStyle(MacPalette.ink2)
                        }
                    }
                }
                GridRow {
                    Color.clear.gridCellUnsizedAxes([.horizontal, .vertical])
                    HStack(spacing: MacSpace.xs) {
                        Toggle("All day", isOn: $draft.allDay).macSwitch()
                        Text("All day").macText(.item).foregroundStyle(MacPalette.ink)
                    }
                }
                if appointment == nil {
                    GridRow {
                        MacFormLabel("Repeats")
                        VStack(alignment: .leading, spacing: MacSpace.xxs) {
                            Picker("Repeats", selection: $draft.repeats) {
                                if draft.repeats == nil { Text("Choose").tag(EventRepeat?.none) }
                                ForEach(EventRepeat.allCases) { Text($0.rawValue).tag(EventRepeat?.some($0)) }
                            }
                            .macMenuBox()
                            // Why Save waits, said where it's chosen.
                            if draft.needsRepeatChoice(editing?.item) {
                                Text("Choose how it repeats").macText(.small).foregroundStyle(MacPalette.ink2)
                            }
                        }
                    }
                }
                GridRow(alignment: .top) {
                    // Level with the middle of the first row of faces.
                    MacFormLabel("Who's it for?", beside: MacFaceToggles.faceSide)
                    MacFaceToggles(selected: $draft.forWhom, store: store)
                }
                GridRow {
                    MacFormLabel("Place")
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        MacField("Place", text: $draft.place, prompt: "Optional")
                        Text(NewEventWhere.line(editing: editing != nil, writesTo: model.newEventsGo(store.household).writesTo,
                                                wanted: model.newEventsGo(store.household).wanted))
                            .macText(.small).foregroundStyle(MacPalette.ink2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        } foot: {
            // Remove set apart at the leading edge, in red, asking first; Cancel (Escape) and the sun (Return) trailing.
            MacSheetFoot(failure: failure) {
                if editing != nil {
                    Button("Remove event", role: .destructive) { askRemove = true }.buttonStyle(.macDestructive)
                }
            } cancel: {
                cancel()
            } main: {
                (editing == nil ? "Add to \(TodayWords.dayName(draft.day, today: today))" : "Save",
                 draft.missing(editing?.item) == nil && !saving,
                 { Task { await save() } })
            }
        }
        .confirmationDialog("Discard this event?", isPresented: $askDiscard, titleVisibility: .visible) {
            Button("Discard", role: .destructive) { dismiss() }
            Button("Keep editing", role: .cancel) {}
        }
        .confirmationDialog(RemoveWords.event(draft.title), isPresented: $askRemove, titleVisibility: .visible) {
            Button("Remove event", role: .destructive) { Task { await remove() } }
            Button("Cancel", role: .cancel) {}
        }
        .onAppear { if original == nil { fillIn(today) } }
    }

    private func timeMenu(_ label: String, value: (hour: Int, minute: Int), odd: (hour: Int, minute: Int)?, set: @escaping ((hour: Int, minute: Int)) -> Void) -> some View {
        Picker(label, selection: Binding(get: { value.hour * 60 + value.minute }, set: { set(($0 / 60, $0 % 60)) })) {
            ForEach(EventClock.steps(keeping: odd), id: \.self) { m in Text(EventClock.words(m)).tag(m) }
        }
        .monospacedDigit()
        .macMenuBox()
    }

    /// Cancel, close and Escape protect changes to dates and people too.
    private func cancel() {
        guard !saving else { return }
        if dirty { askDiscard = true } else { dismiss() }
    }

    private var dayBinding: Binding<Date> {
        Binding(get: { TodayDays.noon(draft.day, in: store.zone) },
                set: {
                    draft.day = Day($0, in: store.zone)
                    if EventTimes.dayTaps(today: store.today).contains(draft.day) { anotherDay = false }
                })
    }

    private func fillIn(_ today: Day) {
        draft = EventDraft(day: initialDay, now: WallTime(.now, in: store.zone), editing: editing?.item, appointment: appointment)
        original = draft
        anotherDay = !EventTimes.dayTaps(today: today).contains(draft.day)
        if case .at? = editing?.item.startTime { oddStart = draft.start }
        if case .at? = editing?.item.endTime { oddEnd = draft.end }
        if editing == nil { titleFocused = true }
    }

    private func save() async {
        guard !saving, !store.cannotChange,
              let submission = draft.submission(editing, appointment: appointment, delivery: &delivery) else { return }
        let today = store.today, day = draft.day
        saving = true
        defer { saving = false }
        do {
            let saved = try await store.change { try await submission.save($0) }
            if let added = saved.added {
                await store.calendars.finishWrites()
                dismiss()
                model.added(added, day: day)
                router.show("Added to \(TodayWords.dayName(day, today: today))", undo: { await store.undo(saved.entry) })
            } else {
                dismiss()
                router.show("Saved", undo: { await store.undo(saved.entry) })
            }
        } catch {
            // The sheet stays, with everything typed, and says what happened.
            failure = MacWords.failure(error)
        }
    }

    private func remove() async {
        guard let review = editing, !saving else { return }
        saving = true
        defer { saving = false }
        do {
            let saved = try await store.change { try await $0.removeOwnEvent(review.item.event, revision: review.editRevision) }
            dismiss()
            onRemoved?(review.item.event)
            router.show("Removed", undo: { await store.undo(saved.entry) })
        } catch {
            failure = MacWords.failure(error)
        }
    }
}

