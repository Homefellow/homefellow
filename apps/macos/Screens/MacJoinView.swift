import AppKit
import SwiftUI

// docs/app.md section 7 on a Mac (ADR 006 section 5): I have an invite opens on "Join your family",
// one page as every setup page is, with two cards: the link someone was sent, the likelier way in on a Mac ("Open
// the link you were sent", where a pasted link joins by itself), and "Or hold your devices together" with this
// Mac's code drawn at once, listening for ten minutes ("Can't scan? Show it as text" beside it). A link opened with
// the app joins by itself too. While the household arrives: "Bringing in the Riveras' home…" with a bar. Then
// "Which one are you?" over the household's faces in their rings (a child's device: the children), those without a
// phone first, Someone else among them; "Hi, Jo.", or "A picture for you" if theirs is still the letter, with Not
// Jo?; their calendars, with "Already here, from Sam's iPhone"; then Today. A child's device goes from its answer straight to Today. Until "Which one are you?" is answered the
// Mac stays on it, closed and opened again too: the core refuses every other save until then.

struct MacJoinView: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    @Bindable var model: MacSetupModel
    var back: (() -> Void)?

    @State private var step: JoinStep = .invite
    @State private var failure: JoinRules.Failure?
    @State private var lastLink: InviteLink?
    @State private var pasted = ""
    @State private var newName = ""
    @State private var progress = 0.0
    @State private var joinedAs: RowID?
    @State private var rings = 0
    @State private var answering = false
    @State private var answerFailure: String?
    @State private var near = MacNearReceiving()
    /// The people who already have a device here.
    @State private var withPhones: Set<RowID> = []
    /// "Not Jo?" clicked: the next answer changes the person the Mac already has.
    @State private var changing = false

    var body: some View {
        Group {
            if step == .calendars {
                MacSetupWeekView(store: store, router: router, model: model, joining: true, openOn: .calendars)
            } else {
                // Only the painting beside it: the page says its own name.
                MacSetupWindow {
                    // A step with nothing to ask at its foot has no strip, and so no rule over an empty one.
                    if hasStrip {
                        MacSetupPage(back: backAction, title: title, line: line) { page } strip: { strip }
                    } else {
                        MacSetupPage(back: backAction, title: title, line: line) { page } strip: { EmptyView() }
                    }
                }
            }
        }
        .onAppear(perform: appear)
        .onChange(of: step) { _, s in
            if model.persists, let checkpoint = s.onEntry { store.setupStep = checkpoint }
            if s == .invite { near.startIfIdle(store: store) } else if !near.isBusy { near.stop() }
        }
        .onChange(of: model.openedInvite) { _, opened in
            guard let opened else { return }
            model.openedInvite = nil
            take(opened)
        }
        .onChange(of: store.status?.personNeeded) { _, needed in
            // Asked who from elsewhere (a recovery checked later): the question.
            if needed == true, step == .invite || step == .joining { step = .which }
        }
        .onDisappear { near.stop() }
    }

    /// Who's joining, by name, once they've said.
    private var myName: String { store.entity(joinedAs)?.name ?? newName.trimmed }

    /// The page's name for each step. While a panel names itself (the household coming across side by side, the
    /// wait for a copy), the page leaves its head to it: one heading a screen.
    private var title: String? {
        switch step {
        case .invite: near.isBusy ? nil : JoinWords.heading
        case .joining: SetupWords.bringingIn(store.household?.name)
        case .which: JoinRules.waitingForCopy(store.status) ? nil : JoinWords.which
        case .name: JoinWords.andYou
        case .hi: JoinWords.hi(myName)
        case .picture: JoinWords.picture
        case .calendars: nil
        }
    }

    private var line: String? {
        switch step {
        // Its two cards say the two ways in: nothing to say twice above them.
        case .invite: nil
        case .which: JoinRules.waitingForCopy(store.status) ? nil : store.lists.people.isEmpty ? NearWords.nobodyHereYet : JoinWords.alreadyHere
        case .hi: JoinWords.alreadyHere
        case .picture: JoinWords.hi(myName)
        case .joining, .name, .calendars: nil
        }
    }

    /// The household that came across side by side, once it's all here: its Next is the strip's sun.
    private var arrivedNear: NearJoinResult? {
        if step == .invite, case .arrived(let result) = near.state { return result }
        return nil
    }

    private var hasStrip: Bool {
        switch step {
        case .invite: arrivedNear != nil
        case .name, .hi, .picture: true
        case .joining, .which, .calendars: false
        }
    }

    private var backAction: (() -> Void)? {
        switch step {
        case .invite where near.offersALink: back
        case .name: { step = .which }
        default: nil
        }
    }

    private func appear() {
        // Joined (or recovered) and not yet said who: the question, and nowhere else.
        if store.status?.personNeeded == true {
            store.beginSetup()
            step = .which
            return
        }
        if let resume = model.joinResume {
            step = resume
            joinedAs = resume == .which ? nil : store.me
            changing = resume == .which && store.me != nil
        }
        if step == .invite { near.startIfIdle(store: store) }
        if let opened = model.openedInvite {
            model.openedInvite = nil
            take(opened)
        }
    }

    // MARK: The page

    @ViewBuilder
    private var page: some View {
        switch step {
        case .invite:
            VStack(alignment: .leading, spacing: MacSpace.s) {
                // On a Mac the link comes first: it arrives in Messages or Mail, and a Mac has no camera for a code.
                if near.offersALink {
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        Text("Open the link you were sent").macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                        Text("Open it in Messages or Mail, or paste it here.").macText(.body).foregroundStyle(MacPalette.ink2)
                        if let failure { MacSetupLine(text: failure.words, failed: !failure.retry) }
                        if failure?.retry == true, let lastLink {
                            Button("Try again") { take(lastLink.url.absoluteString) }.buttonStyle(.macPrimary)
                        } else {
                            HStack(spacing: MacSpace.xs) {
                                MacField("Your invite", text: $pasted, prompt: "Paste the link here", style: .lead)
                                    .onChange(of: pasted) { _, text in if InviteLink(text) != nil { take(text) } }
                                    .onSubmit { take(pasted) }
                                Button(failure == nil ? "Paste invite" : "Paste another") {
                                    if let text = NSPasteboard.general.string(forType: .string) { take(text) }
                                }
                                .buttonStyle(.macPush)
                                .controlSize(.large)
                            }
                            .padding(.top, MacSpace.xxs)
                        }
                    }
                    .macSetupCard()
                    if !AppleChannel.current.isolated {
                        MacNearReceivePanel(near: near, store: store, beside: true) { _ in nearArrived() }
                            .macSetupCard()
                    }
                } else {
                    // The household is coming across: the panel names itself, in the head's own place, and its
                    // Next is the strip's.
                    MacNearReceivePanel(near: near, store: store, footless: true) { _ in nearArrived() }
                }
            }
        case .joining:
            ProgressView(value: progress).tint(MacPalette.controlOn).frame(maxWidth: 320)
                .accessibilityLabel(SetupWords.bringingIn(store.household?.name))
        case .which where JoinRules.waitingForCopy(store.status):
            MacWaitingForCopyView(store: store)
        case .which:
            if let answerFailure { MacSetupLine(text: answerFailure) }
            cast
        case .name:
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                MacField("Name", text: $newName, prompt: "Name", style: .lead)
                    .textContentType(.givenName)
                    .autocorrectionDisabled()
                    .onSubmit { answerAsNew() }
                    .frame(maxWidth: 320)
                if let answerFailure { MacSetupLine(text: answerFailure) }
            }
        case .hi:
            cast
        case .picture:
            picture
        case .calendars:
            EmptyView()
        }
    }

    /// Who's on the page: while choosing, the answers without a device; afterwards the household, people then animals.
    private var shown: [EntitySummary] {
        if step == .which { return JoinRules.orderedAnswers(store.lists.people, childsDevice: store.isChildsDevice, withPhones: withPhones).first }
        return store.lists.people + store.lists.animals
    }

    private var alreadyHaveDevices: [EntitySummary] {
        step == .which ? JoinRules.orderedAnswers(store.lists.people, childsDevice: store.isChildsDevice, withPhones: withPhones).hasPhone : []
    }

    /// The household's faces, in rows from the page's edge as the family's page stands them: each in their ring.
    private var cast: some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            MacFlowLayout(spacing: 0) {
                ForEach(shown) { p in face(p) }
                if step == .which {
                    // Someone else: the family's page's own dashed circle and its +, among the faces.
                    Button { step = .name } label: {
                        MacSetupFace(name: "Someone else", quiet: true) {
                            Circle()
                                .strokeBorder(MacPalette.ink.opacity(0.34), style: StrokeStyle(lineWidth: 1.5, dash: [4, 4]))
                                .overlay {
                                    Image(systemName: "plus").font(.system(size: 20, weight: .regular)).foregroundStyle(MacPalette.ink2)
                                }
                        }
                    }
                    .buttonStyle(.macFaceHover)
                    .disabled(answering)
                }
            }
            // Flush with the page's edge: a face stands in the middle of its place.
            .padding(.leading, -MacSetupFaceLayout.overhang)
            if !alreadyHaveDevices.isEmpty {
                MacModalHeading("Already has a phone")
                MacFlowLayout(spacing: 0) {
                    ForEach(alreadyHaveDevices) { p in face(p) }
                }
                .padding(.leading, -MacSetupFaceLayout.overhang)
            }
        }
        .task(id: step) {
            guard step == .which, let devices = try? await store.read({ try await $0.devices() }) else { return }
            // Recovering: the one choosing has lost their device, which is still on the list; nobody is set apart.
            withPhones = Recovered.isOn ? [] : Set(devices.filter { !$0.thisDevice && $0.removedAt == nil }.compactMap(\.person))
        }
    }

    private func face(_ p: EntitySummary) -> some View {
        Button {
            guard step == .which, !answering else { return }
            if store.isChildsDevice, p.kind != "child" { answerFailure = JoinRules.downAsGrownUp(p.name); return }
            Task { await answer(person: p.id, name: nil) }
        } label: {
            MacSetupFace(name: p.name, under: p.id == joinedAs && step != .which ? "That's you." : nil) {
                MacAvatarView(store: store, id: p.id, name: p.name, picture: p.picture, ring: MacPalette.person(p.colour),
                              size: MacMeetFamilyView.portrait, symbol: nil)
                    .modifier(MacRingOfLight(trigger: p.id == joinedAs ? rings : 0))
            }
        }
        .buttonStyle(.macFaceHover)
        .allowsHitTesting(step == .which)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(p.id == joinedAs && step != .which ? "\(p.name), that's you" : p.name)
        .accessibilityAddTraits(step == .which ? .isButton : [])
    }

    /// "A picture for you": their face as it stands now beside the tray it's chosen from, on one card.
    @ViewBuilder
    private var picture: some View {
        if let me = store.entity(joinedAs) {
            HStack(alignment: .top, spacing: MacSpace.m) {
                MacAvatarView(store: store, id: me.id, name: me.name, picture: me.picture, ring: MacPalette.person(me.colour), size: 96)
                    .modifier(MacRingOfLight(trigger: rings))
                // One row of faces (All faces has the rest).
                MacFaceTray(name: me.name, id: me.id, type: .person, kind: me.kind, current: me.picture, isSelf: true, store: store,
                            colour: MacPalette.person(me.colour), oneRow: true) { choice in
                    switch choice {
                    case .letter: break
                    case .face(let face): Task { await setPicture(face: face) }
                    case .photo(let image): Task { _ = try? await store.setPhoto(image, for: me.id); rings += 1 }
                    }
                }
                .padding(.top, MacSpace.xs)
            }
            .macSetupCard()
        }
    }

    // MARK: The strip

    @ViewBuilder
    private var strip: some View {
        switch step {
        case .invite:
            if arrivedNear != nil {
                Button("Next") { nearArrived() }.buttonStyle(.macPrimary).keyboardShortcut(.defaultAction)
            }
        case .joining, .which, .calendars:
            EmptyView()
        case .name:
            Button("Add me") { answerAsNew() }.buttonStyle(.macPrimary).keyboardShortcut(.defaultAction)
                .disabled(newName.trimmed.isEmpty || answering)
        case .hi, .picture:
            HStack(spacing: MacSpace.s) {
                Button("Next") { step = .calendars }.buttonStyle(.macPrimary).keyboardShortcut(.defaultAction)
                notMe
            }
        }
    }

    /// "Not Jo?": the wrong person. Back to the question; the next answer is a change of person.
    @ViewBuilder
    private var notMe: some View {
        if let name = store.entity(joinedAs)?.name {
            Button("Not \(name)?") {
                changing = true
                joinedAs = nil
                model.joinResume = .which
                step = .which
            }
            .buttonStyle(.macPush)
        }
    }

    // MARK: Joining

    /// A link or code given: on to joining, or a line saying why it can't be used.
    private func take(_ text: String) {
        guard let parsed = InviteLink(text) else {
            failure = JoinRules.Failure(words: JoinRules.notAnInvite, retry: false)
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
        near.stop()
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
            // The device's own word: the core names it "Jo's Mac" once it's said whose it is.
            _ = try await store.read { try await $0.join(invite: link.invite, deviceName: "Mac", deviceType: PlatformDevice.coreDeviceType) }
            MacSetupModel.joined(store: store)
            model.joinResume = .which
            await store.noteChanged()
            await store.syncNow()
            withAnimation(.linear(duration: 0.2)) { progress = 1 }
            pasted = ""
            step = .which
        } catch let refusal as CoreRefusal {
            await MacSetupModel.leaveNothingBehind(store)
            failure = JoinRules.joinFailure(refusal)
            step = .invite
        } catch {
            await MacSetupModel.leaveNothingBehind(store)
            failure = JoinRules.Failure(words: "Joining needs a connection. Try again when you're online.", retry: true)
            step = .invite
        }
    }

    /// The household came across side by side: "Which one are you?" when not yet set, otherwise straight on (Today
    /// for a child's device, the calendars for a grown-up's).
    private func nearArrived() {
        near.stop()
        if store.status?.personNeeded == true || store.me == nil {
            model.joinResume = .which
            step = .which
        } else if store.isChildsDevice {
            model.finish(store: store, router: router)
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
        // copy, it's said, never a silent second Nell.
        if store.lists.people.isEmpty { AddedBeforeCopy.name = name }
        Task { await answer(person: nil, name: name) }
    }

    /// "Which one are you?" answered: someone already here, or someone new by name. Then "Hi, Jo.", or for a
    /// child's device, Today.
    private func answer(person: RowID?, name: String?) async {
        answering = true
        answerFailure = nil
        defer { answering = false }
        do {
            let done = try await store.read { [changing] in try await $0.setDevicePerson(person, newName: name, change: changing, deviceKind: "Mac") }
            changing = false
            joinedAs = done.id
            if store.isChildsDevice {
                await store.noteChanged()
                model.finish(store: store, router: router)
                return
            }
            let lists = try? await store.read { try await $0.homeLists() }
            let picture = (lists?.people ?? []).first { $0.id == done.id }?.picture
            let next: JoinStep = picture == nil ? .picture : .hi
            model.joinResume = next
            store.setupStep = next.rawValue
            await store.noteChanged()
            rings += 1
            step = next
        } catch let refusal as CoreRefusal {
            answerFailure = JoinRules.answerFailure(refusal)
            if step == .name, person != nil { step = .which }
        } catch {
            answerFailure = "That didn't work. Try again."
        }
    }

    private func setPicture(face: String) async {
        guard let me = joinedAs else { return }
        _ = try? await store.change { try await $0.changeEntity(me, EntityChange(picture: .set(face))) }
        rings += 1
    }
}

// MARK: This Mac's code, side by side (SideBySideViews.swift)

/// Listening for the other device, and what came of it.
@MainActor
@Observable
final class MacNearReceiving {
    enum State: Equatable {
        case idle
        case showing
        case working(NearJoinStage)
        case arrived(NearJoinResult)
        case failed(String)
    }

    private(set) var state: State = .idle
    private(set) var code: NearCode?
    /// The household's name once the copy is in.
    private(set) var household: String?
    /// The six digits the other device's question shows too ("481 205").
    private(set) var confirmation: String?
    @ObservationIgnored private var receiver = NearReceiver(endpoint: .iroh())
    @ObservationIgnored private var task: Task<Void, Never>?

    /// Whether the household is coming in or has come.
    var isBusy: Bool {
        switch state {
        case .working, .arrived: true
        default: false
        }
    }

    /// Whether the link's way in shows under the code: not while the household is coming in or has come.
    var offersALink: Bool { !isBusy }

    func startIfIdle(store: HomeStore) {
        if !AppleChannel.current.isolated, case .idle = state { start(store: store) }
    }

    /// Listens, with a fresh code after a failure (each code's secret is used once).
    func start(store: HomeStore) {
        #if DEBUG
        // The preview household (the walk-through's) listens for nobody: it shows a code of the real shape, made
        // from fixed bytes, so the step is pictured as a person sees it once the code is made.
        if store.isPreview, UserDefaults.standard.bool(forKey: "HFPreview") {
            state = .showing
            code = Self.previewCode
            return
        }
        #endif
        task?.cancel()
        if case .failed = state {
            receiver.stop()
            code = nil
            receiver = NearReceiver(endpoint: .iroh())
        }
        state = .showing
        confirmation = nil
        let receiver = receiver
        task = Task { [weak self] in
            do {
                let code = try await receiver.start()
                self?.code = code
                let hello = try await NearConversation.hello(code: code, store: store)
                let link = try await receiver.connect(wait: JoinRules.listensFor)
                defer { link.close() }
                // The household arrives here: setup carries on in the window until its last step. (A refill, on a
                // Mac that already belongs, stays where it is.)
                if store.phase != .member { store.beginSetup() }
                let result = try await NearConversation.join(link: link, hello: hello, code: code, core: StoreNearCore(store: store, asScreen: false)) { s in
                    if case .askingOther(let d?) = s { self?.confirmation = d }
                    self?.state = .working(s)
                }
                await store.refresh()
                self?.household = store.household?.name
                self?.state = .arrived(result)
            } catch let f as NearFailure {
                if !Task.isCancelled { self?.state = .failed(f.words) }
                await MacSetupModel.leaveNothingBehind(store)
            } catch let r as CoreRefusal {
                if !Task.isCancelled { self?.state = .failed(r.words(for: .joining) ?? NearWords.couldntLoad) }
                await MacSetupModel.leaveNothingBehind(store)
            } catch {
                if !Task.isCancelled { self?.state = .failed(NearFailure.cut(have: 0).words) }
                await MacSetupModel.leaveNothingBehind(store)
            }
        }
    }

    func stop() {
        task?.cancel()
        receiver.stop()
        if !isBusy { state = .idle }
    }

    #if DEBUG
    /// An `hfnear2:` code as the core writes one (a key and a secret, in base64url JSON), from fixed
    /// bytes: no listener is behind it.
    static let previewCode: NearCode = {
        func b64(_ bytes: [UInt8]) -> String {
            Data(bytes).base64EncodedString().replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_")
                .replacingOccurrences(of: "=", with: "")
        }
        let key = (0..<32).map { UInt8(($0 * 73 + 41) % 256) }
        let secret = (0..<16).map { UInt8(($0 * 151 + 7) % 256) }
        let json = #"{"k":"\#(b64(key))","s":"\#(b64(secret))"}"#
        return NearCode(text: "hfnear2:" + b64(Array(json.utf8)), secret: Data(secret))
    }()
    #endif
}

/// "Hold your devices together": the code (and as text, on request), and what happens to it.
struct MacNearReceivePanel: View {
    @Bindable var near: MacNearReceiving
    let store: HomeStore
    /// Refilling a device that already belongs (waiting for a copy, or photos still to come), rather than joining.
    var refill = false
    /// Under the link on a Mac's joining page, as the other way in: "Or hold your devices together" in a quieter
    /// heading, its code a little smaller.
    var beside = false
    /// Its Next stands somewhere else (a setup page's strip): once the household is here the panel only says so.
    var footless = false
    let arrived: (NearJoinResult) -> Void

    @State private var asText = false
    @State private var copied = false

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            switch near.state {
            case .idle, .showing:
                if beside {
                    // On its card under the link: the code, and beside it what to do with it, in its middle.
                    HStack(alignment: .center, spacing: MacSpace.m + 4) {
                        code
                        VStack(alignment: .leading, spacing: MacSpace.xs) {
                            holdTogether
                            Text(NearWords.holdTogetherLine)
                                .macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                            asTextOrLink.padding(.top, MacSpace.xxs)
                        }
                    }
                } else {
                    holdTogether
                    MacPanelLine(refill ? NearWords.refillLine : NearWords.holdTogetherLine)
                    code
                    asTextOrLink
                }
            case .working(let s):
                MacPanelTitle(SetupWords.bringingIn(store.household?.name))
                switch s {
                case .askingOther:
                    MacPanelLine(NearWords.askingOther)
                    if let digits = near.confirmation {
                        VStack(alignment: .leading, spacing: MacSpace.xxs) {
                            Text(NearWords.checkTheyMatch).macText(.small).foregroundStyle(MacPalette.ink2)
                            Text(NearWords.digits(digits)).font(.system(size: 44, weight: .semibold, design: .rounded)).monospacedDigit()
                                .foregroundStyle(MacPalette.ink)
                        }
                    }
                case .copy(let have, let total):
                    MacPanelLine(NearWords.keepClose)
                    ProgressView(value: total > 0 ? Double(have) / Double(total) : 0).tint(MacPalette.controlOn).frame(maxWidth: 320)
                case .loading:
                    MacPanelLine(NearWords.keepClose)
                    ProgressView(value: 1).tint(MacPalette.controlOn).frame(maxWidth: 320)
                case .photos(let done, let of):
                    MacPanelLine(NearWords.photosComing(done, of: of))
                    ProgressView(value: of > 0 ? Double(done) / Double(of) : 1).tint(MacPalette.controlOn).frame(maxWidth: 320)
                }
            case .arrived(let result):
                MacPanelTitle(result.isRefill ? NearWords.upToDate : NearWords.arrived(near.household))
                if result.photosOwed > 0 {
                    MacPanelLine(NearWords.photosLeft(result.photosOwed))
                }
                if !footless {
                    Button(result.isRefill ? "Done" : "Next") { arrived(result) }.buttonStyle(.macPrimary).keyboardShortcut(.defaultAction)
                }
            case .failed(let words):
                holdTogether
                MacSetupLine(text: words)
                Button("Try again") { near.start(store: store) }.buttonStyle(.macPrimary)
            }
        }
        .animation(.easeInOut(duration: 0.25), value: near.state)
    }

    /// The code's side: a little smaller as the other way in, under the link.
    private var codeSide: CGFloat { beside ? 160 : 208 }

    /// "Hold your devices together": the panel's own name, or on its card under the link "Or hold your devices
    /// together".
    @ViewBuilder
    private var holdTogether: some View {
        if beside {
            Text(NearWords.orHoldTogether).macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
        } else {
            MacPanelTitle(NearWords.holdTogether)
        }
    }

    /// The code's place is held from the start: its empty frame (a wait on a Mac is never a spinner), then the code as
    /// soon as it's made.
    @ViewBuilder
    private var code: some View {
        if let code = near.code {
            MacQRCodeView(text: code.text, size: codeSide).accessibilityLabel("This Mac's code")
        } else {
            MacQRCodeWaiting(size: codeSide).accessibilityLabel("This Mac's code")
        }
    }

    /// Under (or beside) the code: the way to it as text, then the text and its copy.
    @ViewBuilder
    private var asTextOrLink: some View {
        if let code = near.code {
            if asText {
                Text(code.text).font(.system(.footnote, design: .monospaced)).foregroundStyle(MacPalette.ink).textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
                Button(copied ? "Copied" : "Copy the code") {
                    // This Mac only, and gone after a minute: the code lets someone pass for this Mac.
                    MacSensitiveCopy.copy(code.text, for: .seconds(60))
                    copied = true
                }
                .buttonStyle(.macPush)
            } else {
                Button("Can't scan? Show it as text") { asText = true }
                    .buttonStyle(.macTextLink)
                    .macText(.item)
                    .foregroundStyle(MacPalette.ink)
                    .underline()
            }
        }
    }
}

/// A face on a setup page that isn't the family's own (Which one are you?, Hi): the family's page's portrait in its
/// place, its name under it and one quiet line under that, so every setup page stands its faces alike.
enum MacSetupFaceLayout {
    /// A face's place: six stand in a row across the page's column at the window's least width (all but the whole
    /// measure), so a household of six is one row in every window, edge to edge as the cards on the other pages are.
    static var cell: CGFloat {
        let least = MacWindowBounds.least.width
        return ((least - MacSetupLayout.painting(window: least) - 2 * MacSpace.xl) / 6).rounded(.down)
    }
    /// How far a place reaches past its face on each side (a row of them starts this far left of the page's edge,
    /// so its first face stands on the edge).
    static var overhang: CGFloat { (cell - MacMeetFamilyView.portrait) / 2 }
    /// The least room between one face's name and the next's.
    static let between: CGFloat = 8
}

struct MacSetupFace<Picture: View>: View {
    let name: String
    var under: String?
    /// A place that isn't anyone yet (Someone else): its name in ink 2.
    var quiet = false
    @ViewBuilder var picture: Picture

    var body: some View {
        VStack(spacing: 6) {
            picture.frame(width: MacMeetFamilyView.portrait, height: MacMeetFamilyView.portrait)
            VStack(spacing: 1) {
                // A long name draws a little smaller before it would touch the next face's.
                Text(name).macText(.item).foregroundStyle(quiet ? MacPalette.ink2 : MacPalette.ink).lineLimit(1)
                    .minimumScaleFactor(0.85)
                    .frame(maxWidth: MacSetupFaceLayout.cell - MacSetupFaceLayout.between)
                Text(under ?? " ").macText(.small).foregroundStyle(MacPalette.ink2)
            }
        }
        .frame(width: MacSetupFaceLayout.cell)
        .padding(.vertical, 6)
        .contentShape(Rectangle())
    }
}

/// The page's words while joining, each its screen's one heading or the line under it.
enum JoinWords {
    static let heading = "Join your family"
    static let which = "Which one are you?"
    static let alreadyHere = "Your family's already here."
    static let andYou = "And you?"
    static let picture = "A picture for you"
    /// "Hi, Jo."; "Hi." before there's a name.
    static func hi(_ name: String) -> String { name.trimmed.isEmpty ? "Hi." : "Hi, \(name.trimmed)." }
}

extension View {
    /// A setup page's card: the place's own lifted white, with the room the example week's card has.
    func macSetupCard() -> some View {
        self
            .padding(MacSpace.m + 4)
            .frame(maxWidth: .infinity, alignment: .leading)
            .macCard()
    }
}

/// Text put on the pasteboard that shouldn't stay: marked for this Mac only and as concealed (so clipboard
/// managers leave it), and taken off again after a while if it's still there.
enum MacSensitiveCopy {
    @MainActor
    static func copy(_ text: String, for duration: Duration) {
        let pb = NSPasteboard.general
        pb.clearContents()
        let item = NSPasteboardItem()
        item.setString(text, forType: .string)
        item.setString("", forType: NSPasteboard.PasteboardType("org.nspasteboard.ConcealedType"))
        item.setString("", forType: NSPasteboard.PasteboardType("org.nspasteboard.TransientType"))
        pb.writeObjects([item])
        let count = pb.changeCount
        Task { @MainActor in
            try? await Task.sleep(for: duration)
            if NSPasteboard.general.changeCount == count { NSPasteboard.general.clearContents() }
        }
    }
}
