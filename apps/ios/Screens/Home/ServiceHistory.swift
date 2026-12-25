import SwiftUI

struct MaintenanceSection: View {
    let history: ServiceHistory
    let supplies: [HouseholdSupply]
    let pet: Bool
    let vehicle: Bool
    let editable: Bool
    let interval: ShownDetail?
    let editInterval: (ShownDetail) -> Void
    @Binding var feedback: UndoNote?
    let open: (ServiceEdit) -> Void
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var expanded = false

    var body: some View {
        let recent = vehicle ? history.vehicleHighlights : history.highlights
        let records = expanded ? history.records : recent
        let canExpand = history.records.count > recent.count
        let toggleLabel = expanded ? "Show recent" : "All records (\(history.records.count))"
        if editable || !records.isEmpty || interval != nil {
            PageSection(heading: pet ? "Care history" : "Maintenance",
                        action: vehicle && canExpand ? (toggleLabel, { expanded.toggle() }) : nil) {
                if !vehicle { controls }
                ForEach(records) { record in
                    if (!vehicle && editable) || record.id != records.first?.id { PageDivider(inset: Space.m) }
                    Button { open(ServiceEdit(record: record)) } label: {
                        PageRowLabel {
                            HStack {
                                VStack(alignment: .leading, spacing: Space.xxs) {
                                    Text(history.label(record.work)).hfText(.item)
                                    Text(record.summary).hfText(.small).foregroundStyle(Palette.ink2)
                                    if let note = record.note {
                                        Text(note).hfText(.small).foregroundStyle(Palette.ink2)
                                            .lineLimit(expanded || !editable ? nil : 2)
                                    }
                                }
                                Spacer(minLength: 0)
                                if editable { Image(systemName: "chevron.right").font(.footnote).foregroundStyle(Palette.ink2) }
                            }
                        }
                    }
                    .buttonStyle(.padRow)
                    .accessibilityIdentifier("service.record." + record.id)
                    .disabled(!editable)
                }
                if !vehicle && canExpand {
                    PageDivider(inset: Space.m)
                    Button { expanded.toggle() } label: {
                        PageRowLabel {
                            Label(toggleLabel, systemImage: expanded ? "chevron.up" : "clock.arrow.circlepath")
                                .hfText(.item)
                        }
                    }.buttonStyle(.padRow)
                }
                if let interval, let value = HomeWords.value(interval) {
                    if !records.isEmpty { PageDivider(inset: Space.m) }
                    Button { editInterval(interval) } label: {
                        PageRowLabel {
                            HStack {
                                VStack(alignment: .leading, spacing: Space.xxs) {
                                    Text("Oil change interval").hfText(.item)
                                    Text(value).hfText(.small).foregroundStyle(Palette.ink2)
                                }
                                Spacer(minLength: 0)
                                if editable { Image(systemName: "chevron.right").font(.footnote).foregroundStyle(Palette.ink2) }
                            }
                        }
                    }
                    .buttonStyle(.padRow)
                    .accessibilityIdentifier("service.oilInterval")
                    .disabled(!editable)
                }
                if vehicle && editable {
                    if !records.isEmpty || interval != nil { PageDivider(inset: Space.m) }
                    controls
                }
            }
        }
    }

    @ViewBuilder private var controls: some View {
        if editable {
            // An overlay here can cover Log care and Log again after the visit changes the layout.
            let layout = typeSize.isAccessibilitySize
                ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0))
                : AnyLayout(HStackLayout(spacing: 0))
            layout {
                Button { open(ServiceEdit()) } label: {
                    PageRowLabel {
                        HStack(spacing: Space.s) {
                            Image(systemName: pet ? "pawprint.fill" : "wrench.and.screwdriver.fill")
                                .foregroundStyle(Palette.fixedInk)
                                .frame(width: 38, height: 38)
                                .background(Pastel.sky.colour, in: Circle())
                            VStack(alignment: .leading, spacing: Space.xxs) {
                                Text(pet ? "Log care" : "Log maintenance").hfText(.item)
                                if let feedback {
                                    Text(feedback.text).hfText(.small).foregroundStyle(Palette.ink2)
                                        .fixedSize(horizontal: false, vertical: true)
                                } else if history.records.isEmpty {
                                    Text(history.options.prefix(3).map(\.label).joined(separator: " · "))
                                        .hfText(.small).foregroundStyle(Palette.ink2)
                                }
                            }
                            Spacer(minLength: 0)
                            Image(systemName: "plus").foregroundStyle(Palette.ink2)
                        }
                    }
                }
                .buttonStyle(.padRow)
                .accessibilityIdentifier("service.add")
                if let saved = feedback, let undo = saved.undo {
                    Button("Undo") {
                        feedback = nil
                        Task { await undo() }
                    }
                    .borderedCapsule()
                    .padding(.horizontal, Space.m)
                    .task(id: saved.id) {
                        try? await Task.sleep(for: .seconds(UIAccessibility.isVoiceOverRunning ? 20 : 8))
                        if !Task.isCancelled, feedback?.id == saved.id { feedback = nil }
                    }
                }
            }
            let repeatable = history.repeatable(excluding: supplies)
            if !repeatable.isEmpty {
                Menu {
                    ForEach(repeatable) { record in
                        Button(history.label(record.work)) { open(ServiceEdit(repeatWork: record.work)) }
                    }
                } label: {
                    Label("Log again", systemImage: "arrow.clockwise")
                        .frame(minHeight: Space.tapTarget)
                        .padding(.horizontal, Space.m)
                }.accessibilityIdentifier("service.repeat")
            }
        }
    }
}

struct ServiceSheet: View {
    let entity: RowID
    let name: String
    let vehicle: Bool
    let pet: Bool
    let choices: [Choice]
    let reminders: [ServiceReminder]
    let edit: ServiceEdit
    let saved: (UndoNote) -> Void
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var customDate = false
    @State private var choseUnknown = false
    @State private var removing = false
    @State private var editor = VisitEditor()

    init(page: EntityPage, history: ServiceHistory, edit: ServiceEdit, saved: @escaping (UndoNote) -> Void) {
        self.saved = saved
        self.entity = page.id
        self.name = HomeWords.inSentence(page)
        self.vehicle = page.entityType == .vehicle
        self.reminders = edit.record == nil ? history.reminders ?? [] : []
        self.pet = page.entityType == .animal
        if let record = edit.record, !history.options.contains(where: { $0.id == record.work }) {
            self.choices = [Choice(id: record.work, label: history.label(record.work))] + history.options
        } else {
            self.choices = history.options
        }
        self.edit = edit
    }


    var body: some View {
        NavigationStack {
            Form {
                if editor.unavailable {
                    Text("Couldn’t check the last save. Close this sheet and reopen it.")
                } else if !editor.loaded {
                    ProgressView("Checking visits…")
                } else if let pending = editor.pending {
                    VisitSummary(pending: pending, choices: choices)
                } else {
                    details.disabled(editor.busy)
                }
            }
            .personalForm()
            .task {
                await editor.open(entity, edit: edit, expanded: edit.record != nil || choices.count <= 5, store: store)
            }
            .onChange(of: store.accessGeneration) { editor.retire(); dismiss() }
            .onChange(of: reminders) { editor.editReminders(reminders) }
            .scrollDismissesKeyboard(.interactively)
            .navigationTitle(edit.record == nil ? (pet ? "Log care" : "Log maintenance") : "Edit record")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() }.disabled(editor.busy) }
                ToolbarItem(placement: .confirmationAction) {
                    Button(editor.title) { Task { await save(removing: false) } }
                        .disabled(!editor.canSave(today: store.today))
                        .accessibilityIdentifier("service.save")
                }
            }
            .safeAreaInset(edge: .bottom) {
                if let issue = editor.issue(today: store.today) {
                    FailedLine(text: issue).padding().frame(maxWidth: .infinity).background(Palette.sheet)
                }
            }
            .interactiveDismissDisabled(editor.busy)
            .confirmationDialog("Remove this record from \(name)?", isPresented: $removing, titleVisibility: .visible) {
                Button("Remove record", role: .destructive) { Task { await save(removing: true) } }
            }
        }
    }

    @ViewBuilder private var details: some View {
        jobs
        when
        if editor.form.showsReminders(reminders, today: store.today) {
            Section {
                ServiceReminderChoices(reminders: reminders, today: store.today, form: $editor.form)
            } header: {
                Text("Also mark done")
            } footer: {
                if editor.form.visitDay(today: store.today) != nil {
                    Text("Selected to-dos repeat from the visit date.")
                }
            }.listRowBackground(Palette.row)
        }
        Section {
            if vehicle {
                HStack {
                    TextField("Odometer", text: $editor.form.reading)
                        .keyboardType(.numberPad).accessibilityIdentifier("service.odometer")
                    Picker("Unit", selection: $editor.form.unit) {
                        Text("mi").tag("mi")
                        Text("km").tag("km")
                    }.pickerStyle(.segmented).frame(maxWidth: 124)
                }
            }
            TextField(pet ? "Who helped or what happened" : "Shop, parts or other notes", text: $editor.form.note, axis: .vertical)
                .lineLimit(1...6).accessibilityIdentifier("service.note")
        } header: {
            Text("More details")
        } footer: {
            Text(vehicle ? "A date, reading or note is enough." : "A date or note is enough.")
            if edit.record != nil { Text("Editing or removing a record leaves to-dos unchanged.") }
        }
        .listRowBackground(Palette.row)
        if edit.record != nil {
            Section {
                Button("Remove record", role: .destructive) { removing = true }
            }.listRowBackground(Palette.row)
        }
    }

    private var jobs: some View {
        Section {
            ForEach(editor.expanded ? choices : Array(choices.prefix(3))) { option in
                let picked = editor.form.work.contains(option.id)
                Button {
                    if edit.record != nil { editor.form.work = [option.id] }
                    else if picked { editor.form.work.remove(option.id) }
                    else { editor.form.work.insert(option.id) }
                } label: {
                    HStack {
                        Text(option.label).hfText(.item)
                        Spacer()
                        Image(systemName: picked ? "checkmark.circle.fill" : "circle")
                            .foregroundStyle(picked ? Palette.ink : Palette.ink2)
                    }.contentShape(Rectangle())
                }
                .foregroundStyle(Palette.ink)
                .accessibilityAddTraits(picked ? [.isSelected] : [])
                .accessibilityIdentifier("service.work." + option.id)
            }
            if !editor.expanded {
                Button("More kinds of work") { editor.expanded = true }.foregroundStyle(Palette.ink)
            }
        } header: {
            Text(pet ? "What care did \(name) get?" : "What was done on \(name)?")
        } footer: {
            if edit.record == nil {
                Text(editor.form.work.count > 1 ? "Each selection gets its own record with the details below." : "Choose everything done in the same visit.")
            }
        }.listRowBackground(Palette.row)
    }

    private var when: some View {
        Section {
            Menu {
                Button("Today") {
                    let day = store.today
                    editor.form.date = DateDraft(month: day.month, day: day.day, year: day.year)
                    customDate = false
                }.accessibilityIdentifier("service.when.today")
                Button("Last month") { editor.form.date = ServiceForm.previousMonth(store.today); customDate = false }
                Button("Choose a date") {
                    if editor.form.date.year == nil { editor.form.date = DateDraft(year: store.today.year) }
                    customDate = true
                }
                Button("I’m not sure") { editor.form.date = DateDraft(); customDate = false; choseUnknown = true }
            } label: {
                HStack {
                    Text("When").hfText(.item)
                    Spacer()
                    Text(editor.form.date.date(.partial).map(HomeWords.partialDate) ?? (choseUnknown || edit.record != nil ? "Date unknown" : "Choose date"))
                        .foregroundStyle(Palette.ink2)
                    Image(systemName: "chevron.up.chevron.down").font(.footnote)
                }.foregroundStyle(Palette.ink)
            }
            .accessibilityIdentifier("service.when")
            if customDate {
                DateWheels(draft: $editor.form.date, mode: .partial, years: DateWheels.pastYears(through: store.today.year))
            }
        } footer: {
            if customDate { Text("You can leave out the day or save just the year.") }
        }.listRowBackground(Palette.row)
    }

    private func save(removing: Bool) async {
        guard let result = await editor.save(removing: removing, pet: pet, store: store, describe: { error in
            if let refusal = error as? CoreRefusal { return refusal.words(for: .saving) }
            return "Couldn’t save. Please try again."
        }) else { return }
        Haptics.success()
        dismiss()
        if let entry = result.entry {
            saved(UndoNote(text: result.message, undo: AddModel.undoing(entry, store: store, router: router)))
        }
    }
}
