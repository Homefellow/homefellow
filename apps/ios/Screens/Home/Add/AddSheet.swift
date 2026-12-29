import SwiftUI

// docs/app.md section 16, "Adding to the home": one sheet for each thing, not one per field. The thing takes shape
// at the top, each answer a chip that goes back to its step; picking over typing, always with a way to type; Save now
// in the bar saves as soon as there’s enough. `+` opens it on the one search.

/// The sheet's state and its one save.
@MainActor
@Observable
final class AddModel {
    var draft: AddDraft
    var original: AddDraft?
    private let delivery = AdditionDelivery()
    let planner = AppliancePlanner()
    var saveToken: String { delivery.token }
    var pendingText = ""
    // Input not yet accepted with Next survives leaving and resuming a picker.
    var inputs: [AddStep: String] = [:]

    func clearSearchDraft() {
        draft = AddDraft(root: .search)
        original = draft
        inputs = [:]
        pendingText = ""
        labelImage = nil
        labelLines = []
        failure = nil
        confirmedDuplicate = nil
    }

    var changed: Bool {
        guard !finished, let original else { return false }
        return draft.hasChanges(from: original) || !pendingText.isEmpty || labelImage != nil
    }
    var contacts = false
    var maps = false
    /// The words Maps opens with.
    var mapsWords = ""
    var failure: String?
    let once = HomeOnce()
    /// The draft has been saved or its existing record opened.
    var finished = false
    var vin = false
    /// The label's photo, while adding, and its lines as the phone read them.
    var labelImage: UIImage?
    var labelLines: [String] = []
    var readingLabel = false
    /// "Add another" was chosen over the one already here with this name.
    var confirmedDuplicate: RowID?

    func duplicate(in lists: HomeLists) -> EntitySummary? {
        guard !finished, let row = AddDuplicates.find(draft, lists: lists), row.id != confirmedDuplicate else { return nil }
        return row
    }
    /// The id the thing will have, made now so it has its own colour from the first step.
    let newID = (UUID().uuidString + UUID().uuidString).replacingOccurrences(of: "-", with: "").lowercased().prefix(32).description

    init(start: AddStart) { draft = AddDraft(root: start.root) }

    /// Closes the whole sheet (a step's own dismiss would only go back a step).
    var close: () -> Void = {}

    /// Saves what's been said as one change, then reveals the row or opens its page with Undo.
    func save(store: HomeStore, router: Router) async {
        guard !finished, duplicate(in: store.lists) == nil else { return }
        guard planner.ready(draft, in: store) else {
            failure = "Review the reminders again before saving."
            return
        }
        guard let review = AdditionReview(draft, today: store.today, lists: store.lists, id: newID,
                                          linkInParent: false, appliance: planner.current(draft, in: store)) else { return }
        await once.run {
            failure = nil
            do {
                let done = try await delivery.save(review.action, in: store)
                finished = true
                Haptics.success()
                close()
                HomeNav.shared.finishSave(done.id, note: review.note, entry: done.entry, store: store, router: router)
                if review.datedTodos { await store.reminders.askIfNotAsked() }
            } catch let refusal as CoreRefusal {
                failure = refusal.words(for: .saving) ?? "That didn't work. Try again."
            } catch {
                failure = "That didn't work. Try again."
            }
        }
    }

    /// Undo from the note, saying so when it doesn't work (and offering it again).
    static func undoing(_ entry: EntryID, store: HomeStore, router: Router) -> @MainActor () async -> Void {
        func run() async {
            do {
                _ = try await store.change { try await $0.undo(entry) }
            } catch {
                router.show("That couldn't be undone.", undo: { await run() })
            }
        }
        return { await run() }
    }
}

extension AddModel {
    /// A photo of the label: read on the phone, then "Which line is the model number?".
    func labelPhoto(_ image: UIImage) {
        labelImage = image
        labelLines = []
        readingLabel = true
        draft.push(.applianceLabel)
        Task {
            labelLines = await LabelReading.lines(image)
            readingLabel = false
        }
    }

    /// Review is a draft. Only Save (here or on an earlier step) writes the vehicle.
    func reviewVehicle() {
        guard draft.vehicle.kind != nil, !finished else { return }
        draft.push(.vehicleMore)
    }

    func finishVehicle(store: HomeStore, router: Router) async {
        guard draft.isVehicle else { return }
        await save(store: store, router: router)
    }
}

struct AddSheet: View {
    let start: AddStart
    @State private var model: AddModel
    @State private var askDiscard = false
    @State private var resumePath: [AddStep] = []
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss

    init(start: AddStart, action: AddAction? = nil, subject: RowID? = nil) {
        self.start = start
        let model = AddModel(start: start)
        if let action { model.draft.start(action, subject: subject, direct: true) }
        _model = State(initialValue: model)
    }

    var body: some View {
        @Bindable var model = model
        let input = ApplianceInput.current(model.draft, in: store)
        NavigationStack(path: $model.draft.path) {
            page(model.draft.root)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        ToolbarCloseButton(fallbackTitle: "Close", accessibilityLabel: "Close") {
                            if model.changed { askDiscard = true } else { dismiss() }
                        }.disabled(model.once.busy)
                    }
                }
                .navigationDestination(for: AddStep.self) { page($0) }
        }
        .environment(model)
        .task(id: input) { await model.planner.load(input, in: store) }
        .disabled(model.once.busy)
        .interactiveDismissDisabled(model.changed || model.once.busy)
        .background(AttemptedDismiss { if !model.once.busy && model.changed { askDiscard = true } })
        .alert("Discard changes?", isPresented: $askDiscard) {
            Button("Keep editing", role: .cancel) {
                if !resumePath.isEmpty {
                    model.draft.path = resumePath
                    resumePath = []
                }
            }
            Button("Discard", role: .destructive) {
                if resumePath.isEmpty { dismiss() }
                else { resumePath = []; model.clearSearchDraft() }
            }
        }
        .onChange(of: AddDuplicates.find(model.draft, lists: store.lists)?.id) { model.confirmedDuplicate = nil }
        .onChange(of: model.draft.path) { previous, path in
            // Only leaving for the chooser can replace the whole draft. Keep native Back within it.
            if model.draft.root == .search {
                if path.isEmpty {
                    if model.changed {
                        resumePath = previous
                        askDiscard = true
                    } else { model.clearSearchDraft() }
                    return
                }
                if previous.isEmpty {
                    if model.original?.current == .search { model.original = model.draft }
                    return
                }
            }
            if let last = previous.last, !path.contains(last) { model.inputs[last] = nil }
            if previous.last != .vehicleAllMakes { model.draft.typingName = false }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
        .background(ContactPicker(isPresented: $model.contacts) { found in
            model.draft.found(found, from: .contacts(found.name))
        })
        .sheet(isPresented: $model.vin) {
            VINScanSheet { vin in
                model.vin = false
                if model.draft.current == .vehicleMore {
                    model.draft.vehicle.vin = vin
                } else {
                    let thisYear = Calendar.current.component(.year, from: .now)
                    model.draft.useVIN(vin, make: VIN.make(vin), year: VIN.year(vin, thisYear: thisYear))
                }
            }
        }
        .sheet(isPresented: $model.maps) {
            FindBusinessSheet(words: model.mapsWords, does: model.draft.helper.does ?? "other") { found in
                model.maps = false
                model.draft.found(found.helper, from: .maps)
            }
        }
        .onAppear {
            guard model.original == nil else { return }
            model.close = { dismiss() }
            #if DEBUG
            AddDebug.apply(to: model, store: store)
            #endif
            model.original = model.draft
        }
    }

    @ViewBuilder private func page(_ step: AddStep) -> some View {
        let input = Binding(get: { model.inputs[step] ?? "" }, set: { model.inputs[step] = $0 })
        switch step {
        case .search: AddSearchPage()
        case .helperDoes: HelperDoesPage()
        case .helperWho: HelperWhoPage(typed: input)
        case .helperFor: HelperForPage()
        case .helperReview: HelperReviewPage()
        case .vehicleKind: VehicleKindPage()
        case .vehicleMake: VehicleMakePage(typed: input)
        case .vehicleAllMakes: VehicleAllMakesPage()
        case .vehicleModel: VehicleModelPage(typed: input)
        case .vehicleYear: VehicleYearPage(pendingYear: input)
        case .vehicleMore: VehicleMorePage()
        case .applianceKind: ApplianceKindPage()
        case .applianceBrand: ApplianceBrandPage(typed: input)
        case .applianceAge: ApplianceAgePage()
        case .applianceRemind: ApplianceRemindPage()
        case .applianceReview: ApplianceReviewPage()
        case .applianceLabel: ApplianceLabelPage()
        }
    }
}

/// A step can offer Save now in the bar and a separate way to continue at the foot.
struct AddPage<Content: View>: View {
    let step: AddStep
    let title: String
    var main: (label: String, enabled: Bool, run: () -> Void)?
    var skip: AddStep?
    var pendingText = ""
    @ViewBuilder let content: () -> Content

    private var duplicate: EntitySummary? {
        model.duplicate(in: store.lists)
    }

    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router

    var body: some View {
        List {
            let showHeader = step != .helperWho || model.draft.showsSaveNow(on: step)
            if showHeader {
                Section {
                    ThingHeader(picture: picture, name: model.draft.thingName, waiting: model.draft.isVehicle ? "The Honda" : model.draft.isAppliance ? "The furnace" : model.draft.helper.does.map(HelperKinds.label) ?? "Someone who helps",
                                said: step == .helperFor ? [] : model.draft.said(names: names, on: step), go: { s in model.draft.go(to: s) }, chipsGo: !model.finished)
                }
                .listRowBackground(Color.clear)
                .listRowInsets(EdgeInsets(top: 0, leading: Space.margin, bottom: 0, trailing: Space.margin))
            }
            if let dup = duplicate, showHeader {
                Section {
                    VStack(alignment: .leading, spacing: Space.xs) {
                        Text("Already saved as “\(dup.name)”").hfText(.body).foregroundStyle(Palette.ink)
                        if let line = HomeLines.line(dup) { Text(line).hfText(.body).foregroundStyle(Palette.ink2) }
                        HomeFlowLayout(spacing: Space.xs) {
                            AddCapsule(label: "Open existing") {
                                // Opening the one already here adds nothing.
                                model.finished = true
                                model.close()
                                router.open(dup.id)
                            }
                            AddCapsule(label: "Add another") { model.confirmedDuplicate = dup.id }
                        }
                    }
                }
                .bareRow(top: Space.xs)
            }
            content()
            if model.planner.needsRetry(model.draft, in: store) {
                Section {
                    FailedLine(text: "Couldn’t check the reminders.")
                    Button("Try again") {
                        let input = ApplianceInput.current(model.draft, in: store)
                        Task { await model.planner.load(input, in: store) }
                    }
                }
            }
            if let failure = model.failure {
                Section { FailedLine(text: failure) }.listRowBackground(Color.clear)
            }
        }
        .listStyle(.insetGrouped)
        .listSectionSpacing(Space.m)
        .contentMargins(.top, Space.xs, for: .scrollContent)
        .personalForm()
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .onChange(of: pendingText, initial: true) { _, text in
            if step == model.draft.current { model.pendingText = text }
        }
        .onChange(of: model.draft.current) { _, current in
            if step == current { model.pendingText = pendingText }
        }
        .toolbar {
            if pendingText.isEmpty && model.draft.showsSaveNow(on: step) {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save now") { Task { await model.save(store: store, router: router) } }
                        .disabled(model.once.busy || duplicate != nil || !model.planner.ready(model.draft, in: store))
                }
            }
        }
        .mainButtonBar {
            if let skip, pendingText.isEmpty {
                Button("Skip") { model.draft.go(to: skip) }.frame(minHeight: Space.tapTarget)
            } else if let main {
                Button(main.label) { main.run() }
                    .disabled(duplicate != nil && !model.draft.showsSaveNow(on: step)
                              && [.helperFor, .helperReview, .applianceReview, .vehicleMore].contains(step))
                    .buttonStyle(.main)
                    .disabled(!main.enabled || model.once.busy ||
                              (step == .applianceReview && !model.planner.ready(model.draft, in: store)))
            }
        }
    }

    private var names: [RowID: String] {
        let l = store.lists
        return Dictionary((l.people + l.animals + l.vehicles + l.appliances).map { ($0.id, $0.linkName) }, uniquingKeysWith: { a, _ in a })
    }

    private var picture: AddPicture.Shown {
        if model.draft.isVehicle { return model.draft.vehicle.kind == nil ? .none : .vehicle(model.draft.vehicle.drawing) }
        // On the colour its id gives it, as Home and its page will show it.
        if model.draft.isAppliance { return ApplianceKinds.kind(model.draft.appliance.kind).map { .ownSymbol(HomeApplianceSymbol.symbol($0.id), id: model.newID) } ?? .none }
        let h = model.draft.helper
        if let existing = h.existing, let e = store.entity(existing) { return .ownLetter(PictureView.letter(of: e.name), id: existing) }
        if let name = model.draft.thingName { return .ownLetter(PictureView.letter(of: name), id: model.newID) }
        if let kind = HelperKinds.kind(h.does) { return .ownSymbol(kind.symbol, id: model.newID) }
        return .none
    }
}

// MARK: The one search

struct AddSearchPage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @State private var query = ""
    @State private var lookup: HouseholdLookup?
    @State private var retry = 0
    @FocusState private var focused: Bool

    private var trimmed: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var request: HouseholdLookup.Request {
        .init(query: trimmed, revision: store.revision, retry: retry)
    }
    private var results: [AddResult] {
        guard let current = lookup?.current(request), !current.failed else { return [] }
        return AddSearch.results(request.query, found: current.found) { store.entity($0) }
    }

    var body: some View {
        List {
            if trimmed.isEmpty {
                Section {
                    ForEach(AddSearch.starts) { r in row(r) }
                }
            } else if lookup?.current(request) == nil {
                ProgressView("Searching Household…")
            } else if lookup?.failed == true {
                Button("Couldn’t search saved items. Try again") { retry += 1 }
            } else {
                let saved = results.filter(\.isSaved)
                let additions = results.filter { !$0.isSaved }
                if !saved.isEmpty {
                    Section("Saved") { ForEach(saved) { r in row(r) } }
                }
                if !additions.isEmpty {
                    Section("Add new") { ForEach(additions) { r in row(r) } }
                } else {
                    typedChoices
                }
                if let does = AddSearch.helperFound(results) {
                    Section {
                        Button { straightTo(does, maps: true) } label: {
                            AddWayRow(picture: .wash("map"), title: "Search Apple Maps for “\(trimmed)”", detail: "Your words go to Apple")
                        }
                        Button { straightTo(does, maps: false) } label: {
                            AddWayRow(picture: .wash("person.crop.circle"), title: "Choose one from Contacts")
                        }
                    } header: {
                        HomeGroupHeading(text: "Or go straight to")
                    }
                    .listRowBackground(Palette.row)
                }
            }
        }
        .listStyle(.insetGrouped)
        .personalForm()
        .navigationTitle("Add to Household")
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Add a vet, a car, the fridge…")
        .textInputAutocapitalization(.never)
        .searchFocused($focused)
        .scrollDismissesKeyboard(.interactively)
        .onSubmit(of: .search) { if let first = results.first { choose(first) } }
        .task(id: request) { [request] in
            await HouseholdLookup.load(request, store: store, includeAgenda: false) { lookup = $0 }
        }
        .onAppear {
            #if DEBUG
            if let q = AddDebug.query { query = q; AddDebug.query = nil }
            #endif
            focused = true
        }
    }

    private var typedChoices: some View {
        Section("Add new") {
            Button {
                model.draft = AddDraft(root: .search)
                model.draft.appliance.name = trimmed
                model.draft.chooseApplianceKind("other")
            } label: {
                AddWayRow(picture: .symbol("house", .sky), title: "Add “\(trimmed)” at home")
            }
            Button { addTyped() } label: {
                AddWayRow(picture: .symbol("person.2", .sage), title: "Add “\(trimmed)” as someone who helps")
            }
        }
        .listRowBackground(Palette.row)
    }

    private func row(_ r: AddResult) -> some View {
        Button { choose(r) } label: {
            if case .open(let id) = r.action {
                HStack(spacing: Space.s) {
                    PictureView(picture: store.entity(id)?.picture, name: r.title, id: id, size: .picker)
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(r.title).hfText(.item).foregroundStyle(Palette.ink)
                        Text(r.detail).hfText(.body).foregroundStyle(Palette.ink2)
                    }
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                }
                .frame(minHeight: Space.tapTarget)
                .contentShape(Rectangle())
            } else {
                AddWayRow(picture: r.picture, title: r.title, detail: r.detail)
            }
        }
        .listRowBackground(Palette.row)
        #if DEBUG
        .onAppear {
            if lookup?.current(request)?.failed == false { AddDebug.searchResultAppeared() }
        }
        #endif
    }

    private func choose(_ r: AddResult) {
        switch r.action {
        case .airFilter:
            router.present(.airFilter)
        case .open(let id):
            model.close()
            router.open(id)
        case .helper, .profile, .appliance, .vehicle:
            model.draft.start(r.action)
        case .form(let adding, let kind):
            // Pets and people keep the form.
            HomeNav.shared.formKind = kind
            router.present(.addToHome(adding))
        }
    }

    private func straightTo(_ does: String, maps: Bool) {
        model.draft.start(.helper(does))
        if maps {
            model.mapsWords = trimmed
            model.maps = true
        } else {
            model.contacts = true
        }
    }

    private func addTyped() {
        let name = trimmed.prefix(1).uppercased() + trimmed.dropFirst()
        model.draft = AddDraft(root: .search)
        model.draft.helper.does = "other"
        model.draft.typed(name)
    }
}

// MARK: Someone who helps

struct HelperDoesPage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store

    var body: some View {
        AddPage(step: .helperDoes, title: "Someone who helps") {
            Section {
                AddLead(text: "What do they do?")
            }
            .listRowBackground(Color.clear)
            .listRowInsets(EdgeInsets(top: Space.s, leading: Space.margin, bottom: 0, trailing: Space.margin))
            ForEach(HelperKinds.groups, id: \.heading) { g in
                Section {
                    KindTiles(kinds: g.kinds, chosen: model.draft.helper.does) { pick($0) }
                } header: {
                    HomeGroupHeading(text: g.heading)
                }
                .listRowBackground(Color.clear)
                .listRowInsets(EdgeInsets(top: 0, leading: Space.margin, bottom: 0, trailing: Space.margin))
            }
            Section {
                AddCapsule(label: HelperKinds.other.label, symbol: "ellipsis", chosen: model.draft.helper.does == "other") { pick(HelperKinds.other) }
            }
            .listRowBackground(Color.clear)
            .listRowInsets(EdgeInsets(top: 0, leading: Space.margin, bottom: Space.l, trailing: Space.margin))
        }
    }

    private func pick(_ k: AddKind) {
        model.draft.chooseDoes(k.id)
    }
}

/// The name alone is enough. A type refines suggestions and can be cleared at any time.
private struct ProviderFocusPicker: View {
    let job: String
    @Environment(AddModel.self) private var model

    var body: some View {
        let choices = ProviderCatalog.bundled.profiles[job] ?? []
        Picker(job == "insurer" ? "Insurance type" : "Specialty", selection: Binding(
            get: { model.draft.helper.focus ?? "" },
            set: { model.draft.helper.setFocus($0.isEmpty ? nil : $0) }
        )) {
            Text("Not sure yet").tag("")
            ForEach(choices, id: \.self) { id in Text(ProviderCatalog.label(id)).tag(id) }
        }
        .accessibilityIdentifier("provider.focus")
    }
}

struct HelperWhoPage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @Binding var typed: String
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var companyGridWidth: CGFloat = 0
    @FocusState private var nameFocused: Bool

    private var companyColumns: Int {
        if typeSize.isAccessibilitySize { return 1 }
        // A wide iPad sheet can still report compact horizontal size class.
        return companyGridWidth >= 450 && typeSize <= .large ? 3 : 2
    }

    private var does: String { model.draft.helper.does ?? "other" }
    var body: some View {
        @Bindable var model = model
        let focus = model.draft.helper.focus
        let profiled = ProviderCatalog.field(does) != nil
        let query = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        let companies = does == "insurer" ? ProviderCatalog.bundled.suggestions(focus: focus, query: query) : []
        let matches = ProviderCatalog.saved(does, focus: focus, query: query, lists: store.lists)
        AddPage(step: .helperWho, title: HelperKinds.label(does),
                main: model.draft.typingName || (profiled && !query.isEmpty) ? ("Next", !query.isEmpty, { model.draft.typed(typed) }) : nil,
                pendingText: profiled || model.draft.typingName ? query : "") {
            Section {
                AddLead(text: model.draft.helper.question(in: store.lists))
            }
            .listRowBackground(Color.clear)
            .listRowInsets(EdgeInsets(top: Space.s, leading: Space.margin, bottom: 0, trailing: Space.margin))
            if !matches.isEmpty {
                Section {
                    ForEach(matches) { p in
                        let open = ProviderCatalog.opensCompany(p, job: does, focus: focus)
                        Button {
                            if open {
                                model.finished = true
                                model.close()
                                router.open(p.id)
                            } else {
                                model.draft.chooseExisting(p.id, name: p.name)
                            }
                        } label: {
                            HStack(spacing: Space.s) {
                                PictureView(picture: p.picture, name: p.name, id: p.id, size: .picker)
                                    .accessibilityHidden(true)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(p.name).hfText(.item).foregroundStyle(Palette.ink)
                                    if open {
                                        Text("Open to add insurance type").hfText(.body).foregroundStyle(Palette.ink2)
                                    } else if let line = HomeLines.line(p) {
                                        Text(line).hfText(.body).foregroundStyle(Palette.ink2)
                                    }
                                }
                                Spacer(minLength: 0)
                                Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                            }
                            .frame(minHeight: Space.tapTarget)
                            .contentShape(Rectangle())
                        }
                    }
                } header: {
                    HomeGroupHeading(text: "Saved in Household")
                }
                .listRowBackground(Palette.row)
            }
            if profiled {
                Section {
                    ProviderFocusPicker(job: does)
                    let hint = does == "insurer" ? "Find or enter a company" : HelperKinds.namePlaceholder(does)
                    TextField(hint, text: $typed, prompt: FieldPrompt.of(hint))
                        .font(.onest(18, .medium, follows: .body))
                        .textInputAutocapitalization(.words)
                        .autocorrectionDisabled()
                        .submitLabel(.next)
                        .onSubmit { model.draft.typed(typed) }
                        .frame(minHeight: Space.tapTarget)
                        .accessibilityIdentifier("provider.name")
                } header: {
                    if !matches.isEmpty { HomeGroupHeading(text: HelperKinds.newProvider(does)) }
                }.listRowBackground(Palette.row)
            }
            if !companies.isEmpty {
                Section {
                    TileGrid(items: companies, across: companyColumns) { name in
                        NameTile(name: name, chosen: model.draft.helper.name == name, horizontalInset: Space.s) { model.draft.typed(name) }
                    }
                    .frame(maxWidth: .infinity)
                    .onGeometryChange(for: CGFloat.self, of: \.size.width) { companyGridWidth = $0 }
                }.bareRow()
            }
            Section {
                Button { model.contacts = true } label: {
                    AddWayRow(picture: .wash("person.crop.circle"), title: "Choose from Contacts", detail: "Brings their phone and address")
                }
                Button {
                    model.mapsWords = does == "other" ? "" : HelperKinds.label(does).lowercased()
                    model.maps = true
                } label: {
                    AddWayRow(picture: .wash("map"), title: "Find a business", detail: "Search Apple Maps. Your words go to Apple.")
                }
                if !profiled {
                    Button {
                        model.draft.typingName.toggle()
                        nameFocused = model.draft.typingName
                    } label: {
                        AddWayRow(picture: .wash("keyboard"), title: "Type a name", chevron: !model.draft.typingName)
                    }
                    if model.draft.typingName {
                        TextField(HelperKinds.namePlaceholder(does), text: $typed, prompt: FieldPrompt.of(HelperKinds.namePlaceholder(does)), axis: .vertical)
                            .lineLimit(1...3)
                            .font(.onest(20, .medium, follows: .title3))
                            .textInputAutocapitalization(.words)
                            .autocorrectionDisabled()
                            .focused($nameFocused)
                            .submitLabel(.next)
                            .onSubmit { model.draft.typed(typed) }
                            .frame(minHeight: Space.tapTarget)
                            .accessibilityLabel("Name")
                    }
                }
            } header: {
                if !matches.isEmpty && !profiled { HomeGroupHeading(text: HelperKinds.newProvider(does)) }
            }
            .listRowBackground(Palette.row)
        }
        .onAppear {
            if ProviderCatalog.field(does) == nil && typed.isEmpty && model.draft.helper.source == .typed {
                typed = model.draft.helper.name
            }
        }
    }
}

struct HelperForPage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize

    private var does: String { model.draft.helper.does ?? "other" }
    private var household: Bool { HelperKinds.householdWide.contains(does) }
    private var links: ProviderLinks { ProviderLinks(model.draft.helper, lists: store.lists) }
    private var quickSave: Bool { !existing && !model.draft.helper.trimmedName.isEmpty && ProviderCatalog.field(does) != nil }
    private var saveLabel: String {
        if existing { return "Link provider" }
        if !quickSave { return "Next" }
        if does == "insurer" && links.pending.isEmpty && links.focus == nil { return "Save company only" }
        return "Save"
    }
    private var existing: Bool { model.draft.helper.existing != nil }

    var body: some View {
        let links = self.links
        let focus = links.focus
        let chosen = links.pending
        let faces = links.faces
        AddPage(step: .helperFor, title: HelperKinds.label(does),
                main: (saveLabel, !links.missingProvider && (quickSave || !chosen.isEmpty) && !model.once.busy, next),
                skip: chosen.isEmpty && !existing && !quickSave ? .helperReview : nil) {
            Section {
                if links.missingProvider {
                    AddLead(text: "This provider is no longer available. Go back to choose another.")
                } else if ["vet", "groomer"].contains(does) && store.lists.animals.isEmpty {
                    AddLead(text: existing ? "Add a pet in Household to link this practice." : "Save the practice now and link a pet later.")
                } else if existing && faces.isEmpty && !links.offersHousehold {
                    AddLead(text: "No one else to link yet.")
                } else if does == "insurer" && ["home_insurance", "renters_insurance"].contains(focus) {
                    AddLead(text: "Does this cover your household?")
                } else if does == "insurer" && faces.isEmpty && !ProviderCatalog.offersHousehold(does, focus: focus) {
                    Text(focus == "pet_insurance" ? "Add a pet in Household to link this policy." : "Add a car or motorcycle in Household to link this policy.")
                        .hfText(.body).foregroundStyle(Palette.ink2)
                } else {
                    AddLead(text: HelperKinds.forQuestion(does))
                }
            }
            .listRowBackground(Color.clear)
            .listRowInsets(EdgeInsets(top: Space.s, leading: Space.margin, bottom: 0, trailing: Space.margin))
            if !links.linked.isEmpty || !links.summary.isEmpty {
                Section {
                    VStack(alignment: .leading, spacing: Space.xxs) {
                        if !links.linked.isEmpty {
                            Text("Already linked to \(links.linked)").hfText(.body).foregroundStyle(Palette.ink2)
                        }
                        if !links.summary.isEmpty { Text(links.summary).hfText(.item).foregroundStyle(Palette.ink) }
                    }
                }.listRowBackground(Palette.row)
            }
            if quickSave {
                Section {
                    ProviderFocusPicker(job: does)
                    Button(does == "insurer" ? "Add policy or contact details" : "Add contact details") {
                        model.draft.push(.helperReview)
                    }
                } footer: {
                    if chosen.isEmpty {
                        Text(does == "insurer" ? "Save now and add who’s covered later." : "You can choose patients later.")
                    }
                }.listRowBackground(Palette.row)
            }
            if household && links.offersHousehold { wholeHousehold }
            Section {
                let longNames = faces.contains { $0.linkName.count > 12 }
                let across = typeSize.isAccessibilitySize ? (longNames ? 1 : 2) : (longNames ? 2 : 4)
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: Space.xs), count: across), spacing: Space.m) {
                    ForEach(faces) { e in
                        PickFace(entity: e, chosen: chosen.contains(.entity(e.id))) { model.draft.toggle(.entity(e.id)) }
                    }
                }
            }
            .listRowBackground(Color.clear)
            .listRowInsets(EdgeInsets(top: 0, leading: Space.margin, bottom: 0, trailing: Space.margin))
            if !household && links.offersHousehold { wholeHousehold }
        }
    }

    private var wholeHousehold: some View {
        Section {
            AddCapsule(label: "The whole household", symbol: "house", chosen: links.pending.contains(.household)) { model.draft.toggle(.household) }
                .frame(maxWidth: .infinity)
        }
        .listRowBackground(Color.clear)
        .listRowInsets(EdgeInsets(top: 0, leading: Space.margin, bottom: 0, trailing: Space.margin))
    }

    private func next() {
        if existing || quickSave {
            Task { await model.save(store: store, router: router) }
        } else {
            model.draft.push(.helperReview)
        }
    }
}

struct HelperReviewPage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        @Bindable var model = model
        AddPage(step: .helperReview, title: HelperKinds.label(model.draft.helper.does ?? "other"),
                main: (model.draft.addButton, model.draft.canSave, { Task { await model.save(store: store, router: router) } })) {
            Section {
                AddLead(text: "How to reach them")
            }
            .listRowBackground(Color.clear)
            .listRowInsets(EdgeInsets(top: Space.s, leading: Space.margin, bottom: 0, trailing: Space.margin))
            Section {
                field("Name", "Name", $model.draft.helper.name, .default, caps: .words)
                field("Phone", "Add a phone", $model.draft.helper.phone, .phonePad)
                field("Address", "Add an address", $model.draft.helper.address, .default, caps: .words)
                field("Website", "Add a website", $model.draft.helper.website, .URL)
                field("Email", "Add an email", $model.draft.helper.email, .emailAddress)
            } footer: {
                if let from = source { Text(from).hfText(.body).foregroundStyle(Palette.ink2) }
            }
            .listRowBackground(Palette.row)
            Section {
                field("Number", "Optional", $model.draft.helper.account, .asciiCapable)
            } header: {
                HomeGroupHeading(text: model.draft.helper.does == "insurer" ? "Policy or member number" : "Account number")
            }
            .listRowBackground(Palette.row)
        }
    }

    private var source: String? {
        switch model.draft.helper.source {
        case .maps: "Filled in from Apple Maps."
        case .contacts(let name): "Filled in from \(name) in Contacts."
        default: nil
        }
    }

    private func field(_ label: String, _ placeholder: String, _ text: Binding<String>, _ keyboard: UIKeyboardType,
                       caps: TextInputAutocapitalization = .never) -> some View {
        let field = TextField(placeholder, text: text, prompt: FieldPrompt.of(placeholder), axis: .vertical)
            .lineLimit(1...3)
            .keyboardType(keyboard)
            .textInputAutocapitalization(caps)
            .autocorrectionDisabled()
            .foregroundStyle(Palette.ink)
        return Group {
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: Space.xxs) {
                    Text(label).hfText(.body).foregroundStyle(Palette.ink2)
                    field
                }
            } else {
                HStack(alignment: .center, spacing: Space.s) {
                    Text(label).hfText(.body).foregroundStyle(Palette.ink2).frame(width: 84, alignment: .leading)
                    field
                }
            }
        }
        .font(.hf(.item))
        .frame(minHeight: Space.tapTarget)
        .accessibilityElement(children: .contain)
    }
}
