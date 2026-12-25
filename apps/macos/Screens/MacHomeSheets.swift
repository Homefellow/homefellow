import AppKit
import SwiftUI
import UniformTypeIdentifiers

// A page's small sheets on a Mac (docs/app.md sections 15 and 17), in the iPhone's words: one detail changed in
// place with its own control, a dated note, "Biscuit is no longer here", who looks after what, and the face tray
// with its photo fitting. Each saves one change with Undo in the note, and says when it didn't save.

// MARK: Pieces

/// Taps that wrap: one word from a list (a kind, a reason, a job), the chosen one filled in ink.
struct MacChoiceTaps: View {
    let choices: [(id: String, label: String)]
    @Binding var chosen: String?
    /// Whether tapping the chosen one again leaves nothing chosen.
    var canClear = true

    var body: some View {
        MacFlowLayout(spacing: MacSpace.xs) {
            ForEach(choices, id: \.id) { c in
                MacTap(label: c.label, chosen: chosen == c.id) {
                    chosen = chosen == c.id && canClear ? nil : c.id
                }
            }
        }
    }
}

/// The same quick answers are available on first entry and when revisiting a saved detail.
struct MacEnergyInput: View {
    let field: EnergyField
    @Binding var text: String

    var body: some View {
        if !field.choices.isEmpty {
            MacFlowLayout(spacing: MacSpace.xs) {
                ForEach(field.choices, id: \.id) { choice in
                    MacTap(label: choice.label, chosen: text == choice.id) {
                        text = text == choice.id ? "" : choice.id
                    }
                    .accessibilityAddTraits(text == choice.id ? .isSelected : [])
                }
            }
        }
        if field != .inverter {
            MacField(field.label, text: $text, prompt: field == .app ? "App name" : "Or enter your own")
            if field == .panels, EnergyField.invalidCount(text) {
                Text(EnergyField.countHint).macText(.small).foregroundStyle(MacPalette.ink)
            }
        }
    }
}

/// One tap: a capsule, filled in ink when chosen.
struct MacTap: View {
    let label: String
    var symbol: String? = nil
    var chosen = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: MacSpace.xxs) {
                if let symbol { Image(systemName: symbol) }
                Text(label)
            }
        }
        .buttonStyle(.macCapsule(chosen: chosen))
    }
}

/// Lays its children in rows, wrapping to the next row when one is full.
struct MacFlowLayout: Layout {
    var spacing: CGFloat = MacSpace.xs
    /// Rows filled evenly (six faces that need two rows go three and three, never five and a lone one).
    var balanced = false

    /// Which items go on each row, by index: as many as fit each row, or with `balanced` the same count on every
    /// row (the last row may hold fewer) in as few rows as the greedy fill needs.
    static func rows(_ widths: [CGFloat], width: CGFloat, spacing: CGFloat, balanced: Bool) -> [[Int]] {
        func fill(cap: Int) -> [[Int]] {
            var rows: [[Int]] = [], row: [Int] = [], x: CGFloat = 0
            for (i, w) in widths.enumerated() {
                if !row.isEmpty, x + w > width || row.count >= cap { rows.append(row); row = []; x = 0 }
                row.append(i)
                x += w + spacing
            }
            if !row.isEmpty { rows.append(row) }
            return rows
        }
        let greedy = fill(cap: .max)
        guard balanced, greedy.count > 1 else { return greedy }
        let even = fill(cap: Int((Double(widths.count) / Double(greedy.count)).rounded(.up)))
        return even.count == greedy.count ? even : greedy
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? 480
        let sizes = subviews.map { $0.sizeThatFits(.unspecified) }
        let rows = Self.rows(sizes.map(\.width), width: width, spacing: spacing, balanced: balanced)
        var widest: CGFloat = 0, height: CGFloat = 0
        for row in rows {
            widest = max(widest, row.map { sizes[$0].width }.reduce(0, +) + spacing * CGFloat(row.count - 1))
            height += (row.map { sizes[$0].height }.max() ?? 0)
        }
        height += spacing * CGFloat(max(0, rows.count - 1))
        return CGSize(width: min(width, widest), height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let sizes = subviews.map { $0.sizeThatFits(.unspecified) }
        let rows = Self.rows(sizes.map(\.width), width: bounds.width, spacing: spacing, balanced: balanced)
        var y = bounds.minY
        for row in rows {
            var x = bounds.minX
            for i in row {
                subviews[i].place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(sizes[i]))
                x += sizes[i].width + spacing
            }
            y += (row.map { sizes[$0].height }.max() ?? 0) + spacing
        }
    }
}

/// "Add a to-do for this" in the note after saving a date nothing acts on, the first time for each detail
/// (HomeDateTodoOffer on the iPhone, under the same key).
enum MacDateTodoOffer {
    private static let key = "home.dateTodoOffered"

    static func firstTime(entity: RowID, detail: String, _ defaults: UserDefaults = .standard) -> Bool {
        var seen = Set(defaults.stringArray(forKey: key) ?? [])
        let id = entity + "/" + detail
        guard !seen.contains(id) else { return false }
        seen.insert(id)
        defaults.set(Array(seen.prefix(500)), forKey: key)
        return true
    }
}

// MARK: A detail

/// One detail, changed where it is: that one value and its control (a field, taps, the birthday's menus, the
/// calendar, a year, how often, a switch), Save, Remove for one that's said, who set it, and "Add a to-do for
/// this" for a date nothing acts on.
struct MacDetailSheet: View {
    let edit: HomeDetailEdit
    let page: EntityPage
    let store: HomeStore
    @Bindable var router: MacRouter

    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @State private var openedRevision: String?
    @State private var freeName = ""
    @State private var word: String?
    @State private var dateText = ""
    @State private var day = Date.now
    @State private var year: Int?
    @State private var count = 3
    @State private var unit: Length.Unit = .months
    @State private var yes: Bool?
    @State private var failure: String?
    @State private var saving = false
    @State private var accountLocked = false
    @State private var setBy: String?
    @State private var picking = false

    private var carField: String? {
        guard page.entityType == .vehicle, HomeWords.text(page, "kind") == "car",
              case .detail(let id) = edit.target, ["make", "model", "year"].contains(id) else { return nil }
        return id
    }

    private var isNew: Bool {
        if case .free(nil) = edit.target { return true }
        return edit.current == .clear
    }

    var body: some View {
        // Who set it, and when, is the quiet line under its name.
        MacModalSheet(edit.label, subtitle: setBy, width: edit.control == .day ? 400 : 440, close: { dismiss() }) {
            if accountLocked {
                Button("Unlock to continue") {
                    Task { accountLocked = !(await MacLocalAuth.unlock(reason: "Change the " + edit.label.lowercased())) }
                }.buttonStyle(.macPush)
            } else {
                control
            }
            if HomeDetails.nothingActsOn(edit) {
                // Nothing reminds about this date: a to-do for it is one click away.
                Button("Add a to-do for this") { todoForThis(Day(day, in: store.zone)) }.buttonStyle(.macLink)
            }
        } foot: {
            MacSheetFoot(failure: failure) {
                if !isNew && !accountLocked {
                    Button("Remove", role: .destructive) { Task { await remove() } }.buttonStyle(.macDestructive)
                }
            } cancel: {
                dismiss()
            } main: {
                ("Save", !accountLocked && value != nil && !saving, { Task { await save() } })
            }
        }
        .onAppear(perform: start)
        .task { await lookUpWhoSet() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didResignActiveNotification)) { _ in
            if edit.target == .detail("account") || edit.reviewOnly, !isNew { accountLocked = true }
        }
    }

    @ViewBuilder private var control: some View {
        if edit.reviewOnly {
            Text(text).textSelection(.enabled)
            Text("This earlier detail is separate. Check the number in the main record before removing it.")
        } else if case .free = edit.target {
            MacField("Name", text: $freeName, prompt: "Shoe size")
            MacField("Value", text: $text)
        } else {
            switch edit.control {
            case .text:
                if case .detail(let id) = edit.target, let field = EnergyField(rawValue: id), field != .inverter {
                    MacEnergyInput(field: field, text: $text)
                        .onSubmit { Task { await save() } }
                } else {
                    if let field = carField {
                        let lists = VehicleLists.bundled
                        let models = lists.models("car", make: HomeWords.text(page, "make"))
                        let quick = field == "make" ? lists.gridMakes("car") :
                            VehicleLists.prioritized(models, current: HomeWords.text(page, "model"), thisYear: store.today.year,
                                                     year: HomeWords.text(page, "year").flatMap(Int.init)).map(\.name)
                        MacFlowLayout(spacing: MacSpace.xs) {
                            ForEach(Array(quick.prefix(8)), id: \.self) { choice in
                                MacTap(label: choice, chosen: text == choice) { text = choice }
                                    .accessibilityAddTraits(text == choice ? .isSelected : [])
                            }
                            if field == "make" || quick.count > 8 {
                                Button(field == "make" ? "All makes" : "All models") { picking = true }
                                    .buttonStyle(.macPush)
                                    .popover(isPresented: $picking) {
                                        MacPickList(title: edit.label, choices: field == "make" ? lists.allMakes : models.map(\.name),
                                                    current: text.isEmpty ? nil : text) { choice in
                                            text = choice ?? ""
                                            picking = false
                                        }
                                    }
                            }
                        }
                        if field == "make", text != HomeWords.text(page, "make"), let model = HomeWords.text(page, "model") {
                            Text("The model will stay \(model). You can change it separately.").macText(.small)
                        }
                    }
                    if case .detail(let id) = edit.target, page.entityType == .appliance {
                        let choices = ApplianceKinds.quickChoices(for: id, kind: HomeWords.text(page, "kind"))
                        if !choices.isEmpty {
                            Text(page.name).macText(.item)
                            if id == "location", HomeWords.text(page, "kind") == "other" {
                                Text(HouseholdArea.customDestination(text)).macText(.small).foregroundStyle(MacPalette.ink2)
                            } else if let summary = PageSummary.line(page, today: store.today) {
                                Text(summary).macText(.small).foregroundStyle(MacPalette.ink2)
                            }
                            MacFlowLayout(spacing: MacSpace.xs) {
                                ForEach(choices, id: \.self) { choice in
                                    let selected = text.localizedCaseInsensitiveCompare(choice) == .orderedSame
                                    MacTap(label: choice, chosen: selected) { text = choice }
                                        .accessibilityAddTraits(selected ? .isSelected : [])
                                }
                            }
                        }
                    }
                    MacField(edit.label, text: $text)
                        .onSubmit { Task { await save() } }
                }
            case .choice:
                MacChoiceTaps(choices: edit.choices.map { (id: $0.id, label: HomeWords.word($0.id, label: $0.label)) }, chosen: $word, canClear: false)
            case .birthday:
                MacDateMenus(label: edit.label, kind: .birthday, text: $dateText, years: MacDateMenus.pastYears(from: store.today), boxed: true)
            case .partial:
                if case .detail(let id) = edit.target {
                    MacDateMenus(label: edit.label, kind: .partial, text: $dateText,
                                 years: HomeDetails.partialYears(for: id, today: store.today), boxed: true)
                }
            case .day:
                MacDayPicker(day: $day, zone: store.zone, today: store.today)
            case .year:
                Picker(edit.label, selection: $year) {
                    Text("Not said").tag(Int?.none)
                    ForEach(Array(stride(from: store.today.year + 1, through: 1950, by: -1)), id: \.self) { y in Text(String(y)).tag(Int?.some(y)) }
                }
                .macMenuBox()
            case .length:
                HStack(spacing: MacSpace.m) {
                    Stepper(value: $count, in: 1...9999) {
                        Text(HomeWords.length(Length(count, unit) ?? Length(1, .months)!)).macText(.item).foregroundStyle(MacPalette.ink)
                    }
                    MacSegmented(options: [(Length.Unit.days, "Days"), (Length.Unit.weeks, "Weeks"), (Length.Unit.months, "Months"), (Length.Unit.years, "Years")],
                                 selection: $unit, name: "Every", height: 30)
                }
            case .yesNo:
                Picker(edit.label, selection: $yes) {
                    if yes == nil { Text("Choose").tag(Bool?.none) }
                    Text("Yes").tag(Bool?.some(true))
                    Text("No").tag(Bool?.some(false))
                }
            }
        }
    }

    /// What the control says now, or nil while it isn't something to save.
    private var value: HomeDetailValue? {
        if edit.reviewOnly { return nil }
        if case .free = edit.target {
            return freeName.trimmed.isEmpty || text.trimmed.isEmpty ? nil : .text(text.trimmed)
        }
        switch edit.control {
        case .text(.number):
            if case .detail("panel_count") = edit.target, EnergyField.invalidCount(text) { return nil }
            return Int(text.trimmingCharacters(in: .whitespacesAndNewlines)).map(HomeDetailValue.number)
        case .text: return text.trimmed.isEmpty ? nil : .text(text.trimmed)
        case .choice: return word.map { .word($0) }
        case .birthday, .partial: return PartialDate(dateText).map { .partial($0) }
        case .day: return .day(Day(day, in: store.zone))
        case .year: return year.map { .number($0) }
        case .length: return Length(count, unit).map { .length($0) }
        case .yesNo: return yes.map(HomeDetailValue.yesNo)
        }
    }

    private func start() {
        guard openedRevision == nil else { return }
        openedRevision = page.editRevision ?? ""
        if case .free(.some) = edit.target { freeName = edit.label }
        switch edit.current {
        case .text(let s): text = s
        case .word(let w): word = w
        case .partial(let p): dateText = p.description
        case .day(let d): day = d.start(in: store.zone)
        case .number(let n): if edit.control == .year { year = n } else { text = String(n) }
        case .length(let l): count = l.count; unit = l.unit
        case .yesNo(let b): yes = b
        case .clear: break
        }
    }

    private func lookUpWhoSet() async {
        guard !isNew, let line = HomeSaving.whoSetLine(edit.target, type: page.entityType) else { return }
        guard let s = try? await store.read({ [id = page.id] in try await $0.whoSet(table: line.table, row: id, column: line.column) }) else { return }
        setBy = HomeWords.setBy(s, today: store.today)
    }

    private func save() async {
        guard let value else { return }
        let detail: HomeDetailSave?
        switch edit.target {
        case .detail(let id): detail = HomeDetails.save(type: page.entityType, id: id, value: value)
        case .free(let old):
            let key = HomeDetails.freeKey(original: old, label: edit.label, edited: freeName)
            detail = HomeDetails.saveFree(name: key, value: text, previousName: old)
        }
        guard await run(detail) else { return }
        // A date nothing acts on, saved for the first time: the note offers a to-do for it.
        if case .day(let d) = value, case .detail(let id) = edit.target, edit.control == .day,
           MacDateTodoOffer.firstTime(entity: page.id, detail: id) {
            router.showToast("Saved", link: MacToastLink(label: "Add a to-do for this") { [router, page, edit] in
                router.activeSheet = .newTodoFor(page.id, title: MacDetailSheet.todoTitle(edit.label, page), due: d)
            })
        }
    }

    /// "Renew the Skoda's inspection": titled and about the thing already.
    static func todoTitle(_ label: String, _ page: EntityPage) -> String {
        TodoWords.renew(label, thing: HomeWords.inSentence(page))
    }

    private func todoForThis(_ d: Day) {
        dismiss()
        router.activeSheet = .newTodoFor(page.id, title: Self.todoTitle(edit.label, page), due: d)
    }

    private func remove() async {
        switch edit.target {
        case .detail(let id): await run(HomeDetails.save(type: page.entityType, id: id, value: .clear))
        case .free(let name?): await run(.free(name: name, value: nil))
        case .free(nil): dismiss()
        }
    }

    @discardableResult
    private func run(_ detail: HomeDetailSave?) async -> Bool {
        guard let detail else { failure = "That didn't work. Try again."; return false }
        saving = true
        defer { saving = false }
        do {
            let saved = try await HomeSaving.save(detail, entity: page.id, revision: openedRevision ?? "", store: store)
            dismiss()
            if case .free = edit.target { router.showToast("Saved", undo: saved.entry) }
            if case .detail(let id) = edit.target {
                let applianceField = page.entityType == .appliance &&
                    (["make", "model", "water_filter_model"].contains(id) || !ApplianceKinds.quickChoices(for: id, kind: HomeWords.text(page, "kind")).isEmpty)
                if carField != nil || applianceField || id == "oil_change_every" || [.provider, .person, .animal].contains(page.entityType) {
                    router.showToast("Saved", undo: saved.entry)
                }
            }
            return true
        } catch {
            if case .free = edit.target, (error as? CoreRefusal)?.code == .outOfRange {
                failure = "That name is already in use. Edit the existing detail or choose a different name."
            } else {
                failure = MacWords.failure(error)
            }
            return false
        }
    }
}

/// A whole day: month and year menus over the calendar (a date a year ahead is two clicks).
struct MacDayPicker: View {
    @Binding var day: Date
    let zone: TimeZone
    let today: Day
    var range: ClosedRange<Date>? = nil

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            HStack(spacing: MacSpace.s) {
                Picker("Month", selection: Binding(get: { Day(day, in: zone).month }, set: { day = set(month: $0) })) {
                    ForEach(1...12, id: \.self) { m in Text(HomeWords.monthName(m)).tag(m) }
                }
                .macMenuBox()
                Picker("Year", selection: Binding(get: { Day(day, in: zone).year }, set: { day = set(year: $0) })) {
                    ForEach((today.year - 20)...(today.year + 10), id: \.self) { y in Text(String(y)).tag(y) }
                }
                .macMenuBox()
            }
            Group {
                if let range {
                    DatePicker("Day", selection: $day, in: range, displayedComponents: .date)
                } else {
                    DatePicker("Day", selection: $day, displayedComponents: .date)
                }
            }
            .datePickerStyle(.graphical)
            .labelsHidden()
            .environment(\.timeZone, zone)
            .macChoiceTint()
            .padding(MacSpace.xs)
            .frame(maxWidth: .infinity)
            .macCard(radius: MacModal.cardRadius)
        }
    }

    /// The same day in another month or year, kept within that month.
    private func set(month: Int? = nil, year: Int? = nil) -> Date {
        let d = Day(day, in: zone)
        let m = month ?? d.month, y = year ?? d.year
        var c = Calendar(identifier: .gregorian)
        c.timeZone = zone
        let last = c.range(of: .day, in: .month, for: Day(year: y, month: m, day: 1)?.start(in: zone) ?? day)?.count ?? 28
        let next = (Day(year: y, month: m, day: min(d.day, last)) ?? d).start(in: zone)
        if let range { return min(range.upperBound, max(range.lowerBound, next)) }
        return next
    }
}

// MARK: A note

/// A note to add (nil) or change.
struct MacNoteEdit: Identifiable {
    let note: Note?
    var id: String { note?.id ?? "new" }
}

/// A dated note: the words, a date (today, up to a year ahead) and Private.
struct MacNoteSheet: View {
    let entity: RowID
    let edit: MacNoteEdit
    let store: HomeStore
    @Bindable var router: MacRouter

    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @State private var day = Date.now
    @State private var isPrivate = false
    @State private var failure: String?
    @State private var busy = false
    @FocusState private var typingNote: Bool

    var body: some View {
        MacModalSheet(edit.note == nil ? "New note" : "Note", width: 460, close: { dismiss() }) {
            TextField("Groomed. Asked for a shorter cut next time.", text: $text, axis: .vertical)
                .lineLimit(3...8)
                .textFieldStyle(.plain)
                .font(.mac(.item))
                .focused($typingNote)
                .macFieldBox(typing: typingNote)
            MacModalGroup {
                HStack(spacing: MacSpace.s) {
                    Text("Date").macText(.item).foregroundStyle(MacPalette.ink)
                    Spacer(minLength: MacSpace.xs)
                    MacDayField("Date", date: $day, in: ...Date.now.addingTimeInterval(366 * 86_400), zone: store.zone)
                }
                MacSwitchRow("Private", footnote: "Never shown on a family screen.", isOn: $isPrivate)
            }
        } foot: {
            MacSheetFoot(failure: failure) {
                if let n = edit.note {
                    Button("Remove", role: .destructive) { Task { await remove(n) } }.buttonStyle(.macDestructive).disabled(busy)
                }
            } cancel: {
                dismiss()
            } main: {
                ("Save", !text.trimmed.isEmpty && !busy, { Task { await save() } })
            }
        }
        .onAppear {
            text = edit.note?.text ?? ""
            isPrivate = edit.note?.isPrivateNote ?? false
            if let on = edit.note?.on { day = on.start(in: store.zone) }
        }
    }

    private func remove(_ n: Note) async {
        busy = true
        defer { busy = false }
        do {
            let done = try await store.change { try await $0.removeNote(n) }
            dismiss()
            router.showToast("Removed", undo: done.entry)
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func save() async {
        busy = true
        defer { busy = false }
        let t = text.trimmed
        let on = Day(day, in: store.zone)
        do {
            if let n = edit.note {
                let done = try await store.change { [isPrivate] in
                    try await $0.changeNote(n, on: on, text: t, isPrivate: isPrivate)
                }
                dismiss()
                router.showToast("Saved", undo: done.entry)
            } else {
                let done = try await store.change { [entity, isPrivate] in
                    try await $0.addNote(entity, on: on, text: t, isPrivate: isPrivate)
                }
                dismiss()
                router.showToast("Added", undo: done.entry)
            }
        } catch {
            failure = MacWords.failure(error)
        }
    }
}

// MARK: No longer here

/// "Biscuit is no longer here": When? on the calendar (today chosen, nothing after today), Why? as taps in one
/// fixed order, and Move to No longer here. Changing when and why reopens it on what was said.
struct MacGoneSheet: View {
    let page: EntityPage
    let store: HomeStore
    @Bindable var router: MacRouter
    var changing = false
    /// Called once it has moved (Edit closes too).
    var moved: () -> Void = {}

    @Environment(\.dismiss) private var dismiss
    @State private var day = Date.now
    @State private var why: String?
    @State private var reasons: [Choice] = []
    @State private var failure: String?
    @State private var busy = false

    private var name: String { HomeWords.capitalisedFirst(HomeWords.inSentence(page)) }

    var body: some View {
        MacModalSheet(changing ? "When and why" : "\(name) is no longer here", width: 460, close: { dismiss() }) {
            Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: MacSpace.s, verticalSpacing: MacSpace.m) {
                GridRow {
                    MacFormLabel("When?", width: 56)
                    MacDayField("When?", date: $day, in: ...Date.now, zone: store.zone)
                }
                if !reasons.isEmpty {
                    GridRow {
                        MacFormLabel("Why?", width: 56)
                        MacChoiceTaps(choices: HomeGoneReasons.ordered(reasons).map { (id: $0.id, label: HomeWords.word($0.id, label: $0.label)) }, chosen: $why)
                    }
                }
            }
        } foot: {
            MacSheetFoot(failure: failure, cancel: { dismiss() }) {
                (changing ? "Save" : "Move to No longer here", !busy, { Task { await move() } })
            }
        }
        .task { reasons = (try? await store.read { [type = page.entityType] in try await $0.goneReasons(type) }) ?? [] }
        .onAppear {
            guard changing, let left = page.left else { return }
            why = left.why
            if let on = left.on.flatMap(Day.init) { day = on.start(in: store.zone) }
        }
    }

    private func move() async {
        busy = true
        defer { busy = false }
        let on = Day(day, in: store.zone)
        let date = PartialDate(year: on.year, month: on.month, day: on.day)
        do {
            let done = try await store.change { [id = page.id, why] in try await $0.markGone(id, on: date, why: why) }
            dismiss()
            if changing {
                router.showToast("Saved", undo: done.entry)
                return
            }
            moved()
            // Back to Home, the note naming what moved, with the way to it.
            let id = page.id
            router.selectedEntityID = nil
            router.showToast(HomeGoneReasons.movedNote(name), undo: done.entry, link: MacToastLink(label: "See it under No longer here") { [router] in
                MacHomeNav.shared.showGone()
                router.openEntity(id)
            })
        } catch {
            failure = MacWords.failure(error)
        }
    }
}

// MARK: Who looks after what

/// From someone's page: "Who looks after Biscuit?", a search, the companies and people already in Who helps, and
/// Add a new provider; a click chooses, then "Provider role" with the helper's own line of work chosen to start. From a
/// helper's page: the people, animals and things, The whole household first, several ticked at once, added as
/// the helper's own trade ("Add as dentist"), with Provider role to say otherwise.
struct MacLooksAfterSheet: View {
    let page: EntityPage
    let store: HomeStore
    @Bindable var router: MacRouter

    struct Chosen: Hashable {
        let others: [RowID?]
        let name: String
        let does: String?
    }

    @Environment(\.dismiss) private var dismiss
    @State private var query = ""
    @State private var chosen: Chosen?
    @State private var job: String?
    @State private var ticked: [String] = []
    @State private var addingNew = false
    @State private var failure: String?
    @State private var busy = false

    @State private var showAll = false
    private var policy: (items: [EntitySummary], household: Bool)? {
        showAll ? nil : PageLinks.policyTargets(page, lists: store.lists)
    }
    private var fromProvider: Bool { page.entityType == .provider }

    private static let width: CGFloat = 460

    var body: some View {
        Group {
            if let chosen { whatFor(chosen) } else { picker }
        }
        .sheet(isPresented: $addingNew) {
            MacAddSheetHost(adding: .steps(.helper, words: query), store: store, router: router) { id, name, does in
                chosen = Chosen(others: [id], name: name, does: does)
                job = does.flatMap { d in HomeWords.helperTaps.contains { $0.id == d } ? d : nil }
            }
        }
    }

    private var candidates: [EntitySummary] {
        let l = store.lists
        let all = fromProvider ? (policy?.items ?? (l.people + l.animals + l.vehicles + l.appliances)) : PageLinks.providers(l.providers, for: page.entityType)
        return all.filter { $0.id != page.id && PageLinks.matches($0, query: query) }
    }

    private var picker: some View {
        let does = HomeWords.text(page, "does")
        return MacModalSheet(fromProvider ? (PageFacts.coverageLinks(page) ? "Who or what is covered?" : "Link people or items") : "Choose a provider",
                             width: Self.width, spacing: MacSpace.s, escapes: !fromProvider, close: { dismiss() }) {
            MacField("Search", text: $query)
            // The household to choose from, as one card: as tall as its rows, then it scrolls inside itself.
            MacSheetScroll(fitsUpTo: 380) {
                MacRows {
                    if fromProvider, query.isEmpty, policy?.household != false {
                        pickRow(key: "household", name: "The whole household", line: nil) { MacHouseholdPicture(size: 32) }
                    }
                    ForEach(candidates) { e in
                        pickRow(key: e.id, name: e.name, line: HomeWords.recordLine(e)) {
                            MacAvatarView(store: store, id: e.id, name: e.name, picture: e.picture, size: 32, symbol: MacHomeLines.symbol(e, in: store.lists))
                        }
                    }
                    if policy == nil, candidates.isEmpty, !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        Text(fromProvider ? "No matching records." : "No matching providers.").macText(.body).foregroundStyle(MacPalette.ink2).macRow()
                    }
                    if let policy {
                        if candidates.isEmpty && (!policy.household || !query.isEmpty) {
                            Text("No other matches for this coverage.").macText(.body).foregroundStyle(MacPalette.ink2)
                        }
                        Button("Show all records") { showAll = true }.buttonStyle(.macLink).macRow()
                    }
                    if !fromProvider {
                        Button { addingNew = true } label: {
                            Label("Add a new provider", systemImage: "plus").macText(.item).foregroundStyle(MacPalette.ink)
                                .frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                        }
                        .buttonStyle(.macRowHover)
                        .macRow()
                    }
                }
                .padding(.horizontal, MacModal.rowInset)
                .padding(.vertical, 2)
            }
            .macCard(radius: MacModal.cardRadius, clips: true)
            if fromProvider, !ticked.isEmpty, !query.isEmpty {
                Button("Clear search (\(ticked.count) selected)") { query = "" }.buttonStyle(.macLink)
            }
            if fromProvider, ticked.isEmpty { Text(PageFacts.coverageLinks(page) ? "Choose who or what this policy covers." : "Choose people, pets or items to link.").macText(.body).foregroundStyle(MacPalette.ink2) }
        } foot: {
            if fromProvider {
                MacSheetFoot(failure: failure) {
                    if policy == nil, does != nil {
                        Button("Change role") { chosen = chosenTicked(does: does); job = does }.buttonStyle(.macPush).disabled(ticked.isEmpty)
                    }
                } cancel: {
                    dismiss()
                } main: {
                    (PageFacts.coverageLinks(page) ? "Save links" : HomeLooksAfter.addButton(does), !ticked.isEmpty && !busy, {
                        let c = chosenTicked(does: does)
                        if let does { Task { await add(c, job: does) } } else { chosen = c }
                    })
                }
            }
        }
    }

    private func pickRow<P: View>(key: String, name: String, line: String?, @ViewBuilder picture: () -> P) -> some View {
        let label = HStack(spacing: MacSpace.s) {
            picture()
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text(name).macText(.item).foregroundStyle(MacPalette.ink)
                if let line { Text(line).macText(.body).foregroundStyle(MacPalette.ink2) }
            }
            Spacer(minLength: 0)
        }
        .contentShape(Rectangle())
        return Group {
            if fromProvider {
                // A choice of several: the Mac's checkboxes, never radio circles, level with the middle of the row;
                // a click anywhere on the row ticks it too.
                let on = Binding(get: { ticked.contains(key) }, set: { on in
                    if on != ticked.contains(key) { ticked = PageLinks.toggle(key, in: ticked) }
                })
                HStack(spacing: MacSpace.xs) {
                    Toggle(name, isOn: on).toggleStyle(.checkbox).labelsHidden()
                        .accessibilityLabel([name, line].compactMap { $0 }.joined(separator: ", "))
                    Button { on.wrappedValue.toggle() } label: { label }
                        .buttonStyle(.plain)
                        .accessibilityHidden(true)
                }
            } else {
                Button {
                    if let e = store.entity(key) {
                        chosen = Chosen(others: [e.id], name: e.linkName, does: e.kind)
                        job = e.kind.flatMap { d in HomeWords.helperTaps.contains { $0.id == d } ? d : nil }
                    }
                } label: {
                    HStack(spacing: MacSpace.s) {
                        label
                        Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
            }
        }
        .macRow()
    }

    private func chosenTicked(does: String?) -> Chosen {
        let others: [RowID?] = ticked.map { $0 == "household" ? nil : $0 }
        let names = ticked.map { key in key == "household" ? "The whole household" : (store.entity(key)?.linkName ?? "") }
        return Chosen(others: others, name: HomeWords.list(names), does: does)
    }

    private func whatFor(_ c: Chosen) -> some View {
        MacModalSheet("Provider role", subtitle: c.name, width: Self.width, close: { dismiss() }) {
            MacChoiceTaps(choices: HomeWords.helperTaps, chosen: $job, canClear: false)
                .frame(maxWidth: .infinity, alignment: .leading)
            if job == nil { Text("Tap what they do.").macText(.body).foregroundStyle(MacPalette.ink2) }
        } foot: {
            MacSheetFoot(failure: failure) {
                Button { failure = nil; chosen = nil } label: { Label("Back", systemImage: "chevron.left") }.buttonStyle(.macPush)
            } cancel: {
                dismiss()
            } main: {
                (HomeLooksAfter.addButton(job), job != nil && !busy, { Task { await add(c, job: job ?? "other") } })
            }
        }
    }

    private func add(_ c: Chosen, job: String) async {
        busy = true
        defer { busy = false }
        do {
            let done: Done
            if fromProvider {
                done = try await store.change { [provider = page.id] in
                    try await $0.addUses(provider: provider, entities: c.others, job: job)
                }
            } else {
                guard let provider = c.others.first ?? nil else { return }
                done = try await store.change { [entity = page.id] in try await $0.addUse(entity: entity, provider: provider, job: job) }
            }
            dismiss()
            router.showToast("Added", undo: done.entry)
        } catch {
            failure = MacWords.failure(error)
        }
    }
}

// MARK: The face tray

/// "A picture for Biscuit": the picture large, the tray under it (a photo first, their letter, the kind's own
/// painted faces, All faces); a click chooses, Save saves, Cancel leaves it as it was.
struct MacPictureSheet: View {
    @State var draft: PortraitDraft
    let store: HomeStore
    let router: MacRouter

    @Environment(\.dismiss) private var dismiss
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var failure: String?
    @State private var saving = false

    var body: some View {
        MacModalSheet("A picture for \(draft.name)", width: 560, close: { dismiss() }) {
            Group {
                if let photo = draft.photo {
                    Image(nsImage: photo).resizable().scaledToFill().frame(width: 96, height: 96).clipShape(Circle())
                } else {
                    MacAvatarView(store: store, id: draft.entity, name: draft.name, picture: draft.shown, size: 96)
                }
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, MacSpace.xxs)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.3), value: draft.shown)
            MacFaceTray(name: draft.name, id: draft.entity, type: draft.type, kind: draft.kind,
                        current: draft.shown, pendingPhoto: draft.photo != nil, isSelf: draft.entity == store.me, store: store) {
                draft.choice = $0
            }
        } foot: {
            MacSheetFoot(failure: failure, cancel: { dismiss() }) {
                ("Save", draft.changed && !saving, { Task { await save() } })
            }
        }
    }

    private func save() async {
        guard !saving, draft.changed else { return }
        saving = true
        defer { saving = false }
        do {
            let receipt = try await store.savePortrait(draft)
            if let entry = receipt.entry { router.showToast("Picture changed", undo: entry) }
            dismiss()
        } catch {
            failure = MacWords.failure(error)
        }
    }
}

/// The tray: Choose a photo first (a Mac has no camera here: a photo file), their letter (a finished choice), the
/// kind's own painted faces, and All faces last.
struct MacFaceTray: View {
    let name: String
    let id: String
    let type: EntityType
    var kind: String?
    let current: String?
    var pendingPhoto = false
    var isSelf = false
    /// Faces someone else in the household already has: offered after the rest (FaceTray.swift).
    var used: Set<String> = []
    let store: HomeStore
    /// Their own colour, where the household doesn't hold them yet (setup's page): the ring round their letter and
    /// their chosen face.
    var colour: Color? = nil
    /// One row only (a form's Picture, where it sits among other fields): as many of the kind's faces as fit beside
    /// the three captioned tiles, the rest in All faces. Elsewhere (setup, the picture sheet) the faces wrap.
    var oneRow = false
    let pick: (PictureChoice) -> Void

    @State private var fitting: MacFittingPhoto?
    @State private var allFaces = false
    /// The tray's width, for `oneRow`.
    @State private var width: CGFloat = 0

    /// A captioned tile's width (Choose a photo, Their letter, All faces), its words on one line.
    static let captionWidth: CGFloat = 84
    static let faceSide: CGFloat = 56

    /// How many faces fit one row beside the three captioned tiles at `width` (all of them while it's unmeasured).
    static func facesInOneRow(width: CGFloat, of count: Int) -> Int {
        guard width > 0 else { return count }
        // In one row every tile is a captioned tile's width, so the circles stand evenly apart.
        let room = width - 3 * captionWidth - 3 * MacSpace.s
        return max(1, min(count, Int((room + MacSpace.s) / (captionWidth + MacSpace.s))))
    }

    private var faces: [Face] {
        var own = Array(FaceTrayOrder.usedLast(FaceTrayOrder.own(for: type, kind: kind), used: used).prefix(24))
        // One chosen from All faces that isn't among the kind's own comes first.
        if let current, let face = Faces.named(current), !own.contains(face) { own.insert(face, at: 0) }
        // One row, never a lone face and All faces wrapped onto a second: the rest are in All faces.
        guard oneRow else { return own }
        // The chosen face is always in the row: first.
        if let current, let i = own.firstIndex(where: { $0.id == current }), i > 0 { own.insert(own.remove(at: i), at: 0) }
        return Array(own.prefix(Self.facesInOneRow(width: width, of: own.count)))
    }

    var body: some View {
        MacFlowLayout(spacing: MacSpace.s) {
            tile(caption: "Choose a photo", chosen: pendingPhoto) { symbolTile("photo.on.rectangle") } action: { choosePhoto() }
            tile(caption: type == .animal ? "A paw" : FaceTrayOrder.letterCaption(isSelf: isSelf), chosen: !pendingPhoto && current == nil) {
                MacAvatarView(store: store, id: id, name: name, picture: nil, ring: !pendingPhoto && current == nil ? ring : colour, size: Self.faceSide,
                              animal: type == .animal)
            } action: { pick(.letter) }
            ForEach(faces) { f in
                tile(caption: nil, chosen: !pendingPhoto && current == f.id) {
                    MacAvatarView(store: store, id: id, name: name, picture: f.id, ring: !pendingPhoto && current == f.id ? ring : nil, size: Self.faceSide)
                } action: { pick(.face(f.id)) }
                .frame(width: oneRow ? Self.captionWidth : nil)
                .help(f.label)
                .accessibilityLabel(f.label)
            }
            tile(caption: "All faces") { symbolTile("square.grid.3x3") } action: { allFaces = true }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
        .sheet(item: $fitting) { f in
            MacPhotoFit(name: name, image: f.image) { cropped in pick(.photo(cropped)) }
        }
        .sheet(isPresented: $allFaces) {
            MacAllFacesSheet(name: name, id: id, current: current, store: store) { face in pick(.face(face)) }
        }
    }

    /// The chosen picture's ring: their own colour, ink for something with none (`MacFaceChoice`'s).
    private var ring: Color { colour ?? store.entity(id)?.colour.map { MacPalette.person($0) } ?? MacPalette.ink }

    /// A tile that isn't a face (Choose a photo, All faces): its symbol on the row's white with the field's edge.
    private func symbolTile(_ symbol: String) -> some View {
        ZStack {
            Circle().fill(MacPalette.row)
            Circle().strokeBorder(MacPalette.ink.opacity(MacFieldBox.edge), lineWidth: 1)
            Image(systemName: symbol).font(.system(size: 19, weight: .medium)).foregroundStyle(MacPalette.ink)
        }
    }

    private func tile<P: View>(caption: String?, chosen: Bool = false, @ViewBuilder picture: () -> P, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            VStack(spacing: MacSpace.xxs) {
                picture()
                    .frame(width: Self.faceSide, height: Self.faceSide)
                    .overlay(alignment: .bottomTrailing) { if chosen { MacChosenBadge(side: 18).offset(x: 1, y: 1) } }
                if let caption {
                    Text(caption).macText(.small).foregroundStyle(MacPalette.ink).lineLimit(1).minimumScaleFactor(0.9)
                        .multilineTextAlignment(.center).frame(width: Self.captionWidth)
                }
            }
        }
        .buttonStyle(.macFaceHover)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }

    private func choosePhoto() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.image]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.message = "Choose a photo of \(name)"
        panel.begin { response in
            guard response == .OK, let url = panel.url, let image = NSImage(contentsOf: url) else { return }
            Task { @MainActor in fitting = MacFittingPhoto(image: image) }
        }
    }
}

struct MacFittingPhoto: Identifiable {
    let id = UUID()
    let image: NSImage
}

/// Every face, in groups: Grown-ups, Older, Teenagers, Children, Babies, Animals, Cars and bikes, Things.
struct MacAllFacesSheet: View {
    let name: String
    let id: String
    let current: String?
    let store: HomeStore
    let chose: (String) -> Void
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let ring = store.entity(id)?.colour.map { MacPalette.person($0) } ?? MacPalette.ink
        // Something to choose from: a click chooses and closes; its × (Escape) leaves it as it was.
        MacModalSheet("All faces", width: 560, height: 560, scroll: .fills, spacing: MacSpace.l, close: { dismiss() }) {
            ForEach(Faces.groups, id: \.heading) { g in
                let faces = Faces.all.filter { $0.id != Faces.household && g.has($0) }
                if !faces.isEmpty {
                    VStack(alignment: .leading, spacing: MacSpace.s) {
                        MacModalHeading(g.heading)
                        MacFlowLayout(spacing: MacSpace.s) {
                            ForEach(faces) { f in
                                Button {
                                    chose(f.id)
                                    dismiss()
                                } label: {
                                    MacAvatarView(store: store, id: id, name: name, picture: f.id, ring: current == f.id ? ring : nil, size: 56)
                                        .overlay(alignment: .bottomTrailing) { if current == f.id { MacChosenBadge(side: 18).offset(x: 1, y: 1) } }
                                }
                                .buttonStyle(.macFaceHover)
                                .help(f.label)
                                .accessibilityLabel(f.label)
                                .accessibilityAddTraits(current == f.id ? .isSelected : [])
                            }
                        }
                    }
                }
            }
        }
    }
}

/// "Fit Biscuit's photo": the photo under a circle, moved with a drag and sized with the slider (or a pinch on the
/// trackpad); Use photo. "Photos stay on your family's phones." is said the first time.
struct MacPhotoFit: View {
    let name: String
    let image: NSImage
    let use: (NSImage) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var fit = PhotoFraming()
    @SwiftUI.AppStorage("home.photoLineShown") private var lineShown = false
    @State private var showLine = false

    var body: some View {
        MacModalSheet("Fit \(name)'s photo", width: 400, close: { dismiss() }) {
            VStack(spacing: MacSpace.m) {
                PhotoFramingControls(name: name, image: Image(nsImage: image), pixels: MacPhotoCrop.pixelSize(image),
                                     night: MacPalette.night, cream: MacPalette.cream, control: MacPalette.controlOn,
                                     radius: MacModal.cardRadius, fit: $fit)
                if showLine {
                    Text("Photos stay on your family's phones.").macText(.body).foregroundStyle(MacPalette.ink2)
                }
            }
            .frame(maxWidth: .infinity)
        } foot: {
            MacSheetFoot(cancel: { dismiss() }) {
                ("Use photo", true, {
                    lineShown = true
                    if let cropped = MacPhotoCrop.crop(image, diameter: PhotoFraming.diameter, offset: fit.offset, zoom: fit.zoom) { use(cropped) }
                    dismiss()
                })
            }
        }
        .onAppear { showLine = !lineShown }
    }
}

/// The square under the circle, cut from the photo. Checked in Tests/MacHomeTests.swift.
enum MacPhotoCrop {
    static func pixelSize(_ image: NSImage) -> CGSize {
        guard let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return image.size }
        return CGSize(width: cg.width, height: cg.height)
    }

    /// The part of the photo (in its pixels, top-left origin) under a circle of `diameter` points, with the photo
    /// fitted so its shorter side fills the circle at zoom 1, then zoomed and moved by `offset` points.
    static func rect(pixels: CGSize, diameter: CGFloat, offset: CGSize, zoom: CGFloat) -> CGRect {
        PhotoFraming.crop(pixels, diameter: diameter, offset: offset, zoom: zoom).integral
    }

    static func crop(_ image: NSImage, diameter: CGFloat, offset: CGSize, zoom: CGFloat) -> NSImage? {
        guard let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return nil }
        let r = rect(pixels: CGSize(width: cg.width, height: cg.height), diameter: diameter, offset: offset, zoom: zoom)
        guard let cut = cg.cropping(to: r) else { return nil }
        return NSImage(cgImage: cut, size: CGSize(width: cut.width, height: cut.height))
    }
}
