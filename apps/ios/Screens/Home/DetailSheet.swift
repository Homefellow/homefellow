import SwiftUI

// Changing one detail (docs/app.md section 15): a small sheet with that one value and its control (taps for a
// choice, the birthday wheels or the calendar for a date, a field for words), Save at the top right. "Something
// else" asks for a name and a value. A detail that's said can be taken back with Remove, so a slip doesn't stay.

struct HomeDetailSheet: View {
    let edit: HomeDetailEdit
    let entity: RowID
    let type: EntityType
    let revision: String
    /// A child's birthday: the year wheel puts a child's years nearest.
    var child = false

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @State private var freeName = ""
    @State private var word: String?
    @State private var date = DateDraft()
    @State private var registration: HomeDetailValue = .clear
    @State private var day = Date.now
    @State private var year: Int?
    @State private var interval = Length(3, .months)!
    @State private var yes: Bool?
    @State private var failure: String?
    @State private var saving = false
    /// Who set it, as the core says: "Set by Jo on November 3".
    @State private var setBy: String?
    @State private var addingTodo = false
    @State private var filterTodo = false
    @State private var openedRevision: String?
    @Environment(\.scenePhase) private var phase
    @State private var accountLocked = false
    private var energyField: EnergyField? { detailID.flatMap(EnergyField.init(rawValue:)) }
    private var airFilter: Bool { type == .appliance && detailID == "filter_size" }
    private var applianceChoices: [String] {
        type == .appliance ? ApplianceKinds.quickChoices(for: detailID, kind: item?.kind) : []
    }
    @FocusState private var focused: Bool

    private var detailID: String? { if case .detail(let id) = edit.target { id } else { nil } }

    private var item: EntitySummary? { store.entity(entity) }
    private var isRegistration: Bool { type == .vehicle && detailID == "registration_expires" }
    private var car: Bool { type == .vehicle && item?.kind == "car" }
    private var tileEditor: Bool {
        if car && ["make", "model", "year"].contains(detailID) { return true }
        return type == .appliance && detailID == "make"
    }

    private var isNew: Bool {
        if case .free(nil) = edit.target { return true }
        return edit.current == .clear
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    if accountLocked {
                        Button("Unlock to continue") {
                            Task { accountLocked = !(await HomeFaceID.unlock(reason: "Change the " + edit.label.lowercased())) }
                        }
                    } else {
                        control.listRowBackground(Palette.row)
                    }
                } footer: {
                    VStack(alignment: .leading, spacing: Space.xxs) {
                        if let failure { FailedLine(text: failure) }
                        if let setBy { Text(setBy).hfText(.small).foregroundStyle(Palette.ink2) }
                    }
                }
                if airFilter, case .text(let size) = value {
                    Section {
                        Button(edit.current == value ? "Set a reminder" : "Save and set a reminder") {
                            Task {
                                if edit.current != value {
                                    guard let change = HomeDetails.save(type: type, id: "filter_size", value: .text(size)),
                                          await run(change, closing: false) else { return }
                                }
                                filterTodo = true
                            }
                        }.disabled(saving)
                    } footer: {
                        Text("Choose when to change this filter. Saving the size alone won’t schedule anything.")
                    }
                }
                if HomeDetails.nothingActsOn(edit) {
                    // Nothing in version 1 reminds about this date: a to-do for it is one tap away.
                    Section {
                        Button("Add a to-do for this") { addingTodo = true }
                            .foregroundStyle(Palette.ink)
                            .listRowBackground(Palette.row)
                    }
                }
                if !isNew && !accountLocked {
                    Section {
                        Button("Remove", role: .destructive) { Task { await remove() } }
                            .foregroundStyle(Palette.error)
                            .listRowBackground(Palette.row)
                    }
                }
            }
            .personalForm()
            .navigationTitle(edit.label)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await save() } }.disabled(accountLocked || value == nil || saving)
                }
            }
            .onChange(of: phase) { _, next in
                if detailID == "account" || edit.reviewOnly, !isNew, next != .active { accountLocked = true }
            }
            .onAppear(perform: start)
            .task { await lookUpWhoSet() }
        }
        .sheet(isPresented: $filterTodo, onDismiss: { dismiss() }) {
            let name = store.entity(entity)?.name ?? "Air filter"
            NewTodoSheet(beforeEvent: nil, title: "Change filter · \(name) · \(text.trimmingCharacters(in: .whitespacesAndNewlines))", about: [entity])
        }
        .sheet(isPresented: $addingTodo) {
            // Titled and about the thing already: "Renew the Skoda's inspection".
            let e = store.entity(entity)
            let thing = HomeWords.inSentence(e?.name ?? "", type: type, kind: e?.kind)
            NewTodoSheet(beforeEvent: nil, day: Day(day, in: store.zone), title: TodoWords.renew(edit.label, thing: thing), about: [entity])
        }
        .presentationDetents(detents)
        .presentationDragIndicator(.visible)
    }

    private var detents: Set<PresentationDetent> {
        if !applianceChoices.isEmpty || tileEditor { return [.large] }
        switch edit.control {
        case .day, .birthday, .partial: return [.large]
        default: return [.medium, .large]
        }
    }

    @ViewBuilder private var control: some View {
        if edit.reviewOnly {
            Text(text).textSelection(.enabled)
            Text("This earlier detail is separate. Check the number in the main record before removing it.")
        } else if case .free = edit.target {
            TextField("Name", text: $freeName, prompt: FieldPrompt.of("Name")).font(.hf(.item)).focused($focused).autocorrectionDisabled()
            TextField("Value", text: $text, prompt: FieldPrompt.of("Value")).font(.hf(.item))
        } else if isRegistration {
            RegistrationEditor(label: edit.label, value: $registration, store: store)
        } else {
            switch edit.control {
            case .text(let k):
                if tileEditor { suggestions }
                if let field = energyField, !field.choices.isEmpty {
                    EnergyChoices(field: field, text: $text)
                        .padding(.vertical, Space.xs)
                    if field == .panels, EnergyField.invalidCount(text) {
                        Text(EnergyField.countHint).hfText(.small).foregroundStyle(Palette.ink)
                    }
                }
                if !applianceChoices.isEmpty {
                    VStack(alignment: .leading, spacing: Space.s) {
                        if let unit = item {
                            Text(unit.name).hfText(.item)
                            if detailID != "location", let line = HomeLines.line(unit) {
                                Text(line).hfText(.small).foregroundStyle(Palette.ink2)
                            }
                        }
                        if airFilter {
                            Text("Match the size printed on the edge of the filter, or type it below.").hfText(.body)
                        } else if detailID != "location" {
                            Text("Where do you find the filter?").hfText(.body)
                        } else if item?.kind == "other" {
                            Text(HouseholdArea.customDestination(text)).hfText(.body).foregroundStyle(Palette.ink2)
                        }
                        HomeFlowLayout(spacing: Space.xs) {
                            ForEach(applianceChoices, id: \.self) { choice in
                                AddCapsule(label: choice, chosen: text.localizedCaseInsensitiveCompare(choice) == .orderedSame) { focused = false; text = choice }
                                    .buttonStyle(.borderless)
                            }
                        }
                    }
                    .padding(.vertical, Space.s)
                }
                let placeholder = airFilter ? "Another size" : edit.label
                TextField(placeholder, text: $text, prompt: FieldPrompt.of(placeholder))
                    .font(.hf(.item))
                    .focused($focused)
                    .keyboardType(energyField == .storage || energyField == .power ? .decimalPad : keyboard(k))
                    .textContentType(contentType(k))
                    // A detail's words are a name, a maker, a model or a place: kept as typed, words in capitals
                    // (a place in sentence case).
                    .textInputAutocapitalization(k == .plain ? (detailID == "location" ? .sentences : .words) : .never)
                    .autocorrectionDisabled()
            case .choice:
                HomeChoiceTaps(choices: edit.choices.map { (id: $0.id, label: HomeWords.word($0.id, label: $0.label)) }, chosen: $word, canClear: false)
                    .padding(.vertical, Space.xs)
            case .birthday:
                DateWheels(draft: $date, mode: .birthday, child: child)
            case .partial:
                DateWheels(draft: $date, mode: .partial,
                           years: HomeDetails.partialYears(for: detailID ?? "", today: store.today, selected: date.year))
            case .day:
                // The month and the year chosen straight away (a date a year ahead is two taps), then the day.
                HStack(spacing: Space.s) {
                    Picker("Month", selection: Binding(get: { HomeMonthYear.month(of: day, in: store.zone) },
                                                       set: { day = HomeMonthYear.set(day, month: $0, in: store.zone) })) {
                        ForEach(1...12, id: \.self) { m in Text(HomeWords.monthName(m)).tag(m) }
                    }
                    Picker("Year", selection: Binding(get: { HomeMonthYear.year(of: day, in: store.zone) },
                                                      set: { day = HomeMonthYear.set(day, year: $0, in: store.zone) })) {
                        ForEach(HomeMonthYear.years(around: store.today.year), id: \.self) { y in Text(String(y)).tag(y) }
                    }
                }
                .pickerStyle(.menu)
                .labelsHidden()
                .tint(Palette.ink)
                .frame(maxWidth: .infinity, alignment: .leading)
                DatePicker(edit.label, selection: $day, displayedComponents: .date)
                    .datePickerStyle(.graphical)
                    .tint(Palette.ink)
                    .environment(\.timeZone, store.zone)
            case .year:
                if car {
                    VehicleYears(model: VehicleLists.bundled.model("car", make: item?.make, name: item?.model),
                                 current: item?.year, selection: year) { year = $0 }
                        .padding(.vertical, Space.s)
                    if let year { LabeledContent("Selected", value: String(year)) }
                } else {
                    YearWheel(year: $year)
                }
            case .length:
                HomeIntervalEditor(interval: $interval)
            case .yesNo:
                Picker(edit.label, selection: $yes) {
                    if yes == nil { Text("Choose").tag(Bool?.none) }
                    Text("Yes").tag(Bool?.some(true))
                    Text("No").tag(Bool?.some(false))
                }
            }
        }
    }

    @ViewBuilder private var suggestions: some View {
        if detailID == "make" {
            let names = car ? VehicleLists.bundled.gridMakes("car") : BrandLists.bundled.brands(item?.kind)
            if !names.isEmpty {
                TileGrid(items: names, across: NameTile.columns(typeSize)) { name in
                    NameTile(name: name, chosen: text == name) { focused = false; text = name }
                }
                .padding(.vertical, Space.s)
            }
            if car, let existing = item?.model, text != item?.make {
                Text("The model will stay \(existing). You can change it separately.").hfText(.small)
            }
        } else if car && detailID == "model" {
            let models = VehicleLists.bundled.models("car", make: item?.make)
            if !models.isEmpty {
                VehicleModelTiles(models: models, current: text, year: item?.year) { focused = false; text = $0.name }
                    .padding(.vertical, Space.s)
            }
            if let year = item?.year, let model = models.first(where: { $0.name == text }),
               !model.years(thisYear: store.today.year).contains(year) {
                Text("Our list doesn’t include \(String(year)) for this model. Your saved year will stay.").hfText(.small)
            }
        }
    }

    /// What the control says now, or nil while it isn't something to save.
    private var value: HomeDetailValue? {
        if edit.reviewOnly { return nil }
        if isRegistration { return registration == .clear && isNew ? nil : registration }
        if case .free = edit.target {
            let n = freeName.trimmingCharacters(in: .whitespaces), v = text.trimmingCharacters(in: .whitespaces)
            return n.isEmpty || v.isEmpty ? nil : .text(v)
        }
        switch edit.control {
        case .text(.number):
            if energyField == .panels, EnergyField.invalidCount(text) { return nil }
            return Int(text.trimmingCharacters(in: .whitespacesAndNewlines)).map(HomeDetailValue.number)
        case .text:
            let t = text.trimmingCharacters(in: .whitespacesAndNewlines)
            return t.isEmpty ? nil : .text(t)
        case .choice: return word.map { .word($0) }
        case .birthday: return date.date(.birthday).map { .partial($0) }
        case .partial: return date.date(.partial).map { .partial($0) }
        case .day: return .day(Day(day, in: store.zone))
        case .year: return year.map { .number($0) }
        case .length: return .length(interval)
        case .yesNo: return yes.map(HomeDetailValue.yesNo)
        }
    }

    private func start() {
        guard openedRevision == nil else { return }
        openedRevision = revision
        if isRegistration { registration = edit.current }
        if case .free(.some) = edit.target { freeName = edit.label }
        switch edit.current {
        case .text(let s): text = s
        case .word(let w): word = w
        case .partial(let p): date = DateDraft(p)
        case .day(let d): day = d.start(in: store.zone)
        case .number(let n): if edit.control == .year { year = n } else { text = String(n) }
        case .length(let l): interval = l
        case .yesNo(let b): yes = b
        case .clear:
            // The birthday wheels start on no date chosen, with the month wheel at the current month.
            if edit.control == .birthday { date = DateDraft(month: Calendar.current.component(.month, from: .now)) }
        }
        if case .text = edit.control, applianceChoices.isEmpty, !tileEditor, energyField?.choices.isEmpty != false { focused = true }
        if case .free = edit.target { focused = true }
    }

    /// The line it lives in: a column of its type's table, or one of the entity's details.
    private func lookUpWhoSet() async {
        guard !isNew, let line = HomeSaving.whoSetLine(edit.target, type: type) else { return }
        guard let s = try? await store.read({ [entity] in try await $0.whoSet(table: line.table, row: entity, column: line.column) }) else { return }
        setBy = HomeWords.setBy(s, today: store.today)
    }

    private func save() async {
        guard let value else { return }
        let detail: HomeDetailSave?
        switch edit.target {
        case .detail(let id): detail = HomeDetails.save(type: type, id: id, value: value)
        case .free(let old):
            let key = HomeDetails.freeKey(original: old, label: edit.label, edited: freeName)
            detail = HomeDetails.saveFree(name: key, value: text, previousName: old)
        }
        guard await run(detail) else { return }
        // A date nothing acts on, saved for the first time: the note offers a to-do for it.
        if case .day(let d) = value, case .detail(let id) = edit.target, edit.control == .day,
           HomeDateTodoOffer.firstTime(entity: entity, detail: id) {
            router.show("Saved", go: ("Add a to-do for this", { HomeNav.shared.todoForDay(d) }))
        }
    }

    private func remove() async {
        switch edit.target {
        case .detail(let id): await run(HomeDetails.save(type: type, id: id, value: .clear))
        case .free(let name?): await run(.free(name: name, value: nil))
        case .free(nil): dismiss()
        }
    }

    @discardableResult
    private func run(_ detail: HomeDetailSave?, closing: Bool = true) async -> Bool {
        guard let detail else { failure = "That didn't work. Try again."; return false }
        saving = true
        defer { saving = false }
        do {
            let saved = try await HomeSaving.save(detail, entity: entity, revision: openedRevision ?? "", store: store)
            if closing {
                dismiss()
                let contactOrCare = type == .provider || type == .person || type == .animal
                let identity = type == .appliance && (detailID == "make" || detailID == "model")
                if (detailID == nil || !applianceChoices.isEmpty || identity || detailID == "water_filter_model"
                    || detailID == "oil_change_every" || tileEditor || isRegistration || contactOrCare),
                   let entry = saved.entry {
                    router.show("Saved", undo: AddModel.undoing(entry, store: store, router: router))
                }
            }
            return true
        } catch let refusal as CoreRefusal {
            if case .free = edit.target, refusal.code == .outOfRange {
                failure = "That name is already in use. Edit the existing detail or choose a different name."
            } else {
                failure = refusal.words(for: .saving)
            }
        } catch {
            failure = "That didn't work. Try again."
        }
        return false
    }

    private func keyboard(_ k: HomeDetailControl.Keyboard) -> UIKeyboardType {
        switch k {
        case .plain: .default
        case .phone: .phonePad
        case .email: .emailAddress
        case .url: .URL
        case .account: .asciiCapable
        case .number: .numberPad
        }
    }

    private func contentType(_ k: HomeDetailControl.Keyboard) -> UITextContentType? {
        switch k {
        case .phone: .telephoneNumber
        case .email: .emailAddress
        case .url: .URL
        default: nil
        }
    }
}

/// "Add a detail": what its kind could have that isn't said yet, then Something else, as rows in a small sheet.
struct HomeAddDetailSheet: View {
    enum Choice: Equatable {
        case detail(ShownDetail)
        case free
    }

    let page: EntityPage
    let chose: (Choice) -> Void
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                ForEach(HomeDetails.sections(HomeDetails.unsaid(page), on: page)) { section in
                    Section(section.heading) { detailRows(section.fields) }
                }
                Button { pick(.free) } label: {
                    Text("Something else").hfText(.item).foregroundStyle(Palette.ink)
                        .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading).contentShape(Rectangle())
                }
                .listRowBackground(Palette.row)
            }
            .listStyle(.insetGrouped)
            .personalForm()
            .navigationTitle("Add a detail")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }

    private func detailRows(_ details: [ShownDetail]) -> some View {
        ForEach(details) { d in
            Button { pick(.detail(d)) } label: {
                Text(HomeDetails.label(d, on: page)).hfText(.item).foregroundStyle(Palette.ink)
                    .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading).contentShape(Rectangle())
            }
            .listRowBackground(Palette.row)
        }
    }

    private func pick(_ c: Choice) {
        chose(c)
        dismiss()
    }
}

/// "Add a to-do for this" in the note after saving a date nothing acts on, the first time for each detail.
enum HomeDateTodoOffer {
    private static let key = "home.dateTodoOffered"

    /// True the first time for this detail of this entity (and remembered), false after.
    static func firstTime(entity: RowID, detail: String, _ defaults: UserDefaults = .standard) -> Bool {
        var seen = Set(defaults.stringArray(forKey: key) ?? [])
        let id = entity + "/" + detail
        guard !seen.contains(id) else { return false }
        seen.insert(id)
        defaults.set(Array(seen.prefix(500)), forKey: key)
        return true
    }
}

/// The month and year menus over a whole day's calendar. Checked in HomeLogicTests.swift.
enum HomeMonthYear {
    static func month(of date: Date, in zone: TimeZone) -> Int { Day(date, in: zone).month }
    static func year(of date: Date, in zone: TimeZone) -> Int { Day(date, in: zone).year }

    /// Years offered: twenty back, ten ahead.
    static func years(around year: Int) -> [Int] { Array((year - 20)...(year + 10)) }

    /// The same day in another month or year, kept within that month (January 31 to February is the 28th or 29th).
    static func set(_ date: Date, month: Int? = nil, year: Int? = nil, in zone: TimeZone) -> Date {
        let d = Day(date, in: zone)
        let m = month ?? d.month, y = year ?? d.year
        let last = DateDraft.days(month: m, year: y)
        return (Day(year: y, month: m, day: min(d.day, last)) ?? d).start(in: zone)
    }
}
