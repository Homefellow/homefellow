import SwiftUI

// A to-do's sheet on a Mac (docs/app.md section 12; TodoSheetScreen.swift on the iPhone): a sheet to read, with
// Edit at the top right (the New to-do form, filled in). The title in Gloock (struck once a one-off is done); the
// timing as a sentence ("Every 8 weeks. Last done October 3, by Jo. Next: the week of November 23."), why it stopped,
// its note; a done one-off's line ("Done November 23, by Bea and Tom") with Not done after all; Who's doing it (a
// face, or Anyone: a menu, saved at once); What it's about (faces; the picker); for a repeating one Booked? (choose an
// event by week, or Add the appointment); the history; Private; "Added by Jo, November 23"; and at the foot Done
// (sun) with Done by… as its pull-down, Skip this time, Not needed and Remove to-do (in red) in More. Ticking one that
// books a repeating to-do asks "Is it on the calendar?". It follows changes from other devices as they come.

struct MacTodoDetailSheet: View {
    let todoID: RowID
    let store: HomeStore
    @Bindable var router: MacRouter
    /// What to show when the store can't read the to-do (the preview home has no sheets of its own).
    var standIn: TodoSheet? = nil
    /// Set when it's shown in the inspector or a popover: closes it there (else it's a sheet, and closes itself).
    var onClose: (() -> Void)? = nil
    /// Shown as a list's detail (All to-dos): no close of its own, the list's choice is what shows it.
    var inPane = false
    /// Shown in a popover from the row (below Large): its Edit and More at its top, as the window's toolbar isn't
    /// over it.
    var inPopover = false

    /// The inspector's pane is sliding out: its toolbar items go at once.
    @Environment(\.macPaneLeaving) private var paneLeaving
    @Environment(\.dismiss) private var dismissSheet
    private var inInspector: Bool { onClose != nil }
    /// A sheet or a popover: on the paper, with its own round buttons at its top trailing corner.
    private var modal: Bool { !inInspector || inPopover }
    private func dismiss() { if let onClose { onClose() } else { dismissSheet() } }
    @State private var sheet: TodoSheet?
    @State private var addedOn: Day?
    @State private var choosingAbout: TodoSheet?
    @State private var booking: AppointmentDraft?
    @State private var addingAppointment: AppointmentDraft?
    @State private var askOnCalendar: AppointmentDraft?
    /// "Choose it": the repeating to-do whose appointment is being chosen (not the one just ticked).
    @State private var choosingFor: AppointmentDraft?
    @State private var confirmStop = false
    @State private var confirmRemove = false
    @State private var removal: TodoSheet?
    @State private var choosingDoneBy: TodoSheet?
    @State private var editing = false
    private var model: TodayModel { .shared }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            MacSheetScroll(fitsUpTo: inPopover ? MacPoppedItem.scrollHeight : nil) {
                if let s = sheet { content(s) }
            }
            // In the inspector, who added it stands at the column's foot (as the event's provenance does).
            if inInspector && !inPopover, let s = sheet, let words = addedWords(s) {
                Text(words).macText(.small).foregroundStyle(MacPalette.ink2)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, inPane ? MacSplit.paneMargin : MacSpace.m)
                    .padding(.top, MacSpace.s)
                    .padding(.bottom, MacSpace.m)
            }
        }
        // A sheet's and a popover's own buttons, round at its top trailing corner as every modal's close is: Edit and
        // More where there's something to change, then (a sheet's) the close, which takes Escape.
        .overlay(alignment: .topTrailing) {
            if modal {
                HStack(spacing: MacSpace.xs) {
                    if let s = sheet, !store.cannotChange, !s.gone {
                        Button { if inPopover { handOff(.editTodo(s)) } else { editing = true } } label: { Image(systemName: "pencil") }
                            .help("Edit").accessibilityLabel("Edit")
                        Menu { moreItems(s) } label: { Image(systemName: "ellipsis") }
                            .menuStyle(.button)
                            .menuIndicator(.hidden)
                            .fixedSize()
                            .help("More").accessibilityLabel("More")
                    }
                    if !inInspector { MacModalClose(escapes: true) { dismiss() } }
                }
                .modifier(MacRoundActions(round: true))
                .padding(.top, MacModal.closeInset)
                .padding(.trailing, MacModal.closeInset)
            }
        }
        // In the inspector, Edit, More and the close are the window's toolbar's, over it.
        .toolbar {
            if inInspector && !inPopover && !inPane && !paneLeaving {
                ToolbarItemGroup(placement: .automatic) {
                    if let s = sheet, !store.cannotChange, !s.gone {
                        Button { editing = true } label: { Image(systemName: "pencil") }
                            .help("Edit").accessibilityLabel("Edit")
                        Menu { moreItems(s) } label: { Image(systemName: "ellipsis") }
                            .menuIndicator(.hidden).tint(.primary).help("More").accessibilityLabel("More")
                    }
                    MacInspectorClose { dismiss() }
                }
            }
        }
        .frame(width: inPopover ? MacPoppedItem.width : (inInspector ? nil : 520))
        .frame(maxHeight: inPopover ? MacPoppedItem.maxHeight : (inInspector ? nil : 640))
        .frame(maxWidth: inInspector && !inPopover ? .infinity : nil, maxHeight: inInspector && !inPopover ? .infinity : nil, alignment: .top)
        // A modal (a sheet, a popover) stands on the paper; the inspector is the window's own pane.
        .background(inPane ? Color.clear : modal ? MacPalette.paper : MacPalette.sheet)
        .task(id: store.revision) { await load() }
        // Read: the inspector's pane may slide in, already filled.
        .onChange(of: sheet != nil, initial: true) { _, has in if has, inInspector, !inPopover { router.paneReady(.todo(todoID)) } }
        .sheet(isPresented: $editing) {
            if let s = sheet { MacTodoEditorSheet(store: store, router: router, initialAbout: nil, editing: s) { dismiss() } }
        }
        .sheet(item: $addingAppointment) { draft in
            MacAppointmentForm(draft: draft, store: store, router: router)
        }
        .sheet(item: $choosingFor, onDismiss: { if addingAppointment == nil { dismiss() } }) { draft in
            // The repeating one's week of events, booking that to-do; Add the appointment adds and books it.
            VStack(alignment: .leading, spacing: 0) {
                MacBookingList(draft: draft, store: store, router: router) { choosingFor = nil } addAppointment: {
                    addingAppointment = draft
                    choosingFor = nil
                }
                MacSheetFoot(cancel: { choosingFor = nil }) { nil }
            }
            .macModal(width: MacBookingList.width)
        }
        .confirmationDialog(RemoveWords.todo(removal?.title ?? ""), isPresented: $confirmRemove, titleVisibility: .visible) {
            Button("Remove", role: .destructive) { if let removal { remove(removal) } }
            Button("Cancel", role: .cancel) {}
        }
        .confirmationDialog(StopWords.question(sheet?.title ?? ""), isPresented: $confirmStop, titleVisibility: .visible) {
            Button("Stop it", role: .destructive) { act { await model.notNeeded($0, store: store, router: router) } }
            Button("Cancel", role: .cancel) {}
        }
        .confirmationDialog("Is it on the calendar?", isPresented: Binding(get: { askOnCalendar != nil }, set: { if !$0 { askOnCalendar = nil } }),
                            titleVisibility: .visible, presenting: askOnCalendar) { target in
            Button("Choose it") { choosingFor = target }
            Button("Add it") { addingAppointment = target }
            Button("Not yet", role: .cancel) { dismiss() }
        }
    }

    private func load() async {
        await model.load(store)
        // What was shown stays if a read fails, so an open Edit keeps what's typed.
        // The preview home reads no to-do's sheet: the one handed in, else (a to-do opened by a click there) one made
        // from Today's row, so the inspector and the popover aren't blank.
        if let read = try? await store.read({ [today = store.today, todoID] in try await $0.todo(todoID, today: today) }) { sheet = read }
        // A stand-in for another to-do (one handed in for an earlier click) is never shown for this one.
        else if sheet == nil { sheet = standIn.flatMap { $0.id == todoID ? $0 : nil } ?? MacAllTodosView.standIn(todoID, store: store) }
        if addedOn == nil, let set = try? await store.read({ [todoID] in try await $0.whoSet(table: "todo", row: todoID, column: "gone") }) ?? nil {
            addedOn = set.on
        }
    }

    /// "Added by Jonah, November 23", when the store knows who.
    private func addedWords(_ s: TodoSheet) -> String? {
        guard let by = store.entity(s.addedBy)?.name else { return nil }
        return "Added by \(by)" + (addedOn.map { ", \(TodayWords.monthDay($0))" } ?? "")
    }

    @ViewBuilder
    private func content(_ s: TodoSheet) -> some View {
        let today = store.today
        let child = store.cannotChange
        let person: (RowID?) -> String? = { store.entity($0)?.name }
        VStack(alignment: .leading, spacing: MacSpace.l) {
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                // Gloock in a sheet and in a split's pane (All to-dos, as a list's or a household's name there); Onest
                // Lead in the inspector (the window's one Gloock is elsewhere). In the pane, Edit and More stand at the
                // head's trailing end, where every pane's controls do: under the window's toolbar band.
                HStack(alignment: .top, spacing: MacSpace.s) {
                    Text(s.title ?? "").macText(inInspector && !inPane ? .lead : .title).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                        .strikethrough(s.due?.done == true && s.due?.repeats == false, color: MacPalette.ink)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(minHeight: inPane ? MacSplit.paneHead : nil, alignment: .leading)
                        // A sheet's or a popover's round buttons stand beside it: its words never run under them.
                        .padding(.trailing, modal ? 3 * MacModal.closeSide + 2 * MacSpace.xs : 0)
                    if inPane, !store.cannotChange, !s.gone {
                        Spacer(minLength: MacSpace.xs)
                        HStack(spacing: MacSpace.xs) {
                            Button { editing = true } label: { Image(systemName: "pencil") }
                                .buttonStyle(.macHeaderSymbol(onCard: true))
                                .help("Edit").accessibilityLabel("Edit")
                            Menu { moreItems(s) } label: { Image(systemName: "ellipsis") }
                                .menuStyle(.button)
                                .buttonStyle(.macHeaderSymbol(onCard: true))
                                .menuIndicator(.hidden)
                                .fixedSize()
                                .help("More").accessibilityLabel("More")
                        }
                        .padding(.top, (MacSplit.paneHead - MacHeaderControl.height) / 2)
                    }
                }
                Text(TodoWords.sentence(s, today: today, name: model.name, person: person))
                    .macText(.body).foregroundStyle(MacPalette.ink).monospacedDigit().fixedSize(horizontal: false, vertical: true)
                if let why = s.due?.stopped { Text(TodoWords.stopped(why) + ".").macText(.body).foregroundStyle(MacPalette.ink2) }
                if let note = s.note, !note.isEmpty { Text(note).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true) }
            }

            // Done, directly under what it is: the sun with Done by… attached as its pull-down.
            foot(s)

            // A done one-off leads with its done line and Not done after all; it has no Done button.
            if let line = DoneLine.line(s, person: person) {
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    Label { Text(line).macText(.item).foregroundStyle(MacPalette.ink) } icon: {
                        Image(systemName: "checkmark.circle.fill").foregroundStyle(MacPalette.ink)
                    }
                    if !child, Untick.offered(s) {
                        Button(Untick.words(s)) { Task { await model.untick(s, store: store, router: router) } }.buttonStyle(.macCapsule)
                    }
                }
            }

            labelled("Who's doing it") {
                Menu {
                    Button("Anyone") { setWho(nil) }
                    ForEach(store.lists.people) { p in Button(p.name) { setWho(p.id) } }
                } label: {
                    MacFacesLine(ids: s.who.map { [$0] } ?? [], none: "Anyone", store: store)
                }
                .menuStyle(.button)
                .buttonStyle(.plain)
                .fixedSize()
                .macHover(.row(bleed: MacSpace.xxs, vertical: 2, radius: 6))
                .disabled(child)
                .accessibilityLabel("Who's doing it: " + (store.entity(s.who)?.name ?? "Anyone"))
            }

            labelled("What it's about") {
                Button { choosingAbout = s } label: { row { MacFacesLine(ids: s.about, none: "Nothing yet", store: store) } }
                    .buttonStyle(.macRowHover)
                    .disabled(child)
                    .popover(item: $choosingAbout, arrowEdge: .trailing) { s in
                        MacForWhomPicker(title: "What's it about?", chosen: Set(s.about), store: store) { picked in
                            choosingAbout = nil
                            guard picked != Set(s.about) else { return }
                            Task { await model.save(store, router, note: "Saved", entry: { $0.entry }) { try await $0.changeTodo(s.id, TodoChange(revision: s.editRevision, about: picked.sorted())) } }
                        }
                    }
            }

            if s.timing.repeats {
                labelled("Booked?") {
                    Button { booking = AppointmentDraft(s) } label: {
                        row {
                            BookingLabel(sheet: s, store: store)
                                .id("\(s.appointment ?? "")|\(store.accessGeneration)|\(store.revision)")
                        }
                    }
                    .buttonStyle(.macRowHover)
                    .disabled(child)
                    .popover(item: $booking, arrowEdge: .trailing) { draft in
                        MacBookingList(draft: draft, store: store, router: router) { booking = nil } addAppointment: {
                            booking = nil
                            if inPopover { handOff(.appointment(draft)) } else { addingAppointment = draft }
                        }
                    }
                }
            }

            if !DoneLine.history(s).isEmpty {
                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    ForEach(DoneLine.history(s)) { t in
                        Text(TodoWords.history(t, person: person)).macText(.body).foregroundStyle(MacPalette.ink2).monospacedDigit()
                    }
                }
            }

            if !child, !s.gone {
                MacSwitchRow("Private", footnote: "Never shown on a family screen.", isOn: Binding(get: { s.isPrivateTodo }, set: { setPrivate($0) }))
            } else if s.isPrivateTodo {
                Label("Private \u{2014} never shown on a family screen", systemImage: "lock.fill").macText(.small).foregroundStyle(MacPalette.ink2)
            }

            // Who asked for it, and when: "Added by Jonah, November 23" (in the inspector, at its foot).
            if !(inInspector && !inPopover), let words = addedWords(s) {
                Text(words).macText(.small).foregroundStyle(MacPalette.ink2)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, inPane ? MacSplit.paneMargin : inInspector ? MacSpace.m : MacSpace.l)
        // A modal's title stands on its round buttons' centre line.
        .padding(.top, inPane ? MacSplit.paneTop : modal ? MacModal.closeInset + 1 : MacSpace.s)
        .padding(.bottom, inInspector ? MacSpace.xl : MacSpace.l)
    }

    /// Skip this time and Not needed, then Remove to-do last in red.
    @ViewBuilder
    private func moreItems(_ s: TodoSheet) -> some View {
        if !store.cannotChange, s.status != "not_needed", let due = s.due, due.open, !due.done || due.repeats {
            if due.repeats { Button("Skip this time") { act { await model.skip($0, store: store, router: router) } } }
            Button("Not needed") {
                if !due.repeats {
                    act { await model.notNeeded($0, store: store, router: router) }
                } else if inPopover {
                    ask(StopWords.question(s.title ?? ""), [.init(words: "Stop it", role: .destructive) { [model, store, router] in
                        Task { await model.notNeeded(due, store: store, router: router) }
                    }])
                } else {
                    confirmStop = true
                }
            }
        }
        if !store.cannotChange, !s.gone {
            Divider()
            Button("Remove to-do", role: .destructive) {
                if !s.timing.repeats {
                    remove(s)
                } else if inPopover {
                    ask(RemoveWords.todo(s.title ?? ""), [.init(words: "Remove", role: .destructive) { [model, store, router] in
                        Task { await model.save(store, router, note: "Removed", entry: { $0.entry }) { try await $0.removeTodo(s) } }
                    }])
                } else {
                    removal = s
                    confirmRemove = true
                }
            }
        }
    }

    @ViewBuilder
    private func foot(_ s: TodoSheet) -> some View {
        let child = store.cannotChange
        // Done is the sun with Done by… as its attached pull-down; Skip this time, Not needed and Remove to-do are in
        // the More menu, which a sheet shows beside Done and the inspector at its top.
        HStack(alignment: .center, spacing: MacSpace.s) {
            // Already done: who did it can still be changed (it changes who; it doesn't add a second line).
            if !child, !s.timing.repeats, s.due?.done == true {
                doneByButton("Done by someone else\u{2026}", s)
            }
            if !child, s.status != "not_needed", let due = s.due, due.open, !due.done || due.repeats {
                MacSunSplitButton("Done", menuHelp: "Done by…", showsMenu: !store.lists.people.isEmpty) {
                    done(by: nil)
                } menu: {
                    Section("Done by") {
                        ForEach(DoneLine.people(store.lists.people, me: store.me)) { p in Button(p.name) { done(by: p.id) } }
                    }
                }
                .keyboardShortcut(.defaultAction)
                .contextMenu { MacDoneByMenu(store: store) { done(by: $0) } }
            }
            // A repeating one's latest tick or skip is taken back here (the done line above is only a one-off's).
            if !child, s.timing.repeats, Untick.offered(s) {
                Button(Untick.words(s)) { Task { await model.untick(s, store: store, router: router) } }.buttonStyle(.macPush)
            }
            Spacer(minLength: 0)
        }
        .frame(maxWidth: .infinity)
    }

    private func doneByButton(_ words: String, _ s: TodoSheet) -> some View {
        Button { choosingDoneBy = s } label: { Label(words, systemImage: "person.crop.circle.badge.checkmark") }
            .buttonStyle(.macPush)
            .popover(item: $choosingDoneBy, arrowEdge: .bottom) { review in
                MacDoneByList(store: store) { who in
                    choosingDoneBy = nil
                    Task { await model.changeWho(review, to: who, store: store, router: router) }
                }
            }
    }

    private func labelled<C: View>(_ heading: String, @ViewBuilder _ content: () -> C) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            MacFormHeading(heading)
            content()
        }
    }

    private func row<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        HStack {
            content()
            Spacer(minLength: 0)
            if !store.cannotChange { Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3) }
        }
        .frame(minHeight: 36)
        .contentShape(Rectangle())
    }

    // MARK: Changing it

    private func setWho(_ who: RowID?) {
        guard let sheet else { return }
        Task { await model.save(store, router, note: "Saved", entry: { $0.entry }) { try await $0.changeTodo(sheet.id, TodoChange(who: who.map { .set($0) } ?? .clear, revision: sheet.editRevision)) } }
    }

    private func setPrivate(_ isPrivate: Bool) {
        guard let sheet else { return }
        Task { await model.save(store, router, note: "Saved", entry: { $0.entry }) { try await $0.changeTodo(sheet.id, TodoChange(revision: sheet.editRevision, isPrivate: isPrivate)) } }
    }

    // A popover can't hold a sheet or an alert: there, the popover closes and the window shows it.

    private func handOff(_ next: MacSheet) {
        router.popped = nil
        router.activeSheet = next
    }

    private func ask(_ title: String, _ answers: [MacWindowQuestion.Answer]) {
        router.popped = nil
        let cancels = answers.contains { $0.role == .cancel }
        router.question = MacWindowQuestion(title: title, answers: answers + (cancels ? [] : [.init(words: "Cancel", role: .cancel) {}]))
    }

    /// Runs an action on this to-do as it stands today, then closes the sheet.
    private func act(_ action: @escaping (DueTodo) async -> Void) {
        guard let due = sheet?.due else { return }
        Task {
            await action(due)
            dismiss()
        }
    }

    private func remove(_ reviewed: TodoSheet) {
        Task {
            if await model.save(store, router, note: "Removed", entry: { $0.entry }, { try await $0.removeTodo(reviewed) }) != nil {
                dismiss()
            }
        }
    }

    private func done(by: RowID?) {
        guard let s = sheet, let due = s.due else { return }
        Task {
            guard await model.done(due, by: by, store: store, router: router) else { return }
            if let id = Booking.target(s, repeats: { model.sheets[$0]?.timing.repeats == true }),
               let target = AppointmentDraft(model.sheets[id]) {
                if inPopover {
                    // Asked by the window, the popover gone: Choose it and Add it open their sheets there.
                    ask("Is it on the calendar?", [
                        .init(words: "Choose it") { [router] in router.activeSheet = .chooseBooking(target) },
                        .init(words: "Add it") { [router] in router.activeSheet = .appointment(target) },
                        .init(words: "Not yet", role: .cancel) {},
                    ])
                } else {
                    askOnCalendar = target
                }
            } else {
                dismiss()
            }
        }
    }
}

/// Browse from the due week. Choosing an event books it, with Undo.
struct MacBookingList: View {
    let draft: AppointmentDraft
    let store: HomeStore
    let router: MacRouter
    let close: () -> Void
    let addAppointment: () -> Void
    @State private var issue: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text("Booked?").macText(.heading).foregroundStyle(MacPalette.ink).padding(.bottom, MacSpace.xxs)
            MacHairline()
            ScrollView {
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    BookingWeek(draft: draft, store: store) { item in
                        Button { Task { await book(item) } } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(item.title ?? "").macText(.item).foregroundStyle(MacPalette.ink)
                                Text(TodayWords.when(item)).macText(.body).foregroundStyle(MacPalette.ink2).monospacedDigit()
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.macRowHover)
                        .macRow()
                    }
                }
                .padding(.vertical, MacSpace.xs)
            }
            .scrollBounceBehavior(.basedOnSize)
            .frame(idealHeight: 230, maxHeight: 320)
            if let issue { Text(issue).macText(.small).foregroundStyle(MacPalette.ink2) }
            Button(action: addAppointment) {
                Label("Add the appointment", systemImage: "plus").macText(.item).foregroundStyle(MacPalette.ink)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.macRowHover)
            .macRow()
        }
        .padding(MacSpace.m)
        .frame(width: Self.width)
        .macPopoverPaper()
    }

    static let width: CGFloat = 340

    private func book(_ item: AgendaItem) async {
        do {
            let saved = try await store.change { try await $0.tieAppointment(draft.booking, event: item) }
            close()
            router.show(TodayWords.booked(item), undo: { await store.undo(saved.entry) })
        } catch {
            issue = MacWords.failure(error)
        }
    }
}

/// "Done by": everyone in the household, the person at this Mac first, with their faces.
struct MacDoneByList: View {
    let store: HomeStore
    let pick: (RowID) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text("Done by").macText(.heading).foregroundStyle(MacPalette.ink).padding(.bottom, MacSpace.xs)
            MacHairline()
            ForEach(DoneLine.people(store.lists.people, me: store.me)) { p in
                Button { pick(p.id) } label: {
                    HStack(spacing: MacSpace.s) {
                        MacAvatarView(store: store, id: p.id, name: p.name, picture: p.picture, size: 28)
                        Text(p.name).macText(.item).foregroundStyle(MacPalette.ink)
                        Spacer(minLength: 0)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
                .macRow()
            }
        }
        .padding(MacSpace.m)
        .frame(width: 260)
        .macPopoverPaper()
    }
}

/// New event for a repeating to-do's appointment: its title and what it's about filled in, on the week it's due;
/// once added, it's booked ("Booked" with Undo).
struct MacAppointmentForm: View {
    let draft: AppointmentDraft
    let store: HomeStore
    let router: MacRouter

    var body: some View {
        MacEventEditorSheet(store: store, router: router, initialDay: draft.day(today: store.today),
                            editing: nil, appointment: draft)
    }
}
