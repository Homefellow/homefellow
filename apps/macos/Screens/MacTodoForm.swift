import SwiftUI

// New to-do on a Mac (docs/app.md section 12, "Adding a to-do"; NewTodoSheet.swift on the iPhone): the title ("Buy
// stamps") and a note; When? as five rows, a click choosing one and opening what it needs beneath it (No particular
// day; By a day, the calendar from today; Before something on the calendar, the coming events and How long before?;
// Before another to-do, the open to-dos and How long before?; Again and again, How often? then When was it last done?
// or Not sure and When should the first one be?), each read back once set; Who's doing it? (Anyone and everyone's
// faces); What's it about? (the picker); Start showing it, only once it has a day (A week before to start); Private;
// and Add to-do (sun), with what it still needs said beside it. Cancel with something typed asks "Discard this
// to-do?". The same form edits a to-do ("Edit to-do", Save), saving only what changed, with Remove to-do. The first
// to-do with a day asks for reminders after it's added (section 13).

struct MacTodoEditorSheet: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    /// About someone or something (a page's "To-do about Biscuit").
    let initialAbout: RowID?
    /// Already titled and due, from a date on a page ("Add a to-do for this").
    var initialTitle: String? = nil
    var initialDue: Day? = nil
    /// Opened on a day (a day's `+`, Month's chosen day): By a day, that day.
    var day: Day? = nil
    /// Opened from an event's "Add a to-do before this": that event, the day before.
    var beforeEvent: RowID? = nil
    var occurrence: String? = nil
    /// A to-do being changed (its sheet's Edit).
    @State private var editing: TodoSheet? = nil
    @State private var delivery = TodoDelivery()
    /// After Remove, so the to-do's sheet closes too.
    var removed: (() -> Void)? = nil

    @Environment(\.dismiss) private var dismiss
    @FocusState private var titleFocused: Bool
    @State private var title = ""
    @State private var note = ""
    @State private var kind: TodoForm.Kind = .none
    @State private var due: Day = .today(in: .current)
    @State private var event: AgendaItem?
    @State private var otherTodo: DueTodo?
    @State private var daysBefore = 1
    @State private var anotherBefore = false
    @State private var every: Length?
    @State private var anotherEvery = false
    @State private var everyCount = 8
    @State private var everyUnit: Length.Unit = .weeks
    @State private var lastDone: Day?
    @State private var notSure = false
    @State private var firstDue: Day = .today(in: .current)
    @State private var who: RowID?
    @State private var about: Set<RowID> = []
    @State private var choosingAbout = false
    @State private var startShowing: StartShowing = .weekBefore
    @State private var isPrivate = false
    @State private var askDiscard = false
    @State private var askRemove = false
    @State private var askStillDone = false
    @State private var failure: String?
    @State private var saving = false
    @State private var started = false
    private var model: TodayModel { .shared }

    init(store: HomeStore, router: MacRouter, initialAbout: RowID?, initialTitle: String? = nil, initialDue: Day? = nil, day: Day? = nil,
         beforeEvent: RowID? = nil, occurrence: String? = nil, editing: TodoSheet? = nil, removed: (() -> Void)? = nil) {
        self.store = store
        self.router = router
        self.initialAbout = initialAbout
        self.initialTitle = initialTitle
        self.initialDue = initialDue
        self.day = day ?? initialDue
        self.beforeEvent = beforeEvent
        self.occurrence = occurrence
        self._editing = State(initialValue: editing)
        self.removed = removed
    }

    /// Editing a to-do that already repeats: when it was last done is in its ticks, so it isn't asked again.
    private var keepsItsTicks: Bool { editing?.timing.repeats == true && kind == .repeats }

    private var length: Length? { anotherEvery ? Length(everyCount, everyUnit) : every }

    /// What's been chosen, as the core takes it; nil while a choice still needs something.
    private var when: TodoWhen? {
        switch kind {
        case .none: return TodoWhen.none
        case .byDay: return .byDay(due)
        // A repeating event is chosen once: the to-do comes round before each one.
        case .beforeEvent: return event.map { .beforeEvent(event: $0.event, occurrence: $0.repeats ? nil : $0.occurrence, daysBefore: daysBefore) }
        case .beforeTodo: return otherTodo.map { .beforeTodo(todo: $0.id, daysBefore: daysBefore) }
        case .repeats:
            guard let length else { return nil }
            if keepsItsTicks, case .repeats(_, let first)? = editing?.timing { return .repeats(every: length, lastDone: nil, firstDue: first) }
            if notSure { return .repeats(every: length, lastDone: nil, firstDue: firstDue) }
            guard let lastDone else { return nil }
            return .repeats(every: length, lastDone: lastDone, firstDue: nil)
        }
    }

    /// The chosen row's words once set: "By March 31", "2 days before Alex's birthday party", "Every 8 weeks, last
    /// done October 3".
    private func reading(_ k: TodoForm.Kind) -> String {
        guard k == kind else { return k.words }
        switch k {
        case .none: return k.words
        case .byDay: return "By \(TodayWords.monthDay(due))"
        case .beforeEvent: return event.map { "\(TodoWords.before(daysBefore)) \(TodayWords.title($0))" } ?? k.words
        case .beforeTodo: return otherTodo.map { "\(TodoWords.before(daysBefore)) \($0.title)" } ?? k.words
        case .repeats:
            guard let length else { return k.words }
            if notSure { return "\(TodoWords.every(length)), first on \(TodayWords.monthDay(firstDue))" }
            return lastDone.map { "\(TodoWords.every(length)), last done \(TodayWords.monthDay($0))" } ?? TodoWords.every(length)
        }
    }

    private var missing: String? {
        TodoForm.missing(title: title, kind: kind, hasEvent: event != nil, hasTodo: otherTodo != nil, every: length, when: when)
    }

    private var dirty: Bool {
        if let editing {
            return title.trimmingCharacters(in: .whitespacesAndNewlines) != (editing.title ?? "")
                || note.trimmingCharacters(in: .whitespacesAndNewlines) != (editing.note ?? "")
        }
        let t = title.trimmingCharacters(in: .whitespacesAndNewlines)
        return (!t.isEmpty && t != (initialTitle ?? "")) || !note.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    /// The labels' column: wide enough for "What's it about?" on one line.
    private static let labels: CGFloat = 112

    var body: some View {
        let today = store.today
        return MacModalSheet(editing == nil ? "New to-do" : "Edit to-do", width: 580, scroll: .fits(MacSheetMetrics.editorScroll),
                             spacing: MacSpace.l, close: { cancel() }) {
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                MacField("Title", text: $title, prompt: "Buy stamps", style: .lead)
                    .focused($titleFocused)
                // What the waiting sun still needs, under the title it's waiting for (docs/app.md, The
                // layouts), never under the note.
                if missing == TodoForm.needsTitle {
                    Text(TodoForm.needsTitle).macText(.small).foregroundStyle(MacPalette.ink2)
                        .padding(.leading, MacFieldBox.horizontal)
                }
                MacField("Note", text: $note, prompt: "Note (optional)")
                    .padding(.top, MacSpace.xxs)
            }

            // The Mac's columns form, as New event's: ink 2 labels in their column, one family of controls each.
            Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: MacSpace.s, verticalSpacing: MacSpace.m) {
                // When?: one menu, which opens what its choice needs under it (never five rows of a phone list).
                GridRow {
                    MacFormLabel("When?", width: Self.labels)
                    VStack(alignment: .leading, spacing: MacSpace.s) {
                        Picker("When?", selection: $kind) {
                            ForEach(TodoForm.Kind.allCases, id: \.self) { k in Text(k.words).tag(k) }
                        }
                        .macMenuBox()
                        details(kind, today: today)
                        if let missing, missing != TodoForm.needsTitle {
                            Text(missing).macText(.small).foregroundStyle(MacPalette.ink2)
                        }
                    }
                }
                GridRow(alignment: .top) {
                    MacFormLabel("Who's doing it?", width: Self.labels, beside: MacFaceToggles.faceSide)
                    MacWhoToggles(who: $who, store: store)
                }
                GridRow {
                    MacFormLabel("What's it about?", width: Self.labels)
                    Button { choosingAbout = true } label: {
                        HStack(spacing: MacSpace.xs) {
                            if about.isEmpty {
                                Text("Optional").macText(.body).foregroundStyle(MacPalette.ink3)
                            } else {
                                MacFacesLine(ids: Array(about).sorted(), none: "Optional", store: store)
                            }
                            Spacer(minLength: 0)
                            Image(systemName: "chevron.right").font(.system(size: 10, weight: .semibold)).foregroundStyle(MacPalette.ink2)
                        }
                        .macFieldBox(typing: choosingAbout)
                    }
                    .buttonStyle(.macTileHover(.rounded(MacFieldBox.radius)))
                    .accessibilityLabel("What's it about?")
                    .popover(isPresented: $choosingAbout, arrowEdge: .trailing) {
                        MacForWhomPicker(title: "What's it about?", chosen: about, store: store) { about = $0; choosingAbout = false }
                    }
                }
                if when?.hasDay == true || keepsItsTicks {
                    GridRow {
                        MacFormLabel("Start showing it", width: Self.labels)
                        Picker("Start showing it", selection: $startShowing) {
                            ForEach(StartShowing.allCases) { Text($0.rawValue).tag($0) }
                        }
                        .macMenuBox()
                    }
                }
                GridRow {
                    MacFormLabel("Private", width: Self.labels)
                    HStack(spacing: MacSpace.xs) {
                        Toggle("Private", isOn: $isPrivate).macSwitch()
                        Text("Never shown on a family screen.").macText(.small).foregroundStyle(MacPalette.ink2)
                    }
                }
            }
        } foot: {
            // Remove set apart at the leading edge, in red; Cancel (Escape) and the sun (Return) trailing.
            MacSheetFoot(failure: failure) {
                if let editing, !store.cannotChange {
                    Button("Remove to-do", role: .destructive) {
                        if editing.timing.repeats { askRemove = true } else { Task { await removeEdited() } }
                    }
                    .buttonStyle(.macDestructive)
                }
            } cancel: {
                cancel()
            } main: {
                (editing == nil ? "Add to-do" : "Save", missing == nil && when != nil && !saving, {
                    Task {
                        if editing == nil { await add() }
                        // A new day on a done one-off: ask whether it's still done, rather than quietly undoing it.
                        else if let e = editing, let when, DoneLine.editUndoes(e, newTiming: when.timing.timing) { askStillDone = true }
                        else { await saveEdit(keepDone: false) }
                    }
                })
            }
        }
        .confirmationDialog(RemoveWords.todo(editing?.title ?? ""), isPresented: $askRemove, titleVisibility: .visible) {
            Button("Remove", role: .destructive) { Task { await removeEdited() } }
            Button("Cancel", role: .cancel) {}
        }
        .confirmationDialog(editing.map { TodoForm.stillDoneQuestion($0, person: { store.entity($0)?.name }) } ?? "", isPresented: $askStillDone,
                            titleVisibility: .visible) {
            Button("Keep it done") { Task { await saveEdit(keepDone: true) } }
            Button("Mark it not done") { Task { await saveEdit(keepDone: false) } }
            Button("Cancel", role: .cancel) {}
        }
        .confirmationDialog("Discard this to-do?", isPresented: $askDiscard, titleVisibility: .visible) {
            Button("Discard", role: .destructive) { dismiss() }
            Button("Keep editing", role: .cancel) {}
        }
        .task { await model.load(store) }
        .onAppear { if !started { started = true; fillIn(today) } }
    }

    /// Cancel, the close and Escape: with something typed, it asks first.
    private func cancel() {
        if dirty { askDiscard = true } else { dismiss() }
    }

    /// Rows to choose from under a menu (the coming events, How long before?): one card, a click choosing one.
    private func choices<Rows: View>(@ViewBuilder _ rows: () -> Rows) -> some View {
        VStack(alignment: .leading, spacing: 0) { rows() }
            .padding(.horizontal, MacModal.rowInset)
            .padding(.vertical, MacSpace.xxs)
            .frame(maxWidth: .infinity, alignment: .leading)
            .macCard(radius: MacModal.cardRadius)
    }

    // MARK: What each choice opens

    @ViewBuilder
    private func details(_ k: TodoForm.Kind, today: Day) -> some View {
        switch k {
        case .none:
            EmptyView()
        case .byDay:
            MacDayField("By", date: dayBinding($due), in: TodayDays.noon(today, in: store.zone)..., zone: store.zone)
        case .beforeEvent:
            // Once one is chosen only it shows (clicked again, the list comes back), so How long before? is close.
            let coming = event.map { [$0] } ?? TodoForm.comingEvents(model.items, today: today)
            choices {
                if coming.isEmpty {
                    Text("Nothing coming up.").macGroupLine()
                }
                ForEach(coming) { item in
                    MacChoiceRow(words: TodayWords.title(item), line: TodayWords.when(item), on: event?.id == item.id) {
                        event = event?.id == item.id ? nil : item
                    }
                }
            }
            if event != nil { howLongBefore }
        case .beforeTodo:
            let open = TodoForm.otherTodos(model.todos, except: editing?.id)
            choices {
                if open.isEmpty {
                    Text("No other to-dos yet.").macGroupLine()
                }
                ForEach(otherTodo.map { [$0] } ?? open) { t in
                    MacChoiceRow(words: t.title, line: model.line(t, today: today), on: otherTodo?.id == t.id) {
                        otherTodo = otherTodo?.id == t.id ? nil : t
                    }
                }
            }
            if otherTodo != nil { howLongBefore }
        case .repeats:
            MacFormHeading("How often?")
            choices {
                ForEach(HowOften.allCases) { o in
                    MacChoiceRow(words: o.words, on: !anotherEvery && every == o.length) { anotherEvery = false; every = o.length }
                }
                MacChoiceRow(words: "Another\u{2026}", on: anotherEvery) { anotherEvery = true }
                if anotherEvery {
                    HStack(spacing: MacSpace.xs) {
                        Text("Every").macText(.item).foregroundStyle(MacPalette.ink)
                        Picker("Every", selection: $everyCount) { ForEach(1...52, id: \.self) { Text("\($0)").tag($0) } }
                            .macMenuBox()
                        Picker("Unit", selection: $everyUnit) {
                            Text(everyCount == 1 ? "week" : "weeks").tag(Length.Unit.weeks)
                            Text(everyCount == 1 ? "month" : "months").tag(Length.Unit.months)
                        }
                        .macMenuBox()
                    }
                    .padding(.vertical, MacSpace.xs)
                }
            }
            if !keepsItsTicks {
                MacFormHeading(notSure ? "When should the first one be?" : "When was it last done?")
                if notSure {
                    MacDayField("First", date: dayBinding($firstDue), in: TodayDays.noon(today, in: store.zone)..., zone: store.zone)
                    choices {
                        MacChoiceRow(words: "I know when it was last done", on: false) { notSure = false }
                    }
                } else {
                    // Nothing chosen to start: a day is given, or Not sure.
                    choices {
                        MacChoiceRow(words: lastDone.map { "Last done \(TodayWords.monthDay($0))" } ?? "Choose a day", on: lastDone != nil) {
                            if lastDone == nil { lastDone = today }
                        }
                        MacChoiceRow(words: "Not sure", on: false) { notSure = true }
                    }
                    if let last = lastDone {
                        MacDayField("Last done", date: dayBinding(Binding(get: { last }, set: { lastDone = $0 })), in: ...TodayDays.noon(today, in: store.zone),
                                    zone: store.zone)
                    }
                }
            }
        }
    }

    @ViewBuilder
    private var howLongBefore: some View {
        MacFormHeading("How long before?")
        choices {
            ForEach(TodoForm.beforeChoices, id: \.self) { n in
                MacChoiceRow(words: TodoForm.beforeWords(n), on: !anotherBefore && daysBefore == n) {
                    anotherBefore = false
                    daysBefore = n
                }
            }
            MacChoiceRow(words: "Another\u{2026}", on: anotherBefore) {
                anotherBefore = true
                if TodoForm.beforeChoices.contains(daysBefore) { daysBefore = 3 }
            }
            if anotherBefore {
                Stepper(value: $daysBefore, in: 1...365) {
                    Text(daysBefore == 1 ? "1 day before" : "\(daysBefore) days before").macText(.item).foregroundStyle(MacPalette.ink).monospacedDigit()
                }
                .padding(.vertical, MacSpace.xs)
            }
        }
    }

    private func dayBinding(_ day: Binding<Day>) -> Binding<Date> {
        Binding(get: { TodayDays.noon(day.wrappedValue, in: store.zone) }, set: { day.wrappedValue = Day($0, in: store.zone) })
    }

    // MARK: Filling in

    private func fillIn(_ today: Day) {
        due = day ?? today
        firstDue = today
        if let editing { fillIn(from: editing, today: today); return }
        if let initialTitle { title = initialTitle }
        about = Set([initialAbout].compactMap { $0 })
        if let day { kind = .byDay; due = max(day, today) }
        if let beforeEvent, let item = model.item(beforeEvent, occurrence: occurrence, today: today) {
            kind = .beforeEvent
            event = item
            daysBefore = 1
        }
        titleFocused = true
    }

    private func fillIn(from s: TodoSheet, today: Day) {
        title = s.title ?? ""
        note = s.note ?? ""
        who = s.who
        about = Set(s.about)
        isPrivate = s.isPrivateTodo
        startShowing = StartShowing.allCases.first { $0.length == s.showsBefore } ?? .weekBefore
        switch TodoWhen.from(s.timing) {
        case .none: kind = .none
        case .byDay(let d): kind = .byDay; due = d
        case .beforeEvent(let e, let occ, let days):
            kind = .beforeEvent
            event = model.item(e, occurrence: occ, today: today)
            daysBefore = days
            anotherBefore = !TodoForm.beforeChoices.contains(days)
        case .beforeTodo(let t, let days):
            kind = .beforeTodo
            otherTodo = model.todos.first { $0.id == t }
            daysBefore = days
            anotherBefore = !TodoForm.beforeChoices.contains(days)
        case .repeats(let l, _, let first):
            kind = .repeats
            if HowOften.allCases.contains(where: { $0.length == l }) || !(l.unit == .weeks || l.unit == .months) {
                every = l
            } else {
                anotherEvery = true
                everyCount = min(52, l.count)
                everyUnit = l.unit
            }
            if let first { firstDue = first }
        }
    }

    // MARK: Saving

    private func add() async {
        guard !saving, !store.cannotChange else { return }
        saving = true
        defer { saving = false }
        guard let when else { return }
        let (timing, last) = when.timing
        let trimmedNote = note.trimmingCharacters(in: .whitespacesAndNewlines)
        let new = NewTodo(title: title.trimmingCharacters(in: .whitespacesAndNewlines), who: who,
                          note: trimmedNote.isEmpty ? nil : trimmedNote,
                          about: Array(about).sorted(), timing: timing,
                          showsBefore: when.hasDay ? startShowing.length : nil, lastDone: last, isPrivate: isPrivate)
        let request = delivery.request(new)
        do {
            let saved = try await store.change { try await request.save($0) }
            dismiss()
            let dueDay: Day? = { if case .byDay(let d) = when { return d } else { return nil } }()
            model.added(saved.id, day: dueDay)
            router.show("Added", undo: { await store.undo(saved.entry) })
            if when.hasDay { await MacRemindersAsk.askIfNotAsked(store) }
        } catch {
            failure = MacWords.failure(error)
        }
    }

    /// The core applies the reviewed changes and any completion decision in one entry.
    private func saveEdit(keepDone: Bool) async {
        guard !saving, !store.cannotChange else { return }
        saving = true
        defer { saving = false }
        guard let s = editing, let when else { return }
        let (timing, last) = when.timing
        let newNote = note.trimmingCharacters(in: .whitespacesAndNewlines)
        let draft = NewTodo(title: title.trimmingCharacters(in: .whitespacesAndNewlines), who: who,
                            note: newNote.isEmpty ? nil : newNote, about: about.sorted(), timing: timing,
                            showsBefore: (when.hasDay || keepsItsTicks) ? startShowing.length : nil,
                            lastDone: last, isPrivate: isPrivate)
        let request = delivery.request(draft, replacing: s, keepDone: keepDone)
        do {
            let saved = try await store.change { try await request.save($0) }
            dismiss()
            if let entry = saved.entry { router.show("Saved", undo: { await store.undo(entry) }) }
            if when.hasDay { await MacRemindersAsk.askIfNotAsked(store) }
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func removeEdited() async {
        guard !saving, let editing else { return }
        if await model.save(store, router, note: "Removed", entry: { $0.entry }, { try await $0.removeTodo(editing) }) != nil {
            dismiss()
            removed?()
        }
    }
}
