import SwiftUI

// A page's Edit (docs/app.md section 15): every field on one screen, like Contacts' edit. The picture with Change
// picture, the name, other names, the same detail groups as the saved page, who helps with it,
// and No longer here… at the foot, with Delete… below it for something
// added by mistake. ✕ cancels; ✓ saves only what changed.

struct HomePageEditForm: View {
    let page: EntityPage

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var values: [String: HomeDetailValue] = [:]
    @State private var unfinishedDates: [String: DateDraft] = [:]
    @State private var openedRevision: String?
    @State private var start: [String: HomeDetailValue] = [:]
    @State private var otherName = ""
    @State private var others: [OtherName] = []
    /// Other names added and removed here: saved with ✓, dropped with ✕.
    @State private var addedOthers: [String] = []
    @State private var removedOthers: Set<RowID> = []
    /// An exact install date asked for over the rough age.
    @State private var exactInstalled = false
    @State private var picture = false
    @State private var looksAfter = false
    @State private var gone = false
    /// Delete…'s question, showing.
    @State private var deleting = false
    @State private var deleteFailure: String?
    /// For someone: whether a phone in the household is theirs (nil until known, and Delete… waits for it).
    @State private var hasPhone: Bool?
    /// Make or model, while its list is open.
    @State private var picking: String?
    /// The drawing a new make or model brings, saved as the picture when the picture is a drawing or none.
    @State private var newDrawing: BodyStyle?
    @State private var failure: String?
    @State private var saving = false
    @State private var accountOpen = false
    /// Person/animal colour choices from the core, the initial picked colour (nil = automatic), and current selection.
    @State private var colourChoices: [String] = []
    @State private var automaticColour: String?
    @State private var startColour: String?
    @State private var chosenColour: String?
    @State private var colourLoaded = false
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.dynamicTypeSize) private var typeSize

    private var type: EntityType { page.entityType }
    private var invalidPanels: Bool { EnergyField.invalidCount(values["panel_count"]?.fieldText ?? "") }
    private var kind: String? { HomeWords.text(page, HomeWords.kindColumn(type)) }
    private var columns: [ShownDetail] { HomeDetails.columns(type).compactMap { id in page.columns.first { $0.id == id } } }
    /// Its typed details; the rough age is part of the one "Installed" row among the columns.
    private var typedDetails: [ShownDetail] { (page.typed + page.typedUnfilled).filter { $0.id != "installed_between" } }
    private var roughAge: ShownDetail? { (page.typed + page.typedUnfilled).first { $0.id == "installed_between" } }
    private var details: [ShownDetail] { columns + typedDetails + (roughAge.map { [$0] } ?? []) }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    VStack(spacing: Space.xs) {
                        if type == .appliance, page.picture == nil {
                            HomeApplianceSymbol(kind: kind, id: page.id, pictureSize: .page)
                        } else {
                            let ringColour = (type == .person || type == .animal) ? (chosenColour ?? automaticColour) : nil
                            PictureView(picture: page.picture, name: page.name, id: page.id, size: .page)
                                .padding(ringColour != nil ? 3 : 0)
                                .overlay {
                                    if let ringColour {
                                        Circle().strokeBorder(Palette.person(ringColour), lineWidth: 3)
                                    }
                                }
                        }
                        Button("Change picture") { picture = true }.borderedCapsule()
                    }
                    .frame(maxWidth: .infinity)
                }
                .listRowBackground(Color.clear)

                if (type == .person || type == .animal), !colourChoices.isEmpty {
                    Section {
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: 44), spacing: Space.s)], alignment: .leading, spacing: Space.s) {
                            ForEach(colourChoices, id: \.self) { word in
                                let picked = chosenColour == word
                                Button {
                                    Haptics.selection()
                                    chosenColour = word
                                } label: {
                                    ZStack {
                                        Circle().fill(Palette.person(word)).frame(width: 34, height: 34)
                                        if picked {
                                            Image(systemName: "checkmark").font(.caption.weight(.bold)).foregroundStyle(Palette.sheet)
                                        }
                                    }
                                    .frame(width: Space.tapTarget, height: Space.tapTarget)
                                    .overlay(Circle().strokeBorder(picked ? Palette.ink : .clear, lineWidth: 2))
                                    .contentShape(Circle())
                                }
                                .buttonStyle(.padRow)
                                .accessibilityLabel(word.capitalized)
                                .accessibilityAddTraits(picked ? .isSelected : [])
                            }
                        }
                        .padding(.vertical, Space.xxs)
                        Button {
                            Haptics.selection()
                            chosenColour = nil
                        } label: {
                            HStack {
                                Text("Automatic").hfText(.item).foregroundStyle(Palette.ink)
                                Spacer()
                                if chosenColour == nil { Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(Palette.ink) }
                            }
                            .frame(minHeight: Space.tapTarget)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.padRow)
                        .accessibilityAddTraits(chosenColour == nil ? .isSelected : [])
                    } header: {
                        HomeGroupHeading(text: "Colour")
                    }
                    .listRowBackground(Palette.row)
                }

                Section {
                    row("Name") {
                        TextField("Name", text: $name, prompt: FieldPrompt.of("Name")).font(.hf(.item)).textInputAutocapitalization(.words).autocorrectionDisabled()
                    }
                }
                .listRowBackground(Palette.row)

                Section {
                    ForEach(others.filter { !removedOthers.contains($0.id) }) { n in
                        Text(n.name).hfText(.item).foregroundStyle(Palette.ink)
                            .swipeActions { Button("Remove", role: .destructive) { removedOthers.insert(n.id) } }
                    }
                    ForEach(addedOthers, id: \.self) { n in
                        Text(n).hfText(.item).foregroundStyle(Palette.ink)
                            .swipeActions { Button("Remove", role: .destructive) { addedOthers.removeAll { $0 == n } } }
                    }
                    row("Add") {
                        HStack {
                            TextField(HomeWords.otherNamePlaceholder(type, kind: kind), text: $otherName, prompt: FieldPrompt.of(HomeWords.otherNamePlaceholder(type, kind: kind))).font(.hf(.item))
                                .textInputAutocapitalization(.never).autocorrectionDisabled()
                                .submitLabel(.done)
                                .onSubmit { addOther() }
                            if !otherName.trimmingCharacters(in: .whitespaces).isEmpty {
                                Button("Add") { addOther() }.borderedCapsule()
                            }
                        }
                    }
                } header: {
                    HomeGroupHeading(text: "Also called")
                }
                .listRowBackground(Palette.row)

                let sections = HomeDetails.sections(columns + typedDetails, on: page)
                ForEach(sections) { section in
                    Section {
                        ForEach(section.fields) { d in editor(d) }
                    } header: {
                        HomeGroupHeading(text: section.heading)
                    } footer: {
                        if let failure, section.id == sections.last?.id { FailedLine(text: failure) }
                    }
                    .listRowBackground(Palette.row)
                }

                if !store.isChildsDevice || type != .person {
                    Section {
                        ForEach(Array(jobs.enumerated()), id: \.offset) { _, j in
                            VStack(alignment: .leading, spacing: 2) {
                                Text(j.name).hfText(.item).foregroundStyle(Palette.ink)
                                if !j.line.isEmpty { Text(j.line).hfText(.body).foregroundStyle(Palette.ink2) }
                            }
                            .frame(minHeight: Space.tapTarget, alignment: .leading)
                        }
                        Button { looksAfter = true } label: {
                            HomeAddRow(text: PageLinks.addLabel(page))
                        }
                    } header: {
                        HomeGroupHeading(text: type == .provider ? PageLinks.heading(page) : "Who helps with \(HomeWords.inSentence(page))")
                    }
                    .listRowBackground(Palette.row)
                }

                // Someone moving out is Settings' (section 20): the recovery code, their phones, then this.
                if type == .person, page.left == nil, HomeChildRules.mayLeave(type, childsDevice: store.isChildsDevice) {
                    Section {
                        Button("Moving out…") { dismiss(); router.present(.settings) }
                            .font(.hf(.item))
                            .foregroundStyle(Palette.ink2)
                            .frame(maxWidth: .infinity, minHeight: Space.tapTarget)
                    }
                    .listRowBackground(Color.clear)
                }

                if type != .person, page.left == nil, !store.isChildsDevice {
                    Section {
                        Button("No longer here…") { gone = true }
                            .font(.hf(.item))
                            .foregroundStyle(Palette.ink2)
                            .frame(maxWidth: .infinity, minHeight: Space.tapTarget)
                    }
                    .listRowBackground(Color.clear)
                }

                if canDelete {
                    Section {
                        Button(HomeDeleting.button(page), role: .destructive) { deleting = true }
                            .font(.hf(.item))
                            .frame(maxWidth: .infinity, minHeight: Space.tapTarget)
                            // Asked from the button, so on iOS 26 the question points at it.
                            .confirmationDialog(HomeDeleting.question(page), isPresented: $deleting, titleVisibility: .visible) {
                                Button("Delete", role: .destructive) { Task { await delete() } }
                                Button("Cancel", role: .cancel) {}
                            } message: {
                                Text(HomeDeleting.why(page.entityType))
                            }
                    } footer: {
                        if let deleteFailure { FailedLine(text: deleteFailure) }
                    }
                    .listRowBackground(Color.clear)
                }
            }
            .personalForm()
            .navigationTitle("Edit")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { ToolbarCancelButton { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    ToolbarConfirmButton(fallbackTitle: "Save", accessibilityLabel: "Save") { Task { await save() } }
                        .disabled(saving || invalidPanels || !unfinishedDates.isEmpty || name.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .onAppear {
                guard openedRevision == nil else { return }
                openedRevision = page.editRevision ?? ""
                name = page.name
                others = page.otherNames
                for d in details { start[d.id] = HomeDetails.current(d) }
                values = start
            }
            // Leaving the app hides the account number again.
            .onChange(of: scenePhase) { _, phase in if phase != .active { accountOpen = false } }
            .sheet(isPresented: $picture) {
                HomePictureSheet(draft: PortraitDraft(page, access: store.accessGeneration, kind: kind))
            }
            .sheet(isPresented: $looksAfter) { HomeLooksAfterSheet(page: page) }
            .sheet(isPresented: $gone) { HomeGoneSheet(page: page) { dismiss() } }
            .task {
                if type == .person {
                    let devices = try? await store.read { try await $0.devices() }
                    hasPhone = devices.map { $0.contains { $0.person == page.id && $0.removedAt == nil } }
                }
                if type == .person || type == .animal {
                    if !colourLoaded, let c = try? await store.read({ try await $0.colours() }) {
                        colourChoices = c.choices
                        if let mine = c.colours[page.id] {
                            automaticColour = mine.colour
                            startColour = mine.picked ? mine.colour : nil
                            chosenColour = startColour
                        }
                        colourLoaded = true
                    }
                }
            }
            .sheet(item: Binding(get: { picking.map(PickID.init) }, set: { picking = $0?.id })) { p in
                VehiclePickSheet(title: p.id == "make" ? "Make" : "Model", choices: choices(p.id), current: textOf(p.id)) { chosen in
                    // Correcting a make never erases a saved model or year.
                    values[p.id] = chosen.map { .text($0) } ?? .clear
                    // A new model is drawn by its body style, unless a picture of its own was chosen.
                    if p.id == "model", let m = chosen { newDrawing = VehicleLists.bundled.model(kindNow, make: textOf("make"), name: m)?.body }
                    picking = nil
                }
            }
        }
        .presentationDetents([.large])
    }

    private struct PickID: Identifiable { let id: String }

    /// A column's text as edited so far.
    private func textOf(_ id: String) -> String? {
        if case .text(let t) = values[id] ?? .clear, !t.trimmingCharacters(in: .whitespaces).isEmpty { return t }
        return nil
    }

    /// The kind as edited so far.
    private var kindNow: String? {
        if case .word(let w) = values["kind"] ?? .clear { return w }
        return kind
    }

    /// The make's or model's list for the kind.
    private func choices(_ id: String) -> [String] {
        let lists = VehicleLists.bundled
        if id == "make" { return kindNow == "car" ? lists.allMakes : lists.gridMakes(kindNow) }
        return lists.models(kindNow, make: textOf("make")).map(\.name)
    }

    /// Who looks after it (or, for a provider, who it looks after), one row each with what for.
    private var jobs: [(id: RowID?, name: String, line: String, uses: [RowID])] {
        HomeWords.jobRows(type == .provider ? page.looksAfter : page.providers)
    }

    /// A row of a label beside its control, like Contacts' edit; stacked at the largest sizes.
    @ViewBuilder private func row<C: View>(_ label: String, @ViewBuilder _ control: () -> C) -> some View {
        if typeSize.isAccessibilitySize {
            VStack(alignment: .leading, spacing: Space.xxs) {
                Text(label).hfText(.body).foregroundStyle(Palette.ink2)
                control()
            }
            .frame(minHeight: Space.tapTarget)
        } else {
            HStack(spacing: Space.s) {
                Text(label).hfText(.body).foregroundStyle(Palette.ink2).frame(width: 84, alignment: .leading)
                control()
            }
            .frame(minHeight: Space.tapTarget)
        }
    }

    @ViewBuilder private func editor(_ d: ShownDetail) -> some View {
        if d.id == "installed", let age = roughAge, !exactInstalled, values["installed"] ?? .clear == .clear {
            // One "Installed": the rough age, with an exact date when one is known.
            roughAgeEditor(age)
        } else if d.id == "registration_expires" {
            RegistrationEditor(label: HomeDetails.label(d, on: page), value: binding(d.id), store: store)
        } else if d.id == "installed_between" {
            roughAgeEditor(d)
        } else if type == .vehicle, d.id == "make" || d.id == "model", kindNow == "car" || kindNow == "motorcycle" || kindNow == "bicycle" {
            // Make and Model open the same lists as adding.
            Button { picking = d.id } label: {
                LabeledContent {
                    HStack(spacing: Space.xs) {
                        Text(textOf(d.id) ?? "Add").foregroundStyle(textOf(d.id) == nil ? Palette.ink3 : Palette.ink)
                        Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                    }
                } label: {
                    Text(HomeDetails.label(d, on: page)).foregroundStyle(Palette.ink)
                }
                .font(.hf(.item))
                .frame(minHeight: Space.tapTarget)
                .contentShape(Rectangle())
            }
        } else if !HomeChildRules.mayChange(d.id, of: type, childsDevice: store.isChildsDevice) {
            // Who someone is, shown, not a control: a child's device doesn't manage who belongs.
            LabeledContent {
                Text(HomeWords.value(d).map { d.id == "role" ? HomeWords.roleWord(d.value.text ?? "") : $0 } ?? "Not said")
                    .foregroundStyle(Palette.ink2)
            } label: {
                Text(HomeDetails.label(d, on: page)).foregroundStyle(Palette.ink)
            }
            .font(.hf(.item))
        } else if let field = EnergyField(rawValue: d.id) {
            let answer = Binding(get: { field.editText(values[d.id]) }, set: { values[d.id] = field.editValue($0) })
            EnergyInput(field: field, text: answer)
        } else if d.id == "account", !accountOpen, d.value != .null {
            // The account number shows to change only after Face ID.
            Button { Task { accountOpen = await HomeFaceID.unlock() } } label: {
                LabeledContent {
                    Text(HomeWords.value(d) ?? "").foregroundStyle(Palette.ink)
                } label: {
                    Text(HomeDetails.label(d, on: page)).foregroundStyle(Palette.ink)
                }
                .font(.hf(.item))
            }
            .accessibilityHint("Shows it after Face ID")
        } else {
            HomeFieldEditor(id: d.id, label: HomeDetails.label(d, on: page), control: HomeDetailControl.of(d) ?? .text(.plain),
                            choices: HomeDetailControl.of(d) == .choice ? HomeDetails.choices(for: d, type: type) : [],
                            value: binding(d.id), unfinished: $unfinishedDates[d.id])
        }
    }

    /// The rough age as when adding (the years it lies between), with "A date…" for an exact one.
    @ViewBuilder private func roughAgeEditor(_ d: ShownDetail) -> some View {
            // Its age, roughly, as when adding: the years it lies between.
            let year = store.today.year
            let current: String? = { if case .text(let t) = values[d.id] ?? .clear { return t }; return nil }()
            let ranges = ApplianceAge.allCases.compactMap { a in a.installedBetween(thisYear: year).map { (a.label, $0) } }
            Picker(HomeDetails.label(d, on: page), selection: Binding<String?>(get: { current }, set: { v in
                if v == "date" { exactInstalled = true; return }
                values[d.id] = v.map { .text($0) } ?? .clear
            })) {
                Text("Not said").tag(String?.none)
                if let c = current, !ranges.contains(where: { $0.1 == c }) { Text(ApplianceAge.words(c) ?? c).tag(String?.some(c)) }
                ForEach(ranges, id: \.1) { r in Text(r.0).tag(String?.some(r.1)) }
                // A date when it's known, in place of the rough age.
                Text("A date…").tag(String?.some("date"))
            }
            .font(.hf(.item)).tint(Palette.ink)
    }

    private func binding(_ id: String) -> Binding<HomeDetailValue> {
        Binding(get: { values[id] ?? .clear }, set: { values[id] = $0 })
    }

    /// Delete… for something added by mistake: not on a child's phone, and not for someone with a phone in the
    /// household or the one deleting ("Someone moving out" is theirs). The core refuses those too.
    private var canDelete: Bool {
        HomeDeleting.offered(type: type, childsDevice: store.isChildsDevice, isMe: page.id == store.me, hasPhone: hasPhone)
    }

    /// Deletes it, with its to-dos and what links to it, in one change: the form closes, its page leaves every tab,
    /// and the note at the foot has Undo.
    private func delete() async {
        deleteFailure = nil
        do {
            let done = try await store.change { [id = page.id] in try await $0.deleteEntity(id) }
            dismiss()
            router.dropPages(of: page.id)
            router.show(HomeDeleting.deletedNote(page), undo: done.entry.map { AddModel.undoing($0, store: store, router: router) })
        } catch let refusal as CoreRefusal {
            deleteFailure = refusal.words(for: .saving)
        } catch {
            deleteFailure = "That didn't work. Try again."
        }
    }

    private func save() async {
        guard !saving, !invalidPanels, unfinishedDates.isEmpty, let openedRevision else { return }
        saving = true
        defer { saving = false }
        let changed = HomeEditing.changed(start: start, now: values, order: details.map(\.id))
        let newName = name.trimmingCharacters(in: .whitespacesAndNewlines)
        do {
            let drawing = newDrawing.flatMap { d -> String? in
                let current = page.picture
                guard current == nil || current.flatMap(BodyStyle.init(picture:)) != nil, current != d.picture else { return nil }
                return d.picture
            }
            let pending = otherName.trimmingCharacters(in: .whitespacesAndNewlines)
            let edit = try HomeEditing.edit(
                revision: openedRevision, type: type, changes: changed,
                name: newName == page.name ? nil : newName, drawing: drawing,
                colour: colourLoaded && chosenColour != startColour ? (chosenColour.map { .set($0) } ?? .clear) : .keep,
                addNames: addedOthers + (pending.isEmpty ? [] : [pending]), removeNames: removedOthers.sorted()
            )
            let saved = try await store.change { [id = page.id] in try await $0.editEntity(id, edit) }
            if let entry = saved.entry {
                router.show("Saved", undo: AddModel.undoing(entry, store: store, router: router))
            }
            dismiss()
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .saving)
        } catch {
            failure = "That didn't work. Try again."
        }
    }

    /// Another name, kept with the form until ✓.
    private func addOther() {
        let n = otherName.trimmingCharacters(in: .whitespaces)
        guard !n.isEmpty else { return }
        if !addedOthers.contains(n), !others.contains(where: { $0.name == n && !removedOthers.contains($0.id) }) { addedOthers.append(n) }
        otherName = ""
    }
}
