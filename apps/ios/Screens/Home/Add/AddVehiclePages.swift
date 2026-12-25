import SwiftUI

// A car or bike (docs/app.md section 16): what it is, its make from a grid of the common ones or all of them, its
// model with its body style, the year on the iPhone's own wheel limited to the model's years, and then, once it's
// added, what to call it, the plate, the month registration renews and the VIN. The VIN can be scanned at the start
// instead, and gives the make and year.

struct VehicleKindPage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        AddPage(step: .vehicleKind, title: "A car or bike") {
            Section { AddLead(text: "What is it?") }.bareRow(top: Space.s)
            Section {
                TileGrid(items: VehicleKinds.all.map(\.id), across: typeSize.isAccessibilitySize ? 1 : 2) { id in
                    ArtTile(art: BodyStyle.of(kind: id), label: VehicleKinds.label(id), chosen: model.draft.vehicle.kind == id) { pick(id) }
                }
            }
            .bareRow()
            Section {
                VStack(alignment: .leading, spacing: Space.s) {
                    Text("Have the car handy? Scan the VIN and the phone reads its make and year.").hfText(.body).foregroundStyle(Palette.ink2)
                    AddCapsule(label: "Scan the VIN", symbol: "barcode.viewfinder") { model.vin = true }
                }
            }
            .bareRow(top: Space.s, bottom: Space.l)
        }
    }

    private func pick(_ id: String) {
        if model.draft.chooseKind(id) { model.reviewVehicle() }
    }
}

/// A kind of vehicle as a tile: its drawing over its word.
struct ArtTile: View {
    let art: BodyStyle
    let label: String
    let chosen: Bool
    let action: () -> Void

    var body: some View {
        Button {
            Haptics.selection()
            action()
        } label: {
            VStack(spacing: Space.xs) {
                VehicleArt(style: art).frame(height: 52)
                Text(label).font(.onest(15, .medium, follows: .subheadline)).foregroundStyle(Palette.ink)
            }
            .padding(Space.s)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(RoundedRectangle(cornerRadius: 16, style: .continuous).fill(Palette.row))
            .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(chosen ? Palette.ink : Palette.hairline, lineWidth: chosen ? 2 : 1))
            .contentShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        }
        .buttonStyle(.padCard)
        .accessibilityLabel(label)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// A field that opens for Other: its words, and Next at the foot.
private struct TypedField: View {
    let placeholder: String
    @Binding var text: String
    var caps: TextInputAutocapitalization = .words
    let next: () -> Void
    @FocusState private var focused: Bool

    var body: some View {
        TextField(placeholder, text: $text, prompt: FieldPrompt.of(placeholder))
            .font(.onest(20, .medium, follows: .title3))
            .textInputAutocapitalization(caps)
            .autocorrectionDisabled()
            .submitLabel(.next)
            .onSubmit(next)
            .focused($focused)
            .padding(Space.s)
            .frame(minHeight: Space.tapTarget)
            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Palette.row))
            .onAppear { focused = true }
    }
}

struct VehicleMakePage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @Environment(\.dynamicTypeSize) private var typeSize
    @Binding var typed: String

    private var kind: String? { model.draft.vehicle.kind }
    private var trimmed: String { typed.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        @Bindable var model = model
        AddPage(step: .vehicleMake, title: VehicleKinds.label(kind ?? "car"),
                main: model.draft.typingName ? ("Next", !trimmed.isEmpty, { choose(trimmed) }) : nil,
                pendingText: model.draft.typingName ? trimmed : "") {
            Section { AddLead(text: "What make?") }.bareRow(top: Space.s)
            if model.draft.typingName {
                Section { TypedField(placeholder: "As it's written on the \(kind == "bicycle" ? "bike" : "car")", text: $typed) { choose(trimmed) } }.bareRow()
                Section { BackToList(label: "Back to the makes") }.bareRow(top: Space.xs)
            } else {
                Section {
                    let makes = VehicleLists.bundled.gridMakes(kind) + (kind == "car" ? ["All makes…"] : [])
                    TileGrid(items: makes, across: NameTile.columns(typeSize)) { m in
                        if m == "All makes…" {
                            NameTile(name: "All makes", chosen: false) { model.draft.push(.vehicleAllMakes) }
                                .accessibilityHint("Every make, A to Z")
                        } else {
                            NameTile(name: m, chosen: model.draft.vehicle.make == m) { choose(m) }
                        }
                    }
                }
                .bareRow()
                Section {
                    HomeFlowLayout(spacing: Space.xs) {
                        AddCapsule(label: "Don't know") { choose(nil) }
                        AddCapsule(label: "Other") { model.draft.typingName = true }
                    }
                }
                .bareRow(top: Space.xs, bottom: Space.l)
            }
        }
    }

    private func choose(_ make: String?) {
        if let m = make, m.isEmpty { return }
        if model.draft.chooseMake(make) { model.reviewVehicle() }
    }
}

struct VehicleAllMakesPage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @State private var query = ""

    private var makes: [String] {
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        return VehicleLists.bundled.allMakes.filter { q.isEmpty || $0.lowercased().contains(q) }
    }

    var body: some View {
        let groups = Dictionary(grouping: makes) { String($0.prefix(1)) }
        List {
            ForEach(groups.keys.sorted(), id: \.self) { letter in
                Section {
                    ForEach(groups[letter] ?? [], id: \.self) { m in
                        Button { choose(m) } label: {
                            HStack {
                                Text(m).hfText(.item).foregroundStyle(Palette.ink)
                                Spacer()
                                if model.draft.vehicle.make == m { Image(systemName: "checkmark").foregroundStyle(Palette.ink) }
                            }
                            .frame(minHeight: Space.tapTarget)
                            .contentShape(Rectangle())
                        }
                    }
                } header: {
                    HomeGroupHeading(text: letter)
                }
                .listRowBackground(Palette.row)
            }
            Section {
                VStack(alignment: .leading, spacing: Space.s) {
                    Text(makes.isEmpty ? "No make called “\(query)” in the list." : "Not here?").hfText(.body).foregroundStyle(Palette.ink2)
                    AddCapsule(label: "Type it", symbol: "keyboard") {
                        model.draft.path.removeAll { $0 == .vehicleAllMakes }
                        model.draft.typingName = true
                    }
                }
            }
            .bareRow(top: Space.s, bottom: Space.l)
        }
        .listStyle(.insetGrouped)
        .personalForm()
        .navigationTitle("All makes")
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Search all makes")
        .textInputAutocapitalization(.never)
    }

    private func choose(_ m: String) {
        if model.draft.chooseMake(m) { model.reviewVehicle() }
    }
}

struct VehicleModelPage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @Binding var typed: String
    @State private var vehicleSearch = VehicleSearch()

    private var v: VehicleDraft { model.draft.vehicle }
    private var trimmed: String { typed.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var thisYear: Int { Calendar.current.component(.year, from: .now) }
    private var listed: [VehicleModel] { VehicleLists.bundled.models(v.kind, make: v.make) }

    var body: some View {
        @Bindable var model = model
        AddPage(step: .vehicleModel, title: v.make ?? "Model",
                main: model.draft.typingName ? ("Next", !trimmed.isEmpty, { choose(trimmed, body: nil) }) : nil,
                pendingText: model.draft.typingName ? trimmed : "") {
            Section {
                VStack(alignment: .leading, spacing: Space.xs) {
                    AddLead(text: v.kind == "motorcycle" ? "What kind of \(v.make ?? "motorcycle")?" : "Which \(v.make ?? "one")?")
                    if v.fromVIN, let vin = v.vin {
                        Text("From the VIN: \(VINWords.found(vin, thisYear: thisYear)).").hfText(.body).foregroundStyle(Palette.ink2)
                    }
                }
            }
            .bareRow(top: Space.s)
            if v.fromVIN, let vin = v.vin, !model.draft.typingName {
                Section {
                    VStack(alignment: .leading, spacing: Space.xs) {
                        Text("The VIN doesn't say the model on the phone. NHTSA, the US road safety agency, can: this sends it the VIN, and nothing else.")
                            .hfText(.body).foregroundStyle(Palette.ink2)
                        AddCapsule(label: vehicleSearch.lookingUp ? "Looking…" : "Find the model online", symbol: "globe") {
                            Task { await vehicleSearch.findModel(vin, draft: { model.draft }) { model.draft = $0 } }
                        }
                        .disabled(vehicleSearch.lookingUp)
                        if vehicleSearch.lookupFailed { FailedLine(text: "NHTSA couldn't be reached, or didn't know it. Pick the model below.") }
                    }
                }
                .bareRow(bottom: Space.xs)
            }
            if model.draft.typingName {
                Section { TypedField(placeholder: "Model", text: $typed) { choose(trimmed, body: nil) } }.bareRow()
                Section { BackToList(label: "Back to the models") }.bareRow(top: Space.xs)
            } else {
                Section {
                    if !listed.isEmpty {
                        VehicleModelTiles(models: listed, current: v.model) { choose($0.name, body: $0.body) }
                            .bareRow()
                    }
                    if case .found(let names) = vehicleSearch.more {
                        ForEach(names, id: \.self) { n in row(n, line: "From the online list", body: nil) }
                    }
                }
                .listRowBackground(Palette.row)
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        AddCapsule(label: "Don't know") { choose(nil, body: nil) }
                        moreSection
                    }
                }
                .bareRow(top: Space.xs, bottom: Space.l)
            }
        }
        .onChange(of: model.draft.current) { vehicleSearch.reset() }
        .onChange(of: model.draft.typingName) { vehicleSearch.reset() }
        .onChange(of: model.draft.vehicle.make) { vehicleSearch.reset() }
        .onDisappear { vehicleSearch.reset() }
    }

    @ViewBuilder private var moreSection: some View {
        switch vehicleSearch.more {
        case .notAsked:
            Text("Not here?").hfText(.body).foregroundStyle(Palette.ink2)
            HomeFlowLayout(spacing: Space.xs) {
                if v.kind == "car" { AddCapsule(label: "Search more", symbol: "globe") { vehicleSearch.more = .asking } }
                AddCapsule(label: "Type it", symbol: "keyboard") { model.draft.typingName = true }
            }
        case .asking:
            Text("This asks a public list of models online (NHTSA, the US road safety agency). It sends the make, “\(v.make ?? "")”, and nothing else.")
                .hfText(.body).foregroundStyle(Palette.ink2)
            HomeFlowLayout(spacing: Space.xs) {
                AddCapsule(label: "Search", symbol: "globe") { Task { await vehicleSearch.searchMore { model.draft } } }
                AddCapsule(label: "Not now") { vehicleSearch.more = .notAsked }
            }
        case .looking:
            Text("Looking…").hfText(.body).foregroundStyle(Palette.ink2)
        case .found(let names):
            Text(names.isEmpty ? "Nothing more for \(v.make ?? "it") online." : "Others from the online list are at the end.").hfText(.body).foregroundStyle(Palette.ink2)
            AddCapsule(label: "Type it", symbol: "keyboard") { model.draft.typingName = true }
        case .failed:
            FailedLine(text: "The online list can't be reached. Type the model instead.")
            AddCapsule(label: "Type it", symbol: "keyboard") { model.draft.typingName = true }
        }
    }

    private func row(_ name: String, line: String, body: BodyStyle?) -> some View {
        Button { choose(name, body: body) } label: {
            HStack(spacing: Space.s) {
                VehicleArt(style: body ?? v.drawing).frame(width: 64, height: 32)
                VStack(alignment: .leading, spacing: 2) {
                    Text(name).hfText(.item).foregroundStyle(Palette.ink)
                    Text(line).hfText(.body).foregroundStyle(Palette.ink2)
                }
                Spacer(minLength: 0)
                if v.model == name { Image(systemName: "checkmark").font(.body.weight(.semibold)).foregroundStyle(Palette.ink) }
            }
            .frame(minHeight: Space.tapTarget)
            .contentShape(Rectangle())
        }
        .accessibilityAddTraits(v.model == name ? .isSelected : [])
    }

    private func choose(_ name: String?, body: BodyStyle?) {
        if let n = name, n.isEmpty { return }
        if model.draft.chooseModel(name, body: body ?? VehicleLists.bundled.model(v.kind, make: v.make, name: name)?.body) {
            model.reviewVehicle()
        }
    }
}

struct VehicleModelTiles: View {
    let models: [VehicleModel]
    let current: String?
    var year: Int? = nil
    let choose: (VehicleModel) -> Void
    @Environment(\.dynamicTypeSize) private var size
    @Environment(HomeStore.self) private var store
    @State private var filter = ""

    var body: some View {
        let query = filter.trimmingCharacters(in: .whitespaces)
        let shown = VehicleLists.prioritized(models, current: current, thisYear: store.today.year, year: year)
            .filter { query.isEmpty || $0.name.localizedCaseInsensitiveContains(query) }
        VStack(alignment: .leading, spacing: Space.s) {
            if models.count > 10 {
                TextField("Find a model", text: $filter)
                    .textFieldStyle(.roundedBorder).autocorrectionDisabled().accessibilityLabel("Find a model")
            }
            TileGrid(items: shown, across: size.isAccessibilitySize ? 1 : 2) { m in
                ArtTile(art: m.body, label: m.name, chosen: m.name == current) { choose(m) }
                    .accessibilityHint(m.body.label)
            }
            if shown.isEmpty { Text("No match. You can type a model below.").hfText(.small) }
        }
    }
}

/// The catalog suggests years, but a family can always enter a year from outside its coverage.
struct VehicleYears: View {
    let model: VehicleModel?
    let current: Int?
    var selection: Int?
    var initialDigits = ""
    var onTyping: (String) -> Void = { _ in }
    let choose: (Int) -> Void
    @Environment(HomeStore.self) private var store
    @Environment(\.dynamicTypeSize) private var size
    @State private var expanded = false
    @State private var manual = false
    @State private var digits = ""
    @FocusState private var focused: Bool

    static func options(_ model: VehicleModel?, current: Int?, thisYear: Int) -> [Int] {
        var years = model?.years(thisYear: thisYear) ?? []
        if years.isEmpty { years = Array(stride(from: thisYear + 1, through: 1980, by: -1)) }
        if let current {
            years.removeAll { $0 == current }
            years.insert(current, at: 0)
        }
        return years
    }

    static func typed(_ digits: String) -> Int? {
        VehicleSaving.typedYear(digits)
    }

    var body: some View {
        let years = Self.options(model, current: current, thisYear: store.today.year)
        VStack(alignment: .leading, spacing: Space.s) {
            if manual {
                HStack {
                    TextField("Year", text: $digits).keyboardType(.numberPad).focused($focused)
                        .textFieldStyle(.roundedBorder).accessibilityLabel("Four-digit year")
                    Button("Use year") { if let y = Self.typed(digits) { focused = false; choose(y); manual = false } }
                        .disabled(Self.typed(digits) == nil).buttonStyle(.borderless)
                }
                if !digits.isEmpty && Self.typed(digits) == nil {
                    Text("Enter a four-digit year.").hfText(.body).foregroundStyle(Palette.ink2)
                }
                AddCapsule(label: "Back to years") { manual = false }
            } else {
                TileGrid(items: Array(years.prefix(expanded ? years.count : 12)), across: size.isAccessibilitySize ? 2 : 3) { year in
                    NameTile(name: String(year), chosen: year == (selection ?? current)) { choose(year) }
                }
                HomeFlowLayout(spacing: Space.xs) {
                    if years.count > 12 && !expanded { AddCapsule(label: "Earlier years") { expanded = true } }
                    AddCapsule(label: "Type a year", symbol: "keyboard") { manual = true; focused = true }
                }
            }
        }
        .onAppear {
            if !initialDigits.isEmpty { digits = initialDigits; manual = true }
        }
        .onChange(of: manual ? digits : "") { _, value in onTyping(value) }
    }
}

struct VehicleYearPage: View {
    @Binding var pendingYear: String
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    private var v: VehicleDraft { model.draft.vehicle }

    var body: some View {
        AddPage(step: .vehicleYear, title: "Year", skip: .vehicleMore, pendingText: pendingYear) {
            Section {
                VStack(alignment: .leading, spacing: Space.s) {
                    AddLead(text: "What year?")
                    if v.fromVIN, let vin = v.vin {
                        Text("From the VIN: \(VINWords.found(vin, thisYear: store.today.year)).").hfText(.body).foregroundStyle(Palette.ink2)
                    }
                    VehicleYears(model: VehicleLists.bundled.model(v.kind, make: v.make, name: v.model), current: v.year,
                                 initialDigits: pendingYear, onTyping: { pendingYear = $0 }) { year in
                        model.draft.vehicle.year = year
                        model.reviewVehicle()
                    }
                }
            }.bareRow(top: Space.s)
        }
    }
}

struct VehicleMorePage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var anotherName = ""
    @State private var naming = false

    private var v: VehicleDraft { model.draft.vehicle }
    private var thisYear: Int { store.today.year }
    private static let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]

    var body: some View {
        @Bindable var model = model
        AddPage(step: .vehicleMore, title: "Review", main: ("Save", model.draft.canSave, { Task { await model.finishVehicle(store: store, router: router) } })) {
            Section {
                VStack(alignment: .leading, spacing: Space.s) {
                    HomeGroupHeading(text: "Call it")
                    HomeFlowLayout(spacing: Space.xs) {
                        ForEach(v.suggestedNames, id: \.self) { n in
                            AddCapsule(label: n, chosen: !naming && v.name == n) {
                                naming = false
                                model.draft.vehicle.nickname = n == v.autoName ? nil : n
                            }
                        }
                        if !v.suggestedNames.isEmpty {
                            AddCapsule(label: "Another name", chosen: naming) { naming = true }
                        }
                    }
                    if naming || v.suggestedNames.isEmpty {
                        TextField("Grandpa's truck", text: $anotherName, prompt: FieldPrompt.of("Grandpa's truck"))
                            .font(.hf(.item))
                            .textInputAutocapitalization(.words)
                            .autocorrectionDisabled()
                            .padding(Space.s)
                            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Palette.row))
                            .onChange(of: anotherName) { _, n in
                                let t = n.trimmingCharacters(in: .whitespaces)
                                model.draft.vehicle.nickname = t.isEmpty ? nil : t
                            }
                    }
                }
            }
            .bareRow(top: Space.s)
            Section {
                VStack(alignment: .leading, spacing: Space.s) {
                    HomeGroupHeading(text: "Plate")
                    TextField("Optional", text: $model.draft.vehicle.plate, prompt: FieldPrompt.of("Optional"))
                        .font(.hf(.item))
                        .textInputAutocapitalization(.characters)
                        .autocorrectionDisabled()
                        .padding(Space.s)
                        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Palette.row))
                }
            }
            .bareRow(top: Space.s)
            if v.kind != "bicycle" {
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        RegistrationPreview(store: store, expires: VehicleSaving.expiry(v)) { plan, due in
                            DisclosureGroup("Registration renewal (optional)") {
                                Text(VehicleSaving.registrationExplanation).hfText(.body).foregroundStyle(Palette.ink2)
                                    .padding(.vertical, Space.s)
                                TileGrid(items: plan.months, across: typeSize.isAccessibilitySize ? 3 : 6) { choice in
                                    let m = choice.month
                                    let past = v.registrationMonth != m && v.registrationYear.map { !choice.accepts($0) } == true
                                    NameTile(name: Self.months[m - 1], chosen: v.registrationMonth == m) { model.draft.registration(month: choice) }
                                        .disabled(past)
                                        .opacity(past ? 0.4 : 1)
                                        .accessibilityLabel(HomeWords.monthName(m))
                                }
                                HomeFlowLayout(spacing: Space.xs) {
                                    ForEach(plan.years, id: \.self) { y in
                                        AddCapsule(label: String(y), chosen: v.registrationYear == y) { model.draft.registration(year: y, in: plan) }
                                    }
                                    if v.registrationMonth != nil {
                                        AddCapsule(label: "Clear", symbol: "xmark") { model.draft.clearRegistration() }
                                    }
                                }
                            }
                            if let due {
                                let r = VehicleSaving.registrationLine(v, due: due)
                                HStack(alignment: .top, spacing: Space.s) {
                                    AddPicture(shown: .wash("checkmark.circle"), side: 36)
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(r.title).hfText(.item).foregroundStyle(Palette.ink)
                                        Text(r.line).hfText(.body).foregroundStyle(Palette.ink2)
                                    }
                                }
                                .padding(.top, Space.xxs)
                            }
                        }
                    }
                }
                .bareRow(top: Space.s)
            }
            if v.kind == "car" || v.kind == "motorcycle" || v.kind == "trailer" {
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        HomeGroupHeading(text: "VIN")
                        if let vin = v.vin {
                            Text("•••• \(String(vin.suffix(4)))").hfText(.item).foregroundStyle(Palette.ink)
                            Text(v.fromVIN ? "Scanned, matches the \(v.line ?? "car")" : "Scanned").hfText(.body).foregroundStyle(Palette.ink2)
                        } else {
                            AddCapsule(label: "Scan the VIN", symbol: "barcode.viewfinder") { model.vin = true }
                            Text("On the windshield, driver's side, or the door frame.").hfText(.body).foregroundStyle(Palette.ink2)
                        }
                    }
                }
                .bareRow(top: Space.s, bottom: Space.l)
            }
        }
        .onAppear {
            if let nickname = v.nickname, !v.suggestedNames.contains(nickname) {
                anotherName = nickname
                naming = true
            }
        }
    }
}

/// A make or a model picked from the lists when changing a car later, with a search and a way to type one.
struct VehiclePickSheet: View {
    let title: String
    let choices: [String]
    let current: String?
    let chosen: (String?) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var query = ""

    private var trimmed: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var shown: [String] { choices.filter { trimmed.isEmpty || $0.lowercased().contains(trimmed.lowercased()) } }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    ForEach(shown, id: \.self) { c in
                        Button { chosen(c) } label: {
                            HStack {
                                Text(c).hfText(.item).foregroundStyle(Palette.ink)
                                Spacer()
                                if c == current { Image(systemName: "checkmark").foregroundStyle(Palette.ink) }
                            }
                            .frame(minHeight: Space.tapTarget)
                            .contentShape(Rectangle())
                        }
                    }
                    if !trimmed.isEmpty, !choices.contains(where: { $0.lowercased() == trimmed.lowercased() }) {
                        Button { chosen(trimmed) } label: { HomeAddRow(text: "Use “\(trimmed)”") }
                    }
                }
                .listRowBackground(Palette.row)
                if current != nil {
                    Section {
                        Button("Don't know") { chosen(nil) }.font(.hf(.item)).foregroundStyle(Palette.ink)
                    }
                    .listRowBackground(Palette.row)
                }
            }
            .listStyle(.insetGrouped)
            .personalForm()
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: choices.isEmpty ? "Type it" : "Search or type")
            .textInputAutocapitalization(.words)
            .toolbar { ToolbarItem(placement: .cancellationAction) { ToolbarCloseButton(fallbackTitle: "Cancel", accessibilityLabel: "Cancel") { dismiss() } } }
        }
        .presentationDetents([.large])
    }
}

/// Out of typing, back to the choices: a way back from Other or Something else.
struct BackToList: View {
    let label: String
    @Environment(AddModel.self) private var model

    var body: some View {
        AddCapsule(label: label, symbol: "chevron.left") { model.draft.typingName = false }
    }
}
