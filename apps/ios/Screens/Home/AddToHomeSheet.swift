import SwiftUI

// docs/app.md section 16, "Adding to the home": a large sheet titled for what's added ("New pet"). The name (Onest
// 22, a placeholder by kind), What kind as taps, the picture (the face tray's first row, for someone, a pet or a
// car), More about Biscuit folded (the kind's fields in the order a person gives them; "Furnace" also offers filter
// size and fuel, "Dog" the microchip and rabies shot), and Add Biscuit (sun). Only the name is needed. A name
// that's already here, under any of its names, says "Dr. Lee is already here." with Open Dr. Lee and Add another.
// After adding, its page opens with the note "Added" and Undo.

struct AddToHomeSheet: View {
    let adding: HomeAddition
    var initialName = ""
    /// Who looks after what adds someone new and goes on to "What for?" instead of opening the page.
    var onAdded: ((RowID, String, String?) -> Void)?

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var kind: String?
    @State private var livesHere = true
    @State private var face: String?
    @State private var faceChosen = false
    @State private var photo: UIImage?
    @State private var more = false
    @State private var values: [String: HomeDetailValue] = [:]
    @State private var unfinishedDates: [String: DateDraft] = [:]
    @State private var typed: [DetailField] = []
    @State private var already: Found?
    @State private var addAnother = false
    @State private var failure: String?
    @State private var adding_ = false
    /// The add itself, once it's in.
    @State private var added: Done?
    /// What didn't save after the add, said under the form.
    @State private var notSaved: String?
    @State private var newID = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
    @FocusState private var nameFocused: Bool

    @State private var delivery = AdditionDelivery()
    @State private var original: (name: String, kind: String?)?
    @State private var askDiscard = false

    private var changed: Bool {
        guard let original, added == nil else { return false }
        return trimmed != original.name || kind != original.kind || !livesHere || faceChosen || photo != nil
            || !unfinishedDates.isEmpty || values.values.contains { $0 != .clear }
    }

    private var waiting: String? {
        if !unfinishedDates.isEmpty { return "Finish or clear the date in More about." }
        return trimmed.isEmpty ? HomeAdding.stillNeeded(adding) : nil
    }

    private func cancel() {
        guard !adding_ else { return }
        if changed { askDiscard = true } else { dismiss() }
    }

    private var type: EntityType { adding.entityType }
    private var trimmed: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var hasPicture: Bool { type == .person || type == .animal || type == .vehicle }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    // Grows to four lines rather than cutting a long name at the largest sizes.
                    TextField(HomeWords.namePlaceholder(adding), text: $name, prompt: FieldPrompt.of(HomeWords.namePlaceholder(adding)), axis: .vertical)
                        .lineLimit(1...4)
                        .font(.onest(22, follows: .title2))
                        // A name is kept as typed ("Northline" stays one word); its words in capitals, except a thing
                        // at home or someone who helps, whose first letter only is ("The fridge", "Dr Okafor at Fernhill").
                        .textInputAutocapitalization(type == .appliance || type == .provider ? .sentences : .words)
                        .autocorrectionDisabled()
                        .textContentType(type == .person ? .givenName : nil)
                        .focused($nameFocused)
                        .submitLabel(.done)
                        .accessibilityLabel("Name")
                    if let already, !addAnother {
                        VStack(alignment: .leading, spacing: Space.xs) {
                            Text("\(already.name) is already here.").hfText(.body).foregroundStyle(Palette.ink)
                            HomeFlowLayout(spacing: Space.l) {
                                Button("Open \(already.name)") { open(already) }.borderedCapsule()
                                Button("Add another") { addAnother = true }.borderedCapsule()
                            }
                        }
                    }
                } footer: { FormWaitingLine() }
                .listRowBackground(Palette.row)

                Section {
                    // Up to six kinds in one line (a pet's, a vehicle's); more wrap in rows.
                    let kinds = HomeWords.kindTaps(adding)
                    if kinds.count <= 6 {
                        HomeChoiceTaps(choices: kinds, chosen: $kind, oneLine: true)
                            .listRowInsets(HomeChoiceTaps.oneLineInsets)
                    } else {
                        HomeChoiceTaps(choices: kinds, chosen: $kind)
                            .padding(.vertical, Space.xs)
                    }
                    if type == .person {
                        Toggle("Lives here", isOn: $livesHere).font(.hf(.item)).tint(Palette.ink)
                    }
                } header: {
                    HomeGroupHeading(text: "What kind")
                }
                .listRowBackground(Palette.row)

                if hasPicture {
                    Section {
                        FaceTray(name: trimmed.isEmpty ? HomeWords.namePlaceholder(adding) : trimmed, id: newID, type: type, kind: kind,
                                     current: face, pendingPhoto: photo) { choice in
                            switch choice {
                            case .letter: face = nil; photo = nil
                            case .face(let f): face = f; photo = nil
                            case .photo(let p): photo = p
                            }
                            faceChosen = true
                        }
                        .listRowInsets(EdgeInsets())
                    } header: {
                        HomeGroupHeading(text: "Picture")
                    }
                    .listRowBackground(Palette.row)
                }

                Section {
                    DisclosureGroup(isExpanded: $more) {
                        ForEach(HomeDetails.whenAdding(type), id: \.self) { id in
                            HomeFieldEditor(id: id, label: HomeDetails.label(id), control: HomeDetails.addingControl(id), choices: [],
                                            value: binding(id), unfinished: $unfinishedDates[id], child: kind == "child")
                        }
                        ForEach(typed) { d in
                            HomeFieldEditor(id: d.id, label: d.label, control: HomeDetailControl.of(d),
                                            choices: d.choices, value: binding(d.id), unfinished: $unfinishedDates[d.id], child: kind == "child")
                        }
                    } label: {
                        Text(HomeWords.moreAbout(name, person: type == .person, type: type, kind: kind)).hfText(.item).foregroundStyle(Palette.ink)
                    }
                    .tint(Palette.ink)
                }
                .listRowBackground(Palette.row)

                if let failure {
                    Section { FailedLine(text: failure) }.listRowBackground(Color.clear)
                }
                if let notSaved, let added {
                    Section {
                        FailedLine(text: notSaved)
                        HomeFlowLayout(spacing: Space.l) {
                            Button("Try again") { Task { await saveRest(added.id) } }.borderedCapsule()
                            Button("Open \(trimmed)") { finish(added.id) }.borderedCapsule()
                        }
                    }
                    .listRowBackground(Palette.row)
                }
            }
            .personalForm()
            .scrollDismissesKeyboard(.immediately)
            .navigationTitle(HomeWords.addTitle(adding))
            .navigationBarTitleDisplayMode(.large)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel", action: cancel).disabled(adding_) } }
            // The main button docked at the foot; while it waits its words say what it needs (an iPad: Add in the bar).
            .formMainAction(HomeWords.addButton(name), waiting: waiting,
                            enabled: !(trimmed.isEmpty || adding_) && unfinishedDates.isEmpty, shown: (already == nil || addAnother) && added == nil) {
                Task { await add() }
            }
            .onAppear {
                guard original == nil else { return }
                if name.isEmpty { name = initialName }
                // A kind chosen in the one search ("boiler" found the furnace).
                if let k = HomeNav.shared.formKind { kind = k; HomeNav.shared.formKind = nil }
                #if DEBUG
                if let n = HomeDebug.addName { name = n; HomeDebug.addName = nil }
                if let k = HomeDebug.addKind { kind = k; HomeDebug.addKind = nil }
                if HomeDebug.addMore { more = true; HomeDebug.addMore = false }
                #endif
                original = (trimmed.isEmpty ? HomeAdding.nameFromKind(adding, kind) ?? "" : trimmed, kind)
                nameFocused = true
            }
            .task(id: trimmed) { await lookForName() }
            .task(id: kind) { await loadTyped() }
            .onChange(of: kind) { old, k in
                // A car gets the painted vehicle that matches its kind, until a picture is chosen.
                if type == .vehicle, !faceChosen { face = HomeWords.vehicleFace(k) }
                // With no name typed, the kind is the name ("The dishwasher"), shown as it will be saved.
                let before = HomeAdding.nameFromKind(adding, old)
                if trimmed.isEmpty || (before != nil && name == before) {
                    name = HomeAdding.nameFromKind(adding, k) ?? (name == before ? "" : name)
                }
            }
        }
        .interactiveDismissDisabled(changed || adding_)
        .background(AttemptedDismiss { if changed && !adding_ { askDiscard = true } })
        .alert("Discard changes?", isPresented: $askDiscard) {
            Button("Keep editing", role: .cancel) {}
            Button("Discard", role: .destructive) { dismiss() }
        }
        .presentationDetents([.large])
        // No grabber, like every other form sheet (New event, New to-do): Cancel closes it.
        .presentationDragIndicator(.hidden)
    }

    private func binding(_ id: String) -> Binding<HomeDetailValue> {
        Binding(get: { values[id] ?? .clear }, set: { values[id] = $0 })
    }

    /// The core's search, a moment after typing stops: is it already here?
    private func lookForName() async {
        let q = trimmed
        addAnother = false
        guard !q.isEmpty else { already = nil; return }
        try? await Task.sleep(for: .milliseconds(300))
        guard !Task.isCancelled else { return }
        let found = (try? await store.read { try await $0.find(q, limit: 5) }) ?? []
        already = HomeAdding.already(found)
    }

    private func loadTyped() async {
        let k = kind
        let fields = (try? await store.read { [type] in try await $0.detailsFor(type, kind: k) }) ?? []
        // A kind nobody has said offers nothing extra: the extras are for the kind picked.
        guard !Task.isCancelled else { return }
        typed = k == nil ? [] : fields
    }

    private func open(_ found: Found) {
        if let onAdded {
            onAdded(found.id, found.name, found.kind)
            dismiss()
            return
        }
        dismiss()
        router.open(found.id)
    }

    private func add() async {
        guard !adding_, added == nil, unfinishedDates.isEmpty, !trimmed.isEmpty else { return }
        adding_ = true
        defer { adding_ = false }
        let new = HomeAdding.newEntity(type: type, name: trimmed, kind: kind, livesHere: livesHere, face: photo == nil ? face : nil, values: values)
        do {
            let action = HouseholdAddition.form(new, id: newID, fields: typed, values: values)
            let done = try await delivery.save(action, in: store)
            added = done
            await saveRest(done.id)
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .saving)
        } catch {
            failure = "That didn't work. Try again."
        }
    }

    /// Typed details are part of the add. Only a photo can need a separate retry.
    private func saveRest(_ id: RowID) async {
        if let photo {
            do {
                try await store.setPhoto(photo, for: id)
            } catch {
                notSaved = HomeAdding.notSaved(name: trimmed, missed: ["photo"])
                return
            }
        }
        notSaved = nil
        finish(id)
    }

    private func finish(_ id: RowID) {
        Haptics.success()
        dismiss()
        if let onAdded {
            onAdded(id, trimmed, kind)
        } else {
            HomeNav.shared.finishSave(id, note: "Added", entry: notSaved == nil ? added?.entry : nil,
                                      store: store, router: router)
        }
    }
}

/// One field in a form (adding, Edit): the right control for it, inline.
struct HomeFieldEditor: View {
    let id: String
    let label: String
    let control: HomeDetailControl
    let choices: [Choice]
    @Binding var value: HomeDetailValue
    @Binding var unfinished: DateDraft?
    /// A child's birthday: the year wheel puts a child's years nearest.
    var child = false

    @Environment(HomeStore.self) private var store
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var wheels = false

    var body: some View {
        switch control {
        case .text(let k):
            // The label stays beside the words once something is typed (a filled field still says what it is).
            LabeledContent {
                TextField(label, text: Binding<String>(get: { value.fieldText }, set: { value = control.enteredText($0) }))
                    .multilineTextAlignment(typeSize.isAccessibilitySize ? .leading : .trailing)
                    .foregroundStyle(Palette.ink)
            } label: {
                Text(label).foregroundStyle(Palette.ink)
            }
                .font(.hf(.item))
                .keyboardType(k == .phone ? .phonePad : k == .email ? .emailAddress : k == .url ? .URL : k == .number ? .numberPad : .default)
                // Names, makers, models and places are kept as typed.
                .autocorrectionDisabled()
                .textInputAutocapitalization(k == .plain ? (id == "location" ? .sentences : .words) : .never)
        case .birthday, .partial:
            Button {
                if !wheels {
                    // The name keyboard can cover the entire inline picker.
                    UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
                }
                wheels.toggle()
            } label: {
                LabeledContent {
                    Text(unfinished != nil ? control.dateHint : dateText ?? "Choose")
                        .foregroundStyle(dateText == nil ? Palette.ink3 : Palette.ink)
                } label: {
                    Text(label).foregroundStyle(Palette.ink)
                }
                .font(.hf(.item))
                .frame(minHeight: Space.tapTarget)
                .contentShape(Rectangle())
            }
            .buttonStyle(.padRow)
            if wheels {
                DateWheels(draft: Binding(get: { draft }, set: { d in
                    if let date = d.date(control == .birthday ? .birthday : .partial) {
                        value = .partial(date)
                        unfinished = nil
                    } else {
                        unfinished = d == DateDraft() ? nil : d
                    }
                }), mode: control == .birthday ? .birthday : .partial, child: child,
                           years: HomeDetails.partialYears(for: id, today: store.today, selected: draft.year))
                if unfinished != nil || value != .clear {
                    Button("Clear date") { unfinished = nil; value = .clear; wheels = false }
                }
            }
        case .day:
            if case .day(let d) = value {
                HStack {
                    DatePicker(label, selection: Binding(get: { d.start(in: store.zone) }, set: { value = .day(Day($0, in: store.zone)) }), displayedComponents: .date)
                        .font(.hf(.item)).tint(Palette.ink).environment(\.timeZone, store.zone)
                    Button { value = .clear } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(Palette.ink3) }
                        .buttonStyle(.padRow).frame(width: Space.tapTarget, height: Space.tapTarget).accessibilityLabel("Clear \(label)")
                }
            } else {
                Button { value = .day(store.today) } label: {
                    LabeledContent { Text("Choose").foregroundStyle(Palette.ink3) } label: { Text(label).foregroundStyle(Palette.ink) }.font(.hf(.item))
                }
                .buttonStyle(.padRow)
            }
        case .year:
            Picker(label, selection: Binding<Int?>(get: { yearValue }, set: { value = $0.map { .number($0) } ?? .clear })) {
                Text("Not said").tag(Int?.none)
                ForEach(DateWheels.pastYears(through: Calendar.current.component(.year, from: .now) + 1), id: \.self) { y in Text(String(y)).tag(Int?.some(y)) }
            }
            .font(.hf(.item)).tint(Palette.ink)
        case .choice:
            Picker(label, selection: Binding<String?>(get: { wordValue }, set: { value = $0.map { .word($0) } ?? .clear })) {
                Text("Not said").tag(String?.none)
                ForEach(choices, id: \.id) { c in Text(HomeWords.word(c.id, label: c.label)).tag(String?.some(c.id)) }
            }
            .font(.hf(.item)).tint(Palette.ink)
        case .length:
            LabeledContent(label) {
                Menu {
                    ForEach(["P3M", "P6M", "P1Y"], id: \.self) { text in
                        if let preset = Length(text) {
                            Button(HomeWords.length(preset)) { value = .length(preset) }
                        }
                    }
                    if value == .clear {
                        Button("Custom interval") { value = .length(Length(1, .months)!) }
                    } else {
                        Button("Not said") { value = .clear }
                    }
                } label: {
                    Text(value == .clear ? "Choose" : "Presets")
                }
                .tint(Palette.ink)
            }
            if case .length(let current) = value {
                HomeIntervalEditor(interval: Binding(get: {
                    if case .length(let latest) = value { return latest }
                    return current
                }, set: { value = .length($0) }))
            }
        case .yesNo:
            Picker(label, selection: $value.answer) {
                Text("Not said").tag(Bool?.none)
                Text("Yes").tag(Bool?.some(true))
                Text("No").tag(Bool?.some(false))
            }
            .font(.hf(.item)).tint(Palette.ink)
        }
    }

    private var draft: DateDraft {
        if let unfinished { return unfinished }
        if case .partial(let p) = value { return DateDraft(p) }
        return control == .birthday ? DateDraft(month: Calendar.current.component(.month, from: .now)) : DateDraft()
    }

    private var yearValue: Int? { if case .number(let n) = value { return n }; return nil }
    private var wordValue: String? { if case .word(let w) = value { return w }; return nil }

    private var dateText: String? {
        if case .partial(let p) = value { return HomeWords.partialDate(p) }
        return nil
    }

}

/// A preset is optional. Both the page editor and the single-detail sheet
/// keep the exact calendar unit, including values first supplied by Ask.
struct HomeIntervalEditor: View {
    @Binding var interval: Length

    var body: some View {
        Stepper(value: Binding(get: { interval.count }, set: { count in
            if let next = Length(count, interval.unit) { interval = next }
        }), in: 1...9999) {
            Text(HomeWords.length(interval)).hfText(.item).foregroundStyle(Palette.ink)
        }
        Picker("Unit", selection: Binding(get: { interval.unit }, set: { unit in
            if let next = Length(interval.count, unit) { interval = next }
        })) {
            Text("Days").tag(Length.Unit.days)
            Text("Weeks").tag(Length.Unit.weeks)
            Text("Months").tag(Length.Unit.months)
            Text("Years").tag(Length.Unit.years)
        }
        .pickerStyle(.menu)
        .tint(Palette.ink)
    }
}
