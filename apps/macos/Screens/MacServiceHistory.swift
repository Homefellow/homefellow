import SwiftUI

struct MacServiceHistory: View {
    let page: EntityPage
    let history: ServiceHistory
    let store: HomeStore
    @Bindable var router: MacRouter
    let editable: Bool
    let editInterval: (ShownDetail) -> Void
    @Binding var edit: ServiceEdit?
    @State private var expanded = false

    var body: some View {
        let pet = page.entityType == .animal
        let vehicle = PageFacts.motorVehicle(page)
        let recent = vehicle ? history.vehicleHighlights : history.highlights
        let interval = PageFacts.oilInterval(page)
        if editable || !recent.isEmpty || interval != nil {
            MacGroup(pet ? "Care history" : "Maintenance") {
                if !vehicle { controls }
                ForEach(expanded ? history.records : recent) { record in
                    Button { edit = ServiceEdit(record: record) } label: {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(history.label(record.work)).macText(.item)
                            Text(record.summary).macText(.small).foregroundStyle(MacPalette.ink2)
                            if let note = record.note {
                                Text(note).macText(.small).lineLimit(expanded || !editable ? nil : 2)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover)
                    .disabled(!editable)
                    .macRow(MacSpace.s)
                }
                if history.records.count > recent.count {
                    Button(expanded ? "Show recent" : "All records (\(history.records.count))") { expanded.toggle() }
                        .buttonStyle(.macRowHover).macRow()
                }
                if let interval, let value = HomeWords.value(interval) {
                    Button { editInterval(interval) } label: {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Oil change interval").macText(.item)
                            Text(value).macText(.small).foregroundStyle(MacPalette.ink2)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover).disabled(!editable).macRow(MacSpace.s)
                }
                if vehicle { controls }
            }
            .sheet(item: $edit) { item in
                MacServiceSheet(page: page, history: history, store: store, router: router, edit: item)
            }
        }
    }

    @ViewBuilder private var controls: some View {
        if editable {
            MacAddRow(page.entityType == .animal ? "Log care" : "Log maintenance") { edit = ServiceEdit() }
            let repeatable = history.repeatable(excluding: page.supplies ?? [])
            if !repeatable.isEmpty {
                Menu("Log again") {
                    ForEach(repeatable) { record in
                        Button(history.label(record.work)) { edit = ServiceEdit(repeatWork: record.work) }
                    }
                }.menuStyle(.borderlessButton)
            }
        }
    }
}

struct MacServiceSheet: View {
    let page: EntityPage
    let history: ServiceHistory
    let store: HomeStore
    @Bindable var router: MacRouter
    let edit: ServiceEdit
    @Environment(\.dismiss) private var dismiss
    @State var editor = VisitEditor()
    @State private var removing = false
    private var pet: Bool { page.entityType == .animal }
    private var reminders: [ServiceReminder] { edit.record == nil ? history.reminders ?? [] : [] }
    private var date: Binding<String> {
        Binding(get: { editor.form.date.date(.partial)?.description ?? "" }, set: { editor.form.date = DateDraft(PartialDate($0)) })
    }

    var body: some View {
        let title = edit.record != nil ? "Edit record" : (pet ? "Log care" : "Log maintenance")
        MacModalSheet(title, subtitle: page.name, width: 490, close: { if !editor.busy { dismiss() } }) {
            if editor.unavailable {
                Text("Couldn’t check the last save. Close this sheet and reopen it.")
            } else if !editor.loaded {
                ProgressView("Checking visits…")
            } else if let pending = editor.pending {
                VisitSummary(pending: pending, choices: history.options)
            } else {
                details.disabled(editor.busy)
            }
        } foot: {
            MacSheetFoot(failure: editor.issue(today: store.today)) {
                if edit.record != nil {
                    Button("Remove", role: .destructive) { removing = true }.buttonStyle(.macDestructive).disabled(editor.busy)
                }
            } cancel: {
                if !editor.busy { dismiss() }
            } main: {
                (editor.title, editor.canSave(today: store.today), { Task { await save(remove: false) } })
            }
        }
        .task { await editor.open(page.id, edit: edit, store: store) }
        .onChange(of: store.accessGeneration) { editor.retire(); dismiss() }
        .interactiveDismissDisabled(editor.busy)
        .onChange(of: reminders) { editor.editReminders(reminders) }
        .confirmationDialog("Remove this record from \(page.name)?", isPresented: $removing, titleVisibility: .visible) {
            Button("Remove record", role: .destructive) { Task { await save(remove: true) } }
        }
    }

    @ViewBuilder private var details: some View {
        jobs
        MacModalGroup {
            MacDateMenus(label: "When", kind: .partial, text: date, years: MacDateMenus.pastYears(from: store.today))
            HStack {
                Button("Today") { date.wrappedValue = store.today.description }
                Button("Last month") { editor.form.date = ServiceForm.previousMonth(store.today) }
                Button("I’m not sure") { editor.form.date = DateDraft() }
            }
            if page.entityType == .vehicle {
                HStack {
                    TextField("Odometer", text: $editor.form.reading)
                    Picker("Unit", selection: $editor.form.unit) {
                        Text("mi").tag("mi")
                        Text("km").tag("km")
                    }.labelsHidden().pickerStyle(.segmented).frame(width: 100)
                }
            }
        }
        if editor.form.showsReminders(reminders, today: store.today) {
            MacModalGroup {
                Text("Also mark done").macText(.item)
                ServiceReminderChoices(reminders: reminders, today: store.today, form: $editor.form)
                if editor.form.visitDay(today: store.today) != nil {
                    Text("Selected to-dos repeat from the visit date.").macText(.small).foregroundStyle(MacPalette.ink2)
                }
            }
        }
        if edit.record != nil {
            Text("Editing or removing a record leaves to-dos unchanged.").macText(.small).foregroundStyle(MacPalette.ink2)
        }
        TextField(pet ? "Who helped or what happened" : "Shop, parts or other notes", text: $editor.form.note, axis: .vertical)
            .lineLimit(2...5).textFieldStyle(.roundedBorder)
        Text(pet || page.entityType != .vehicle ? "A date or a note is enough." : "A date, an odometer reading or a note is enough.")
            .macText(.small).foregroundStyle(MacPalette.ink2)
    }

    @ViewBuilder private var jobs: some View {
        if let record = edit.record {
            Picker("Record", selection: Binding(get: { editor.form.work.first ?? record.work }, set: { editor.form.work = [$0] })) {
                if !history.options.contains(where: { $0.id == record.work }) {
                    Text(history.label(record.work)).tag(record.work)
                }
                ForEach(history.options) { job in Text(job.label).tag(job.id) }
            }
        } else {
            Text("Choose everything done in the same visit.").macText(.item)
            LazyVGrid(columns: [GridItem(.flexible(), alignment: .leading), GridItem(.flexible(), alignment: .leading)], spacing: 10) {
                ForEach(editor.expanded ? history.options : Array(history.options.prefix(6))) { job in
                    Toggle(job.label, isOn: Binding(get: { editor.form.work.contains(job.id) }, set: { on in
                        if on { editor.form.work.insert(job.id) } else { editor.form.work.remove(job.id) }
                    })).toggleStyle(.checkbox)
                }
            }
            if !editor.expanded && history.options.count > 6 {
                Button("More kinds of work") { editor.expanded = true }
            }
        }
    }

    private func save(remove: Bool) async {
        guard let result = await editor.save(removing: remove, pet: pet, store: store, describe: { MacWords.failure($0) })
        else { return }
        dismiss()
        router.showToast(result.message, undo: result.entry)
    }
}
