import SwiftUI

struct MeetFamilyScreen: View {
    @Bindable var model: SetupModel
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @State private var adding: SetupRow?
    @State private var typed = ""
    @State private var editing: CastMember?
    @FocusState private var field: SetupRow?
}

struct SkipButton: View {
    let title: String
    let action: () -> Void
    init(_ title: String, action: @escaping () -> Void) { self.title = title; self.action = action }

    var body: some View {
        Button(action: action) {
            Text(title).hfText(.item).foregroundStyle(Palette.ink)
                .padding(.horizontal, Space.m)
                .frame(minHeight: 40)
                .overlay(Capsule().strokeBorder(Palette.ink, lineWidth: 1.25))
                .frame(minHeight: Space.tapTarget)
                .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
        .frame(maxWidth: .infinity)
    }
}

enum SetupRow: String, CaseIterable, Identifiable {
    case adults = "Grown-ups", children = "Children", pets = "Pets"
    var id: Self { self }
    var action: String {
        switch self {
        case .adults: "Add a grown-up"
        case .children: "Add a child"
        case .pets: "Add a pet"
        }
    }
    var role: String? {
        switch self {
        case .adults: "adult"
        case .children: "child"
        case .pets: nil
        }
    }
}

extension SetupDraft {
    static let colours = ["teal", "violet", "orange", "blue", "rose", "brown", "green", "plum", "red", "slate"]
    var ready: Bool { !household.trimmed.isEmpty && you != nil }

    mutating func add(_ name: String, to row: SetupRow) {
        guard !name.trimmed.isEmpty else { return }
        let taken = Set(cast.compactMap(\.colour))
        let colour = Self.colours.first { !taken.contains($0) } ?? Self.colours[cast.count % Self.colours.count]
        let member = CastMember(id: CastMember.newID(), kind: row == .pets ? .pet : .person,
                                name: name.trimmed, role: row.role, colour: colour)
        // The first grown-up starts the household even when children or pets were typed first.
        if row == .adults && you == nil { cast.insert(member, at: 0) } else { cast.append(member) }
        if row == .pets { pets = .unknown }
        beat = .whoElse
    }

    mutating func toggleNoPets() {
        guard !cast.contains(where: { $0.kind == .pet }) else { return }
        pets = pets == .none ? .unknown : .none
    }
}

extension MeetFamilyScreen {
    var body: some View {
        SetupPage(lights: model.draft.cast.count, focusedEntry: field.map { "\($0.rawValue)-\(model.draft.cast.count)" }) {
            if !locked {
                SetupBack {
                    if !typed.trimmed.isEmpty { adding = nil; typed = ""; field = nil }
                    else { model.stage = .start }
                }
            }
            if model.welcomeBack { Text("Welcome back.").hfText(.item) }
            Text("Who lives here?").hfText(.display).accessibilityAddTraits(.isHeader)
            TextField("Household name", text: $model.draft.household).setupField("Household name")
                .disabled(locked)
            Text("Add a name, then tap a face to change its picture or colour.").hfText(.body).foregroundStyle(Palette.ink2)
            ForEach(SetupRow.allCases) { row in
                familyRow(row).disabled(locked)
            }
            // A saved draft may still contain vehicles from an earlier version.
            ForEach(model.draft.cast.filter { $0.kind == .vehicle }) { vehicle in
                HStack { CastPicture(member: vehicle, size: .picker); Text(vehicle.name).hfText(.item) }
            }
            if let failure = model.startFailure {
                Text(failure).hfText(.body).foregroundStyle(Palette.ink2)
            } else if !model.draft.ready {
                Text(model.draft.household.trimmed.isEmpty ? "Give your household a name to carry on." : "Add yourself to carry on.")
                    .hfText(.small).foregroundStyle(Palette.ink2)
            }
            Button(model.startFailure != nil ? "Try again" : model.draft.cast.count <= 1 ? "It's just me" : "That's everyone") {
                start()
            }
            .buttonStyle(.main)
            .disabled(!model.draft.ready || model.starting || !typed.trimmed.isEmpty)
            if model.starting { ProgressView("Starting your household…") }
        }
        .sheet(item: $editing) { member in
            SetupMemberEditor(model: model, member: member)
        }
        .onAppear {
            if model.draft.beat == .turned && model.startFailure == nil { start() }
        }
    }

    private var locked: Bool { model.starting || !model.draft.applied.isEmpty || store.setupUnderway }

    private func start() {
        guard model.draft.ready, !model.starting else { return }
        model.draft.household = model.draft.household.trimmed
        model.draft.beat = .turned
        Task { await model.turnToWeek(store: store, router: router) }
    }

    private func submit(_ row: SetupRow) {
        guard !typed.trimmed.isEmpty else { adding = nil; return }
        model.draft.add(typed, to: row)
        model.welcomeBack = false
        typed = ""
        Haptics.selection()
    }

    private func familyRow(_ row: SetupRow) -> some View {
        let members = model.draft.cast.filter { member in
            switch row {
            case .adults: member.kind == .person && member.role != "child"
            case .children: member.kind == .person && member.role == "child"
            case .pets: member.kind == .pet
            }
        }
        let you = row == .adults && model.draft.you == nil
        let action = you ? "You" : row.action
        return VStack(alignment: .leading, spacing: Space.s) {
            Text(row.rawValue).hfText(.lead).accessibilityAddTraits(.isHeader)
            WrapLayout(spacing: Space.m) {
                ForEach(members) { member in
                    Button { editing = member } label: {
                        VStack(spacing: Space.xs) {
                            CastPicture(member: member, size: .tray)
                                .padding(3).overlay(Circle().stroke(Palette.person(member.colour), lineWidth: 3))
                            Text(member.name).hfText(.item)
                            if member.id == model.draft.you?.id { Text("You").hfText(.small) }
                        }
                        .frame(width: 92)
                        .accessibilityElement(children: .combine)
                    }.buttonStyle(.plain).accessibilityHint("Edit picture, colour or name")
                }
                if adding != row {
                    Button {
                        adding = row
                        field = row
                    } label: {
                        VStack(spacing: Space.xs) {
                            Image(systemName: "plus").frame(width: 62, height: 62)
                                .overlay(Circle().stroke(style: StrokeStyle(lineWidth: 1.5, dash: [5, 4])))
                            Text(action).hfText(.item)
                        }.frame(width: 110)
                    }.disabled(!typed.trimmed.isEmpty)
                }
                if row == .pets && members.isEmpty {
                    Button(model.draft.pets == .none ? "Undo no pets" : "No pets") {
                        model.draft.toggleNoPets()
                        if adding == .pets { adding = nil }
                    }.borderedCapsule().disabled(adding == .pets && !typed.trimmed.isEmpty)
                }
            }
            if adding == row {
                VStack(alignment: .leading, spacing: Space.xs) {
                    TextField(you ? "Your name" : row.action, text: $typed)
                        .setupField(you ? "Your name" : row.action)
                        .focused($field, equals: row).submitLabel(.done)
                        .onSubmit { submit(row) }.onAppear { field = row }
                    WrapLayout(spacing: Space.s) {
                        Button("Add") { submit(row) }.borderedCapsule().disabled(typed.trimmed.isEmpty)
                        Button("Cancel") { typed = ""; adding = nil; field = nil }.frame(minHeight: Space.tapTarget)
                    }
                }.id("\(row.rawValue)-\(model.draft.cast.count)")
            }
        }.setupCard()
    }
}

private struct SetupMemberEditor: View {
    let model: SetupModel
    @State var member: CastMember
    @Environment(\.dismiss) private var dismiss
    @State private var removing = false
    @State private var photoFailed = false
    private var isMe: Bool { member.id == model.draft.you?.id }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.m) {
                    CastPicture(member: member).padding(3).overlay(Circle().stroke(Palette.person(member.colour), lineWidth: 3))
                    TextField("Name", text: $member.name).setupField("Name")
                    if !isMe && member.kind == .person {
                        Picker("Role", selection: $member.role) {
                            Text("Grown-up").tag(String?.some("adult"))
                            Text("Child").tag(String?.some("child"))
                            if member.role == nil { Text("Not set").tag(String?.none) }
                        }.pickerStyle(.menu)
                    }
                    if member.kind == .pet {
                        Picker("Kind of pet", selection: $member.kindWord) {
                            Text("Not set").tag(String?.none)
                            ForEach(["dog", "cat", "bird", "fish", "rabbit", "other"], id: \.self) { kind in
                                Text(kind.capitalized).tag(Optional(kind))
                            }
                        }.pickerStyle(.menu)
                    }
                    Text("Picture").hfText(.lead)
                    FaceTray(name: member.name, id: member.id, type: member.entityType,
                             kind: member.role ?? member.kindWord, current: member.picture.faceName,
                             pendingPhoto: member.photoImage, isSelf: isMe,
                             used: Set(model.draft.cast.filter { $0.id != member.id }.compactMap(\.picture.faceName))) { choice in
                        photoFailed = false
                        switch choice {
                        case .letter: member.picture = .letter
                        case .face(let face): member.picture = .face(face)
                        case .photo(let image):
                            if let file = SetupDraft.keepPhoto(image) { member.picture = .photo(file) }
                            else { photoFailed = true }
                        }
                    }.padding(.horizontal, -Space.margin)
                    if photoFailed { Text("Couldn't keep this photo. Try again.").hfText(.body) }
                    Text("Colour").hfText(.lead)
                    WrapLayout {
                        ForEach(SetupDraft.colours, id: \.self) { colour in
                            Button { member.colour = colour } label: {
                                Circle().fill(Palette.person(colour)).frame(width: 34, height: 34)
                                    .padding(5).overlay(Circle().stroke(Palette.ink, lineWidth: member.colour == colour ? 2 : 0))
                            }.accessibilityLabel(colour.capitalized)
                                .accessibilityAddTraits(member.colour == colour ? .isSelected : [])
                        }
                    }
                    if !isMe {
                        Button("Remove from household", role: .destructive) { removing = true }
                            .frame(minHeight: Space.tapTarget)
                            .confirmationDialog("Remove this entry?", isPresented: $removing) {
                                Button("Remove", role: .destructive) { model.draft.remove(member.id); dismiss() }
                            }
                    }
                }.sideMargins().padding(.vertical, Space.m)
            }
            .background(Palette.paper).foregroundStyle(Palette.ink)
            .navigationTitle("Edit face").navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") {
                        member.name = member.name.trimmed
                        model.draft.update(member.id) { $0 = member }
                        if case .photo = member.picture { model.draft.photoUsed = true }
                        dismiss()
                    }.disabled(member.name.trimmed.isEmpty)
                }
            }
        }
    }
}
