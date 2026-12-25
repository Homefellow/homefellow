import SwiftUI

// docs/app.md section 12, "Adding a to-do": a large sheet, "New to-do"; the title ("Buy stamps"); When? as five rows,
// a tap choosing one and opening what it needs beneath it (No particular day; By a day; Before something on the
// calendar; Before another to-do; Again and again, with How often? and When was it last done? or Not sure); Who's
// doing it? (the grown-ups' faces and Anyone); What's it about? (the picker); Start showing it, only when it has a
// day; and Add to-do (sun). After adding: "Added" with Undo, and the to-do flashes where it now shows. The first
// to-do with a day asks for reminders after it's added (section 13).

struct NewTodoSheet: View {
    let beforeEvent: RowID?
    var occurrence: String?
    var day: Day?
    /// A to-do being changed (its sheet's Edit): the same form, filled in, saving only what changed.
    @State private var editing: TodoSheet? = nil
    @State private var delivery = TodoDelivery()
    /// Filled in to start (Home's "Add a to-do for this": "Renew the Skoda's inspection", about the Skoda).
    var startTitle: String?
    var startAbout: [RowID] = []

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @FocusState private var titleFocused: Bool
    @State private var title = ""
    @State private var note = ""
    @State private var kind: WhenKind = .none
    @State private var due: Day = .today(in: .current)
    @State private var event: AgendaItem?
    @State private var otherTodo: DueTodo?
    @State private var daysBefore = 1
    @State private var anotherBefore = false
    @State private var every: Length?
    @State private var anotherEvery = false
    @State private var everyCount = 8
    @State private var everyUnit: Length.Unit = .weeks
    /// Nothing until the person gives a day: a tick nobody made is never recorded.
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
    @State private var started = false
    @State private var saving = false
    @Environment(\.dynamicTypeSize) private var typeSize
    private var model: TodayModel { .shared }

    init(beforeEvent: RowID?, occurrence: String? = nil, day: Day? = nil, title: String? = nil, about: [RowID] = []) {
        self.beforeEvent = beforeEvent
        self.occurrence = occurrence
        self.day = day
        self.startTitle = title
        self.startAbout = about
    }

    init(editing: TodoSheet) {
        self.beforeEvent = nil
        self._editing = State(initialValue: editing)
    }

    /// Editing a to-do that already repeats: when it was last done is in its ticks, so it isn't asked again.
    private var keepsItsTicks: Bool { editing?.timing.repeats == true && kind == .repeats }

    enum WhenKind: CaseIterable {
        case none, byDay, beforeEvent, beforeTodo, repeats
        var words: String {
            switch self {
            case .none: "No particular day"
            case .byDay: "By a day"
            case .beforeEvent: "Before something on the calendar"
            case .beforeTodo: "Before another to-do"
            case .repeats: "Again and again"
            }
        }
    }

    /// What's been chosen, as the core takes it; nil while a choice still needs something.
    private var when: TodoWhen? {
        switch kind {
        case .none: return TodoWhen.none
        case .byDay: return .byDay(due)
        // A repeating event is chosen once: the to-do comes round before each one.
        case .beforeEvent: return event.map { .beforeEvent(event: $0.event, occurrence: $0.repeats ? nil : $0.occurrence, daysBefore: daysBefore) }
        case .beforeTodo: return otherTodo.map { .beforeTodo(todo: $0.id, daysBefore: daysBefore) }
        case .repeats:
            guard let length = anotherEvery ? Length(everyCount, everyUnit) : every else { return nil }
            if keepsItsTicks {
                if case .repeats(_, let first)? = editing?.timing { return .repeats(every: length, lastDone: nil, firstDue: first) }
            }
            if notSure { return .repeats(every: length, lastDone: nil, firstDue: firstDue) }
            guard let lastDone else { return nil }
            return .repeats(every: length, lastDone: lastDone, firstDue: nil)
        }
    }

    /// The chosen row's words once set: "By March 31", "2 days before Alex's birthday party", "Every 8 weeks, last
    /// done October 3".
    private func reading(_ k: WhenKind) -> String {
        guard k == kind else { return k.words }
        switch k {
        case .none: return k.words
        case .byDay: return "By \(Wording.monthDay(due))"
        case .beforeEvent: return event.map { "\(TodoWords.before(daysBefore)) \(TodayWords.title($0))" } ?? k.words
        case .beforeTodo: return otherTodo.map { "\(TodoWords.before(daysBefore)) \($0.title)" } ?? k.words
        case .repeats:
            guard let length = anotherEvery ? Length(everyCount, everyUnit) : every else { return k.words }
            if notSure { return "\(TodoWords.every(length)), first on \(Wording.monthDay(firstDue))" }
            return lastDone.map { "\(TodoWords.every(length)), last done \(Wording.monthDay($0))" } ?? TodoWords.every(length)
        }
    }

    /// What Add still needs, said beside it so a grey button is never a mystery.
    private var missing: String? {
        if title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return "Give it a title" }
        switch kind {
        case .beforeEvent where event == nil: return "Choose something on the calendar"
        case .beforeTodo where otherTodo == nil: return "Choose a to-do"
        case .repeats where (anotherEvery ? Length(everyCount, everyUnit) : every) == nil: return "Choose how often"
        case .repeats where when == nil: return "Say when it was last done, or Not sure"
        default: return nil
        }
    }

    var body: some View {
        let today = store.today
        NavigationStack {
          ScrollViewReader { proxy in
            Form {
                Section {
                    TextField("Buy stamps", text: $title, prompt: FieldPrompt.of(typeSize.isAccessibilitySize ? "Title" : "Buy stamps"), axis: .vertical)
                        .lineLimit(1...4)
                        .font(.onest(21, .medium, follows: .title3))
                        .padding(.vertical, Space.xs)
                        .foregroundStyle(Palette.ink)
                        .focused($titleFocused)
                        .submitLabel(.done)
                        .accessibilityLabel("Title")
                        .autocorrectionDisabled()
                        .textInputAutocapitalization(.sentences)
                    // At the rows' size, on the title's edge: a second row of the same band, not a faint footnote.
                    TextField("Note (optional)", text: $note, prompt: FieldPrompt.of("Note (optional)"), axis: .vertical)
                        .lineLimit(1...4)
                        .hfText(.item)
                        .frame(minHeight: Space.tapTarget)
                        .foregroundStyle(Palette.ink2)
                        .accessibilityLabel("Note")
                } footer: { FormWaitingLine() }
                .listRowBackground(Palette.row)
                Section {
                    ForEach(WhenKind.allCases, id: \.self) { k in
                        ChoiceRow(words: reading(k), on: kind == k) { kind = k }
                        if kind == k { details(k, today: today) }
                    }
                } header: { FormHeading("When?") }
                .listRowBackground(Palette.row)
                Section {
                    WhoToggles(who: $who)
                } header: { FormHeading("Who's doing it?") }
                .listRowBackground(Palette.row)
                Section {
                    Button { choosingAbout = true } label: {
                        HStack {
                            FacesLine(ids: Array(about).sorted(), none: "Optional")
                            Spacer(minLength: 0)
                            Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                        }
                        .frame(minHeight: Space.tapTarget)
                        .contentShape(Rectangle())
                    }
                    .accessibilityLabel("What's it about?")
                } header: { FormHeading("What's it about?") }
                .listRowBackground(Palette.row)
                if when?.hasDay == true || keepsItsTicks {
                    Section {
                        Picker("Start showing it", selection: $startShowing) {
                            ForEach(StartShowing.allCases) { Text($0.rawValue).tag($0) }
                        }
                        .pickerStyle(.menu)
                        .tint(Palette.ink2)
                    }
                    .listRowBackground(Palette.row)
                }
                Section {
                    Toggle(isOn: $isPrivate) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Private").hfText(.item).foregroundStyle(Palette.ink)
                            Text("Never shown on a family screen.").hfText(.small).foregroundStyle(Palette.ink2)
                        }
                    }
                    .tint(Palette.ink)
                }
                .listRowBackground(Palette.row)
                if let failure {
                    Section { FailedLine(text: failure) }.listRowBackground(Color.clear)
                }
                if let editing, !store.cannotChange {
                    Section {
                        Button("Remove to-do", role: .destructive) {
                            if editing.timing.repeats { askRemove = true } else { Task { await removeEdited() } }
                        }
                        .foregroundStyle(Palette.error)
                        .frame(maxWidth: .infinity)
                    }
                    .listRowBackground(Palette.row)
                }
            }
            .personalForm()
            // Room under the last row, clear of the main button's fade.
            .contentMargins(.bottom, Space.l, for: .scrollContent)
            // Once how often is chosen, the question still to answer comes into view.
            .onChange(of: every) { _, _ in scrollToLastDone(proxy) }
            .onChange(of: anotherEvery) { _, _ in scrollToLastDone(proxy) }
          }
            .navigationTitle(editing == nil ? "New to-do" : "Edit to-do")
            .navigationBarTitleDisplayMode(.large)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { if dirty { askDiscard = true } else { dismiss() } }.disabled(saving)
                }
            }
            .formMainAction(editing == nil ? "Add to-do" : "Save", waiting: missing, enabled: missing == nil && when != nil && !saving) {
                Task {
                    if editing == nil { await add() }
                    // A new day on a done one-off: ask whether it's still done, rather than quietly undoing it.
                    else if let e = editing, let when, DoneLine.editUndoes(e, newTiming: when.timing.timing) { askStillDone = true }
                    else { await saveEdit(keepDone: false) }
                }
            }
            .confirmationDialog(RemoveWords.todo(editing?.title ?? ""), isPresented: $askRemove, titleVisibility: .visible) {
                Button("Remove", role: .destructive) { Task { await removeEdited() } }
                Button("Cancel", role: .cancel) {}
            }
            .confirmationDialog(stillDoneQuestion, isPresented: $askStillDone, titleVisibility: .visible) {
                Button("Keep it done") { Task { await saveEdit(keepDone: true) } }
                Button("Mark it not done") { Task { await saveEdit(keepDone: false) } }
                Button("Cancel", role: .cancel) {}
            }
            .confirmationDialog("Discard this to-do?", isPresented: $askDiscard, titleVisibility: .visible) {
                Button("Discard", role: .destructive) { dismiss() }
                Button("Keep editing", role: .cancel) {}
            }
            .sheet(isPresented: $choosingAbout) {
                ForWhomPicker(title: "What's it about?", chosen: about) { about = $0 }
            }
        }
        .presentationDetents([.large])
        .interactiveDismissDisabled(dirty || saving)
        .background(AttemptedDismiss { if !saving { askDiscard = true } })
        .onAppear { if !started { started = true; fillIn(today); original = draft } }
    }

    private struct Draft: Equatable {
        let title, note: String
        let kind: WhenKind
        let when: TodoWhen?
        let who: RowID?
        let about: Set<RowID>
        let showing: StartShowing
        let isPrivate: Bool
    }

    @State private var original: Draft?
    private var draft: Draft {
        Draft(title: title, note: note, kind: kind, when: when, who: who, about: about,
              showing: startShowing, isPrivate: isPrivate)
    }
    private var dirty: Bool { original != nil && original != draft }

    private func scrollToLastDone(_ proxy: ScrollViewProxy) {
        guard kind == .repeats, !keepsItsTicks, lastDone == nil, !notSure else { return }
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(250))
            withAnimation(Motion.moving()) { proxy.scrollTo(LastDoneAnchor(), anchor: .center) }
        }
    }

    private func fillIn(_ today: Day) {
        due = day ?? today
        firstDue = today
        if let editing { fillIn(from: editing, today: today); return }
        if let startTitle { title = startTitle }
        about = Set(startAbout)
        if let day { kind = .byDay; due = day }
        if let beforeEvent, let item = model.item(beforeEvent, occurrence: occurrence) {
            kind = .beforeEvent
            event = item
            daysBefore = 1
        }
        // A place looking at a choice leaves the keyboard down so the choice shows.
        if let k = TodayLook.newTodoKind { kind = k; TodayLook.newTodoKind = nil; title = "Take Biscuit to the groomer"; return }
        titleFocused = true
    }

    // MARK: What each choice opens

    @ViewBuilder
    private func details(_ k: WhenKind, today: Day) -> some View {
        switch k {
        case .none:
            EmptyView()
        case .byDay:
            DatePicker("By", selection: dayBinding($due), in: TodayDays.noon(today, in: store.zone)..., displayedComponents: .date)
                .datePickerStyle(.graphical)
                .environment(\.timeZone, store.zone)
                .tint(Palette.ink)
        case .beforeEvent:
            // Once one is chosen only it shows (tapped again, the list comes back), so How long before? is close.
            let coming = event.map { [$0] } ?? comingEvents(today)
            if coming.isEmpty {
                Text("Nothing coming up.").hfText(.body).foregroundStyle(Palette.ink2)
            }
            ForEach(coming) { item in
                ChoiceRow(words: TodayWords.title(item), line: TodayWords.when(item), on: event?.id == item.id, indent: true) {
                    event = event?.id == item.id ? nil : item
                }
            }
            if event != nil { howLongBefore }
        case .beforeTodo:
            let open = model.todos.filter { $0.open && !$0.done && $0.stopped == nil && $0.id != editing?.id }
            if open.isEmpty {
                Text("No other to-dos yet.").hfText(.body).foregroundStyle(Palette.ink2)
            }
            ForEach(otherTodo.map { [$0] } ?? open) { t in
                ChoiceRow(words: t.title, line: model.line(t, today: today), on: otherTodo?.id == t.id, indent: true) {
                    otherTodo = otherTodo?.id == t.id ? nil : t
                }
            }
            if otherTodo != nil { howLongBefore }
        case .repeats:
            Text("How often?").hfText(.heading).foregroundStyle(Palette.ink).padding(.top, Space.xs)
            ForEach(HowOften.allCases) { o in
                ChoiceRow(words: o.words, on: !anotherEvery && every == o.length, indent: true) { anotherEvery = false; every = o.length }
            }
            ChoiceRow(words: "Another\u{2026}", on: anotherEvery, indent: true) { anotherEvery = true }
            if anotherEvery {
                HStack(spacing: 0) {
                    Picker("Every", selection: $everyCount) { ForEach(1...52, id: \.self) { Text("\($0)").tag($0) } }
                    Picker("Unit", selection: $everyUnit) {
                        Text(everyCount == 1 ? "week" : "weeks").tag(Length.Unit.weeks)
                        Text(everyCount == 1 ? "month" : "months").tag(Length.Unit.months)
                    }
                }
                .pickerStyle(.wheel)
                .frame(height: 140)
            }
            if !keepsItsTicks {
            Text(notSure ? "When should the first one be?" : "When was it last done?").hfText(.heading).foregroundStyle(Palette.ink).padding(.top, Space.xs)
                .id(LastDoneAnchor())
            if notSure {
                DatePicker("First", selection: dayBinding($firstDue), in: TodayDays.noon(today, in: store.zone)..., displayedComponents: .date)
                    .datePickerStyle(.graphical).environment(\.timeZone, store.zone).tint(Palette.ink)
                ChoiceRow(words: "I know when it was last done", on: false, indent: true) { notSure = false }
            } else {
                // Nothing chosen to start: a day is given, or Not sure.
                ChoiceRow(words: lastDone.map { "Last done \(Wording.monthDay($0))" } ?? "Choose a day", on: lastDone != nil, indent: true) {
                    if lastDone == nil { lastDone = today }
                }
                if let last = lastDone {
                    DatePicker("Last done", selection: dayBinding(Binding(get: { last }, set: { lastDone = $0 })), in: ...TodayDays.noon(today, in: store.zone), displayedComponents: .date)
                        .datePickerStyle(.graphical).environment(\.timeZone, store.zone).tint(Palette.ink)
                }
                ChoiceRow(words: "Not sure", on: false, indent: true) { notSure = true }
            }
            }
        }
    }

    @ViewBuilder
    private var howLongBefore: some View {
        Text("How long before?").hfText(.heading).foregroundStyle(Palette.ink).padding(.top, Space.xs)
        ForEach([0, 1, 2, 7], id: \.self) { n in
            ChoiceRow(words: n == 0 ? "The same day" : n == 2 ? "2 days before" : TodoWords.before(n), on: !anotherBefore && daysBefore == n, indent: true) {
                anotherBefore = false
                daysBefore = n
            }
        }
        ChoiceRow(words: "Another\u{2026}", on: anotherBefore, indent: true) { anotherBefore = true; if [0, 1, 2, 7].contains(daysBefore) { daysBefore = 3 } }
        if anotherBefore {
            Stepper(value: $daysBefore, in: 1...365) {
                Text(daysBefore == 1 ? "1 day before" : "\(daysBefore) days before").hfText(.item)
            }
        }
    }

    /// The events coming up in the next three months, a repeating one once (at its next), busy-only ones left out.
    private func comingEvents(_ today: Day) -> [AgendaItem] {
        let end = today.adding(days: 90)
        var seen = Set<RowID>()
        return model.items.filter { item in
            guard !item.isBusyOnly, item.title != nil, let d = item.startTime?.day, d >= today, d <= end else { return false }
            return seen.insert(item.event).inserted
        }
        .prefix(40)
        .map { $0 }
    }

    private func dayBinding(_ day: Binding<Day>) -> Binding<Date> {
        Binding(get: { TodayDays.noon(day.wrappedValue, in: store.zone) },
                set: { day.wrappedValue = Day($0, in: store.zone); Haptics.selection() })
    }

    // MARK: Adding

    /// Fills the form in from the to-do being edited.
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
            anotherBefore = ![0, 1, 2, 7].contains(days)
        case .beforeTodo(let t, let days):
            kind = .beforeTodo
            otherTodo = model.todos.first { $0.id == t }
            daysBefore = days
            anotherBefore = ![0, 1, 2, 7].contains(days)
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

    /// "It was done November 23, by Bea. Its new day makes it due again. Mark it not done?"
    private var stillDoneQuestion: String {
        guard let e = editing else { return "" }
        let done = DoneLine.line(e, person: { store.entity($0)?.name }) ?? "Done"
        return "It was \(done.prefix(1).lowercased() + done.dropFirst()). Its new day makes it due again. Mark it not done?"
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
            if when.hasDay { await store.reminders.askIfNotAsked() }
        } catch {
            failure = TodayModel.failure(error)
        }
    }

    /// Remove, from Edit: "Removed" with Undo; Edit and the to-do's sheet both close.
    private func removeEdited() async {
        guard !saving, let editing else { return }
        if await TodayModel.shared.save(store, router, note: "Removed", entry: { $0.entry }, { try await $0.removeTodo(editing) }) != nil {
            dismiss()
            router.sheet = nil
        }
    }

    private func add() async {
        guard !saving, !store.cannotChange, missing == nil else { return }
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
            Haptics.success()
            router.show("Added", undo: { await store.undo(saved.entry) })
            if when.hasDay { await store.reminders.askIfNotAsked() }
        } catch {
            // The sheet stays, with everything typed, and says what happened.
            failure = TodayModel.failure(error)
        }
    }
}

/// A row that's chosen with a tap, checked when it is: one of New to-do's "When?" rows and what they open.
struct ChoiceRow: View {
    let words: String
    var line: String?
    let on: Bool
    var indent = false
    let action: () -> Void

    var body: some View {
        Button {
            Haptics.selection()
            action()
        } label: {
            HStack(spacing: Space.s) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(words).hfText(.item).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                    if let line { Text(line).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true) }
                }
                Spacer(minLength: 0)
                if on { Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(Palette.ink) }
            }
            .padding(.leading, indent ? Space.m : 0)
            .frame(minHeight: Space.tapTarget)
            .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Who's doing it: everyone in the household who's a person, children too, and Anyone (chosen to start).
struct WhoToggles: View {
    @Binding var who: RowID?
    @Environment(HomeStore.self) private var store

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(alignment: .top, spacing: Space.s) {
                anyone
                ForEach(store.lists.people) { e in
                    let on = who == e.id
                    Button {
                        Haptics.selection()
                        who = e.id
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

    private var anyone: some View {
        let on = who == nil
        return Button {
            Haptics.selection()
            who = nil
        } label: {
            VStack(spacing: Space.xxs) {
                Image(systemName: "person.2")
                    .font(.system(size: 17, weight: .medium))
                    .foregroundStyle(Palette.ink)
                    .frame(width: PictureSize.picker.rawValue, height: PictureSize.picker.rawValue)
                    .background(Circle().fill(Palette.hairline))
                    .padding(3)
                    .overlay(Circle().strokeBorder(on ? Palette.ink : .clear, lineWidth: 2))
                Text("Anyone").hfText(.small).foregroundStyle(on ? Palette.ink : Palette.ink2)
            }
            .frame(minWidth: 56)
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Where "When was it last done?" is, to bring it into view.
struct LastDoneAnchor: Hashable {}

/// A form section's heading in ink, not the system's pale grey.
struct FormHeading: View {
    let words: String
    init(_ words: String) { self.words = words }
    var body: some View {
        Text(words).hfText(.heading).foregroundStyle(Palette.ink).textCase(nil).accessibilityAddTraits(.isHeader)
    }
}
