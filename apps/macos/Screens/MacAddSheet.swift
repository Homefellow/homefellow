import AppKit
import Contacts
import ContactsUI
import SwiftUI
import UniformTypeIdentifiers
@preconcurrency import Vision

// Adding to the home on a Mac (docs/app.md section 16): one sheet with its own steps, the Mac's shape for the
// iPhone's pushed pages. The thing takes shape at the top (its picture and name, every answer a chip that goes back
// to its step); a step's main button at the foot moves on, Back goes back, Skip passes a step that can be passed,
// and "Save now" adds from the moment there's a kind and a name. The steps, questions, options, online look-ups,
// duplicate check, who-for, reminders and words are the iPhone's own (AddDraft, AddSearch, HelperKinds,
// ApplianceKinds, ApplianceReminders, VehicleLists, compiled from apps/ios). `+` opens it on the one search.

/// Opens the right sheet for what's being added: the person and pet form, or the steps. A search result can turn
/// one into the other in place.
struct MacAddSheetHost: View {
    let adding: MacHomeAdding
    let store: HomeStore
    @Bindable var router: MacRouter
    /// Someone new from Who looks after: the one added (or chosen as already here), back to its "Provider role".
    var onAdded: ((RowID, String, String?) -> Void)? = nil

    @State private var current: MacHomeAdding?

    var body: some View {
        switch current ?? adding {
        case .form(let a, let kind, let name):
            MacAddFormSheet(adding: a, kind: kind, initialName: name, store: store, router: router, onAdded: onAdded)
        case .shortcut(.airFilter, _):
            MacAirFilterSheet(store: store, router: router) { kind in
                current = .shortcut(.appliance(kind: kind, brand: nil), subject: nil)
            }
        case .shortcut(let action, let subject):
            MacAddStepsSheet(start: .search, words: "", store: store, router: router, onAdded: onAdded, preset: { model in
                model.draft.start(action, subject: subject, direct: true)
            }) { next in current = next }
        case .steps(let start, let words):
            MacAddStepsSheet(start: start, words: words, store: store, router: router, onAdded: onAdded) { next in current = next }
        }
    }
}

/// Reuse the saved unit's detail editor, including its provenance and Undo.
private struct MacAirFilterSheet: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    let addUnit: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var selected: RowID?
    @State private var page: EntityPage?
    @State private var failed = false

    var body: some View {
        let units = store.lists.filterUnits
        Group {
            if let page, page.id == selected, units.contains(where: { $0.id == page.id }) {
                MacDetailSheet(edit: HomeDetails.airFilter(in: page), page: page, store: store, router: router)
            } else {
                MacModalSheet("Air filter", width: 420, scroll: .fits(400), close: { dismiss() }) {
                    if units.isEmpty {
                        Text("Add the unit first so you’ll know which filter fits it.")
                        Button("Add a furnace") { addUnit("furnace") }
                        Button("Add an air conditioner") { addUnit("air_conditioner") }
                    } else {
                        Text("Which unit takes this filter?")
                        ForEach(units) { unit in
                            Button(unit.householdName) { selected = unit.id; failed = false }
                        }
                        if failed { Text("Couldn’t load the filter. Choose a unit to try again.") }
                    }
                }
            }
        }
        .onAppear { if units.count == 1 { selected = units.first?.id } }
        .task(id: failed ? nil : selected) {
            guard let id = selected, !failed else { return }
            do {
                let result = try await store.read { try await $0.entityPage(id, today: store.today) }
                if !Task.isCancelled && selected == id { page = result }
            } catch {
                if !Task.isCancelled { failed = true }
            }
        }
    }
}

/// The router's "Add…" from a menu, as Home's add rows open it.
struct MacAddEntitySheet: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    let initialType: EntityType

    var body: some View {
        MacAddSheetHost(adding: .of(initialType), store: store, router: router)
    }
}

// MARK: The sheet's state

/// The sheet's state and its one save (AddModel on the iPhone).
@MainActor
@Observable
final class MacAddModel {
    var draft: AddDraft
    var original: AddDraft?
    let delivery = AdditionDelivery()
    let planner = AppliancePlanner()
    var failure: String?
    var busy = false
    /// Saved: nothing more is saved from this sheet.
    var finished = false
    /// "Add another" was chosen over the one already here with this name.
    var confirmedDuplicate: RowID?
    /// Someone new from Who looks after: who it looks after is said there, not here.
    let returning: Bool
    /// The id the thing will have, made now so it has its own colour from the first step to its page. (Set only
    /// by the walk-throughs, which picture each step from a model of its own: one id keeps one colour.)
    var newID = (UUID().uuidString + UUID().uuidString).replacingOccurrences(of: "-", with: "").lowercased().prefix(32).description
    /// The label's photo, while adding, and its lines as this Mac read them.
    var labelImage: NSImage?
    var labelLines: [String] = []
    var readingLabel = false

    init(start: AddStart, returning: Bool) {
        draft = AddDraft(root: start.root)
        self.returning = returning
    }

    /// After "Which one?": who they look after next, unless they're for Who looks after, which asks that itself.
    func afterWho() {
        if returning, draft.current == .helperFor {
            if !draft.path.isEmpty { draft.path.removeLast() }
            draft.push(.helperReview)
        }
    }

    /// Review a car or bike with an explicit save, keeping the way back to earlier choices.
    func addVehicle() {
        guard draft.vehicle.kind != nil, !finished else { return }
        draft.push(.vehicleMore)
    }

    /// The label's photo: read on this Mac, then "Which line is the model number?".
    func labelPhoto(_ image: NSImage) {
        labelImage = image
        labelLines = []
        readingLabel = true
        draft.push(.applianceLabel)
        Task {
            labelLines = await MacLabelReading.lines(image)
            readingLabel = false
        }
    }
}

// MARK: The steps

struct MacAddStepsSheet: View {
    let start: AddStart
    let words: String
    let store: HomeStore
    @Bindable var router: MacRouter
    var onAdded: ((RowID, String, String?) -> Void)?
    /// A search result for someone or a pet: the form takes the sheet's place.
    let switchTo: (MacHomeAdding) -> Void

    @Environment(\.householdAddArea) private var originArea
    @Environment(\.dismiss) private var dismiss
    @State private var model: MacAddModel
    @State private var contacts = false
    @State private var maps = false
    @State private var mapsWords = ""
    @State private var vinTyping = false
    @State private var askDiscard = false
    @State private var returnToSearch = false

    init(start: AddStart, words: String, store: HomeStore, router: MacRouter, onAdded: ((RowID, String, String?) -> Void)?,
         preset: ((MacAddModel) -> Void)? = nil, switchTo: @escaping (MacHomeAdding) -> Void) {
        self.start = start
        self.words = words
        self.store = store
        self.router = router
        self.onAdded = onAdded
        self.switchTo = switchTo
        let model = MacAddModel(start: start, returning: onAdded != nil)
        preset?(model)
        model.original = model.draft
        _model = State(initialValue: model)
    }

    private var draft: AddDraft { model.draft }
    private var step: AddStep { draft.current }

    var body: some View {
        let input = ApplianceInput.current(draft, in: store)
        VStack(alignment: .leading, spacing: 0) {
            // The one search has the modal's plain head; a step has the thing taking shape, with the same close.
            if step == .search {
                MacModalHeader("Add", close: { close() })
            } else if step == .helperWho && !draft.showsSaveNow(on: step) {
                MacModalHeader(HelperKinds.label(draft.helper.does ?? "other"), close: { close() })
            } else {
                header
                    .padding(.leading, MacModal.margin)
                    .padding(.trailing, MacModal.closeInset)
                    .padding(.top, MacModal.closeInset)
                    .padding(.bottom, MacSpace.s)
                if let dup = AddDuplicates.find(draft, lists: store.lists), model.confirmedDuplicate != dup.id, !model.finished {
                    duplicate(dup).padding(.horizontal, MacModal.margin).padding(.bottom, MacSpace.s)
                }
                // A rule under the thing taking shape; the search's own head needs none.
                MacHairline()
            }
            MacSheetScroll {
                VStack(alignment: .leading, spacing: MacSpace.m) {
                    stepView
                    if model.planner.needsRetry(draft, in: store) {
                        Text("Couldn’t check the reminders.").macText(.body)
                        Button("Try again") { Task { await model.planner.load(input, in: store) } }
                    }
                }
                .padding(.horizontal, MacModal.margin)
                .padding(.top, step == .search ? MacSpace.xxs : MacSpace.m)
                .padding(.bottom, MacModal.bottom)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            foot
        }
        // Sized to the step: the five kinds open compact, the steps have room to grow.
        .macModal(width: 580, height: step == .search ? 500 : 660)
        .task(id: input) { await model.planner.load(input, in: store) }
        .onChange(of: AddDuplicates.find(model.draft, lists: store.lists)?.id) { model.confirmedDuplicate = nil }
        .onChange(of: model.draft.current) { previous, step in
            if previous == .search { model.original = draft }
            if previous != .vehicleAllMakes { typed = "" }
            manualYear = nil
            if step == .search {
                model.draft = AddDraft(root: .search)
                model.original = model.draft
                model.labelImage = nil
                model.labelLines = []
                model.failure = nil
            }
        }
        .onChange(of: model.draft.current) { vehicleSearch.reset() }
        .onChange(of: model.draft.typingName) { vehicleSearch.reset() }
        .onChange(of: model.draft.vehicle.make) { vehicleSearch.reset() }
        .onDisappear { vehicleSearch.reset() }
        .onChange(of: draft.helper.does) { typed = "" }
        .onChange(of: draft.vehicle.kind) {
            naming = false
            anotherName = ""
        }
        .onChange(of: draft.appliance.kind) {
            otherFuel = false
            otherBattery = false
            typingSize = false
            size = ""
        }
        // Escape cancels at every step.
        .disabled(model.busy)
        .onExitCommand { close() }
        .alert("Discard changes?", isPresented: $askDiscard) {
            Button("Keep editing", role: .cancel) { returnToSearch = false }
            Button("Discard", role: .destructive) {
                if returnToSearch { returnToSearch = false; model.draft.path = [] }
                else { dismiss() }
            }
        }
        .background(MacContactPickerAnchor(isPresented: $contacts) { found in
            model.draft.found(found, from: .contacts(found.name))
            model.afterWho()
        })
        .sheet(isPresented: $maps) {
            MacFindBusinessSheet(initialQuery: mapsWords) { biz in
                model.draft.found(biz.helper, from: .maps)
                model.afterWho()
            }
        }
        .sheet(isPresented: $vinTyping) {
            MacVINSheet(thisYear: store.today.year) { vin in
                if step == .vehicleMore {
                    model.draft.vehicle.vin = vin
                } else {
                    model.draft.useVIN(vin, make: VIN.make(vin), year: VIN.year(vin, thisYear: store.today.year))
                }
            }
        }
    }

    // MARK: The top

    private var names: [RowID: String] {
        let l = store.lists
        return Dictionary((l.people + l.animals + l.vehicles + l.appliances).map { ($0.id, $0.linkName) }, uniquingKeysWith: { a, _ in a })
    }

    private var picture: AddPicture.Shown {
        if draft.isVehicle { return draft.vehicle.kind == nil ? .none : .vehicle(draft.vehicle.drawing) }
        if draft.isAppliance { return ApplianceKinds.kind(draft.appliance.kind).map { .ownSymbol(MacAvatarView.applianceSymbol($0.id), id: model.newID) } ?? .none }
        let h = draft.helper
        if let existing = h.existing, let e = store.entity(existing) { return .ownLetter(MacAvatarView.letter(of: e.name), id: existing) }
        if let name = draft.thingName { return .ownLetter(MacAvatarView.letter(of: name), id: model.newID) }
        if let kind = HelperKinds.kind(h.does) { return .ownSymbol(kind.symbol, id: model.newID) }
        return .none
    }

    /// The thing as it takes shape: its picture and name, every answer a chip that goes back to its step.
    private var header: some View {
        // Before there's anything to preview, the step's own title (no empty picture, no greyed sample name).
        let nothingYet = draft.thingName == nil && picture == .none
        return HStack(alignment: .top, spacing: MacSpace.m) {
            if !nothingYet { AddPicture(shown: picture, side: 60) }
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                Text(draft.thingName ?? (nothingYet ? addTitle : draft.isVehicle ? "The Honda" : draft.isAppliance ? "The furnace" : "Paws & Claws"))
                    .macText(.title)
                    .foregroundStyle(draft.thingName == nil && !nothingYet ? MacPalette.ink3 : MacPalette.ink)
                    .accessibilityAddTraits(.isHeader)
                let said = draft.said(names: names, on: step)
                if !said.isEmpty && step != .helperFor {
                    MacFlowLayout(spacing: MacSpace.xs) {
                        ForEach(Array(said.enumerated()), id: \.offset) { _, s in
                            Button(s.words) { if !model.finished { model.draft.go(to: s.step) } }
                                .buttonStyle(.macCapsule)
                                .help("Change this")
                        }
                    }
                }
            }
            // The thing's name first line on the close's centre line, whatever stands beside it.
            .padding(.top, 1)
            Spacer(minLength: MacSpace.xs)
            MacModalClose { close() }
        }
    }

    /// The sheet's title before anything is said: the words of Home's add row for the kind.
    private var addTitle: String {
        draft.isVehicle ? "Add a car or bike" : draft.isAppliance ? "Add something at home" : "Add someone who helps"
    }

    private func duplicate(_ dup: EntitySummary) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            Text("Already saved as “\(dup.name)”").macText(.body).foregroundStyle(MacPalette.ink)
            if let line = MacHomeLines.line(dup) { quiet(line) }
            HStack(spacing: MacSpace.xs) {
                MacTap(label: "Open existing") {
                    // Opening the one already here adds nothing.
                    model.finished = true
                    dismiss()
                    router.openHouseholdItem(dup.id)
                }
                MacTap(label: "Add another") { model.confirmedDuplicate = dup.id }
            }
        }
    }

    // MARK: The foot

    /// The modal kit's foot: Back at the leading edge once there's a step behind; Skip and Save now as quiet words
    /// beside Cancel (Escape, from any step) and the sun verb.
    private var foot: some View {
        MacSheetFoot(failure: model.failure, leading: {
            if !draft.path.isEmpty {
                Button { goBack() } label: { Label("Back", systemImage: "chevron.left") }
                    .buttonStyle(.macPush)
            }
        }, beside: {
            if let skip = skipTo {
                Button("Skip") { model.draft.go(to: skip) }.buttonStyle(.macLink)
            }
            if draft.showsSaveNow(on: step), !model.finished, manualYear == nil {
                Button("Save now") { Task { await save() } }
                    .buttonStyle(.macLink)
                    .disabled(model.busy || needsDuplicateDecision || !model.planner.ready(draft, in: store))
            }
        }, cancel: { close() }, main: {
            mainButton.map { ($0.label, $0.enabled && !model.busy && !(needsDuplicateDecision && !draft.showsSaveNow(on: step) && [.helperFor, .helperReview, .applianceReview, .vehicleMore].contains(step)), $0.run) }
        })
    }

    /// Back a step: out of typing first, then the step before.
    private func goBack() {
        if model.draft.typingName { model.draft.typingName = false; return }
        guard !model.draft.path.isEmpty else { return }
        if draft.root == .search, draft.path.count == 1, changed {
            returnToSearch = true
            askDiscard = true
            return
        }
        model.draft.path.removeLast()
        model.draft.typingName = false
    }

    private var changed: Bool {
        guard let original = model.original else { return false }
        let hasInput = (draft.typingName || step == .helperWho) && !typed.trimmed.isEmpty
        return draft.hasChanges(from: original) || hasInput || model.labelImage != nil || !(manualYear ?? "").isEmpty
    }

    private func close() {
        guard !model.busy else { return }
        if changed { askDiscard = true } else { dismiss() }
    }

    private var needsDuplicateDecision: Bool {
        guard let row = AddDuplicates.find(draft, lists: store.lists) else { return false }
        return row.id != model.confirmedDuplicate
    }

    private var skipTo: AddStep? {
        switch step {
        case .helperFor where draft.helper.forWhom.isEmpty && draft.helper.existing == nil && ProviderCatalog.field(draft.helper.does) == nil: .helperReview
        default: nil
        }
    }

    private var mainButton: (label: String, enabled: Bool, run: () -> Void)? {
        switch step {
        case .helperWho, .vehicleMake, .vehicleModel, .applianceBrand:
            guard draft.typingName || (step == .helperWho && ProviderCatalog.field(draft.helper.does) != nil && !typedWords.trimmed.isEmpty) else { return nil }
            return ("Next", !typedWords.trimmed.isEmpty, submitTyped)
        case .applianceKind:
            guard draft.typingName else { return nil }
            return ("Next", !(draft.appliance.name ?? "").trimmed.isEmpty, { model.draft.chooseApplianceKind("other") })
        case .helperFor:
            let existing = draft.helper.existing != nil
            if !existing && ProviderCatalog.field(draft.helper.does) != nil {
                let companyOnly = draft.helper.does == "insurer" && draft.helper.forWhom.isEmpty && draft.helper.focus == nil
                return (companyOnly ? "Save company only" : "Save", !draft.helper.trimmedName.isEmpty, { Task { await save() } })
            }
            let links = ProviderLinks(draft.helper, lists: store.lists)
            return (existing ? "Link provider" : "Next", !links.missingProvider && !links.pending.isEmpty, {
                if existing { Task { await save() } } else { model.draft.push(.helperReview) }
            })
        case .helperReview:
            return (draft.addButton, draft.canSave, { Task { await save() } })
        case .vehicleYear:
            let year = manualYear.map { VehicleSaving.typedYear($0) } ?? draft.vehicle.year
            return ("Review", year != nil, {
                model.draft.vehicle.year = year
                model.addVehicle()
            })
        case .vehicleMore:
            return ("Save", draft.canSave, { Task { await save() } })
        case .applianceRemind:
            return ("Next", true, { model.draft.push(.applianceReview) })
        case .applianceReview:
            return (applianceAddButton, draft.canSave && model.planner.ready(draft, in: store), { Task { await save() } })
        case .applianceLabel:
            return labelStage == .model ? ("Not on the label", true, { labelStage = .serial }) : ("Use these", true, { model.draft.labelDone() })
        default:
            return nil
        }
    }

    /// "Add the furnace", "Add the smoke alarms", "Add it".
    private var applianceAddButton: String {
        guard let n = draft.appliance.thingName, n.count <= 24 else { return "Add it" }
        return "Add " + HomeWords.inSentence(n)
    }

    // MARK: Each step

    @State private var query = ""
    @State private var lookup: HouseholdLookup?
    @State private var retry = 0
    @State private var typed = ""
    @State private var manualYear: String?
    @State private var labelStage: LabelStage = .model
    @State private var vehicleSearch = VehicleSearch()
    @State private var allMakesQuery = ""
    @State private var naming = false
    @State private var anotherName = ""
    @State private var typingSize = false
    @State private var size = ""
    @State private var otherBattery = false
    @State private var otherFuel = false
    @State private var otherPlace = false

    enum LabelStage { case model, serial }

    private var typedWords: String {
        switch step {
        case .applianceKind: draft.appliance.name ?? ""
        default: typed
        }
    }

    private func submitTyped() {
        let t = typed.trimmed
        guard !t.isEmpty else { return }
        switch step {
        case .helperWho:
            model.draft.typed(t)
            model.afterWho()
        case .vehicleMake:
            if model.draft.chooseMake(t) { model.addVehicle() }
        case .vehicleModel:
            if model.draft.chooseModel(t, body: nil) { model.addVehicle() }
        case .applianceBrand:
            model.draft.chooseBrand(t)
        default: break
        }
        typed = ""
    }

    @ViewBuilder private var stepView: some View {
        switch step {
        case .search: searchStep
        case .helperDoes: helperDoes
        case .helperWho: helperWho
        case .helperFor: helperFor
        case .helperReview: helperReview
        case .vehicleKind: vehicleKind
        case .vehicleMake: vehicleMake
        case .vehicleAllMakes: allMakes
        case .vehicleModel: vehicleModel
        case .vehicleYear: vehicleYear
        case .vehicleMore: vehicleMore
        case .applianceKind: applianceKind
        case .applianceBrand: applianceBrand
        case .applianceAge: applianceAge
        case .applianceRemind: applianceRemind
        case .applianceReview: applianceReview
        case .applianceLabel: applianceLabel
        }
    }

    /// One row of a columns form: the label, its field, a hairline under it (none under the last).
    private func reachRow(_ label: String, _ text: Binding<String>, prompt: String, last: Bool = false) -> some View {
        HStack(spacing: MacSpace.m) {
            Text(label).macText(.body).foregroundStyle(MacPalette.ink2)
                .frame(width: MacPageLayout.labelColumn, alignment: .leading)
            MacField(label, text: text, prompt: prompt)
        }
        .frame(minHeight: 36)
        .overlay(alignment: .bottom) { if !last { MacHairline() } }
    }

    private func lead(_ text: String) -> some View {
        Text(text).macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
    }

    private func quiet(_ text: String) -> some View {
        Text(text).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
    }

    private func typedField(_ placeholder: String, back: String) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            MacField(placeholder, text: $typed)
                .onSubmit(submitTyped)
            MacTap(label: back, symbol: "chevron.left") { model.draft.typingName = false }
        }
    }

    /// A way to go on: its picture, its words and a line, as a row.
    private func wayRow(_ picture: AddPicture.Shown, _ title: String, _ detail: String = "", action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: MacSpace.s) {
                AddPicture(shown: picture, side: 36)
                VStack(alignment: .leading, spacing: 1) {
                    Text(title).macText(.item).foregroundStyle(MacPalette.ink)
                    if !detail.isEmpty { Text(detail).macText(.body).foregroundStyle(MacPalette.ink2) }
                }
                Spacer(minLength: 0)
                Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover)
        .macRow()
    }

    /// Kind tiles two across: a symbol on its pastel beside its word; Something else as one more tile at the end.
    private func wideTiles(_ kinds: [AddKind], chosen: String?, somethingElse: (() -> Void)?, pick: @escaping (AddKind) -> Void) -> some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: MacSpace.s), count: 2), alignment: .leading, spacing: MacSpace.s) {
            ForEach(kinds) { k in
                Button { pick(k) } label: {
                    wideTile(AddPicture(shown: .symbol(k.symbol, k.fill), side: 36), k.label, chosen: chosen == k.id)
                }
                .buttonStyle(.macTileHover(.rounded(12)))
                .accessibilityAddTraits(chosen == k.id ? .isSelected : [])
            }
            if let somethingElse {
                Button(action: somethingElse) {
                    wideTile(Image(systemName: "ellipsis").font(.system(size: 15, weight: .semibold)).foregroundStyle(MacPalette.ink)
                        .frame(width: 36, height: 36).background(MacPalette.paper, in: Circle()), "Something else", chosen: false)
                }
                .buttonStyle(.macTileHover(.rounded(12)))
            }
        }
    }

    private func wideTile(_ picture: some View, _ label: String, chosen: Bool) -> some View {
        HStack(spacing: MacSpace.s) {
            picture
            Text(label).macText(.item).foregroundStyle(MacPalette.ink).lineLimit(1)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, MacSpace.s)
        .frame(maxWidth: .infinity, minHeight: 56)
        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(MacPalette.row))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(chosen ? MacPalette.ink : MacPalette.ink.opacity(MacFieldBox.edge), lineWidth: chosen ? 2 : 1))
        .contentShape(Rectangle())
    }

    /// Kind tiles: a symbol on its pastel over its word.
    private func tiles(_ kinds: [AddKind], across: Int, chosen: String?, pick: @escaping (AddKind) -> Void) -> some View {
        // One tile size on one grid from margin to margin (every section three across).
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: MacSpace.s), count: across), alignment: .leading, spacing: MacSpace.s) {
            ForEach(kinds) { k in
                Button { pick(k) } label: {
                    VStack(spacing: MacSpace.xs) {
                        AddPicture(shown: .symbol(k.symbol, k.fill), side: 40)
                        Text(k.label).macText(.small).foregroundStyle(MacPalette.ink).multilineTextAlignment(.center).lineLimit(2)
                    }
                    .frame(maxWidth: .infinity, minHeight: 84)
                    .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(MacPalette.row))
                    .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(chosen == k.id ? MacPalette.ink : MacPalette.ink.opacity(MacFieldBox.edge), lineWidth: chosen == k.id ? 2 : 1))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macTileHover(.rounded(12)))
                .accessibilityAddTraits(chosen == k.id ? .isSelected : [])
            }
        }
    }

    /// Name tiles: a make or a brand.
    private func nameTiles(_ names: [String], chosen: String?, pick: @escaping (String) -> Void) -> some View {
        // A list in two columns, not a wall of buttons: each name a row, the chosen one ticked.
        let half = (names.count + 1) / 2
        return HStack(alignment: .top, spacing: MacSpace.l) {
            ForEach([Array(names.prefix(half)), Array(names.dropFirst(half))], id: \.self) { column in
                MacRows {
                    ForEach(column, id: \.self) { n in
                        Button { pick(n) } label: {
                            HStack {
                                Text(n).macText(.item).foregroundStyle(MacPalette.ink).lineLimit(1)
                                Spacer(minLength: MacSpace.xs)
                                if chosen == n { Image(systemName: "checkmark").font(.system(size: 11, weight: .semibold)).foregroundStyle(MacPalette.ink) }
                                else { Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3) }
                            }
                            .frame(minHeight: 30)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.macRowHover)
                        .macRow(2)
                        .accessibilityAddTraits(chosen == n ? .isSelected : [])
                        .accessibilityHint(n == "All makes…" ? "Every make, A to Z" : "")
                    }
                }
                .frame(maxWidth: .infinity, alignment: .top)
            }
        }
    }

    // MARK: The one search

    private var request: HouseholdLookup.Request {
        .init(query: query.trimmed, revision: store.revision, retry: retry)
    }
    private var results: [AddResult] {
        guard let current = lookup?.current(request), !current.failed else { return [] }
        return AddSearch.results(request.query, found: current.found) { store.entity($0) }
    }

    @ViewBuilder private var searchStep: some View {
        MacField("Add a vet, a car, the fridge…", text: $query, prompt: "Add a vet, a car, the fridge…")
            .onSubmit { if let first = results.first { choose(first) } }
            .task(id: request) { [request] in
                await HouseholdLookup.load(request, store: store, includeAgenda: false) { lookup = $0 }
            }
            .onAppear { if query.isEmpty { query = words } }
        let q = query.trimmed
        if q.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(AddSearch.starts) { r in resultRow(r) }
            }
        } else if lookup?.current(request) == nil {
            ProgressView("Searching Household…")
        } else if lookup?.failed == true {
            Button("Couldn’t search saved items. Try again") { retry += 1 }
        } else {
            let saved = results.filter(\.isSaved)
            let additions = results.filter { !$0.isSaved }
            if !saved.isEmpty {
                Text("Saved").macText(.heading).foregroundStyle(MacPalette.ink)
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(saved) { r in resultRow(r) }
                }
            }
            Text("Add new").macText(.heading).foregroundStyle(MacPalette.ink)
            if additions.isEmpty {
                wayRow(.symbol("house", .sky), "Add “\(q)” at home", "") {
                    model.draft = AddDraft(root: .search)
                    model.draft.appliance.name = q
                    model.draft.chooseApplianceKind("other")
                }
                wayRow(.symbol("person.2", .sage), "Add “\(q)” as someone who helps", "") { addTyped() }
            } else {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(additions) { r in resultRow(r) }
                }
            }
            if let does = AddSearch.helperFound(results) {
                Text("Or go straight to").macText(.heading).foregroundStyle(MacPalette.ink)
                VStack(alignment: .leading, spacing: 0) {
                    wayRow(.wash("map"), "Search Apple Maps for \u{201C}\(q)\u{201D}", "Your words go to Apple") { straightTo(does, maps: true) }
                    wayRow(.wash("person.crop.circle"), "Choose one from Contacts") { straightTo(does, maps: false) }
                }
            }
        }
    }

    private func resultRow(_ r: AddResult) -> some View {
        Group {
            if case .open(let id) = r.action {
                Button { choose(r) } label: {
                    HStack(spacing: MacSpace.s) {
                        let e = store.entity(id)
                        MacAvatarView(store: store, id: id, name: r.title, picture: e?.picture, size: 36, symbol: e.flatMap { MacHomeLines.symbol($0, in: store.lists) })
                            .accessibilityHidden(true)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(r.title).macText(.item).foregroundStyle(MacPalette.ink)
                            Text(r.detail).macText(.body).foregroundStyle(MacPalette.ink2)
                        }
                        Spacer(minLength: 0)
                        Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
                .macRow()
            } else {
                wayRow(r.picture, r.title, r.detail) { choose(r) }
            }
        }
    }

    private func choose(_ r: AddResult) {
        switch r.action {
        case .airFilter:
            switchTo(.suggestion(.airFilter))
        case .open(let id):
            dismiss()
            router.openHouseholdItem(id)
        case .profile, .helper, .vehicle, .appliance:
            model.draft.start(r.action)
            model.afterWho()
        case .form(let adding, let kind):
            // Typing "dog" opens New pet with Dog already chosen.
            switchTo(.form(adding, kind: kind ?? MacAddWords.formKind(adding, query: query)))
        }
    }

    private func straightTo(_ does: String, maps: Bool) {
        model.draft.start(.helper(does))
        if maps {
            mapsWords = query.trimmed
            self.maps = true
        } else {
            contacts = true
        }
    }

    private func addTyped() {
        let q = query.trimmed
        let name = q.prefix(1).uppercased() + q.dropFirst()
        model.draft = AddDraft(root: .search)
        model.draft.helper.does = "other"
        model.draft.typed(name)
        model.afterWho()
    }

    // MARK: Someone who helps

    @ViewBuilder private var helperDoes: some View {
        lead("What do they do?")
        ForEach(HelperKinds.groups, id: \.heading) { g in
            Text(g.heading).macText(.heading).foregroundStyle(MacPalette.ink2)
            tiles(g.kinds, across: 3, chosen: draft.helper.does) { k in model.draft.chooseDoes(k.id) }
        }
        MacTap(label: HelperKinds.other.label, symbol: "ellipsis", chosen: draft.helper.does == "other") {
            model.draft.chooseDoes("other")
        }
    }

    private func profilePicker(_ job: String) -> some View {
        Picker(job == "insurer" ? "Insurance type" : "Specialty", selection: Binding(
            get: { draft.helper.focus ?? "" },
            set: { model.draft.helper.setFocus($0.isEmpty ? nil : $0) }
        )) {
            Text("Not sure yet").tag("")
            ForEach(ProviderCatalog.bundled.profiles[job] ?? [], id: \.self) { id in
                Text(ProviderCatalog.label(id)).tag(id)
            }
        }
    }

    @ViewBuilder private var helperWho: some View {
        let does = draft.helper.does ?? "other"
        let focus = draft.helper.focus
        let profiled = ProviderCatalog.field(does) != nil
        let already = ProviderCatalog.saved(does, focus: focus, query: typed.trimmed, lists: store.lists)
        lead(draft.helper.question(in: store.lists))
        if !already.isEmpty, !draft.typingName {
            Text("Saved in Household").macText(.heading).foregroundStyle(MacPalette.ink2)
            VStack(alignment: .leading, spacing: 0) {
                ForEach(already) { p in
                    let open = onAdded == nil && ProviderCatalog.opensCompany(p, job: does, focus: focus)
                    Button {
                        if let onAdded {
                            // Already here: back to "Provider role" with them chosen.
                            dismiss()
                            onAdded(p.id, p.name, p.kind)
                        } else if open {
                            model.finished = true
                            dismiss()
                            router.openHouseholdItem(p.id)
                        } else {
                            model.draft.chooseExisting(p.id, name: p.name)
                        }
                    } label: {
                        HStack(spacing: MacSpace.s) {
                            MacAvatarView(store: store, id: p.id, name: p.name, picture: p.picture, size: 36)
                                .accessibilityHidden(true)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(p.name).macText(.item).foregroundStyle(MacPalette.ink)
                                if open { quiet("Open to add insurance type") }
                                else if let line = MacHomeLines.line(p) { quiet(line) }
                            }
                            Spacer(minLength: 0)
                            Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover)
                    .macRow()
                }
            }
            Text(HelperKinds.newProvider(does)).macText(.heading).foregroundStyle(MacPalette.ink2)
        }
        if profiled {
            profilePicker(does)
            MacField("Name", text: $typed, prompt: does == "insurer" ? "Find or enter a company" : HelperKinds.namePlaceholder(does))
                .onSubmit(submitTyped)
        }
        let companies = does == "insurer" ? ProviderCatalog.bundled.suggestions(focus: focus, query: typed.trimmed) : []
        if !companies.isEmpty {
            nameTiles(companies, chosen: draft.helper.name) { name in
                typed = name
                submitTyped()
            }
        }
        if draft.typingName {
            MacField("Name", text: $typed, prompt: HelperKinds.namePlaceholder(does))
                .onSubmit(submitTyped)
                .onAppear { if typed.isEmpty, draft.helper.source == .typed { typed = draft.helper.name } }
        } else {
            VStack(alignment: .leading, spacing: 0) {
                wayRow(.wash("person.crop.circle"), "Choose from Contacts", "Brings their phone and address") { contacts = true }
                wayRow(.wash("map"), "Find a business", "Search Apple Maps. Your words go to Apple.") {
                    mapsWords = does == "other" ? "" : HelperKinds.label(does).lowercased()
                    maps = true
                }
                if !profiled { wayRow(.wash("keyboard"), "Type a name") { model.draft.typingName = true } }
            }
        }
    }

    @ViewBuilder private var helperFor: some View {
        let does = draft.helper.does ?? "other"
        let household = HelperKinds.householdWide.contains(does)
        let l = store.lists
        let links = ProviderLinks(draft.helper, lists: l)
        let focus = links.focus
        let faces = links.faces
        if links.missingProvider {
            lead("This provider is no longer available. Go back to choose another.")
        } else if ["vet", "groomer"].contains(does) && l.animals.isEmpty {
            lead(draft.helper.existing != nil ? "Add a pet in Household to link this practice." : "Save the practice now and link a pet later.")
        } else if draft.helper.existing != nil && faces.isEmpty && !links.offersHousehold {
            lead("No one else to link yet.")
        } else if does == "insurer" && ["home_insurance", "renters_insurance"].contains(focus) {
            lead("Does this cover your household?")
        } else if does == "insurer" && faces.isEmpty && !ProviderCatalog.offersHousehold(does, focus: focus) {
            quiet(focus == "pet_insurance" ? "Add a pet in Household to link this policy." : "Add a car or motorcycle in Household to link this policy.")
        } else {
            lead(HelperKinds.forQuestion(does))
        }
        if !links.linked.isEmpty { quiet("Already linked to \(links.linked)") }
        if !links.summary.isEmpty { Text(links.summary).macText(.item).foregroundStyle(MacPalette.ink) }
        if ProviderCatalog.field(does) != nil, draft.helper.existing == nil {
            profilePicker(does)
            Button(does == "insurer" ? "Add policy or contact details" : "Add contact details") { model.draft.push(.helperReview) }
        }
        if household && links.offersHousehold { wholeHousehold }
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: MacSpace.xs), count: faces.contains { $0.linkName.count > 12 } ? 3 : 5), spacing: MacSpace.m) {
            ForEach(faces) { e in
                // The modal kit's face choice: ringed in their own colour and ticked once chosen.
                MacFaceChoice(store: store, id: e.id, name: e.linkName, picture: e.picture, symbol: MacHomeLines.symbol(e, in: l), size: 52,
                              chosen: draft.helper.forWhom.contains(.entity(e.id))) { model.draft.toggle(.entity(e.id)) }
            }
        }
        if !household && links.offersHousehold { wholeHousehold }
    }

    private var wholeHousehold: some View {
        MacTap(label: "The whole household", symbol: "house", chosen: draft.helper.forWhom.contains(.household)) { model.draft.toggle(.household) }
    }

    @ViewBuilder private var helperReview: some View {
        lead("How to reach them")
        // The Mac's columns form on the sheet's own margin: each label in ink 2 on one column, its field beside it,
        // a hairline between rows (never an inset grouped box that starts 20 pt in from the heading).
        VStack(alignment: .leading, spacing: 0) {
            reachRow("Name", $model.draft.helper.name, prompt: "Name")
            reachRow("Phone", $model.draft.helper.phone, prompt: "Add a phone")
            reachRow("Address", $model.draft.helper.address, prompt: "Add an address")
            reachRow("Website", $model.draft.helper.website, prompt: "Add a website")
            reachRow("Email", $model.draft.helper.email, prompt: "Add an email", last: true)
        }
        Text(draft.helper.does == "insurer" ? "Policy or member number" : "Account number").macText(.heading).foregroundStyle(MacPalette.ink).padding(.top, MacSpace.xs)
        reachRow("Number", $model.draft.helper.account, prompt: "Optional", last: true)
        switch draft.helper.source {
        case .maps?: quiet("Filled in from Apple Maps.")
        case .contacts(let name)?: quiet("Filled in from \(name) in Contacts.")
        default: EmptyView()
        }
    }

    // MARK: A car or bike

    @ViewBuilder private var vehicleKind: some View {
        lead("What is it?")
        LazyVGrid(columns: [GridItem(.flexible(), spacing: MacSpace.s), GridItem(.flexible(), spacing: MacSpace.s)], spacing: MacSpace.s) {
            ForEach(VehicleKinds.all, id: \.id) { k in
                let chosen = draft.vehicle.kind == k.id
                Button {
                    if model.draft.chooseKind(k.id) { model.addVehicle() }
                } label: {
                    VStack(spacing: MacSpace.xs) {
                        VehicleArt(style: BodyStyle.of(kind: k.id)).frame(width: 96, height: 48)
                        Text(k.label).macText(.item).foregroundStyle(MacPalette.ink)
                    }
                    .frame(maxWidth: .infinity, minHeight: 96)
                    .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(MacPalette.row))
                    .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(chosen ? MacPalette.ink : MacPalette.ink.opacity(MacFieldBox.edge), lineWidth: chosen ? 2 : 1))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macTileHover(.rounded(12)))
                .accessibilityAddTraits(chosen ? .isSelected : [])
            }
        }
        // A Mac has no camera here: the VIN is typed, and the Mac reads its maker and year from it.
        quiet("Have the VIN handy? Type it and this Mac reads its make and year.")
        MacTap(label: "Type the VIN", symbol: "barcode.viewfinder") { vinTyping = true }
    }

    @ViewBuilder private var vehicleMake: some View {
        let kind = draft.vehicle.kind
        lead("What make?")
        if draft.typingName {
            typedField("As it's written on the \(kind == "bicycle" ? "bike" : "car")", back: "Back to the makes")
        } else {
            nameTiles(VehicleLists.bundled.gridMakes(kind) + (kind == "car" ? ["All makes…"] : []), chosen: draft.vehicle.make) { m in
                if m == "All makes…" {
                    model.draft.push(.vehicleAllMakes)
                } else if model.draft.chooseMake(m) {
                    model.addVehicle()
                }
            }
            HStack(spacing: MacSpace.l) {
                Button("Other…") { model.draft.typingName = true }.buttonStyle(.macLink)
                Button("Don't know") { if model.draft.chooseMake(nil) { model.addVehicle() } }.buttonStyle(.macLink)
            }
        }
    }

    @ViewBuilder private var allMakes: some View {
        let q = allMakesQuery.trimmed.lowercased()
        let makes = VehicleLists.bundled.allMakes.filter { q.isEmpty || $0.lowercased().contains(q) }
        lead("All makes")
        MacField("Search all makes", text: $allMakesQuery)
        VStack(alignment: .leading, spacing: 0) {
            ForEach(makes, id: \.self) { m in
                Button {
                    if model.draft.chooseMake(m) { model.addVehicle() }
                } label: {
                    HStack {
                        Text(m).macText(.item).foregroundStyle(MacPalette.ink)
                        Spacer()
                        if draft.vehicle.make == m { Image(systemName: "checkmark").foregroundStyle(MacPalette.ink) }
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
                .macRow(MacSpace.xxs)
            }
        }
        quiet(makes.isEmpty ? "No make called \u{201C}\(allMakesQuery.trimmed)\u{201D} in the list." : "Not here?")
        MacTap(label: "Type it", symbol: "keyboard") {
            model.draft.path.removeAll { $0 == .vehicleAllMakes }
            model.draft.typingName = true
            typed = allMakesQuery.trimmed
        }
    }

    @ViewBuilder private var vehicleModel: some View {
        let v = draft.vehicle
        let thisYear = store.today.year
        let listed = VehicleLists.bundled.models(v.kind, make: v.make)
        lead(v.kind == "motorcycle" ? "What kind of \(v.make ?? "motorcycle")?" : "Which \(v.make ?? "one")?")
        if v.fromVIN, let vin = v.vin {
            quiet("From the VIN: \(VINWords.found(vin, thisYear: thisYear)).")
        }
        if v.fromVIN, let vin = v.vin, !draft.typingName {
            quiet("The VIN doesn't say the model on this Mac. NHTSA, the US road safety agency, can: this sends it the VIN, and nothing else.")
            MacTap(label: vehicleSearch.lookingUp ? "Looking…" : "Find the model online", symbol: "globe") {
                Task { await vehicleSearch.findModel(vin, draft: { model.draft }) { model.draft = $0 } }
            }
            .disabled(vehicleSearch.lookingUp)
            if vehicleSearch.lookupFailed { Text("NHTSA couldn't be reached, or didn't know it. Pick the model below.").macText(.body).foregroundStyle(MacPalette.error) }
        }
        if draft.typingName {
            typedField("Model", back: "Back to the models")
        } else {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(listed) { m in modelRow(m.name, line: m.line(thisYear: thisYear), body: m.body) }
                if case .found(let names) = vehicleSearch.more {
                    ForEach(names, id: \.self) { n in modelRow(n, line: "From the online list", body: nil) }
                }
            }
            MacTap(label: "Don't know") { if model.draft.chooseModel(nil, body: nil) { model.addVehicle() } }
            moreModelsView
        }
    }

    private func modelRow(_ name: String, line: String, body: BodyStyle?) -> some View {
        Button {
            let b = body ?? VehicleLists.bundled.model(draft.vehicle.kind, make: draft.vehicle.make, name: name)?.body
            if model.draft.chooseModel(name, body: b) { model.addVehicle() }
        } label: {
            HStack(spacing: MacSpace.s) {
                VehicleArt(style: body ?? draft.vehicle.drawing).frame(width: 64, height: 32)
                VStack(alignment: .leading, spacing: 1) {
                    Text(name).macText(.item).foregroundStyle(MacPalette.ink)
                    Text(line).macText(.body).foregroundStyle(MacPalette.ink2)
                }
                Spacer(minLength: 0)
                if draft.vehicle.model == name { Image(systemName: "checkmark").foregroundStyle(MacPalette.ink) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover)
        .macRow(MacSpace.xxs)
    }

    @ViewBuilder private var moreModelsView: some View {
        let v = draft.vehicle
        switch vehicleSearch.more {
        case .notAsked:
            quiet("Not here?")
            HStack(spacing: MacSpace.xs) {
                if v.kind == "car" { MacTap(label: "Search more", symbol: "globe") { vehicleSearch.more = .asking } }
                MacTap(label: "Type it", symbol: "keyboard") { model.draft.typingName = true }
            }
        case .asking:
            quiet("This asks a public list of models online (NHTSA, the US road safety agency). It sends the make, \u{201C}\(v.make ?? "")\u{201D}, and nothing else.")
            HStack(spacing: MacSpace.xs) {
                MacTap(label: "Search", symbol: "globe") { Task { await vehicleSearch.searchMore { model.draft } } }
                MacTap(label: "Not now") { vehicleSearch.more = .notAsked }
            }
        case .looking:
            quiet("Looking…")
        case .found(let names):
            quiet(names.isEmpty ? "Nothing more for \(v.make ?? "it") online." : "Others from the online list are at the end.")
            MacTap(label: "Type it", symbol: "keyboard") { model.draft.typingName = true }
        case .failed:
            Text("The online list can't be reached. Type the model instead.").macText(.body).foregroundStyle(MacPalette.error)
            MacTap(label: "Type it", symbol: "keyboard") { model.draft.typingName = true }
        }
    }

    @ViewBuilder private var vehicleYear: some View {
        let v = draft.vehicle
        let thisYear = store.today.year
        let years = VehicleLists.bundled.model(v.kind, make: v.make, name: v.model)?.years(thisYear: thisYear) ?? Array(stride(from: thisYear + 1, through: 1980, by: -1))
        lead("What year?")
        if v.fromVIN, let vin = v.vin {
            quiet("From the VIN: \(VINWords.found(vin, thisYear: thisYear)).")
        }
        // The recent years as a grid to click (the chosen one ink), the rest in a menu beside them.
        let recent = Array(years.prefix(16)), older = Array(years.dropFirst(16))
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: MacSpace.xs), count: 4), alignment: .leading, spacing: MacSpace.xs) {
            ForEach(recent, id: \.self) { y in
                Button(String(y)) { model.draft.vehicle.year = y; manualYear = nil }
                    .buttonStyle(.macCapsule(chosen: manualYear == nil && v.year == y))
                    .frame(maxWidth: .infinity)
            }
        }
        if let manualYear {
            MacField("Year", text: Binding(get: { self.manualYear ?? "" }, set: { self.manualYear = $0 }), prompt: "Four-digit year")
            if !manualYear.isEmpty && VehicleSaving.typedYear(manualYear) == nil {
                quiet("Enter a four-digit year.")
            }
        }
        HStack(spacing: MacSpace.l) {
            Button(manualYear == nil ? "Type a year" : "Back to years") {
                manualYear = manualYear == nil ? "" : nil
            }.buttonStyle(.macLink)
            if !older.isEmpty {
                Menu("Earlier") {
                    ForEach(older, id: \.self) { y in Button(String(y)) { model.draft.vehicle.year = y; manualYear = nil } }
                }
                .menuStyle(.button)
                .buttonStyle(.macCapsule)
                .fixedSize()
            }
            Button("Don't know the year") {
                model.draft.vehicle.year = nil
                model.addVehicle()
            }
            .buttonStyle(.macLink)
        }
    }

    @ViewBuilder private var vehicleMore: some View {
        let v = draft.vehicle
        Text("Call it").macText(.heading).foregroundStyle(MacPalette.ink)
        MacFlowLayout(spacing: MacSpace.xs) {
            ForEach(v.suggestedNames, id: \.self) { n in
                MacTap(label: n, chosen: !naming && v.name == n) {
                    naming = false
                    model.draft.vehicle.nickname = n == v.autoName ? nil : n
                }
            }
            if v.autoName != nil {
                MacTap(label: "Another name", chosen: naming) { naming = true }
            }
        }
        if naming || v.autoName == nil {
            MacField("Another name", text: $anotherName, prompt: "Grandpa's truck")
                .onChange(of: anotherName) { _, n in model.draft.vehicle.nickname = n.trimmed.isEmpty ? nil : n.trimmed }
        }
        Text("Plate").macText(.heading).foregroundStyle(MacPalette.ink)
        MacField("Plate", text: $model.draft.vehicle.plate, prompt: "Optional")
        if v.kind != "bicycle" {
            RegistrationPreview(store: store, expires: VehicleSaving.expiry(v)) { plan, due in
                DisclosureGroup("Registration renewal (optional)") {
                    quiet(VehicleSaving.registrationExplanation)
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: MacSpace.xs), count: 6), spacing: MacSpace.xs) {
                        ForEach(plan.months, id: \.month) { choice in
                            let m = choice.month
                            let past = v.registrationMonth != m && v.registrationYear.map { !choice.accepts($0) } == true
                            Button { model.draft.registration(month: choice) } label: {
                                Text(PageRows.shortMonth(m)).macText(.item)
                                    .foregroundStyle(v.registrationMonth == m ? MacPalette.sheet : MacPalette.ink)
                                    .frame(maxWidth: .infinity, minHeight: 32)
                                    .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(v.registrationMonth == m ? MacPalette.ink : MacPalette.row))
                                    .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(v.registrationMonth == m ? Color.clear : MacPalette.ink.opacity(MacFieldBox.edge)))
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.macTileHover(.rounded(8)))
                            .disabled(past)
                            .opacity(past ? 0.4 : 1)
                            .accessibilityLabel(HomeWords.monthName(m))
                        }
                    }
                    HStack(spacing: MacSpace.xs) {
                        ForEach(plan.years, id: \.self) { y in
                            MacTap(label: String(y), chosen: v.registrationYear == y) { model.draft.registration(year: y, in: plan) }
                        }
                        if v.registrationMonth != nil {
                            MacTap(label: "Clear", symbol: "xmark") { model.draft.clearRegistration() }
                        }
                    }
                }
                if let due {
                    let r = VehicleSaving.registrationLine(v, due: due)
                    reminderLine(r.title, r.line)
                }
            }
        }
        if v.kind == "car" || v.kind == "motorcycle" || v.kind == "trailer" {
            Text("VIN").macText(.heading).foregroundStyle(MacPalette.ink)
            if let vin = v.vin {
                Text("•••• \(String(vin.suffix(4)))").macText(.item).foregroundStyle(MacPalette.ink)
                quiet(v.fromVIN ? "Typed, matches the \(v.line ?? "car")" : "Typed")
            } else {
                MacTap(label: "Type the VIN", symbol: "barcode.viewfinder") { vinTyping = true }
                quiet("On the windshield, driver's side, or the door frame.")
            }
        }
    }

    private func reminderLine(_ title: String, _ line: String) -> some View {
        HStack(alignment: .top, spacing: MacSpace.s) {
            AddPicture(shown: .wash("checkmark.circle"), side: 32)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).macText(.item).foregroundStyle(MacPalette.ink)
                Text(line).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            }
        }
        .accessibilityElement(children: .combine)
    }

    // MARK: Something at home

    @ViewBuilder private var applianceKind: some View {
        lead("What is it?")
        if draft.typingName {
            MacField("What it is", text: Binding(get: { model.draft.appliance.name ?? "" }, set: { model.draft.appliance.name = $0 }), prompt: "The sump pump")
                .onSubmit { model.draft.chooseApplianceKind("other") }
            MacTap(label: "Back to the list", symbol: "chevron.left") { model.draft.typingName = false }
        } else {
            // Two across, a symbol beside its word, one size in both sections: the four systems two rows of two,
            // the five appliances with Something else as the sixth, so no row ends ragged and nothing waits under
            // the sheet's foot.
            Text("The house's systems").macText(.heading).foregroundStyle(MacPalette.ink2)
            wideTiles(ApplianceKinds.systems, chosen: draft.appliance.kind, somethingElse: nil) { k in model.draft.chooseApplianceKind(k.id) }
            Text("Appliances").macText(.heading).foregroundStyle(MacPalette.ink2)
            wideTiles(ApplianceKinds.appliances, chosen: draft.appliance.kind, somethingElse: { model.draft.typingName = true }) { k in
                model.draft.chooseApplianceKind(k.id)
            }
        }
    }

    @ViewBuilder private func applianceShortcuts(showRoom: Bool = true) -> some View {
        MacFlowLayout(spacing: MacSpace.xs) {
            if showRoom {
                MacTap(label: "Room", symbol: "mappin") { model.draft.push(.applianceReview) }
            }
            if let label = draft.appliance.filterLabel {
                MacTap(label: label, symbol: draft.appliance.kind == "fridge" ? "drop" : "wind") { model.draft.push(.applianceRemind) }
            }
        }
    }

    @ViewBuilder private var applianceBrand: some View {
        let kind = draft.appliance.kind
        if !draft.typingName { applianceShortcuts() }
        lead("What brand?")
        if draft.typingName {
            typedField("Brand", back: "Back to the brands")
        } else {
            let brands = BrandLists.bundled.brands(kind)
            if !brands.isEmpty {
                nameTiles(brands, chosen: draft.appliance.brand) { b in model.draft.chooseBrand(b) }
            }
            HStack(spacing: MacSpace.xs) {
                MacTap(label: "Don't know", chosen: draft.appliance.brand == "") { model.draft.chooseBrand("") }
                MacTap(label: "Other") { model.draft.typingName = true }
            }
        }
    }

    @ViewBuilder private var applianceAge: some View {
        applianceShortcuts()
        lead("How long ago was it installed?")
        HStack(spacing: MacSpace.xs) {
            ForEach(ApplianceAge.allCases, id: \.self) { a in
                MacTap(label: a.label, chosen: draft.appliance.age == a) { model.draft.chooseAge(a) }
            }
        }
        quiet("You can skip this if you only know when it was made.")
        MacTap(label: "Choose a photo of the label", symbol: "photo") { chooseLabelPhoto() }
    }

    private func chooseLabelPhoto() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.image]
        panel.allowsMultipleSelection = false
        panel.message = "Choose a photo of the label"
        panel.begin { response in
            guard response == .OK, let url = panel.url, let image = NSImage(contentsOf: url) else { return }
            Task { @MainActor in
                labelStage = .model
                model.labelPhoto(image)
            }
        }
    }

    private func howLongAgo(_ q: String, _ answers: [HowLongAgo], _ key: WritableKeyPath<ApplianceDraft, HowLongAgo?>) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            lead(q)
            MacFlowLayout(spacing: MacSpace.xs) {
                ForEach(answers, id: \.self) { h in
                    MacTap(label: h.label, chosen: draft.appliance[keyPath: key] == h) {
                        model.draft.appliance[keyPath: key] = h
                    }
                }
            }
        }
    }

    private func toggle(_ key: WritableKeyPath<ApplianceDraft, String?>, _ v: String) {
        model.draft.appliance[keyPath: key] = draft.appliance[keyPath: key] == v ? nil : v
    }

    @ViewBuilder private var applianceRemind: some View {
        let a = draft.appliance
        switch a.kind {
        case "furnace", "air_conditioner":
            lead("Filter size, if you know it")
            quiet("Printed on the filter's edge.")
            MacFlowLayout(spacing: MacSpace.xs) {
                ForEach(ApplianceKinds.filterSizes, id: \.self) { s in
                    MacTap(label: s, chosen: !typingSize && a.filterSize == s) { typingSize = false; toggle(\.filterSize, s) }
                }
                MacTap(label: "Another size", chosen: typingSize) {
                    typingSize = true
                    model.draft.appliance.filterSize = size.trimmed
                }
                MacTap(label: "Don't know", chosen: !typingSize && a.filterSize == "") { typingSize = false; toggle(\.filterSize, "") }
            }
            if typingSize {
                MacField("Filter size", text: $size, prompt: "16 × 24 × 2")
                    .onChange(of: size) { _, s in model.draft.appliance.filterSize = s.trimmed.isEmpty ? nil : s.trimmed }
            }
            filterLocation
            filterReminder
        case "smoke_alarm":
            lead("How many are there?")
            Stepper(value: Binding(get: { a.count ?? 0 }, set: { model.draft.appliance.count = MacAddWords.alarmCount($0) }), in: 0...99) {
                Text(a.count.map(String.init) ?? "–").font(.custom("Onest-SemiBold", size: 24)).foregroundStyle(MacPalette.ink)
            }
            .fixedSize()
            .accessibilityValue(a.count.map { "\($0)" } ?? "Not said")
            lead("What battery do they take?")
            MacFlowLayout(spacing: MacSpace.xs) {
                ForEach(ApplianceKinds.batteries, id: \.id) { b in
                    MacTap(label: b.label, chosen: !otherBattery && a.batteryType == b.id) { otherBattery = false; toggle(\.batteryType, b.id) }
                }
                MacTap(label: "Other", chosen: otherBattery) { otherBattery = true; model.draft.appliance.batteryType = nil }
                MacTap(label: "Don't know", chosen: !otherBattery && a.batteryType == "") { otherBattery = false; toggle(\.batteryType, "") }
            }
            if otherBattery {
                MacField("Battery", text: Binding(get: { a.batteryType ?? "" }, set: { model.draft.appliance.batteryType = $0 }), prompt: "CR123A")
            }
            Toggle("Remind me to test the alarms monthly", isOn: $model.draft.appliance.remindAboutTests)
                .toggleStyle(.switch)
            if a.batteryType != "sealed" {
                Toggle("Remind me to change the batteries yearly", isOn: $model.draft.appliance.remindAboutBatteries)
                    .toggleStyle(.switch)
            }
            if a.remindAboutBatteries {
                howLongAgo("When were the batteries last changed?", HowLongAgo.years, \.batteriesLast)
            }
        case "water_heater":
            lead("Gas or electric?")
            MacFlowLayout(spacing: MacSpace.xs) {
                ForEach(ApplianceKinds.fuels, id: \.id) { f in
                    MacTap(label: f.label, chosen: a.fuel == f.id) { otherFuel = false; model.draft.appliance.fuelOther = nil; toggle(\.fuel, f.id) }
                }
                MacTap(label: "Other", chosen: otherFuel) { otherFuel = true; model.draft.appliance.fuel = nil }
                MacTap(label: "Don't know", chosen: a.fuel == "") { otherFuel = false; model.draft.appliance.fuelOther = nil; toggle(\.fuel, "") }
            }
            if otherFuel {
                MacField("Fuel", text: Binding(get: { a.fuelOther ?? "" }, set: { model.draft.appliance.fuelOther = $0 }), prompt: "Wood pellets")
            }
            lead("Water heater type (optional)")
            MacFlowLayout(spacing: MacSpace.xs) {
                ForEach(["tank", "tankless"], id: \.self) { type in
                    MacTap(label: type.capitalized, chosen: a.waterHeaterType == type) { toggle(\.waterHeaterType, type) }
                }
            }
            if a.waterHeaterType == "tank" {
                Toggle("Remind me to flush the tank yearly", isOn: $model.draft.appliance.remindAboutFlush)
                    .toggleStyle(.switch)
            }
            if a.remindAboutFlush {
                howLongAgo("When was the tank last flushed?", [.thisYear, .longer, .never, .dontKnow], \.flushedLast)
            }
        case "fridge":
            lead("Does it have a water filter?")
            HStack(spacing: MacSpace.xs) {
                MacTap(label: "Yes", chosen: a.waterFilter == true) { model.draft.appliance.waterFilter = a.waterFilter == true ? nil : true }
                MacTap(label: "No", chosen: a.waterFilter == false) { model.draft.appliance.waterFilter = a.waterFilter == false ? nil : false }
            }
            if a.waterFilter == true {
                MacField("Filter code", text: Binding(
                    get: { draft.appliance.waterFilterModel ?? "" },
                    set: { model.draft.appliance.waterFilterModel = $0 }
                ), prompt: "Optional")
                filterLocation
                filterReminder
            }
        default:
            EmptyView()
        }
        reminderLines
    }

    @ViewBuilder private var filterReminder: some View {
        Toggle("Remind me to change the filter", isOn: $model.draft.appliance.remindAboutFilter)
            .toggleStyle(.switch)
        if draft.appliance.remindAboutFilter {
            Picker("Repeat", selection: $model.draft.appliance.filterMonths) {
                ForEach(ApplianceCare.intervals, id: \.self) { n in Text(ApplianceKinds.filterFrequency(n)).tag(n) }
            }
            howLongAgo("When was the filter last changed?", HowLongAgo.months, \.filterChange)
        }
    }

    @ViewBuilder private var reminderLines: some View {
        let reminders = model.planner.current(draft, in: store)?.lines ?? []
        ForEach(reminders, id: \.self) { r in reminderLine(r.title, r.line) }
    }

    @ViewBuilder private var energyFields: some View {
        let a = draft.appliance
        quiet("Add what you know. You can fill in the rest later.")
        ForEach(EnergyField.fields(for: a.kind), id: \.self) { field in
            Text(field.label).macText(.heading).foregroundStyle(MacPalette.ink)
            MacEnergyInput(field: field, text: $model.draft.appliance.energy[field])
        }
        Text("How long ago was it installed?").macText(.heading).foregroundStyle(MacPalette.ink)
        MacFlowLayout(spacing: MacSpace.xs) {
            ForEach(ApplianceAge.allCases, id: \.self) { age in
                MacTap(label: age.label, chosen: a.age == age) {
                    model.draft.appliance.age = a.age == age ? nil : age
                }
            }
        }
    }

    private var filterLocation: some View {
        MacField("Filter location", text: Binding(
            get: { draft.appliance.filterLocation ?? "" },
            set: { model.draft.appliance.filterLocation = $0 }
        ), prompt: "Filter location (optional)")
    }

    @ViewBuilder private var applianceReview: some View {
        let a = draft.appliance
        if a.kind == "other" {
            MacField("What do you call it?", text: Binding(get: { a.name ?? "" }, set: { model.draft.appliance.name = $0 }),
                     prompt: "Coffee maker or sump pump")
            quiet(HouseholdArea.customDestination(a.location))
        }
        if a.kind == "dryer" {
            Text("Dryer venting (optional)").macText(.heading).foregroundStyle(MacPalette.ink)
            MacFlowLayout(spacing: MacSpace.xs) {
                ForEach(["vented", "ventless"], id: \.self) { type in
                    MacTap(label: type.capitalized, chosen: a.dryerVenting == type) { toggle(\.dryerVenting, type) }
                }
            }
        }
        Text(a.kind == "other" ? "Room (optional)" : "Where is it?").macText(.heading).foregroundStyle(MacPalette.ink)
        MacFlowLayout(spacing: MacSpace.xs) {
            ForEach(ApplianceKinds.places(for: a.kind), id: \.self) { p in
                MacTap(label: p, chosen: !otherPlace && a.location == p) { otherPlace = false; toggle(\.location, p) }
            }
            MacTap(label: "Other", chosen: otherPlace) { if !otherPlace { otherPlace = true; model.draft.appliance.location = nil } }
        }
        .onAppear {
            otherPlace = a.location.map { !$0.isEmpty && !ApplianceKinds.places(for: a.kind).contains($0) } ?? false
        }
        if otherPlace {
            MacField("Where it is", text: Binding(get: { a.location ?? "" }, set: { model.draft.appliance.location = $0 }), prompt: "Under the stairs")
        }
        if a.filterLabel != nil { applianceShortcuts(showRoom: false) }
        if !EnergyField.fields(for: a.kind).isEmpty { energyFields }
        if a.kind != "other" {
            Text("Call it").macText(.heading).foregroundStyle(MacPalette.ink)
            MacField("Name", text: Binding(get: { a.name ?? "" }, set: { model.draft.appliance.name = $0 }),
                     prompt: a.kind.map(ApplianceKinds.named) ?? "Name")
        }
        Text("Model number").macText(.heading).foregroundStyle(MacPalette.ink)
        if let photo = model.labelImage {
            HStack(spacing: MacSpace.s) {
                Image(nsImage: photo).resizable().scaledToFill().frame(width: 56, height: 56).clipShape(RoundedRectangle(cornerRadius: 10))
                VStack(alignment: .leading, spacing: 2) {
                    Text(a.modelNumber ?? "Model number not picked").macText(.item).foregroundStyle(MacPalette.ink)
                    if let s = a.serial { Text("Serial \(s)").macText(.body).foregroundStyle(MacPalette.ink2) }
                }
                Spacer()
            }
            MacTap(label: "Pick from the label again") { labelStage = .model; model.draft.push(.applianceLabel) }
        } else {
            quiet("Use the label to find the model and serial numbers.")
            MacTap(label: "Choose a photo of the label", symbol: "photo") { chooseLabelPhoto() }
        }
        // Or typed, from the label or the manual.
        MacField("Model number", text: Binding(get: { a.modelNumber ?? "" }, set: { model.draft.appliance.modelNumber = $0.uppercased() }))
        MacField("Serial number", text: Binding(get: { a.serial ?? "" }, set: { model.draft.appliance.serial = $0.uppercased() }))
        reminderLines
    }

    @ViewBuilder private var applianceLabel: some View {
        let a = draft.appliance
        if let image = model.labelImage {
            Image(nsImage: image).resizable().scaledToFit().frame(maxHeight: 160).clipShape(RoundedRectangle(cornerRadius: 10))
                .accessibilityLabel("The photo of the label")
        }
        lead(labelStage == .model ? "Which line is the model number?" : "And the serial number?")
        quiet(labelStage == .model ? "Click it." : "If you like. It helps with a warranty claim.")
        if model.labelLines.isEmpty {
            quiet(model.readingLabel ? "Reading the label…" : "No words could be read on this photo.")
        } else {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(model.labelLines, id: \.self) { line in
                    let v = MacLabelReading.value(line)
                    Button {
                        if labelStage == .model {
                            model.draft.appliance.modelNumber = v
                            labelStage = .serial
                        } else {
                            model.draft.appliance.serial = v
                            model.draft.labelDone()
                        }
                    } label: {
                        HStack {
                            Text(line).macText(.item).foregroundStyle(MacPalette.ink).monospaced()
                            Spacer()
                            if a.modelNumber == v { Text("Model number").macText(.small).foregroundStyle(MacPalette.ink2) }
                            else if a.serial == v { Text("Serial").macText(.small).foregroundStyle(MacPalette.ink2) }
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover)
                    .macRow(MacSpace.xxs)
                }
            }
        }
        MacTap(label: "Skip") { model.draft.labelDone() }
    }

    // MARK: Saving

    /// Saves what's been said as one change, then closes, shows it on Home and says so, with Undo.
    private func save() async {
        guard !model.busy, !model.finished, !needsDuplicateDecision else { return }
        guard model.planner.ready(draft, in: store) else {
            model.failure = "Review the reminders again before saving."
            return
        }
        guard let review = AdditionReview(draft, today: store.today, lists: store.lists, id: model.newID,
                                          linkInParent: model.returning,
                                          appliance: model.planner.current(draft, in: store)) else { return }
        model.busy = true
        defer { model.busy = false }
        model.failure = nil
        do {
            let done = try await model.delivery.save(review.action, in: store)
            model.finished = true
            dismiss()
            if let onAdded {
                onAdded(done.id, review.name, review.job)
                return
            }
            router.finishHouseholdSave(done.id, note: review.note, entry: done.entry, area: originArea, lists: store.lists)
        } catch {
            model.failure = MacWords.failure(error)
        }
    }
}

// MARK: Words and helpers of adding

/// Adding's words that live in the iPhone's pages. Checked in Tests/MacHomeTests.swift.
enum MacAddWords {
    /// The smoke alarms' count as the stepper sets it: 1 to 99, as the iPhone's.
    static func alarmCount(_ n: Int) -> Int { max(1, min(99, n)) }

    /// The kind a search's words name for the person and pet form: "dog" is Dog, "kitten" Cat.
    static func formKind(_ adding: HomeAddition, query: String) -> String? {
        guard adding == .pet else { return nil }
        let q = query.trimmed.lowercased()
        let other: [String: String] = ["puppy": "dog", "kitten": "cat"]
        if let k = other[q] { return k }
        return HomeWords.kindTaps(.pet).first { $0.id != "other" && $0.label.lowercased() == q }?.id
    }
}

/// The label's lines as this Mac reads them (Vision's text recognition, on the Mac; nothing is sent), top to bottom.
enum MacLabelReading {
    static func lines(_ image: NSImage) async -> [String] {
        guard let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return [] }
        return await withCheckedContinuation { done in
            let request = VNRecognizeTextRequest { req, _ in
                let found = (req.results as? [VNRecognizedTextObservation] ?? [])
                    .sorted { $0.boundingBox.midY > $1.boundingBox.midY }
                    .compactMap { $0.topCandidates(1).first?.string.trimmingCharacters(in: .whitespaces) }
                    .filter { !$0.isEmpty }
                done.resume(returning: found)
            }
            request.recognitionLevel = .accurate
            request.usesLanguageCorrection = false
            let handler = VNImageRequestHandler(cgImage: cg)
            DispatchQueue.global(qos: .userInitiated).async {
                do { try handler.perform([request]) } catch { done.resume(returning: []) }
            }
        }
    }

    /// The value on a line once its name is taken off: "MODEL 59SC5A080S17--14" is "59SC5A080S17--14".
    static func value(_ line: String) -> String {
        let prefixes = ["MODEL NO.", "MODEL NO", "MODEL NUMBER", "MODEL", "MOD.", "M/N", "SERIAL NO.", "SERIAL NO", "SERIAL NUMBER", "SERIAL", "S/N", "SER."]
        let upper = line.uppercased()
        for p in prefixes where upper.hasPrefix(p) {
            let rest = line.dropFirst(p.count).trimmingCharacters(in: CharacterSet(charactersIn: " :#.-"))
            return rest.isEmpty ? line : rest
        }
        return line
    }
}

/// Typing the VIN, where a Mac can't scan it: a misread one says so; a good one shows what it gives ("2019 Honda")
/// with Use this.
struct MacVINSheet: View {
    let thisYear: Int
    let use: (String) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var typed = ""

    private var vin: String? { VIN.normalized(typed).flatMap { VIN.checks($0) ? $0 : nil } }

    var body: some View {
        MacModalSheet("Type the VIN", subtitle: "It's on the windshield, driver's side, or the door frame.", width: 440, close: { dismiss() }) {
            MacField("VIN", text: $typed, prompt: "17 letters and numbers")
            if let vin {
                VStack(alignment: .leading, spacing: 2) {
                    Text(VINWords.found(vin, thisYear: thisYear)).macText(.lead).foregroundStyle(MacPalette.ink)
                    Text(vin).macText(.body).foregroundStyle(MacPalette.ink2).monospaced()
                }
            } else if typed.filter({ $0.isLetter || $0.isNumber }).count >= 17 {
                Text("That doesn't read as a VIN. Check each character.").macText(.body).foregroundStyle(MacPalette.ink2)
            }
        } foot: {
            MacSheetFoot(cancel: { dismiss() }) {
                ("Use this", vin != nil, { if let vin { use(vin); dismiss() } })
            }
        }
    }
}

/// The Mac's own contact picker, shown beside the sheet while `isPresented`: no permission is asked, and Homefellow
/// sees only the one contact chosen. Brings the name (or company), the first phone, address, email and website.
struct MacContactPickerAnchor: NSViewRepresentable {
    @Binding var isPresented: Bool
    let picked: (FoundHelper) -> Void

    func makeNSView(context: Context) -> NSView { NSView() }

    func updateNSView(_ view: NSView, context: Context) {
        context.coordinator.parent = self
        guard isPresented, context.coordinator.picker == nil else { return }
        DispatchQueue.main.async {
            let picker = CNContactPicker()
            picker.displayedKeys = [CNContactPhoneNumbersKey, CNContactEmailAddressesKey, CNContactPostalAddressesKey, CNContactUrlAddressesKey]
            picker.delegate = context.coordinator
            context.coordinator.picker = picker
            picker.showRelative(to: view.bounds, of: view, preferredEdge: .maxY)
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator(parent: self) }

    final class Coordinator: NSObject, CNContactPickerDelegate {
        var parent: MacContactPickerAnchor
        var picker: CNContactPicker?

        init(parent: MacContactPickerAnchor) { self.parent = parent }

        func contactPicker(_ picker: CNContactPicker, didSelect contact: CNContact) {
            let found = ContactReading.helper(contact)
            DispatchQueue.main.async {
                self.parent.picked(found)
                picker.close()
            }
        }

        func contactPickerDidClose(_ picker: CNContactPicker) {
            DispatchQueue.main.async {
                self.picker = nil
                self.parent.isPresented = false
            }
        }
    }
}
