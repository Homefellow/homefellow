import SwiftUI

// docs/app.md section 12, "A to-do's sheet": the title in Gloock; the timing as a sentence ("Every 8 weeks. Last
// done October 3, by Jo. Next: the week of November 23."); Who's doing it (a face, or "Anyone"); What it's about;
// for a repeating one, Booked? ("Not booked yet", tapped to choose an appointment by week or Add
// the appointment; once booked "Booked: Wednesday, December 2, 10 am"); the history. Done (sun, with Done by… as
// its menu) sits right under the title and its line; Skip this time, Not needed and Remove are in the bar's More. When a to-do that books a repeating one is ticked, the sheet asks "Is it on
// the calendar?" with Choose it, Add it and Not yet. Done on someone's behalf: Done's menu (and a long press on
// Done). Edit (the New to-do form, filled in) at the top; Not done after all once it has a tick or a skip to take
// back.

/// The phone's to-do sheet opens as tall as its content (plus its bar), from the medium height up; checked in
/// Tests/PolishLayoutTests.swift.
enum TodoSheetFit {
    /// The bar and the grabber above the content.
    static let bar: CGFloat = 72

    static func fitted(content: CGFloat) -> PresentationDetent? {
        content > 0 ? .height((content + bar).rounded()) : nil
    }

    static func detents(content: CGFloat) -> Set<PresentationDetent> {
        fitted(content: content).map { [$0, .large] } ?? [.medium, .large]
    }
}

struct TodoSheetScreen: View {
    let todo: RowID
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var systemDismiss
    /// In the iPad's inspector (App/WideShell.swift): closing it shuts the inspector.
    @Environment(\.inInspector) private var inInspector
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var sheet: TodoSheet?
    @State private var choosingAbout: TodoSheet?
    @State private var booking: AppointmentDraft?
    @State private var addingAppointment: AppointmentDraft?
    @State private var askOnCalendar: AppointmentDraft?
    @State private var confirmStop = false
    @State private var editing = false
    @State private var confirmRemove = false
    @State private var removal: TodoSheet?
    @State private var choosingDoneBy: TodoSheet?
    /// The day it was added, from who set it first.
    @State private var addedOn: Day?
    /// What it holds, and the height shown between the bar and the foot (TodoSheetFit; the inspector's foot).
    @State private var contentHeight: CGFloat = 0
    @State private var detent: PresentationDetent = .medium
    private var model: TodayModel { .shared }

    /// Closes the sheet, or the inspector it's shown in.
    private func dismiss() {
        if inInspector { router.closeBeside() } else { systemDismiss() }
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                if let sheet {
                    content(sheet)
                        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { contentHeight = $0 }
                }
            }
            // In the iPad's inspector "Added by" stands at the inspector's foot, whatever its height; the rest
            // scrolls above it.
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if inInspector, let sheet, let line = addedLine(sheet) {
                    Text(line).hfText(.small).foregroundStyle(Palette.ink2)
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
                        Button("Close", systemImage: "xmark") { dismiss() }
                    }
                }
                if let sheet, !store.cannotChange, !sheet.gone {
                    ToolbarItem(placement: .topBarTrailing) { Button("Edit") { editing = true } }
                    // Skip this time, Not needed and Remove to-do (red, last), on the phone as in the inspector.
                    ToolbarItem(placement: .topBarTrailing) { moreMenu(sheet) }
                }
            }
        }
        .sheet(isPresented: $editing) {
            if let sheet { NewTodoSheet(editing: sheet) }
        }
        .confirmationDialog(RemoveWords.todo(removal?.title ?? ""), isPresented: $confirmRemove, titleVisibility: .visible) {
            Button("Remove", role: .destructive) { if let removal { remove(removal) } }
            Button("Cancel", role: .cancel) {}
        }
        .sheet(item: $choosingDoneBy) { review in
            DoneBySheet { who in
                Task { await model.changeWho(review, to: who, store: store, router: router) }
            }
        }
        // On the phone it opens as tall as what it holds (never a full-height sheet holding a half-height page), and
        // pulls up to full height; once read, the fitted height is chosen (TodoSheetFit).
        .presentationDetents(TodoSheetFit.detents(content: contentHeight), selection: $detent)
        .onChange(of: TodoSheetFit.fitted(content: contentHeight)) { _, fit in if let fit { detent = fit } }
        .presentationDragIndicator(.visible)
        .task(id: store.revision) {
            await model.load(store)
            // A round of keeping in step re-reads it; what was shown stays if a read fails, so an open Edit keeps
            // what's typed.
            if let read = try? await store.read({ [today = store.today] in try await $0.todo(todo, today: today) }) { sheet = read }
            if addedOn == nil, let set = try? await store.read({ [todo] in try await $0.whoSet(table: "todo", row: todo, column: "gone") }) ?? nil {
                addedOn = set.on
            }
            if TodayLook.openBooking { TodayLook.openBooking = false; booking = AppointmentDraft(sheet) }
        }
        .sheet(item: $choosingAbout) { sheet in
            ForWhomPicker(title: "What's it about?", chosen: Set(sheet.about)) { picked in
                Task { await model.save(store, router, note: "Saved", entry: { $0.entry }) { try await $0.changeTodo(sheet.id, TodoChange(revision: sheet.editRevision, about: picked.sorted())) } }
            }
        }
        .sheet(item: $booking) { draft in
            BookingSheet(draft: draft) { addingAppointment = draft }
        }
        .sheet(item: $addingAppointment) { draft in
            NewEventSheet(day: draft.day(today: store.today), appointment: draft)
        }
        .confirmationDialog("Is it on the calendar?", isPresented: Binding(get: { askOnCalendar != nil }, set: { if !$0 { askOnCalendar = nil } }),
                            titleVisibility: .visible, presenting: askOnCalendar) { target in
            Button("Choose it") { booking = target }
            Button("Add it") { addingAppointment = target }
            Button("Not yet", role: .cancel) { dismiss() }
        }
        .confirmationDialog(StopWords.question(sheet?.title ?? ""), isPresented: $confirmStop, titleVisibility: .visible) {
            Button("Stop it", role: .destructive) { act { await model.notNeeded($0, store: store, router: router) } }
            Button("Cancel", role: .cancel) {}
        }
    }

    @ViewBuilder
    private func content(_ s: TodoSheet) -> some View {
        let today = store.today
        let child = store.cannotChange
        VStack(alignment: .leading, spacing: Space.l) {
            VStack(alignment: .leading, spacing: Space.xs) {
                Text(s.title ?? "").hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                    .strikethrough(s.due?.done == true && s.due?.repeats == false, color: Palette.ink)
                Text(TodoWords.sentence(s, today: today, name: model.name, person: { store.entity($0)?.name }))
                    .hfText(.body).foregroundStyle(Palette.ink)
                if let why = s.due?.stopped { Text(TodoWords.stopped(why) + ".").hfText(.body).foregroundStyle(Palette.ink2) }
                if let note = s.note, !note.isEmpty { Text(note).hfText(.body).foregroundStyle(Palette.ink2) }
            }

            // Done, the one main action, right under the title and its line: the sun, with Done by… as its menu.
            if !child, s.status != "not_needed", let due = s.due, due.open, !due.done || due.repeats {
                DoneSplitButton(people: !store.lists.people.isEmpty, done: { done(by: nil) }, doneBy: { done(by: $0) })
            }

            // A done one-off leads with its done line and "Not done after all"; it has no Done button.
            if let line = DoneLine.line(s, person: { store.entity($0)?.name }) {
                VStack(alignment: .leading, spacing: Space.xs) {
                    Label { Text(line).hfText(.item).foregroundStyle(Palette.ink) } icon: {
                        Image(systemName: "checkmark.circle.fill").foregroundStyle(Palette.ink)
                    }
                    if !child, Untick.offered(s) {
                        Button(Untick.words(s)) { Task { await model.untick(s, store: store, router: router) } }
                            .borderedCapsule()
                    }
                }
            }

            labelled("Who's doing it") {
                Menu {
                    Button("Anyone") { setWho(nil) }
                    ForEach(store.lists.people) { p in Button(p.name) { setWho(p.id) } }
                } label: {
                    row { FacesLine(ids: s.who.map { [$0] } ?? [], none: "Anyone") }
                }
                .disabled(child)
                .accessibilityLabel("Who's doing it: " + (store.entity(s.who)?.name ?? "Anyone"))
            }

            labelled("What it's about") {
                Button { choosingAbout = s } label: { row { FacesLine(ids: s.about, none: "Nothing yet") } }
                    .buttonStyle(.padRow)
                    .disabled(child)
            }

            if s.timing.repeats {
                labelled("Booked?") {
                    Button { booking = AppointmentDraft(s) } label: {
                        row {
                            BookingLabel(sheet: s, store: store)
                                .id("\(s.appointment ?? "")|\(store.accessGeneration)|\(store.revision)")
                        }
                    }
                    .buttonStyle(.padRow)
                    .disabled(child)
                }
            }

            if !DoneLine.history(s).isEmpty {
                VStack(alignment: .leading, spacing: Space.xxs) {
                    ForEach(DoneLine.history(s)) { t in
                        Text(TodoWords.history(t, person: { store.entity($0)?.name })).hfText(.body).foregroundStyle(Palette.ink2)
                    }
                }
            }

            if !child, !s.gone {
                Toggle(isOn: Binding(get: { s.isPrivateTodo }, set: { setPrivate($0) })) {
                    VStack(alignment: .leading, spacing: 2) {
                        // No glyph: the label and its line share the rows' left edge.
                        Text("Private").hfText(.item).foregroundStyle(Palette.ink)
                        Text("Never shown on a family screen.").hfText(.small).foregroundStyle(Palette.ink2)
                    }
                }
                .tint(Palette.ink)
                .padding(.vertical, Space.xxs)
            } else if s.isPrivateTodo {
                Label("Private — never shown on a family screen", systemImage: "lock.fill")
                    .hfText(.small).foregroundStyle(Palette.ink2)
            }

            // Who asked for it, and when: "Added by Jonah, November 23". In the inspector, pinned at its foot (body).
            if !inInspector, let line = addedLine(s) {
                Text(line).hfText(.small).foregroundStyle(Palette.ink2)
            }

            // Already done: who did it can still be changed (it changes who, it doesn't add a second line).
            if !child, !s.timing.repeats, s.due?.done == true {
                Button { choosingDoneBy = s } label: {
                    Label("Done by someone else\u{2026}", systemImage: "person.crop.circle.badge.checkmark")
                }
                .borderedCapsule()
                .frame(maxWidth: .infinity)
            }

            // A repeating one's latest tick or skip is taken back here (its done line, above, is only a one-off's).
            if !child, s.timing.repeats, Untick.offered(s) {
                Button(Untick.words(s)) {
                    Task { await model.untick(s, store: store, router: router) }
                }
                .borderedCapsule()
                .frame(maxWidth: .infinity)
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .sideMargins()
        .padding(.top, Space.l)
        .padding(.bottom, Space.xxl)
    }

    /// "Added by Jonah, November 23", once who added it is known.
    private func addedLine(_ s: TodoSheet) -> String? {
        guard let by = store.entity(s.addedBy)?.name else { return nil }
        return "Added by \(by)" + (addedOn.map { ", \(Wording.monthDay($0))" } ?? "")
    }

    /// The inspector's More: Skip this time (a repeating one), Not needed, then Remove to-do last, in red.
    private func moreMenu(_ s: TodoSheet) -> some View {
        Menu {
            if s.status != "not_needed", let due = s.due, due.open, !due.done || due.repeats {
                if due.repeats { Button("Skip this time", systemImage: "arrow.uturn.forward") { act { await model.skip($0, store: store, router: router) } } }
                Button("Not needed", systemImage: "xmark") {
                    if due.repeats { confirmStop = true } else { act { await model.notNeeded($0, store: store, router: router) } }
                }
                Divider()
            }
            Button("Remove to-do", systemImage: "trash", role: .destructive) {
                if s.timing.repeats { removal = s; confirmRemove = true } else { remove(s) }
            }
        } label: {
            Image(systemName: "ellipsis")
        }
        .accessibilityLabel("More")
    }

    /// A labelled part of the sheet: its heading and what it holds.
    /// A fact of the to-do. On the phone, a heading over a hairline with its row under it (as the event's sheet
    /// has); in the iPad's inspector, a label and value row (the label in ink 2 on the left) over a hairline, so the
    /// facts read as one table rather than a stack of bold headings over single rows.
    @ViewBuilder
    private func labelled<C: View>(_ heading: String, @ViewBuilder _ content: () -> C) -> some View {
        if inInspector && !typeSize.isAccessibilitySize {
            VStack(alignment: .leading, spacing: 0) {
                HStack(alignment: .center, spacing: Space.s) {
                    Text(heading).hfText(.body).foregroundStyle(Palette.ink2)
                        .frame(width: TodoInspector.labelWidth, alignment: .leading)
                        .accessibilityAddTraits(.isHeader)
                    content()
                }
                Hairline()
            }
        } else {
            VStack(alignment: .leading, spacing: 0) {
                Text(heading).hfText(.heading).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                    .padding(.bottom, Space.xs)
                Hairline()
                content().padding(.top, Space.xxs)
            }
        }
    }

    private func row<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        HStack {
            content()
            Spacer(minLength: 0)
            if !store.cannotChange { Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3) }
        }
        .frame(minHeight: Space.tapTarget)
        .contentShape(Rectangle())
    }

    // MARK: Changing it

    private func setWho(_ who: RowID?) {
        guard let sheet else { return }
        Haptics.selection()
        Task { await model.save(store, router, note: "Saved", entry: { $0.entry }) { try await $0.changeTodo(sheet.id, TodoChange(who: who.map { .set($0) } ?? .clear, revision: sheet.editRevision)) } }
    }

    private func setPrivate(_ isPrivate: Bool) {
        guard let sheet else { return }
        Haptics.selection()
        Task { await model.save(store, router, note: "Saved", entry: { $0.entry }) { try await $0.changeTodo(sheet.id, TodoChange(revision: sheet.editRevision, isPrivate: isPrivate)) } }
    }

    /// Runs an action on this to-do as it stands today, then closes the sheet.
    private func act(_ action: @escaping (DueTodo) async -> Void) {
        guard let due = sheet?.due else { return }
        Task {
            await action(due)
            dismiss()
        }
    }

    /// Removes it (one added by mistake, or no longer wanted at all): "Removed", with Undo.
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
                askOnCalendar = target
            } else {
                dismiss()
            }
        }
    }

}

/// Browse from the due week, or add a new appointment.
struct BookingSheet: View {
    let draft: AppointmentDraft
    let addAppointment: () -> Void
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var issue: String?

    var body: some View {
        NavigationStack {
            List {
                Section {
                    BookingWeek(draft: draft, store: store) { item in
                        Button { Task { await book(item) } } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(item.title ?? "").hfText(.item).foregroundStyle(Palette.ink)
                                Text(TodayWords.when(item)).hfText(.body).foregroundStyle(Palette.ink2)
                            }
                            .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                    }
                    Button {
                        dismiss()
                        addAppointment()
                    } label: {
                        Label("Add the appointment", systemImage: "plus").hfText(.item).foregroundStyle(Palette.ink)
                            .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                            .contentShape(Rectangle())
                    }
                    if let issue { Text(issue).foregroundStyle(.secondary) }
                }
                .listRowBackground(Palette.row)
            }
            .personalForm()
            .navigationTitle("Booked?")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }

    private func book(_ item: AgendaItem) async {
        do {
            let saved = try await store.change { try await $0.tieAppointment(draft.booking, event: item) }
            dismiss()
            router.show(TodayWords.booked(item), undo: { await store.undo(saved.entry) })
        } catch {
            issue = TodayModel.failure(error)
        }
    }
}

/// "Done by": the household's people other than this phone's, as rows with their faces; a tap records it as theirs.
struct DoneBySheet: View {
    let pick: (RowID) -> Void
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                ForEach(DoneLine.people(store.lists.people, me: store.me)) { p in
                    Button {
                        dismiss()
                        pick(p.id)
                    } label: {
                        HStack(spacing: Space.s) {
                            PictureView(picture: p.picture, name: p.name, id: p.id, size: .row)
                            Text(p.name).hfText(.item).foregroundStyle(Palette.ink)
                            Spacer(minLength: 0)
                        }
                        .frame(minHeight: Space.tapTarget)
                        .contentShape(Rectangle())
                    }
                    .listRowBackground(Palette.row)
                }
            }
            .personalForm()
            .navigationTitle("Done by")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
        }
        .presentationDetents([.medium])
        .presentationDragIndicator(.visible)
    }
}

/// A to-do's Done: a sun split button the size of its words (docs/app.md, A to-do's sheet, 3), on the content's
/// leading edge, with a menu at its trailing end for Done by someone else. One control, so Done by… never stacks
/// under it.
struct DoneSplitButton: View {
    /// Whether there's anyone to say did it.
    let people: Bool
    let done: () -> Void
    let doneBy: (RowID) -> Void

    var body: some View {
        HStack(spacing: 0) {
            Button(action: done) {
                Text("Done").font(.onest(17, .semibold, follows: .body)).foregroundStyle(Palette.fixedInk)
                    .padding(.leading, Space.l)
                    .padding(.trailing, people ? Space.m : Space.l)
                    .frame(minHeight: 48)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.padRow)
            if people {
                Rectangle().fill(Palette.fixedInk.opacity(0.18)).frame(width: 1, height: 28).accessibilityHidden(true)
                Menu {
                    DoneByMenuItems(action: doneBy)
                } label: {
                    Image(systemName: "chevron.down").font(.system(size: 15, weight: .semibold)).foregroundStyle(Palette.fixedInk)
                        .frame(width: 48, height: 48)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel("Done by")
            }
        }
        .background(Capsule().fill(SunUse.mainButton.colour))
        .fixedSize()
        .frame(maxWidth: .infinity, alignment: .leading)
        .contextMenu { if people { DoneByMenu(action: doneBy) } }
    }
}

/// Everyone in the household as Done by's choices, the person holding the phone first.
struct DoneByMenuItems: View {
    let action: (RowID) -> Void
    @Environment(HomeStore.self) private var store

    var body: some View {
        Section("Done by") {
            ForEach(DoneLine.people(store.lists.people, me: store.me)) { p in Button(p.name) { action(p.id) } }
        }
    }
}

/// The to-do's facts in the iPad's inspector.
enum TodoInspector {
    /// The labels' column ("Who's doing it").
    static let labelWidth: CGFloat = 112
}
