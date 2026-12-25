import AppKit
import SwiftUI

// Who lives here (ADR 006 section 5, "Lights on"; docs/app.md section 2): the family's page beside the house. The
// household's name is the page's title, written in place. Under it three rows, Grown-ups, Children and Pets, each
// ending in a dashed circle: a click there, a name and Return adds someone to that row, so the row says who they
// are and nothing else is asked. Every row adds the same way, and nothing opens by itself, so a whole family is
// typed without a pause. Each one added lights a window of the house. A click on a portrait opens their card: name,
// picture, colour (the ring round their face), the row they stand in, Remove; one quiet line says so. A pet with no
// picture yet is a paw in its colour. "No pets" is an answer of its own; a Pets row left alone stays unsaid (Home
// may ask), and cars and birthdays are left to Home. Back keeps everything on the page.

struct MacMeetFamilyView: View {
    let store: HomeStore
    @Bindable var model: MacSetupModel
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// The dashed circle being typed into, and what's typed.
    @State private var adder = FamilyAdder()
    /// Whose card is open: only ever by a click on their face.
    @State private var card: CardID?
    /// The ring of light, once, round whoever just landed or was given a face.
    @State private var rings: [String: Int] = [:]
    @FocusState private var focus: Field?

    private enum Field: Hashable { case household, adder }
    private struct CardID: Identifiable { let id: String }

    /// A portrait on the page, and the width its name has under it.
    static let portrait: CGFloat = 76
    static let cell: CGFloat = 104

    private var draft: SetupDraft { model.draft }
    private var motion: Animation { reduceMotion ? .easeInOut(duration: 0.2) : .timingCurve(0.3, 0.7, 0.2, 1, duration: 0.3) }

    /// Whether the page can go on: a name and this Mac's person, a name still in a field counting.
    private var canGoOn: Bool {
        if draft.canStart { return true }
        return !draft.household.trimmed.isEmpty && draft.you == nil && adder.row == .grownUps && !adder.typed.trimmed.isEmpty
    }

    var body: some View {
        MacSetupWindow(lights: HouseLights.lit(members: draft.cast.count)) {
            // Back keeps what's on the page: the first screen shows the household's name again, and Start a
            // household returns here with everyone still in their rows.
            MacSetupPage(back: { model.backToStart() }) {
                VStack(alignment: .leading, spacing: 0) {
                    if model.welcomeBack {
                        Text("Welcome back.")
                            .macText(.body)
                            .foregroundStyle(MacPalette.ink2)
                            .padding(.bottom, MacSpace.xs)
                    }
                    householdName
                    HStack(alignment: .firstTextBaseline, spacing: MacSpace.s) {
                        Text("Who lives here?")
                            .font(.custom("Onest-Medium", size: 15))
                            .foregroundStyle(MacPalette.ink2)
                        Spacer(minLength: MacSpace.xs)
                        // Once there's a face to click: where its picture and colour are, said once, quietly.
                        if !draft.cast.isEmpty {
                            Text("Click any face to pick a picture or colour.")
                                .macText(.small)
                                .foregroundStyle(MacPalette.ink3)
                                .lineLimit(1)
                                .transition(.opacity)
                        }
                    }
                    .padding(.top, MacSpace.xs)
                    VStack(spacing: 0) {
                        ForEach(FamilyRow.allCases, id: \.self) { row($0) }
                    }
                    .padding(.top, MacSpace.s)
                }
            } strip: {
                if let failure = model.startFailure {
                    MacSetupLine(text: failure, failed: !MacSetupLine.isWait(failure))
                }
                HStack(spacing: MacSpace.m) {
                    Button(model.starting ? "Starting…" : draft.startButton) { Task { await goOn() } }
                        .buttonStyle(.macPrimary)
                        .disabled(!canGoOn || model.starting)
                    // What's still wanted, while something is; nothing once the page can go on.
                    if let hint = draft.startHint {
                        Text(hint)
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        }
        .sheet(item: $card) { c in
            MacFamilyCard(store: store, model: model, id: c.id) { rings[c.id, default: 0] += 1 }
        }
        .onAppear {
            // A page begun before colours were handed out: everyone gets the next one nobody has.
            for m in draft.cast where m.colour == nil {
                let colour = PersonColours.next(taken: model.draft.cast.map(\.colour))
                model.draft.update(m.id) { $0.colour = colour }
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) {
                if draft.household.trimmed.isEmpty { focus = .household } else if draft.you == nil { open(.grownUps) }
            }
        }
    }

    // MARK: The household's name

    /// The page's title, typed in place: pale until there's a name, a rule under it while it's being typed.
    private var householdName: some View {
        TextField("", text: $model.draft.household, prompt: Text("Your household's name").foregroundStyle(MacPalette.ink.opacity(0.2)))
            .textFieldStyle(.plain)
            .font(.custom("Gloock-Regular", size: 30))
            .foregroundStyle(MacPalette.ink)
            .autocorrectionDisabled()
            .focused($focus, equals: .household)
            .onSubmit { if draft.you == nil { open(.grownUps) } else { focus = nil } }
            .padding(.bottom, MacSpace.xxs)
            .overlay(alignment: .bottom) {
                Rectangle()
                    .fill(MacPalette.ink.opacity(focus == .household ? MacFieldBox.typingEdge : 0.12))
                    .frame(height: focus == .household ? 1.5 : 1)
            }
            .accessibilityLabel("Household name")
            .accessibilityAddTraits(.isHeader)
    }

    // MARK: The rows

    private func row(_ row: FamilyRow) -> some View {
        HStack(alignment: .top, spacing: 0) {
            Text(row.title)
                .macText(.heading)
                .foregroundStyle(MacPalette.ink)
                .frame(width: 92, alignment: .leading)
                .padding(.top, 6 + Self.portrait / 2 - 9)
                .accessibilityAddTraits(.isHeader)
            MacFlowLayout(spacing: 0) {
                ForEach(draft.members(in: row)) { m in
                    portrait(m)
                        .transition(.opacity.combined(with: .scale(scale: 0.86)))
                }
                if row == .pets, draft.pets == .none {
                    noPets
                } else {
                    adder(row)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            // "No pets" is offered beside an empty Pets row: an answer of its own, never assumed.
            if row == .pets, draft.pets != .none, draft.members(in: .pets).isEmpty, adder.row != .pets {
                Button("No pets") { withAnimation(motion) { model.draft.sayNoPets() } }
                    .buttonStyle(.macCapsule)
                    .padding(.top, 6 + Self.portrait / 2 - 15)
            }
        }
        .padding(.vertical, MacSpace.xs)
        .overlay(alignment: .top) { if row != .grownUps { MacHairline() } }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(row.title)
    }

    /// "No pets." said, with the way to take it back.
    private var noPets: some View {
        HStack(spacing: MacSpace.s) {
            Text("No pets.").macText(.item).foregroundStyle(MacPalette.ink2)
            Button("Change") { withAnimation(motion) { model.draft.unsayNoPets() } }
                .buttonStyle(.macLink)
        }
        .frame(height: Self.portrait + 12)
        .padding(.leading, MacSpace.xs)
    }

    /// Someone on the page: their portrait in their ring, their name, and "You" under this Mac's person.
    private func portrait(_ m: CastMember) -> some View {
        Button {
            adder.close()
            card = CardID(id: m.id)
        } label: {
            VStack(spacing: 6) {
                MacCastPicture(member: m, size: Self.portrait, store: store, ring: MacPalette.person(m.colour))
                    .modifier(MacRingOfLight(trigger: rings[m.id, default: 0]))
                VStack(spacing: 1) {
                    Text(m.name).macText(.item).foregroundStyle(MacPalette.ink).lineLimit(1)
                    Text(m.id == draft.you?.id ? "You" : " ").macText(.small).foregroundStyle(MacPalette.ink2)
                }
            }
            .frame(width: Self.cell)
            .padding(.vertical, 6)
            .contentShape(Rectangle())
        }
        .buttonStyle(.macFaceHover)
        .help("Name, picture and colour")
        .accessibilityLabel(m.id == draft.you?.id ? "\(m.name), you" : m.name)
        .accessibilityHint("Opens their name, picture and colour")
    }

    /// The dashed circle at a row's end. Clicked, it takes a name: the letter shows in the colour they'll have,
    /// Return adds them, and it stays for the next. Escape, or Return with nothing typed, puts it away.
    @ViewBuilder
    private func adder(_ row: FamilyRow) -> some View {
        let label = row.adder(youAdded: draft.you != nil)
        if adder.row == row {
            let colour = MacPalette.person(PersonColours.next(taken: draft.cast.map(\.colour)))
            VStack(spacing: 6) {
                ZStack {
                    Circle().fill(MacPalette.row)
                    Circle().fill(colour.opacity(0.14))
                    Circle().strokeBorder(colour, lineWidth: 1.5)
                    Text(adder.typed.trimmed.isEmpty ? "" : MacAvatarView.letter(of: adder.typed))
                        .font(.custom("Onest-SemiBold", size: Self.portrait * 0.44))
                        .foregroundStyle(colour)
                }
                .frame(width: Self.portrait, height: Self.portrait)
                .accessibilityHidden(true)
                TextField("", text: $adder.typed, prompt: Text(row.prompt(youAdded: draft.you != nil)).foregroundStyle(MacPalette.ink3))
                    .textFieldStyle(.plain)
                    .font(.mac(.item))
                    .foregroundStyle(MacPalette.ink)
                    .multilineTextAlignment(.center)
                    .autocorrectionDisabled()
                    .focused($focus, equals: .adder)
                    .onSubmit { add() }
                    .onExitCommand { adder.close() }
                    .macFieldBox(typing: focus == .adder)
                    .frame(width: 136)
                    .accessibilityLabel(label)
                Text("Return to add").macText(.small).foregroundStyle(MacPalette.ink3)
            }
            .frame(width: 148)
            .padding(.vertical, 6)
        } else {
            Button { open(row) } label: {
                VStack(spacing: 6) {
                    Circle()
                        .strokeBorder(MacPalette.ink.opacity(0.34), style: StrokeStyle(lineWidth: 1.5, dash: [4, 4]))
                        .frame(width: Self.portrait, height: Self.portrait)
                        .overlay {
                            Image(systemName: "plus").font(.system(size: 20, weight: .regular)).foregroundStyle(MacPalette.ink2)
                        }
                    VStack(spacing: 1) {
                        Text(label).macText(.item).foregroundStyle(MacPalette.ink2).lineLimit(1)
                        Text(" ").macText(.small)
                    }
                }
                .frame(width: Self.cell)
                .padding(.vertical, 6)
                .contentShape(Rectangle())
            }
            .buttonStyle(.macFaceHover)
            .accessibilityLabel(label)
        }
    }

    // MARK: What a click does

    private func open(_ row: FamilyRow) {
        withAnimation(motion) { adder.open(row) }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { focus = .adder }
    }

    /// Return in a row's field: whoever's typed joins that row, and the field stays for the next, a grown-up, a
    /// child or a pet alike. Nothing else opens. With nothing typed, the field is put away.
    private func add() {
        var added: CastMember?
        withAnimation(motion) { added = adder.submit(into: &model.draft) }
        guard let added else { return }
        model.welcomeBack = false
        rings[added.id, default: 0] += 1
        focus = .adder
    }

    /// The page goes on to the week: a name still in a field is added first, so it can't be lost.
    private func goOn() async {
        if !adder.typed.trimmed.isEmpty { add() }
        adder.close()
        model.draft.household = model.draft.household.trimmed
        guard model.draft.canStart else { return }
        model.draft.beat = .turned
        await model.turnToWeek(store: store)
    }
}

// MARK: Someone's card

/// Someone's card on the family's page, opened by a click on their face: their name, what a pet is, their picture (a
/// pet's opens on the animals),
/// their colour from all ten, the row they stand in, and Remove. What's changed is kept as it's made.
private struct MacFamilyCard: View {
    let store: HomeStore
    @Bindable var model: MacSetupModel
    let id: String
    /// A face was chosen: the ring of light, on the page.
    let landed: () -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var name = ""

    var body: some View {
        let member = model.draft.member(id)
        let isYou = member != nil && member?.id == model.draft.you?.id
        MacModalSheet(member?.name ?? "", subtitle: member.flatMap { model.draft.line(for: $0) }, width: 468, scroll: .fits(460),
                      escapes: true, close: { dismiss() }) {
            if let m = member {
                HStack(spacing: MacSpace.s) {
                    MacCastPicture(member: m, size: 52, store: store, ring: MacPalette.person(m.colour))
                    MacField("Name", text: $name, style: .lead)
                        .autocorrectionDisabled()
                        .onSubmit { dismiss() }
                }
                if m.kind == .pet { kinds(m) }
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    MacModalHeading("Picture")
                    MacFaceTray(name: m.name, id: m.id, type: m.entityType, kind: m.kind == .pet ? m.kindWord : m.role,
                                current: m.picture.faceName, isSelf: isYou,
                                used: Set(model.draft.cast.filter { $0.id != m.id }.compactMap(\.picture.faceName)),
                                store: store, colour: MacPalette.person(m.colour)) { pick($0) }
                }
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    MacModalHeading("Colour")
                    swatches(m)
                }
            }
        } foot: {
            MacSheetFoot(leading: {
                if let m = member, !isYou {
                    Button("Remove \(m.name)", role: .destructive) {
                        dismiss()
                        model.draft.remove(m.id)
                    }
                    .buttonStyle(.macDestructive)
                }
            }, beside: {
                // A person stands in one of two rows; this Mac's person stays a grown-up, and a pet a pet.
                if let m = member, m.kind == .person, !isYou {
                    let to: FamilyRow = model.draft.row(of: m) == .children ? .grownUps : .children
                    Button("Move to \(to.title)") { model.draft.move(m.id, to: to) }
                        .buttonStyle(.macLink)
                }
            }, cancel: nil, main: { ("Done", true, { dismiss() }) })
        }
        .onAppear { name = member?.name ?? "" }
        .onChange(of: name) { _, typed in
            // A name is never blank: what was there stays until something's typed.
            if !typed.trimmed.isEmpty { model.draft.update(id) { $0.name = typed.trimmed } }
        }
    }

    /// "Biscuit is a", with the kinds to tap: one tap says it, a second takes it back. Never required.
    private func kinds(_ m: CastMember) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            MacModalHeading(MeetFamilyRules.question(.petKind(m.id), in: model.draft) ?? "")
            MacFlowLayout(spacing: MacSpace.xs) {
                ForEach(MeetFamilyRules.petKinds, id: \.1) { kind in
                    MacTapChoice(title: kind.0, chosen: m.kindWord == kind.1) {
                        model.draft.update(m.id) { $0.kindWord = $0.kindWord == kind.1 ? nil : kind.1 }
                    }
                }
            }
        }
    }

    /// All ten colours. Theirs carries its ring; one somebody else has is marked with a dot, and can still be chosen.
    private func swatches(_ m: CastMember) -> some View {
        HStack(spacing: MacSpace.xxs) {
            ForEach(PersonColours.all, id: \.self) { word in
                let chosen = m.colour == word
                let taken = model.draft.cast.contains { $0.id != m.id && $0.colour == word }
                Button { model.draft.update(m.id) { $0.colour = word } } label: {
                    Circle()
                        .fill(MacPalette.person(word))
                        .frame(width: 24, height: 24)
                        .padding(4)
                        .overlay { if chosen { Circle().strokeBorder(MacPalette.person(word), lineWidth: 2) } }
                        .overlay(alignment: .bottom) {
                            if taken, !chosen { Circle().fill(MacPalette.ink3).frame(width: 4, height: 4).offset(y: 5) }
                        }
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .help(taken && !chosen ? "\(word.capitalized), already someone's" : word.capitalized)
                .accessibilityLabel(word.capitalized)
                .accessibilityAddTraits(chosen ? .isSelected : [])
            }
        }
        .padding(.bottom, MacSpace.xxs)
    }

    private func pick(_ choice: PictureChoice) {
        switch choice {
        case .letter:
            model.draft.update(id) { $0.picture = .letter }
        case .face(let face):
            model.draft.update(id) { $0.picture = .face(face) }
            landed()
        case .photo(let image):
            guard let file = SetupDraft.keepPhoto(image) else { return }
            model.draft.update(id) { $0.picture = .photo(file) }
            model.draft.photoUsed = true
            landed()
        }
    }
}

/// Someone on the cast page: their photo kept for setup, their painted face, or their letter, in their ring.
struct MacCastPicture: View {
    let member: CastMember
    let size: CGFloat
    let store: HomeStore
    var ring: Color? = nil

    var body: some View {
        if let photo = member.photoImage {
            Image(nsImage: photo).resizable().scaledToFill().frame(width: size, height: size).clipShape(Circle())
                .overlay {
                    // As every pictured face: the ring set a hair off the photo by a thin band of white.
                    if let ring {
                        let width = MacAvatarLook.ringWidth(size)
                        Circle().strokeBorder(MacPalette.row, lineWidth: width + MacAvatarLook.gapWidth(size))
                        Circle().strokeBorder(ring, lineWidth: width)
                    }
                }
        } else {
            // A pet with no picture yet is a paw in its colour (the household doesn't hold it yet, so it's said here).
            MacAvatarView(store: store, id: member.id, name: member.name, picture: member.picture.faceName, ring: ring, size: size,
                          animal: member.kind == .pet)
        }
    }
}

/// The ring of light: a sun ring that grows from the circle and fades, once, when a face lands.
struct MacRingOfLight: ViewModifier {
    let trigger: Int
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content.overlay {
            if !reduceMotion, trigger > 0 {
                Circle()
                    .strokeBorder(MacPalette.sun, lineWidth: 3)
                    // At rest (phase 0) it isn't there; it lights (1), then grows and fades (2).
                    .phaseAnimator([0, 1, 2], trigger: trigger) { ring, phase in
                        ring.scaleEffect(phase == 2 ? 1.25 : 1).opacity(phase == 1 ? 1 : 0)
                    } animation: { phase in phase == 2 ? .easeOut(duration: 0.7) : .linear(duration: 0.01) }
                    .allowsHitTesting(false)
            }
        }
    }
}
