import PhotosUI
import SwiftUI
@preconcurrency import Vision

// Something at home (docs/app.md section 16): what it is, its brand, how old roughly, what drives its reminders,
// where it is, and its model number picked from a photo of its label. The person taps the line that's the model
// number; nothing guesses which line is which.

struct ApplianceKindPage: View {
    @Environment(AddModel.self) private var model
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        @Bindable var model = model
        AddPage(step: .applianceKind, title: "Something at home",
                main: model.draft.typingName ? ("Next", !(model.draft.appliance.name ?? "").trimmingCharacters(in: .whitespaces).isEmpty,
                                                { model.draft.chooseApplianceKind("other") }) : nil) {
            Section { AddLead(text: "What is it?") }.bareRow(top: Space.s)
            if model.draft.typingName {
                Section {
                    TextField("The sump pump", text: Binding(get: { model.draft.appliance.name ?? "" }, set: { model.draft.appliance.name = $0 }))
                        .font(.onest(20, .medium, follows: .title3))
                        .textInputAutocapitalization(.sentences)
                        .autocorrectionDisabled()
                        .submitLabel(.next)
                        .onSubmit { model.draft.chooseApplianceKind("other") }
                        .padding(Space.s)
                        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Palette.row))
                }
                .bareRow()
                Section { BackToList(label: "Back to the list") }.bareRow(top: Space.xs)
            } else {
                Section {
                    TileGrid(items: ApplianceKinds.systems, across: typeSize.isAccessibilitySize ? 1 : 2) { k in
                        KindTile(kind: k, chosen: model.draft.appliance.kind == k.id) { model.draft.chooseApplianceKind(k.id) }
                    }
                } header: { HomeGroupHeading(text: "The house's systems") }
                .bareRow()
                Section {
                    TileGrid(items: ApplianceKinds.appliances, across: typeSize.isAccessibilitySize ? 2 : 3) { k in
                        KindTile(kind: k, chosen: model.draft.appliance.kind == k.id) { model.draft.chooseApplianceKind(k.id) }
                    }
                } header: { HomeGroupHeading(text: "Appliances") }
                .bareRow()
                Section {
                    AddCapsule(label: "Something else", symbol: "ellipsis") { model.draft.typingName = true }
                }
                .bareRow(top: Space.xs, bottom: Space.l)
            }
        }
    }
}

/// A room or a filter can be the first thing someone knows about an appliance.
private struct ApplianceShortcuts: View {
    @Environment(AddModel.self) private var model
    var body: some View {
        Section {
            HomeFlowLayout(spacing: Space.xs) {
                AddCapsule(label: "Room", symbol: "mappin") { model.draft.push(.applianceReview) }
                FilterShortcut()
            }
        }.bareRow(top: Space.xs)
    }
}

private struct FilterShortcut: View {
    @Environment(AddModel.self) private var model
    var body: some View {
        if let label = model.draft.appliance.filterLabel {
            AddCapsule(label: label, symbol: model.draft.appliance.kind == "fridge" ? "drop" : "wind") {
                model.draft.push(.applianceRemind)
            }
        }
    }
}

struct ApplianceBrandPage: View {
    @Environment(AddModel.self) private var model
    @Environment(\.dynamicTypeSize) private var typeSize
    @Binding var typed: String

    private var kind: String? { model.draft.appliance.kind }
    private var trimmed: String { typed.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        AddPage(step: .applianceBrand, title: ApplianceKinds.kind(kind)?.label ?? "Brand",
                main: model.draft.typingName ? ("Next", !trimmed.isEmpty, { model.draft.chooseBrand(trimmed) }) : nil,
                pendingText: model.draft.typingName ? trimmed : "") {
            if !model.draft.typingName { ApplianceShortcuts() }
            Section { AddLead(text: "What brand?") }.bareRow(top: Space.s)
            if model.draft.typingName {
                Section {
                    TextField("Brand", text: $typed, prompt: FieldPrompt.of("Brand"))
                        .font(.onest(20, .medium, follows: .title3))
                        .textInputAutocapitalization(.words)
                        .autocorrectionDisabled()
                        .submitLabel(.next)
                        .onSubmit { model.draft.chooseBrand(trimmed) }
                        .padding(Space.s)
                        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Palette.row))
                }
                .bareRow()
                Section { BackToList(label: "Back to the brands") }.bareRow(top: Space.xs)
            } else {
                let brands = BrandLists.bundled.brands(kind)
                if !brands.isEmpty {
                    Section {
                        TileGrid(items: brands, across: NameTile.columns(typeSize)) { b in
                            NameTile(name: b, chosen: model.draft.appliance.brand == b) { model.draft.chooseBrand(b) }
                        }
                    }
                    .bareRow()
                }
                Section {
                    HomeFlowLayout(spacing: Space.xs) {
                        AddCapsule(label: "Don't know", chosen: model.draft.appliance.brand == "") { model.draft.chooseBrand("") }
                        AddCapsule(label: "Other") { model.draft.typingName = true }
                    }
                }
                .bareRow(top: Space.xs, bottom: Space.l)
            }
        }
    }
}

struct ApplianceAgePage: View {
    @Environment(AddModel.self) private var model

    var body: some View {
        AddPage(step: .applianceAge, title: ApplianceKinds.kind(model.draft.appliance.kind)?.label ?? "Installation") {
            ApplianceShortcuts()
            Section {
                VStack(alignment: .leading, spacing: Space.s) {
                    AddLead(text: "How long ago was it installed?")
                    HomeFlowLayout(spacing: Space.xs) {
                        ForEach(ApplianceAge.allCases, id: \.self) { a in
                            AddCapsule(label: a.label, chosen: model.draft.appliance.age == a) { model.draft.chooseAge(a) }
                        }
                    }
                }
            }
            .bareRow(top: Space.s)
            Section {
                VStack(alignment: .leading, spacing: Space.s) {
                    Text("You can skip this if you only know when it was made.").hfText(.body).foregroundStyle(Palette.ink2)
                    LabelPhotoButton()
                }
            }
            .bareRow(top: Space.m, bottom: Space.l)
        }
    }
}

/// "Take a photo of the label": the camera where there is one, else the photo library.
struct LabelPhotoButton: View {
    @Environment(AddModel.self) private var model
    @State private var camera = false
    @State private var library: PhotosPickerItem?

    var body: some View {
        Group {
            if UIImagePickerController.isSourceTypeAvailable(.camera) {
                AddCapsule(label: "Take a photo of the label", symbol: "camera") { camera = true }
            } else {
                PhotosPicker(selection: $library, matching: .images) {
                    HStack(spacing: Space.xs) { Image(systemName: "photo"); Text("Choose a photo of the label") }
                        .font(.onest(16, .medium, follows: .body))
                        .foregroundStyle(Palette.ink)
                        .padding(.horizontal, Space.m)
                        .frame(minHeight: Space.tapTarget)
                        .overlay(Capsule().strokeBorder(Palette.ink.opacity(0.35), lineWidth: 1))
                }
            }
        }
        .fullScreenCover(isPresented: $camera) {
            // The app's own camera picker (Design/FaceTray.swift), which closes itself.
            CameraPicker { image in model.labelPhoto(image) }
                .ignoresSafeArea()
        }
        .onChange(of: library) { _, item in
            Task {
                if let data = try? await item?.loadTransferable(type: Data.self), let image = UIImage(data: data) { model.labelPhoto(image) }
                library = nil
            }
        }
    }
}

/// The label's lines as the phone reads them (Vision's text recognition, on the phone; nothing is sent), top to
/// bottom.
enum LabelReading {
    static func lines(_ image: UIImage) async -> [String] {
        guard let cg = image.cgImage else { return [] }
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
            let handler = VNImageRequestHandler(cgImage: cg, orientation: CGImagePropertyOrientation(image.imageOrientation))
            DispatchQueue.global(qos: .userInitiated).async {
                do { try handler.perform([request]) } catch { done.resume(returning: []) }
            }
        }
    }

    /// The value on a line once its name is taken off: "MODEL 59SC5A080S17--14" is "59SC5A080S17--14". Only the
    /// words before the first space go, and only when they name what follows; the line chosen is the person's.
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

extension CGImagePropertyOrientation {
    init(_ o: UIImage.Orientation) {
        switch o {
        case .up: self = .up
        case .down: self = .down
        case .left: self = .left
        case .right: self = .right
        case .upMirrored: self = .upMirrored
        case .downMirrored: self = .downMirrored
        case .leftMirrored: self = .leftMirrored
        case .rightMirrored: self = .rightMirrored
        @unknown default: self = .up
        }
    }
}

struct ApplianceRemindPage: View {
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @State private var typingSize = false
    @State private var size = ""
    @State private var otherBattery = false
    @State private var otherFuel = false

    private var a: ApplianceDraft { model.draft.appliance }

    var body: some View {
        @Bindable var model = model
        AddPage(step: .applianceRemind, title: ApplianceKinds.kind(a.kind)?.label ?? "Reminders",
                main: ("Next", true, { model.draft.push(.applianceReview) })) {
            switch a.kind {
            case "furnace", "air_conditioner":
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        AddLead(text: "Filter size, if you know it")
                        Text("Printed on the filter's edge.").hfText(.body).foregroundStyle(Palette.ink2)
                        HomeFlowLayout(spacing: Space.xs) {
                            ForEach(ApplianceKinds.filterSizes, id: \.self) { s in
                                AddCapsule(label: s, chosen: !typingSize && a.filterSize == s) { typingSize = false; toggle(\.filterSize, s) }
                            }
                            AddCapsule(label: "Another size", chosen: typingSize) {
                                typingSize = true
                                model.draft.appliance.filterSize = size.trimmingCharacters(in: .whitespaces)
                            }
                            AddCapsule(label: "Don't know", chosen: !typingSize && a.filterSize == "") { typingSize = false; toggle(\.filterSize, "") }
                        }
                        if typingSize {
                            TextField("16 × 24 × 2", text: $size, prompt: FieldPrompt.of("16 × 24 × 2"))
                                .font(.hf(.item))
                                .keyboardType(.numbersAndPunctuation)
                                .padding(Space.s)
                                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Palette.row))
                                .onChange(of: size) { _, s in model.draft.appliance.filterSize = s.trimmingCharacters(in: .whitespaces) }
                        }
                    }
                }
                .bareRow(top: Space.s)
                filterLocation
                filterReminder
            case "smoke_alarm":
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        AddLead(text: "How many are there?")
                        Stepper(value: Binding(get: { a.count ?? 0 }, set: { model.draft.appliance.count = max(1, min(99, $0)) }), in: 0...99) {
                            Text(a.count.map(String.init) ?? "–").font(.onest(28, .semibold, follows: .title2)).foregroundStyle(Palette.ink)
                        }
                        .accessibilityValue(a.count.map { "\($0)" } ?? "Not said")
                    }
                }
                .bareRow(top: Space.s)
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        AddLead(text: "What battery do they take?")
                        HomeFlowLayout(spacing: Space.xs) {
                            ForEach(ApplianceKinds.batteries, id: \.id) { b in
                                AddCapsule(label: b.label, chosen: a.batteryType == b.id) { otherBattery = false; toggle(\.batteryType, b.id) }
                            }
                            AddCapsule(label: "Other", chosen: otherBattery) { otherBattery = true; model.draft.appliance.batteryType = nil }
                            AddCapsule(label: "Don't know", chosen: !otherBattery && a.batteryType == "") { otherBattery = false; toggle(\.batteryType, "") }
                        }
                        if otherBattery {
                            OtherField(placeholder: "CR123A", text: Binding(get: { a.batteryType ?? "" }, set: { model.draft.appliance.batteryType = $0 }))
                        }
                    }
                }
                .bareRow(top: Space.m)
                Section {
                    Toggle("Remind me to test the alarms monthly", isOn: $model.draft.appliance.remindAboutTests)
                        .accessibilityIdentifier("alarms.test")
                    if a.batteryType != "sealed" {
                        Toggle("Remind me to change the batteries yearly", isOn: $model.draft.appliance.remindAboutBatteries)
                            .accessibilityIdentifier("alarms.batteries")
                    }
                }.listRowBackground(Palette.row)
                if a.remindAboutBatteries {
                    question("When were the batteries last changed?", HowLongAgo.years, \.batteriesLast)
                }
            case "water_heater":
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        AddLead(text: "Gas or electric?")
                        HomeFlowLayout(spacing: Space.xs) {
                            ForEach(ApplianceKinds.fuels, id: \.id) { f in
                                AddCapsule(label: f.label, chosen: a.fuel == f.id) { otherFuel = false; model.draft.appliance.fuelOther = nil; toggle(\.fuel, f.id) }
                            }
                            AddCapsule(label: "Other", chosen: otherFuel) { otherFuel = true; model.draft.appliance.fuel = nil }
                            AddCapsule(label: "Don't know", chosen: a.fuel == "") { otherFuel = false; model.draft.appliance.fuelOther = nil; toggle(\.fuel, "") }
                        }
                        if otherFuel {
                            OtherField(placeholder: "Wood pellets", text: Binding(get: { a.fuelOther ?? "" }, set: { model.draft.appliance.fuelOther = $0 }))
                        }
                    }
                }
                .bareRow(top: Space.s)
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        AddLead(text: "Water heater type (optional)")
                        HomeFlowLayout(spacing: Space.xs) {
                            ForEach(["tank", "tankless"], id: \.self) { type in
                                AddCapsule(label: type.capitalized, chosen: a.waterHeaterType == type) {
                                    toggle(\.waterHeaterType, type)
                                }
                            }
                        }
                    }
                }.bareRow(top: Space.m)
                if a.waterHeaterType == "tank" {
                    Section {
                        Toggle("Remind me to flush the tank yearly", isOn: $model.draft.appliance.remindAboutFlush)
                            .accessibilityIdentifier("tank.remind")
                    }.listRowBackground(Palette.row)
                }
                if a.remindAboutFlush {
                    question("When was the tank last flushed?", [.thisYear, .longer, .never, .dontKnow], \.flushedLast, top: Space.m)
                }
            case "fridge":
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        AddLead(text: "Does it have a water filter?")
                        HomeFlowLayout(spacing: Space.xs) {
                            AddCapsule(label: "Yes", chosen: a.waterFilter == true) { model.draft.appliance.waterFilter = a.waterFilter == true ? nil : true }
                            AddCapsule(label: "No", chosen: a.waterFilter == false) {
                                model.draft.appliance.waterFilter = a.waterFilter == false ? nil : false
                            }
                        }
                    }
                }
                .bareRow(top: Space.s)
                if a.waterFilter == true {
                    Section {
                        OtherField(placeholder: "Filter code (optional)", text: Binding(get: { a.waterFilterModel ?? "" }, set: {
                            model.draft.appliance.waterFilterModel = $0
                        }), caps: .characters)
                    }.bareRow(top: Space.s)
                    filterLocation
                    filterReminder
                }
            default:
                EmptyView()
            }
            ReminderLines(reminders: model.planner.current(model.draft, in: store)?.lines ?? [])
        }
        .onAppear {
            if let previous = a.filterSize, !previous.isEmpty, !ApplianceKinds.filterSizes.contains(previous) {
                size = previous
                typingSize = true
            }
            otherBattery = a.batteryType.map { !$0.isEmpty && !ApplianceKinds.batteries.map(\.id).contains($0) } ?? false
            otherFuel = !(a.fuelOther ?? "").isEmpty
        }
    }

    private var filterLocation: some View {
        Section {
            OtherField(placeholder: "Filter location (optional)", text: Binding(
                get: { a.filterLocation ?? "" }, set: { model.draft.appliance.filterLocation = $0 }
            ))
        }.bareRow(top: Space.xs)
    }

    @ViewBuilder private var filterReminder: some View {
        @Bindable var model = model
        Section {
            Toggle("Remind me to change the filter", isOn: $model.draft.appliance.remindAboutFilter)
                .tint(Palette.ink)
                .accessibilityIdentifier("filter.remind")
            if a.remindAboutFilter {
                Picker("Repeat", selection: $model.draft.appliance.filterMonths) {
                    ForEach(ApplianceCare.intervals, id: \.self) { n in Text(ApplianceKinds.filterFrequency(n)).tag(n) }
                }
                .accessibilityIdentifier("filter.interval")
            }
        }.listRowBackground(Palette.row)
        if a.remindAboutFilter {
            question("When was the filter last changed?", HowLongAgo.months, \.filterChange)
        }
    }

    private func question(_ q: String, _ answers: [HowLongAgo], _ key: WritableKeyPath<ApplianceDraft, HowLongAgo?>, top: CGFloat = Space.s) -> some View {
        Section {
            VStack(alignment: .leading, spacing: Space.s) {
                AddLead(text: q)
                HomeFlowLayout(spacing: Space.xs) {
                    ForEach(answers, id: \.self) { h in
                        AddCapsule(label: h.label, chosen: a[keyPath: key] == h) {
                            model.draft.appliance[keyPath: key] = h
                        }
                    }
                }
            }
        }
        .bareRow(top: top)
    }

    private func toggle(_ key: WritableKeyPath<ApplianceDraft, String?>, _ v: String) {
        model.draft.appliance[keyPath: key] = a[keyPath: key] == v ? nil : v
    }
}

/// The to-dos what's been said sets, each with its symbol, title and line.
struct ReminderLines: View {
    let reminders: [ApplianceReminders.Reminder]

    var body: some View {
        if !reminders.isEmpty {
            Section {
                VStack(alignment: .leading, spacing: Space.s) {
                    ForEach(reminders, id: \.self) { r in
                        HStack(alignment: .top, spacing: Space.s) {
                            AddPicture(shown: .wash("checkmark.circle"), side: 36)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(r.title).hfText(.item).foregroundStyle(Palette.ink)
                                Text(r.line).hfText(.body).foregroundStyle(Palette.ink2)
                            }
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
            }
            .bareRow(top: Space.m, bottom: Space.l)
        }
    }
}

/// A field for a word the choices don't have: "Other", typed.
struct OtherField: View {
    let placeholder: String
    @Binding var text: String
    var caps: TextInputAutocapitalization = .sentences

    var body: some View {
        TextField(placeholder, text: $text, prompt: FieldPrompt.of(placeholder))
            .font(.hf(.item))
            .textInputAutocapitalization(caps)
            .autocorrectionDisabled()
            .padding(Space.s)
            .frame(minHeight: Space.tapTarget)
            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Palette.row))
            .accessibilityLabel(placeholder)
    }
}

/// Quick answers and the field share one value. Selecting an answer again clears it.
struct EnergyChoices: View {
    let field: EnergyField
    @Binding var text: String

    var body: some View {
        HomeFlowLayout(spacing: Space.xs) {
            ForEach(field.choices, id: \.id) { choice in
                AddCapsule(label: choice.label, chosen: text == choice.id) {
                    text = text == choice.id ? "" : choice.id
                }
            }
        }
    }
}

struct EnergyInput: View {
    let field: EnergyField
    @Binding var text: String

    var body: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            HomeGroupHeading(text: field.label)
            if !field.choices.isEmpty {
                EnergyChoices(field: field, text: $text)
            }
            if field != .inverter {
                OtherField(placeholder: field == .app ? "App name" : "Or enter your own", text: $text)
                    .keyboardType(field == .panels ? .numberPad : field == .app ? .default : .decimalPad)
                    .accessibilityLabel(field.label)
                    .accessibilityIdentifier("energy." + field.rawValue)
                if field == .panels, EnergyField.invalidCount(text) {
                    Text(EnergyField.countHint).hfText(.small).foregroundStyle(Palette.ink)
                }
            }
        }
    }
}

private struct EnergyDetails: View {
    @Binding var appliance: ApplianceDraft

    var body: some View {
        Section {
            Text("Add what you know. You can fill in the rest later.").hfText(.body).foregroundStyle(Palette.ink2)
            ForEach(EnergyField.fields(for: appliance.kind), id: \.self) { field in
                EnergyInput(field: field, text: $appliance.energy[field])
            }
            VStack(alignment: .leading, spacing: Space.xs) {
                HomeGroupHeading(text: "How long ago was it installed?")
                HomeFlowLayout(spacing: Space.xs) {
                    ForEach(ApplianceAge.allCases, id: \.self) { age in
                        AddCapsule(label: age.label, chosen: appliance.age == age) {
                            appliance.age = appliance.age == age ? nil : age
                        }
                    }
                }
            }
        }
        .bareRow(top: Space.s)
    }
}

struct ApplianceReviewPage: View {
    @State private var otherPlace = false
    @Environment(AddModel.self) private var model
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router

    private var a: ApplianceDraft { model.draft.appliance }

    var body: some View {
        @Bindable var model = model
        let energy = !EnergyField.fields(for: a.kind).isEmpty
        AddPage(step: .applianceReview, title: energy ? "Details" : ApplianceKinds.kind(a.kind)?.label ?? "Something at home",
                main: (ApplianceWords.addButton(a), model.draft.canSave, { Task { await model.save(store: store, router: router) } })) {
            if a.kind == "other" {
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        HomeGroupHeading(text: "What do you call it?")
                        OtherField(placeholder: "Coffee maker or sump pump",
                                   text: Binding(get: { a.name ?? "" }, set: { model.draft.appliance.name = $0 }))
                            .accessibilityIdentifier("appliance.custom.name")
                        Text(HouseholdArea.customDestination(a.location)).hfText(.body).foregroundStyle(Palette.ink2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }.bareRow(top: Space.s)
            }
            Section {
                VStack(alignment: .leading, spacing: Space.s) {
                    HomeGroupHeading(text: a.kind == "other" ? "Room (optional)" : "Where is it?")
                    HomeFlowLayout(spacing: Space.xs) {
                        ForEach(ApplianceKinds.places(for: a.kind), id: \.self) { p in
                            AddCapsule(label: p, chosen: !otherPlace && a.location == p) { otherPlace = false; model.draft.appliance.location = a.location == p ? nil : p }
                        }
                        AddCapsule(label: "Other", chosen: otherPlace) { if !otherPlace { otherPlace = true; model.draft.appliance.location = nil } }
                    }
                    if otherPlace {
                        OtherField(placeholder: "Under the stairs", text: Binding(get: { a.location ?? "" }, set: { model.draft.appliance.location = $0 }))
                    }
                    FilterShortcut().accessibilityIdentifier("appliance.review.filter")
                }
            }
            .bareRow(top: Space.s)
            if a.kind == "dryer" {
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        HomeGroupHeading(text: "Dryer venting (optional)")
                        HomeFlowLayout(spacing: Space.xs) {
                            ForEach(["vented", "ventless"], id: \.self) { type in
                                AddCapsule(label: type.capitalized, chosen: a.dryerVenting == type) {
                                    model.draft.appliance.dryerVenting = a.dryerVenting == type ? nil : type
                                }
                            }
                        }
                    }
                }.bareRow(top: Space.s)
            }
            if energy {
                EnergyDetails(appliance: $model.draft.appliance)
            }
            if a.kind != "other" {
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        HomeGroupHeading(text: "Call it")
                        OtherField(placeholder: a.kind.map(ApplianceKinds.named) ?? "Name",
                                   text: Binding(get: { a.name ?? "" }, set: { model.draft.appliance.name = $0 }))
                    }
                }.bareRow(top: Space.s)
            }
            Section {
                VStack(alignment: .leading, spacing: Space.s) {
                    HomeGroupHeading(text: "Model number")
                    if let photo = model.labelImage {
                        HStack(spacing: Space.s) {
                            Image(uiImage: photo).resizable().scaledToFill().frame(width: 56, height: 56).clipShape(RoundedRectangle(cornerRadius: 10))
                            VStack(alignment: .leading, spacing: 2) {
                                Text(a.modelNumber ?? "Model number not picked").hfText(.item).foregroundStyle(Palette.ink)
                                if let s = a.serial { Text("Serial \(s)").hfText(.body).foregroundStyle(Palette.ink2) }
                            }
                        }
                        AddCapsule(label: "Pick from the label again") { model.draft.push(.applianceLabel) }
                    } else {
                        LabelPhotoButton()
                    }
                    // Or typed, from the label or the manual.
                    OtherField(placeholder: "Model number", text: Binding(get: { a.modelNumber ?? "" }, set: { model.draft.appliance.modelNumber = $0 }), caps: .characters)
                    OtherField(placeholder: "Serial number", text: Binding(get: { a.serial ?? "" }, set: { model.draft.appliance.serial = $0 }), caps: .characters)
                }
            }
            .bareRow(top: Space.m)
            ReminderLines(reminders: model.planner.current(model.draft, in: store)?.lines ?? [])
        }
        .onAppear { otherPlace = a.location.map { !$0.isEmpty && !ApplianceKinds.places(for: a.kind).contains($0) } ?? false }
    }
}

/// "Which line is the model number?": the label's lines as the phone read them; a tap picks one, then the serial.
struct ApplianceLabelPage: View {
    @Environment(AddModel.self) private var model
    @State private var stage = Stage.model

    enum Stage { case model, serial }
    private var a: ApplianceDraft { model.draft.appliance }

    var body: some View {
        AddPage(step: .applianceLabel, title: "The label",
                main: stage == .model ? ("Not on the label", true, { stage = .serial }) : ("Use these", true, { model.draft.labelDone() })) {
            if let photo = model.labelImage {
                Section {
                    Image(uiImage: photo).resizable().scaledToFit().frame(maxHeight: 220).clipShape(RoundedRectangle(cornerRadius: 14))
                        .frame(maxWidth: .infinity)
                        .accessibilityLabel("The photo of the label")
                }
                .bareRow(top: Space.s)
            }
            Section {
                VStack(alignment: .leading, spacing: Space.xxs) {
                    AddLead(text: stage == .model ? "Which line is the model number?" : "And the serial number?")
                    Text(stage == .model ? "Tap it." : "If you like. It helps with a warranty claim.").hfText(.body).foregroundStyle(Palette.ink2)
                }
            }
            .bareRow(top: Space.s)
            Section {
                if model.labelLines.isEmpty {
                    Text(model.readingLabel ? "Reading the label…" : "No words could be read on this photo.").hfText(.body).foregroundStyle(Palette.ink2)
                }
                ForEach(Array(model.labelLines.enumerated()), id: \.offset) { _, line in
                    let v = LabelReading.value(line)
                    Button { pick(v) } label: {
                        HStack {
                            Text(line).font(.system(.body, design: .monospaced)).foregroundStyle(Palette.ink).multilineTextAlignment(.leading)
                            Spacer(minLength: Space.xs)
                            if a.modelNumber == v { Text("Model number").hfText(.small).foregroundStyle(Palette.ink2) }
                            else if a.serial == v { Text("Serial").hfText(.small).foregroundStyle(Palette.ink2) }
                        }
                        .frame(minHeight: Space.tapTarget)
                        .contentShape(Rectangle())
                    }
                }
            }
            .listRowBackground(Palette.row)
            if stage == .serial {
                Section { AddCapsule(label: "Skip") { model.draft.labelDone() } }.bareRow(top: Space.xs, bottom: Space.l)
            }
        }
    }

    private func pick(_ v: String) {
        Haptics.selection()
        switch stage {
        case .model:
            model.draft.appliance.modelNumber = v
            stage = .serial
        case .serial:
            if v != a.modelNumber { model.draft.appliance.serial = v }
        }
    }
}

/// The words of adding something at home.
enum ApplianceWords {
    /// "Add the furnace", "Add the smoke alarms", "Add it".
    static func addButton(_ a: ApplianceDraft) -> String {
        guard let n = a.thingName, n.count <= 24 else { return "Add it" }
        return "Add " + HomeWords.inSentence(n)
    }
}
