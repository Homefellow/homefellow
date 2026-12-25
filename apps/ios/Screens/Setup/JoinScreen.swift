import SwiftUI
import VisionKit

// docs/app.md section 7, "Joining from an invite", and the end of "Recovering" in 21: "Your invite" with Paste and
// Scan the code; with a link or code given it goes on by itself to "Bringing in the Riveras' home…" with a progress
// bar. Then "Which one are you?" above the household's grown-ups (a child's device: the children), with Someone
// else among them; "Hi, Jo." and a picture if hers is still her letter; her calendars as in section 4, with
// "Already here, from Sam's iPhone" on the shared ones; then Today. A child's device goes from its answer straight
// to Today. Until "Which one are you?" is answered the phone stays on it, closed and opened again too: the core
// refuses every other save until then.

struct JoinScreen: View {
    let model: SetupModel
    var back: () -> Void = {}

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var step: JoinStep = .invite
    @State private var failure: Failure?
    @State private var lastLink: InviteLink?
    @State private var scanning = false
    @State private var newName = ""
    @FocusState private var typing: Bool
    @State private var progress = 0.0
    @State private var joinedAs: RowID?
    @State private var rings = 0
    @State private var answering = false
    @State private var answerFailure: String?
    /// This phone's code for joining side by side, listening while the invite step shows.
    @State private var near = NearReceiving()
    /// Scan the code tapped where the camera can't scan (a simulator, an older iPhone).
    @State private var cantScan = false
    /// The people who already have a phone here.
    @State private var withPhones: Set<RowID> = []
    /// "Not Jo?" tapped: the next answer changes the person the phone already has.
    @State private var changing = false

    /// Why an invite couldn't be used, with its button.
    struct Failure: Equatable {
        let words: String
        let retry: Bool
    }

    var body: some View {
        content
            .onChange(of: step) { _, s in
                if let checkpoint = s.onEntry { store.setupStep = checkpoint }
            }
    }

    @ViewBuilder
    private var content: some View {
        if step == .calendars {
            WeekScreen(model: model, joining: true)
        } else {
            NavigationStack {
                SetupPage(focusedEntry: typing ? "join-name" : nil) {
                    if (step == .invite && near.offersALink) || step == .name { SetupBack(action: goBack) }
                    page.setupCard()
                    if step != .which, step != .invite { strip.id("join-name") }
                }
                .toolbar(.hidden, for: .navigationBar)
            }
            .onAppear {
                // Joined (or recovered) and not yet said who: the question, and nowhere else.
                if store.status?.personNeeded == true {
                    // Setup carries on through "Hi, Jo." and the calendars, even if it was marked finished.
                    store.beginSetup()
                    step = .which
                    return
                }
                if let resume = model.joinResume {
                    step = resume
                    joinedAs = resume == .which ? nil : store.me
                    // Back on the question with a person already said ("Not Jo?", then closed): a change.
                    changing = resume == .which && store.me != nil
                }
                if let opened = model.openedInvite {
                    model.openedInvite = nil
                    take(opened)
                }
            }
            .onChange(of: model.joinResume) { _, resume in
                guard let resume, step == .invite || step == .joining else { return }
                step = resume
                joinedAs = resume == .which ? nil : store.me
            }
            .onChange(of: step, initial: true) { _, s in
                guard !AppleChannel.current.isolated else { return }
                if s == .invite { if case .working = near.state {} else if case .arrived = near.state {} else { near.start(store: store) } } else if case .working = near.state {} else { near.stop() }
            }
            .onDisappear { near.stop() }
            // A link opened while this screen shows (from a removed or restored phone's screen too: App/Incoming.swift).
            .onChange(of: model.openedInvite) { _, opened in
                guard let opened else { return }
                model.openedInvite = nil
                take(opened)
            }
            .fullScreenCover(isPresented: $scanning) {
                InviteScanner { text in
                    scanning = false
                    take(text)
                } cancel: { scanning = false }
            }
        }
    }

    // MARK: The page

    @ViewBuilder
    private var page: some View {
        VStack(alignment: .leading, spacing: Space.l) {
            switch step {
            case .invite:
                // Side by side first, when someone from the home is next to you; a link sent from afar under it.
                if !AppleChannel.current.isolated {
                    NearReceivePanel(near: near) { _ in nearArrived() }
                }
                if AppleChannel.current.isolated {
                    Text("Open the link you were sent").hfText(.lead).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                    Text("Open it in Messages or Mail, or paste it here.").hfText(.body).foregroundStyle(Palette.ink2)
                } else if case .showing = near.state {
                    Hairline().padding(.top, Space.s)
                    Text("Or open a link you were sent").hfText(.lead).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                    Text("Open it in Messages or Mail, or paste it here.").hfText(.body).foregroundStyle(Palette.ink2)
                } else if case .failed = near.state {
                    Hairline().padding(.top, Space.s)
                    Text("Or open a link you were sent").hfText(.lead).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                }
                // Paste right under the line, large and in ink; Scan the code under it, both on the margin.
                if near.offersALink {
                VStack(alignment: .leading, spacing: Space.s) {
                    if let failure { FailedLine(text: failure.words) }
                    if failure?.retry == true, let lastLink {
                        Button("Try again") { take(lastLink.url.absoluteString) }.buttonStyle(.main)
                    } else {
                        PasteButton(payloadType: String.self) { texts in
                            if let text = texts.first { Task { @MainActor in take(text) } }
                        }
                        .buttonBorderShape(.capsule)
                        .labelStyle(.titleAndIcon)
                        .controlSize(.large)
                        .tint(Palette.ink)
                        .accessibilityLabel(failure == nil ? "Paste invite" : "Paste another")
                        Button("Scan the code") {
                            if DataScannerViewController.isSupported { scanning = true } else { cantScan = true }
                        }
                        .borderedCapsule()
                        if cantScan {
                            Text("This \(UIDevice.current.model) can't scan a code here. Open the link you were sent.").hfText(.body).foregroundStyle(Palette.ink2)
                        }
                    }
                }
                }
            case .joining:
                Text(store.household?.name ?? "Your home").hfText(.display).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                cast
            case .which where Self.waitingForCopy(store.status):
                // Joined by a link whose copy had gone: the household comes from another phone first.
                WaitingForCopyView()
            case .which:
                Text(store.household?.name ?? "Your home").hfText(.display).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                // The question above the faces, which are its answers; with nobody here yet (carried on before the
                // household's copy came), why the list is empty, and adding yourself by name.
                if store.lists.people.isEmpty {
                    Text(NearWords.nobodyHereYet).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                } else {
                    Text("Which one are you?").hfText(.lead).foregroundStyle(Palette.ink)
                }
                if let answerFailure { FailedLine(text: answerFailure) }
                cast
            default:
                Text(store.household?.name ?? "Your home").hfText(.display).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                cast
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// Joined, and the household's copy hasn't come: nobody to choose from yet.
    static func waitingForCopy(_ s: DeviceStatus?) -> Bool {
        if case .waiting = CopyStateLine.of(s) { return true }
        return false
    }

    /// The answers to "Which one are you?": the grown-ups on a grown-up's phone. On a child's device everyone but a
    /// grown-up who already has a phone: a child marked as a grown-up by mistake can still find themselves.
    static func answers(_ people: [EntitySummary], childsDevice: Bool, withPhones: Set<RowID> = []) -> [EntitySummary] {
        people.filter { childsDevice ? ($0.kind == "child" || !withPhones.contains($0.id)) : $0.kind != "child" }
    }

    /// Said when someone down as a grown-up is chosen on a child's device: the core takes only a child there, and
    /// only a grown-up can change who's a child.
    static func downAsGrownUp(_ name: String) -> String {
        "\(name) is down as a grown-up. A grown-up can change that on \(SetupWords.possessive(name)) page, then choose \(name) again."
    }

    /// Who's on the page: while choosing, the answers without a phone; afterwards the household, people then animals.
    private var shown: [EntitySummary] {
        if step == .which { return Self.orderedAnswers(store.lists.people, childsDevice: store.isChildsDevice, withPhones: withPhones).first }
        return store.lists.people + store.lists.animals
    }

    /// The answers that already have a phone, after the rest under "Already has a phone": an invite is most
    /// likely for someone who hasn't one yet.
    private var alreadyHavePhones: [EntitySummary] {
        step == .which ? Self.orderedAnswers(store.lists.people, childsDevice: store.isChildsDevice, withPhones: withPhones).hasPhone : []
    }

    /// The answers split: those with no phone yet first, those with one after.
    static func orderedAnswers(_ people: [EntitySummary], childsDevice: Bool, withPhones: Set<RowID>) -> (first: [EntitySummary], hasPhone: [EntitySummary]) {
        let all = answers(people, childsDevice: childsDevice, withPhones: withPhones)
        return (all.filter { !withPhones.contains($0.id) }, all.filter { withPhones.contains($0.id) })
    }

    private func face(_ p: EntitySummary) -> some View {
        VStack(spacing: Space.xxs) {
            PictureView(picture: p.picture, name: p.name, id: p.id, size: .setup)
                .ringOfLight(trigger: p.id == joinedAs ? rings : 0)
            Text(p.name).hfText(.item).foregroundStyle(Palette.ink).lineLimit(2)
            if p.id == joinedAs, step != .which { Text("That's you.").hfText(.small).foregroundStyle(Palette.ink2) }
        }
        .frame(maxWidth: .infinity)
        .contentShape(Rectangle())
        .onTapGesture {
            guard step == .which, !answering else { return }
            if store.isChildsDevice, p.kind != "child" { answerFailure = Self.downAsGrownUp(p.name); return }
            Task { await answer(person: p.id, name: nil) }
        }
        .padHover()
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(p.id == joinedAs && step != .which ? "\(p.name), that's you" : p.name)
        .accessibilityAddTraits(step == .which ? .isButton : [])
    }

    private var columns: [GridItem] {
        Array(repeating: GridItem(.flexible(), spacing: Space.s, alignment: .top), count: typeSize.isAccessibilitySize ? 2 : 3)
    }

    private var cast: some View {
        VStack(alignment: .leading, spacing: Space.l) {
            LazyVGrid(columns: columns, alignment: .leading, spacing: Space.l) {
                ForEach(shown) { p in face(p) }
                if step == .which {
                    // Someone else, a dashed circle among the faces, as "Who else?" is on the cast page.
                    Button { step = .name } label: {
                        VStack(spacing: Space.xxs) {
                            Circle().strokeBorder(Palette.ink.opacity(0.35), style: StrokeStyle(lineWidth: 1.5, dash: [5, 5]))
                                .frame(width: PictureSize.setup.rawValue, height: PictureSize.setup.rawValue)
                            Text("Someone else").hfText(.item).foregroundStyle(Palette.ink2).lineLimit(2).multilineTextAlignment(.center)
                                .minimumScaleFactor(0.6)
                        }
                        .frame(maxWidth: .infinity)
                        // The whole cell is the button, as each face's is: a plain button answers only where it
                        // draws, and the dashed circle is only a stroke, so its middle wasn't part of it.
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.padRow)
                    .disabled(answering)
                }
            }
            if !alreadyHavePhones.isEmpty {
                Text("Already has a phone").hfText(.small).foregroundStyle(Palette.ink2).accessibilityAddTraits(.isHeader)
                LazyVGrid(columns: columns, alignment: .leading, spacing: Space.l) {
                    ForEach(alreadyHavePhones) { p in face(p) }
                }
            }
        }
        .animation(Motion.or(Motion.rowFades, reduce: reduceMotion), value: shown.map(\.id))
        .task(id: step) {
            guard step == .which, let devices = try? await store.read({ try await $0.devices() }) else { return }
            // Recovering: the one choosing has lost their phone, which is still on the list; nobody is set apart.
            withPhones = Recovered.isOn ? [] : Set(devices.filter { !$0.thisDevice && $0.removedAt == nil }.compactMap(\.person))
        }
    }

    // MARK: The strip

    private var strip: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            switch step {
            case .invite:
                EmptyView()
            case .joining:
                Text(SetupWords.bringingIn(store.household?.name)).hfText(.lead).foregroundStyle(Palette.ink)
                ProgressView(value: progress).tint(Palette.ink).accessibilityLabel(SetupWords.bringingIn(store.household?.name))
            case .which:
                EmptyView()
            case .name:
                Text("And you?").hfText(.lead).foregroundStyle(Palette.ink)
                TextField("Name", text: $newName, prompt: FieldPrompt.of("Name"))
                    .font(.onest(22))
                    .textContentType(.givenName)
                    .textInputAutocapitalization(.words)
                    .autocorrectionDisabled()
                    .submitLabel(.done)
                    .focused($typing)
                    .onSubmit { answerAsNew() }
                    .padding(.horizontal, Space.s)
                    .frame(minHeight: Space.tapTarget + Space.xs)
                    .background(Palette.row, in: RoundedRectangle(cornerRadius: 12))
                    .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Palette.hairline))
                    .onAppear { typing = true }
                if let answerFailure { FailedLine(text: answerFailure) }
                Button("Add me") { answerAsNew() }.buttonStyle(.main).disabled(newName.trimmed.isEmpty || answering)
            case .hi:
                Text("Hi, \(store.entity(joinedAs)?.name ?? newName.trimmed).").hfText(.lead).foregroundStyle(Palette.ink)
                Button("Next") { step = .calendars }.buttonStyle(.main)
                notMe
            case .picture:
                Text("Hi, \(store.entity(joinedAs)?.name ?? newName.trimmed).").hfText(.body).foregroundStyle(Palette.ink2)
                Text("A picture for you").hfText(.lead).foregroundStyle(Palette.ink)
                if let me = store.entity(joinedAs) {
                    FaceTray(name: me.name, id: me.id, type: .person, kind: me.kind, current: me.picture, isSelf: true) { choice in
                        switch choice {
                        case .letter: break
                        case .face(let face): Task { await setPicture(face: face) }
                        case .photo(let image): Task { _ = try? await store.setPhoto(image, for: me.id) }
                        }
                    }
                    .padding(.horizontal, -Space.margin)
                }
                Button("Next") { step = .calendars }.buttonStyle(.main)
                notMe
            case .calendars:
                EmptyView()
            }
        }
        .sideMargins()
        .padding(.top, Space.m)
        .padding(.bottom, Space.s)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.sheet.ignoresSafeArea(edges: .bottom))
        .overlay(alignment: .top) { Hairline() }
    }

    /// "Not Jo?": tapped the wrong person. Back to the question; the next answer is a change of person.
    @ViewBuilder
    private var notMe: some View {
        if let name = store.entity(joinedAs)?.name {
            Button("Not \(name)?") {
                changing = true
                joinedAs = nil
                model.joinResume = .which
                step = .which
            }
            .borderedCapsule()
            .frame(maxWidth: .infinity)
        }
    }

    // MARK: Joining

    /// A link or code given: on to joining, or a line saying why it can't be used.
    private func take(_ text: String) {
        guard let parsed = InviteLink(text) else {
            failure = Failure(words: "That isn't a Homefellow invite.", retry: false)
            step = .invite
            return
        }
        failure = nil
        lastLink = parsed
        Task { await join(parsed) }
    }

    /// Joins with the invite alone and brings the household in; who you are is asked next.
    private func join(_ link: InviteLink) async {
        guard step == .invite else { return }
        step = .joining
        progress = 0.1
        model.stage = .join
        let creep = Task { @MainActor in
            while !Task.isCancelled, progress < 0.9 {
                try? await Task.sleep(for: .milliseconds(250))
                withAnimation(.linear(duration: 0.25)) { progress = min(0.9, progress + 0.04) }
            }
        }
        defer { creep.cancel() }
        do {
            // The household exists now: setup stays up, on "Which one are you?", until it says it's finished.
            try await Joining.join(store: store, invite: link.invite)
            model.joinResume = .which
            await store.noteChanged()
            withAnimation(.linear(duration: 0.2)) { progress = 1 }
            Haptics.success()
            step = .which
        } catch let refusal as CoreRefusal {
            await SetupModel.leaveNothingBehind(store)
            failure = Self.joinFailure(refusal)
            step = .invite
        } catch {
            await SetupModel.leaveNothingBehind(store)
            failure = Failure(words: "Joining needs a connection. Try again when you're online.", retry: true)
            step = .invite
        }
    }

    /// The design's three: used or run out, not an invite, or no connection. Whatever else stopped it (a mailbox
    /// that doesn't answer as one should) is said as no connection, with Try again.
    static func joinFailure(_ refusal: CoreRefusal) -> Failure {
        let aboutTheInvite = refusal.code == .badInvite || refusal.code == .badWelcome
            || (refusal.code == .refused && ["ticket_used", "expired", "unknown_ticket"].contains(refusal.mailboxSaid ?? ""))
        return aboutTheInvite
            ? Failure(words: refusal.words(for: .joining) ?? "That isn't a Homefellow invite.", retry: false)
            : Failure(words: "Joining needs a connection. Try again when you're online.", retry: true)
    }

    /// The household came across side by side and the phone joined: "Which one are you?" when not yet set,
    /// otherwise straight on (Today for a child's device, calendars for a grown-up's).
    private func nearArrived() {
        near.stop()
        SetupLocal.reset(store)
        SetupDraft.clear()
        if store.status?.personNeeded == true || store.me == nil {
            model.joinResume = .which
            step = .which
        } else if store.isChildsDevice {
            Haptics.success()
            model.finish(store: store, router: router, reduceMotion: reduceMotion)
        } else {
            joinedAs = store.me
            model.joinResume = .calendars
            step = .calendars
        }
    }

    private func answerAsNew() {
        let name = newName.trimmed
        guard !name.isEmpty else { return }
        // Added by name to a household whose people hadn't come yet: if someone of the same name arrives with the
        // copy, Today says so (CopyStateBanner), never a silent second Nell.
        if store.lists.people.isEmpty { AddedBeforeCopy.name = name }
        typing = false
        Task { await answer(person: nil, name: name) }
    }

    /// "Which one are you?" answered: someone already here, or someone new by name (a name already here is that
    /// person, and the reply says so). Then "Hi, Jo.", or for a child's device, Today.
    private func answer(person: RowID?, name: String?) async {
        answering = true
        answerFailure = nil
        defer { answering = false }
        Haptics.selection()
        do {
            let me = try await Joining.answer(store: store, person: person, name: name, change: changing)
            changing = false
            joinedAs = me
            if store.isChildsDevice {
                await store.noteChanged()
                Haptics.success()
                model.finish(store: store, router: router, reduceMotion: reduceMotion)
                return
            }
            let lists = try? await store.read { try await $0.homeLists() }
            let picture = (lists?.people ?? []).first { $0.id == me }?.picture
            let next: JoinStep = picture == nil ? .picture : .hi
            model.joinResume = next
            store.setupStep = next.rawValue
            await store.noteChanged()
            rings += 1
            Haptics.success()
            step = next
        } catch let refusal as CoreRefusal {
            answerFailure = Self.answerFailure(refusal)
            if step == .name, person != nil { step = .which }
        } catch {
            answerFailure = "That didn't work. Try again."
        }
    }

    /// The words for a refused answer, in one place. `not_a` (a grown-up chosen on a child's device) can't be tapped
    /// here, the answers being filtered.
    static func answerFailure(_ refusal: CoreRefusal) -> String {
        switch refusal.code {
        case .notA: "That isn't one of the answers here. Choose again."
        case .personAlreadySet: "This \(UIDevice.current.model) already says who it is."
        default: refusal.words(for: .saving) ?? "That didn't work. Try again."
        }
    }

    private func setPicture(face: String) async {
        guard let me = joinedAs else { return }
        _ = try? await store.change { try await $0.changeEntity(me, EntityChange(picture: .set(face))) }
        rings += 1
        Haptics.success()
    }

    private func goBack() {
        switch step {
        case .name: step = .which
        default: back()
        }
    }
}

struct InviteScanner: View {
    let found: (String) -> Void
    let cancel: () -> Void

    var body: some View {
        NavigationStack {
            QRScanner(found: found)
                .ignoresSafeArea()
                .navigationTitle("Scan the code")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel", action: cancel) } }
        }
    }
}

/// The camera reading a QR code, through VisionKit.
struct QRScanner: UIViewControllerRepresentable {
    let found: (String) -> Void
    /// Which codes count: an invite's link unless told otherwise (a phone's code side by side).
    var accepts: (String) -> Bool = { InviteLink($0) != nil }

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let scanner = DataScannerViewController(recognizedDataTypes: [.barcode(symbologies: [.qr])], qualityLevel: .balanced, isHighlightingEnabled: true)
        scanner.delegate = context.coordinator
        try? scanner.startScanning()
        return scanner
    }

    func updateUIViewController(_ controller: DataScannerViewController, context: Context) {}

    func makeCoordinator() -> Coordinator { Coordinator(found: found, accepts: accepts) }

    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        let found: (String) -> Void
        let accepts: (String) -> Bool
        private var done = false
        init(found: @escaping (String) -> Void, accepts: @escaping (String) -> Bool) { self.found = found; self.accepts = accepts }

        func dataScanner(_ scanner: DataScannerViewController, didAdd items: [RecognizedItem], allItems: [RecognizedItem]) {
            guard !done else { return }
            for case .barcode(let code) in items {
                if let text = code.payloadStringValue, accepts(text) {
                    done = true
                    scanner.stopScanning()
                    found(text)
                    return
                }
            }
        }
    }
}
