import AppKit
import MapKit
import SwiftUI

// Home's sheets on a Mac: a page's Edit (every field, its typed details, its colour), putting two people together,
// finding a business on Apple Maps, and asking about a page. Dates are picked from menus, never typed (docs/app.md,
// "What a builder must not do").

/// A date picked from menus (month, day, year), kept as the text the core reads: `--MM-DD`, `YYYY`, `YYYY-MM` or
/// `YYYY-MM-DD`; empty while it isn't a whole answer for its kind.
struct MacDateMenus: View {
    /// Which parts a date has, and which may be left out.
    enum Kind {
        /// Month and day; the year may be "No year".
        case birthday
        /// A year; the month and the day may be left out (the day only with a month).
        case partial
        /// A year, and a month that may be left out; never a day.
        case yearAndMonth
        /// A month and a year.
        case monthOfYear
        /// A whole day.
        case day

        var hasDay: Bool { self == .birthday || self == .partial || self == .day }
        var monthMayBeLeftOut: Bool { self == .partial || self == .yearAndMonth }
    }

    let label: String
    let kind: Kind
    @Binding var text: String
    /// The years offered, in menu order.
    let years: [Int]
    /// Standing on the paper by itself (a detail's own sheet): each menu in the field's box, no label beside them.
    var boxed = false
    /// Full forms keep an incomplete pick across disclosure and scrolling.
    var unfinished: Binding<DateDraft?>? = nil

    @State private var month: Int?
    @State private var day: Int?
    @State private var year: Int?

    /// Years already gone, this year first: for a birthday, when something was born or put in.
    static func pastYears(from today: Day) -> [Int] { Array(stride(from: today.year, through: 1900, by: -1)) }
    /// This year and those ahead: for when something runs out.
    static func comingYears(from today: Day) -> [Int] { Array((today.year - 10)...(today.year + 30)) }

    private static let monthNames = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]

    private var offeredYears: [Int] {
        guard let year, !years.contains(year) else { return years }
        return [year] + years
    }

    private var daysInMonth: Int {
        guard let month else { return 31 }
        switch month {
        case 2:
            guard let year else { return 29 }
            return (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 ? 29 : 28
        case 4, 6, 9, 11: return 30
        default: return 31
        }
    }

    /// What the menus say, as the core's text; empty while a needed part isn't chosen.
    private var composed: String {
        switch kind {
        case .birthday:
            guard let month, let day else { return "" }
            return PartialDate(year: year, month: month, day: day)?.description ?? ""
        case .partial:
            guard let year else { return "" }
            guard let month else { return PartialDate(year: year, month: nil, day: nil)?.description ?? "" }
            return PartialDate(year: year, month: month, day: day)?.description ?? ""
        case .yearAndMonth:
            guard let year else { return "" }
            return PartialDate(year: year, month: month, day: nil)?.description ?? ""
        case .monthOfYear:
            guard let year, let month else { return "" }
            return PartialDate(year: year, month: month, day: nil)?.description ?? ""
        case .day:
            guard let year, let month, let day else { return "" }
            return PartialDate(year: year, month: month, day: day)?.description ?? ""
        }
    }

    var body: some View {
        Group {
            if boxed {
                menus
            } else {
                LabeledContent(label) { menus.labelsHidden().fixedSize() }
            }
        }
        .onAppear { read() }
        .onChange(of: text) { _, _ in if text != composed { read() } }
        .onChange(of: month) { _, _ in fit(); write() }
        .onChange(of: day) { _, _ in write() }
        .onChange(of: year) { _, _ in fit(); write() }
    }

    private var menus: some View {
        HStack(spacing: MacSpace.xs) {
            menu(Picker("Month", selection: $month) {
                Text(kind.monthMayBeLeftOut ? "No month" : "Month").tag(Int?.none)
                ForEach(1...12, id: \.self) { m in
                    Text(Self.monthNames[m - 1]).tag(Int?.some(m))
                }
            }
            .accessibilityLabel("\(label), month"))
            if kind.hasDay {
                menu(Picker("Day", selection: $day) {
                    Text(kind == .partial ? "No day" : "Day").tag(Int?.none)
                    ForEach(1...daysInMonth, id: \.self) { d in
                        Text(String(d)).tag(Int?.some(d))
                    }
                }
                .disabled(month == nil)
                .accessibilityLabel("\(label), day"))
            }
            menu(Picker("Year", selection: $year) {
                Text(kind == .birthday ? "No year" : "Year").tag(Int?.none)
                ForEach(offeredYears, id: \.self) { y in
                    Text(String(y)).tag(Int?.some(y))
                }
            }
            .accessibilityLabel("\(label), year"))
        }
    }

    @ViewBuilder private func menu<P: View>(_ picker: P) -> some View {
        if boxed { picker.macMenuBox() } else { picker }
    }

    /// Takes the parts from the stored text.
    private func read() {
        if let draft = unfinished?.wrappedValue {
            month = draft.month
            day = draft.day
            year = draft.year
            return
        }
        let parts = PartialDate(text.trimmed)
        month = parts?.month
        day = kind.hasDay ? parts?.day : nil
        year = parts?.year
    }

    /// A day the month doesn't have becomes its last; with no month there is no day.
    private func fit() {
        if month == nil { day = nil }
        if let d = day, d > daysInMonth { day = daysInMonth }
    }

    private func write() {
        let next = composed
        if let unfinished {
            let draft = DateDraft(month: month, day: day, year: year)
            if next.isEmpty && draft != DateDraft() {
                unfinished.wrappedValue = draft
                return
            }
            unfinished.wrappedValue = nil
        }
        if next != text { text = next }
    }
}

/// A page's Edit (docs/app.md section 15): every field in one sheet, like Contacts' edit. The picture with Change
/// picture, the colour (or Automatic), the name, other names ("Also called", kept with the sheet until Save), the
/// same detail groups as the saved page, who helps with it, and at the foot Moving
/// out… for a person, No longer here… for anything else, and Delete… for something added by mistake. Save sends
/// only what changed, so a kind nobody chose stays "not said".
struct MacEntityEditSheet: View {
    let page: EntityPage
    let store: HomeStore
    @Bindable var router: MacRouter
    /// Whether this person has a phone in the household (nil: not known yet): then they move out through the steps.
    var hasPhone: Bool? = nil
    let onSaved: () async -> Void

    @Environment(\.dismiss) private var dismiss

    @State private var name = ""
    @State private var values: [String: HomeDetailValue] = [:]
    @State private var unfinishedDates: [String: DateDraft] = [:]
    @State private var openedRevision: String?
    @State private var start: [String: HomeDetailValue] = [:]
    @State private var otherName = ""
    @State private var addedOthers: [String] = []
    @State private var removedOthers: Set<RowID> = []
    /// An exact install date asked for over the rough age.
    @State private var exactInstalled = false
    /// The drawing a new make or model brings, saved as the picture when the picture is a drawing or none.
    @State private var newDrawing: BodyStyle?
    /// The account number shows (and can be changed) only after Touch ID or the password.
    @State private var accountOpen = false
    @State private var colourChoices: [String] = []
    @State private var automaticColour: String?
    @State private var startColour: String?
    @State private var chosenColour: String?
    @State private var colourLoaded = false
    @State private var picture = false
    @State private var looksAfter = false
    @State private var gone = false
    @State private var deleting = false
    @State private var picking: String?
    @State private var busy = false
    @State private var errorMessage: String?

    private var type: EntityType { page.entityType }
    private var invalidPanels: Bool { EnergyField.invalidCount(values["panel_count"]?.fieldText ?? "") }
    private var kind: String? { HomeWords.text(page, HomeWords.kindColumn(type)) }
    private var columns: [ShownDetail] { HomeDetails.columns(type).compactMap { id in page.columns.first { $0.id == id } } }
    /// Its typed details; the rough age is part of the one "Installed" row among the columns.
    private var typedDetails: [ShownDetail] { (page.typed + page.typedUnfilled).filter { $0.id != "installed_between" } }
    private var roughAge: ShownDetail? { (page.typed + page.typedUnfilled).first { $0.id == "installed_between" } }
    private var details: [ShownDetail] { columns + typedDetails + (roughAge.map { [$0] } ?? []) }
    private var jobs: [(id: RowID?, name: String, line: String, uses: [RowID])] {
        HomeWords.jobRows(type == .provider ? page.looksAfter : page.providers)
    }

    var body: some View {
        // Titled with whose page it is ("Sam", "Paws & Claws"), as the name being edited.
        MacModalSheet(page.name, width: 580, scroll: .fits(MacSheetMetrics.editorScroll), margins: false, close: { dismiss() }) {
            Form {
                pictureSection
                if (type == .person || type == .animal), !colourChoices.isEmpty { colourSection }
                Section { MacRowField("Name", text: $name) }
                otherNamesSection
                ForEach(HomeDetails.sections(columns + typedDetails, on: page)) { section in
                    Section(section.heading) {
                        ForEach(section.fields) { d in editor(d) }
                    }
                }
                if !store.isChildsDevice || type != .person { helpersSection }
                footSection
            }
            // The sheet scrolls, not the form: it's as tall as its cards up to a sheet's most.
            .macSheetForm(scrolls: false)
        } foot: {
            MacSheetFoot(failure: errorMessage, cancel: { dismiss() }) {
                ("Save", !busy && !invalidPanels && unfinishedDates.isEmpty && !name.trimmed.isEmpty, { Task { await save() } })
            }
        }
        .onAppear {
            guard openedRevision == nil else { return }
            openedRevision = page.editRevision ?? ""
            name = page.name
            for d in details { start[d.id] = HomeDetails.current(d) }
            values = start
        }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didResignActiveNotification)) { _ in accountOpen = false }
        .task { await loadColours() }
        .sheet(isPresented: $picture) {
            MacPictureSheet(draft: PortraitDraft(page, access: store.accessGeneration, kind: kind), store: store, router: router)
        }
        .sheet(isPresented: $looksAfter) { MacLooksAfterSheet(page: page, store: store, router: router) }
        .sheet(isPresented: $gone) { MacGoneSheet(page: page, store: store, router: router) { dismiss() } }
        .confirmationDialog(HomeDeleting.question(page), isPresented: $deleting, titleVisibility: .visible) {
            Button("Delete", role: .destructive) { Task { await delete() } }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(HomeDeleting.why(type))
        }
    }

    // MARK: Sections

    private var pictureSection: some View {
        Section {
            HStack(spacing: MacSpace.m) {
                let ring = (type == .person || type == .animal) ? (chosenColour ?? automaticColour) : nil
                MacAvatarView(store: store, id: page.id, name: page.name, picture: page.picture,
                              ring: ring.map { MacPalette.person($0) }, size: 72,
                              symbol: type == .appliance && page.picture == nil ? MacAvatarView.applianceSymbol(kind) : nil)
                Button("Change picture") { picture = true }.buttonStyle(.macPush)
                Spacer()
            }
        }
    }

    private var colourSection: some View {
        Section("Colour") {
            HStack(spacing: MacSpace.xs) {
                ForEach(colourChoices, id: \.self) { c in
                    Button { chosenColour = c } label: {
                        ZStack {
                            Circle().fill(MacPalette.person(c)).frame(width: 22, height: 22)
                            if chosenColour == c {
                                Image(systemName: "checkmark").font(.system(size: 10, weight: .bold)).foregroundStyle(MacPalette.sheet)
                            }
                        }
                        .overlay(Circle().strokeBorder(chosenColour == c ? MacPalette.ink : .clear, lineWidth: 1.5).padding(-3))
                    }
                    .buttonStyle(.macGlyphHover)
                    .help(c.capitalized)
                    .accessibilityLabel(c.capitalized)
                    .accessibilityAddTraits(chosenColour == c ? .isSelected : [])
                }
            }
            Toggle("Automatic", isOn: Binding(get: { chosenColour == nil }, set: { on in chosenColour = on ? nil : (automaticColour ?? colourChoices.first) }))
        }
    }

    private var otherNamesSection: some View {
        Section("Also called") {
            ForEach(page.otherNames.filter { !removedOthers.contains($0.id) }) { n in
                HStack {
                    Text(n.name).foregroundStyle(MacPalette.ink)
                    Spacer()
                    Button("Remove") { removedOthers.insert(n.id) }.buttonStyle(.macLink)
                }
            }
            ForEach(addedOthers, id: \.self) { n in
                HStack {
                    Text(n).foregroundStyle(MacPalette.ink)
                    Spacer()
                    Button("Remove") { addedOthers.removeAll { $0 == n } }.buttonStyle(.macLink)
                }
            }
            // A "+" row that is the field: no label reading "Add", the placeholder on the leading edge, Return adds.
            HStack(spacing: MacSpace.xs) {
                Image(systemName: "plus").foregroundStyle(MacPalette.ink2).accessibilityHidden(true)
                // The card form's own plain field, as its other rows have.
                TextField(HomeWords.otherNamePlaceholder(type, kind: kind), text: $otherName,
                          prompt: Text(HomeWords.otherNamePlaceholder(type, kind: kind)).foregroundStyle(MacPalette.ink3))
                    .labelsHidden()
                    .foregroundStyle(MacPalette.ink)
                    .onSubmit { addOther() }
                if !otherName.trimmed.isEmpty {
                    Button("Add") { addOther() }.buttonStyle(.macLink)
                }
            }
        }
    }

    private var helpersSection: some View {
        Section(type == .provider ? PageLinks.heading(page) : "Who helps with \(HomeWords.inSentence(page))") {
            ForEach(Array(jobs.enumerated()), id: \.offset) { _, j in
                VStack(alignment: .leading, spacing: 2) {
                    Text(j.id == nil ? "The whole household" : j.name).foregroundStyle(MacPalette.ink)
                    if !j.line.isEmpty { Text(j.line).macText(.body).foregroundStyle(MacPalette.ink2) }
                }
            }
            Button(PageLinks.addLabel(page)) { looksAfter = true }.buttonStyle(.macPush)
        }
    }

    @ViewBuilder private var footSection: some View {
        let mayDelete = HomeDeleting.offered(type: type, childsDevice: store.isChildsDevice, isMe: page.id == store.me, hasPhone: hasPhone)
        let leaves = page.left == nil && HomeChildRules.mayLeave(type, childsDevice: store.isChildsDevice)
        if leaves || mayDelete {
            if leaves {
                Section {
                    if type == .person {
                        // Someone moving out is Settings' three steps: a new recovery code, their phones, then this.
                        Button("Moving out…") {
                            dismiss()
                            router.activeSheet = .movingOut(page.id)
                        }
                        .macFormRowButton()
                    } else {
                        Button("No longer here…") { gone = true }
                            .macFormRowButton()
                    }
                }
            }
            // Deleting for good is red and alone in its own group.
            if mayDelete {
                Section {
                    Button(HomeDeleting.button(page), role: .destructive) { deleting = true }
                        .macFormRowButton(destructive: true)
                }
            }
        }
    }

    // MARK: A field

    @ViewBuilder private func editor(_ d: ShownDetail) -> some View {
        let label = HomeDetails.label(d, on: page)
        if d.id == "installed", let age = roughAge, !exactInstalled, values["installed"] ?? .clear == .clear {
            // One "Installed": the rough age, with an exact date when one is known.
            roughAgeEditor(age, label: label)
        } else if d.id == "registration_expires" {
            RegistrationEditor(label: label, value: binding(d.id), store: store)
        } else if type == .vehicle, d.id == "make" || d.id == "model", ["car", "motorcycle", "bicycle"].contains(kindNow ?? "") {
            // Make and Model open the same lists as adding, with a search and a way to type one.
            LabeledContent(label) {
                Button(textOf(d.id) ?? "Add") { picking = d.id }
                    .buttonStyle(.macPush)
                    .popover(isPresented: Binding(get: { picking == d.id }, set: { if !$0 { picking = nil } })) {
                        MacPickList(title: label, choices: choices(d.id), current: textOf(d.id)) { chosen in pick(d.id, chosen) }
                    }
            }
        } else if !HomeChildRules.mayChange(d.id, of: type, childsDevice: store.isChildsDevice) {
            // Who someone is, shown, not a control: a child's Mac doesn't manage who belongs.
            LabeledContent(label) {
                Text(HomeWords.value(d).map { d.id == "role" ? HomeWords.roleWord(d.value.text ?? "") : $0 } ?? "Not said")
                    .foregroundStyle(MacPalette.ink2)
            }
        } else if let field = EnergyField(rawValue: d.id) {
            let answer = Binding(get: { field.editText(values[d.id]) }, set: { values[d.id] = field.editValue($0) })
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                Text(label).macText(.body).foregroundStyle(MacPalette.ink2)
                MacEnergyInput(field: field, text: answer)
            }
        } else if d.id == "account", !accountOpen, d.value != .null {
            // The account number shows to change only after Touch ID.
            LabeledContent(label) {
                HStack {
                    Text(HomeWords.value(d) ?? "").foregroundStyle(MacPalette.ink2)
                    Button("Show") {
                        Task { accountOpen = await MacLocalAuth.unlock(reason: "Show the account number for \(page.name)") }
                    }
                    .buttonStyle(.macPush)
                }
            }
        } else if d.id == "does" {
            Picker(label, selection: wordBinding(d.id)) {
                Text("Not said").tag(String?.none)
                ForEach(HelperKinds.groups, id: \.heading) { g in
                    Section(g.heading) { ForEach(g.kinds) { k in Text(k.label).tag(String?.some(k.id)) } }
                }
                Divider()
                Text(HelperKinds.other.label).tag(String?.some(HelperKinds.other.id))
                if let w = word(d.id), HelperKinds.kind(w)?.id != w { Text(w).tag(String?.some(w)) }
            }
        } else {
            MacFieldEditor(id: d.id, label: label, control: control(d), choices: control(d) == .choice ? HomeDetails.choices(for: d, type: type) : [],
                           value: binding(d.id), unfinished: $unfinishedDates[d.id], today: store.today)
        }
    }

    /// A detail's control; the kind (or who someone is) is always one word from its list.
    private func control(_ d: ShownDetail) -> HomeDetailControl {
        d.id == HomeWords.kindColumn(type) ? .choice : (HomeDetailControl.of(d) ?? .text(.plain))
    }

    /// The rough age as when adding (the years it lies between), with "A date…" for an exact one.
    private func roughAgeEditor(_ d: ShownDetail, label: String) -> some View {
        let year = store.today.year
        let current: String? = { if case .text(let t) = values[d.id] ?? .clear { return t }; return nil }()
        let ranges = ApplianceAge.allCases.compactMap { a in a.installedBetween(thisYear: year).map { (a.label, $0) } }
        return Picker(label, selection: Binding<String?>(get: { current }, set: { v in
            if v == "date" { exactInstalled = true; return }
            values[d.id] = v.map { .text($0) } ?? .clear
        })) {
            Text("Not said").tag(String?.none)
            if let c = current, !ranges.contains(where: { $0.1 == c }) { Text(ApplianceAge.words(c) ?? c).tag(String?.some(c)) }
            ForEach(ranges, id: \.1) { r in Text(r.0).tag(String?.some(r.1)) }
            Text("A date…").tag(String?.some("date"))
        }
    }

    private func binding(_ id: String) -> Binding<HomeDetailValue> {
        Binding(get: { values[id] ?? .clear }, set: { values[id] = $0 })
    }

    private func word(_ id: String) -> String? {
        if case .word(let w) = values[id] ?? .clear { return w }
        if case .text(let t) = values[id] ?? .clear { return t }
        return nil
    }

    private func wordBinding(_ id: String) -> Binding<String?> {
        Binding(get: { word(id) }, set: { values[id] = $0.map { .word($0) } ?? .clear })
    }

    /// A column's text as edited so far.
    private func textOf(_ id: String) -> String? {
        if case .text(let t) = values[id] ?? .clear, !t.trimmed.isEmpty { return t }
        return nil
    }

    /// The kind as edited so far.
    private var kindNow: String? { word("kind") ?? kind }

    /// The make's or model's list for the kind.
    private func choices(_ id: String) -> [String] {
        let lists = VehicleLists.bundled
        if id == "make" { return kindNow == "car" ? lists.allMakes : lists.gridMakes(kindNow) }
        return lists.models(kindNow, make: textOf("make")).map(\.name)
    }

    private func pick(_ id: String, _ chosen: String?) {
        let before = textOf(id)
        values[id] = chosen.map { .text($0) } ?? .clear
        // A new make leaves a model, and the year, that were another make's.
        if id == "make", chosen != before { values["model"] = .clear; values["year"] = .clear; newDrawing = BodyStyle.of(kind: kindNow) }
        // A new model is drawn by its body style, unless a picture of its own was chosen.
        if id == "model", let m = chosen { newDrawing = VehicleLists.bundled.model(kindNow, make: textOf("make"), name: m)?.body }
        picking = nil
    }

    /// Another name, kept with the sheet until Save.
    private func addOther() {
        let n = otherName.trimmed
        guard !n.isEmpty else { return }
        if !addedOthers.contains(n), !page.otherNames.contains(where: { $0.name == n && !removedOthers.contains($0.id) }) { addedOthers.append(n) }
        otherName = ""
    }

    private func loadColours() async {
        guard !colourLoaded, type == .person || type == .animal, let c = try? await store.read({ try await $0.colours() }) else { return }
        colourChoices = c.choices
        if let mine = c.colours[page.id] {
            automaticColour = mine.colour
            startColour = mine.picked ? mine.colour : nil
            chosenColour = startColour
        }
        colourLoaded = true
    }

    // MARK: Saving

    private func save() async {
        guard !busy, !invalidPanels, unfinishedDates.isEmpty, let openedRevision else { return }
        busy = true
        errorMessage = nil
        defer { busy = false }
        let changed = HomeEditing.changed(start: start, now: values, order: details.map(\.id))
        // A child's Mac never sends anyone's role or whether they live here.
        let allowed = changed.filter { HomeChildRules.mayChange($0.id, of: type, childsDevice: store.isChildsDevice) }
        // Lives here switched off for someone who still has a device here: that goes through Moving out's three
        // steps (a new recovery code, their devices, then this), so it isn't sent from here.
        var movesOut = false
        if type == .person, MacEditMoving.turnsOff(allowed), page.id != store.me {
            let devices = (try? await store.read { try await $0.devices() }) ?? []
            movesOut = MacMovingOut.needsSteps(person: page.id, devices: devices)
        }
        let newName = name.trimmed
        do {
            let drawing = newDrawing.flatMap { d -> String? in
                let current = page.picture
                guard current == nil || current.flatMap(BodyStyle.init(picture:)) != nil, current != d.picture else { return nil }
                return d.picture
            }
            let pending = otherName.trimmingCharacters(in: .whitespacesAndNewlines)
            let edit = try HomeEditing.edit(
                revision: openedRevision, type: type, changes: allowed.filter { !(movesOut && $0.id == "lives_here") },
                name: newName == page.name ? nil : newName, drawing: drawing,
                colour: colourLoaded && chosenColour != startColour ? (chosenColour.map { .set($0) } ?? .clear) : .keep,
                addNames: addedOthers + (pending.isEmpty ? [] : [pending]), removeNames: removedOthers.sorted()
            )
            let saved = try await store.change { [id = page.id] in try await $0.editEntity(id, edit) }
            if let entry = saved.entry { router.showToast("Saved", undo: entry) }
            await onSaved()
            dismiss()
            if movesOut { router.activeSheet = .movingOut(page.id) }
        } catch {
            errorMessage = MacWords.failure(error)
        }
    }

    /// Deletes it, with its to-dos and what links to it, in one change; the note says so, with Undo.
    private func delete() async {
        do {
            let done = try await store.change { [id = page.id] in try await $0.deleteEntity(id) }
            dismiss()
            router.removeHomePages([page.id])
            router.showToast(HomeDeleting.deletedNote(page), undo: done.entry)
        } catch {
            errorMessage = MacWords.failure(error)
        }
    }
}

/// Whether an Edit turns "Lives here" off (then someone with a device here moves out through the steps instead).
enum MacEditMoving {
    static func turnsOff(_ changed: [(id: String, value: HomeDetailValue)]) -> Bool {
        changed.contains { $0.id == "lives_here" && $0.value == .yesNo(false) }
    }
}

/// One field of Edit or of More about when adding, with the control its value takes: words, a choice, the
/// birthday's or a part date's menus, a whole day, a year, how often, or yes and no.
struct MacFieldEditor: View {
    let id: String
    let label: String
    let control: HomeDetailControl
    var choices: [Choice] = []
    @Binding var value: HomeDetailValue
    @Binding var unfinished: DateDraft?
    let today: Day

    var body: some View {
        switch control {
        case .text:
            MacRowField(label, text: Binding(get: { value.fieldText }, set: { value = control.enteredText($0) }))
        case .choice:
            Picker(label, selection: Binding<String?>(get: { if case .word(let w) = value { w } else if case .text(let t) = value { t } else { nil } },
                                                      set: { value = $0.map { .word($0) } ?? .clear })) {
                Text("Not said").tag(String?.none)
                ForEach(choices) { c in Text(HomeWords.word(c.id, label: c.label)).tag(String?.some(c.id)) }
            }
        case .birthday, .partial, .day:
            MacDateMenus(label: label, kind: control == .birthday ? .birthday : control == .day ? .day : .partial, text: dateText,
                         years: control == .day ? MacDateMenus.comingYears(from: today) : HomeDetails.partialYears(for: id, today: today),
                         unfinished: $unfinished)
            if unfinished != nil {
                Text(control.dateHint).foregroundStyle(.secondary)
            }
        case .year:
            Picker(label, selection: Binding<Int?>(get: { if case .number(let n) = value { n } else { nil } }, set: { value = $0.map { .number($0) } ?? .clear })) {
                Text("Not said").tag(Int?.none)
                ForEach(Array(stride(from: today.year + 1, through: 1950, by: -1)), id: \.self) { y in Text(String(y)).tag(Int?.some(y)) }
            }
        case .length:
            LabeledContent(label) {
                if case .length(let l) = value {
                    HStack {
                        Stepper(HomeWords.length(l), value: Binding(get: { l.count }, set: { value = Length($0, l.unit).map { .length($0) } ?? value }), in: 1...9999)
                        Picker("Unit", selection: Binding(get: { l.unit }, set: { value = Length(l.count, $0).map { .length($0) } ?? value })) {
                            Text("Days").tag(Length.Unit.days)
                            Text("Weeks").tag(Length.Unit.weeks)
                            Text("Months").tag(Length.Unit.months)
                            Text("Years").tag(Length.Unit.years)
                        }
                        .labelsHidden()
                        .fixedSize()
                        Button("Not said") { value = .clear }.buttonStyle(.macLink)
                    }
                } else {
                    Button("Choose") { value = Length(3, .months).map { .length($0) } ?? .clear }.buttonStyle(.macPush)
                }
            }
        case .yesNo:
            Picker(label, selection: $value.answer) {
                Text("Not said").tag(Bool?.none)
                Text("Yes").tag(Bool?.some(true))
                Text("No").tag(Bool?.some(false))
            }
        }
    }

    /// A date's menus, kept as the core's text.
    private var dateText: Binding<String> {
        Binding(get: {
            switch value {
            case .partial(let p): p.description
            case .day(let d): d.description
            case .text(let t): t
            default: ""
            }
        }, set: { t in
            if t.isEmpty { value = .clear; return }
            if control == .day, let d = Day(t) { value = .day(d) } else if let p = PartialDate(t) { value = .partial(p) }
        })
    }
}

/// A make or a model picked from the lists, with a search and a way to type one; Don't know clears it.
struct MacPickList: View {
    let title: String
    let choices: [String]
    let current: String?
    let chosen: (String?) -> Void

    @State private var query = ""

    private var shown: [String] { choices.filter { query.trimmed.isEmpty || $0.lowercased().contains(query.trimmed.lowercased()) } }

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            MacField(title, text: $query, prompt: choices.isEmpty ? "Type it" : "Search or type")
                .onSubmit { if !query.trimmed.isEmpty { chosen(shown.first ?? query.trimmed) } }
            MacSheetScroll {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(shown, id: \.self) { c in
                        Button { chosen(c) } label: {
                            HStack {
                                Text(c).macText(.item).foregroundStyle(MacPalette.ink)
                                Spacer()
                                if c == current { Image(systemName: "checkmark").foregroundStyle(MacPalette.ink) }
                            }
                            .padding(.vertical, 4)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.macRowHover)
                    }
                    if !query.trimmed.isEmpty, !choices.contains(where: { $0.lowercased() == query.trimmed.lowercased() }) {
                        Button("Use \u{201C}\(query.trimmed)\u{201D}") { chosen(query.trimmed) }.buttonStyle(.macLink).padding(.vertical, 4)
                    }
                }
            }
            .frame(height: 260)
            if current != nil {
                Button("Don't know") { chosen(nil) }.buttonStyle(.macLink)
            }
        }
        .padding(MacSpace.s)
        .frame(width: 260)
        .macPopoverPaper()
    }
}

// MARK: Merge Duplicate Person Sheet

struct MacMergePersonSheet: View {
    let target: EntityPage
    let store: HomeStore
    @Bindable var router: MacRouter
    let onMerged: () async -> Void

    @Environment(\.dismiss) private var dismiss

    @State private var duplicateID: RowID = ""
    @State private var busy = false
    @State private var errorMessage: String?

    private var otherPeople: [EntitySummary] {
        store.lists.people.filter { $0.id != target.id }
    }

    var body: some View {
        MacModalSheet("Put two people together", subtitle: "Everything about the other one moves onto \(target.name)'s page.",
                      width: 460, close: { dismiss() }) {
            MacModalGroup {
                Picker("The same person as", selection: $duplicateID) {
                    Text("Choose someone").tag("")
                    ForEach(otherPeople) { p in
                        Text(p.name).tag(p.id)
                    }
                }
            }
        } foot: {
            MacSheetFoot(failure: errorMessage, cancel: { dismiss() }) {
                ("Put together", !busy && !duplicateID.isEmpty, { Task { await merge() } })
            }
        }
    }

    private func merge() async {
        busy = true
        errorMessage = nil
        defer { busy = false }
        let fromID = duplicateID
        do {
            let access = store.accessGeneration
            try await store.mergePeople(fromID, into: target.id, message: "Put together as \(target.name)")
            guard access == store.accessGeneration else { return }
            await onMerged()
            dismiss()
        } catch is CancellationError {
            return
        } catch {
            errorMessage = MacWords.failure(error)
        }
    }
}

// MARK: Find a Business (Apple Maps) Sheet

struct MacFindBusinessSheet: View {
    let onPicked: (FoundBusiness) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var model: BusinessSearchModel

    init(initialQuery: String, onPicked: @escaping (FoundBusiness) -> Void) {
        _model = State(initialValue: BusinessSearchModel(words: initialQuery, searching: MapsBusinessSearch()))
        self.onPicked = onPicked
    }

    var body: some View {
        @Bindable var model = model
        let results = model.results
        let searching = model.phase == .looking
        // Something to choose from: a click on one chooses and closes; its × (Escape) leaves.
        MacModalSheet("Find a business", width: 480, spacing: MacSpace.s, close: { dismiss() }) {
            HStack(spacing: MacSpace.xs) {
                MacField("Search Apple Maps", text: $model.query, prompt: "Search Apple Maps")
                    .onSubmit { Task { await model.search() } }
                Button(searching ? "Looking…" : "Search") {
                    Task { await model.search() }
                }
                .buttonStyle(.macPrimary)
                .disabled(searching || model.trimmed.isEmpty)
            }
            Text("What you type goes to Apple, to search, when you click Search. Nothing else about your home does.")
                .macText(.small)
                .foregroundStyle(MacPalette.ink2)
                .fixedSize(horizontal: false, vertical: true)

            if model.phase == .failed {
                MacModalFailure("Apple Maps can't be reached. Check the connection, or type a name instead.")
            }

            if !results.isEmpty {
                Map(interactionModes: [.pan, .zoom]) {
                    ForEach(results) { biz in
                        Marker(biz.name, coordinate: CLLocationCoordinate2D(latitude: biz.latitude, longitude: biz.longitude))
                    }
                }
                .id(results)
                .frame(height: 150)
                .clipShape(RoundedRectangle(cornerRadius: MacModal.cardRadius, style: .continuous))
            }

            if let searched = model.searched, results.isEmpty && model.phase == .done {
                Text("Nothing found for \u{201C}\(searched)\u{201D}.").macGroupLine()
            } else if !results.isEmpty {
                // What was found, as one card: as tall as its rows, then it scrolls inside itself.
                MacSheetScroll(fitsUpTo: 240) {
                    MacRows {
                        ForEach(results) { biz in
                            Button {
                                onPicked(biz)
                                dismiss()
                            } label: {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(biz.name)
                                        .macText(.item)
                                        .foregroundStyle(MacPalette.ink)
                                    if !biz.address.isEmpty {
                                        Text(biz.address)
                                            .macText(.body)
                                            .foregroundStyle(MacPalette.ink2)
                                    }
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.macRowHover)
                            .macRow()
                        }
                    }
                    .padding(.horizontal, MacModal.rowInset)
                    .padding(.vertical, 2)
                }
                .macCard(radius: MacModal.cardRadius, clips: true)
            }
        }
        .onDisappear { model.reset() }
    }
}

// MARK: What someone who helps does

/// "What they do", chosen from the core's own words in the iPhone's groups (never typed: the core keeps only its
/// words). A job it doesn't know, kept from before, shows as Choose and stays until one is chosen.
struct MacHelperJobPicker: View {
    let label: String
    @Binding var job: String
    /// What was kept before, when it isn't one of the words.
    var unknown: String? = nil

    var body: some View {
        Picker(label, selection: $job) {
            Text(unknown.flatMap { $0.trimmed.isEmpty || MacHelperJobs.known($0) != nil ? nil : "\($0) (choose again)" } ?? "Choose").tag("")
            ForEach(MacHelperJobs.groups, id: \.heading) { group in
                Section(group.heading) {
                    ForEach(group.jobs, id: \.id) { j in Text(j.label).tag(j.id) }
                }
            }
            Divider()
            Text(MacHelperJobs.other.label).tag(MacHelperJobs.other.id)
        }
    }
}
