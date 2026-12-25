import SwiftUI
import UniformTypeIdentifiers
import VisionKit

// Two phones side by side (formats section 16; Core/Phone/SideBySide.swift carries the bytes and
// NearConversation.swift says what goes across). The new phone shows its code under "Hold your phones together" and
// waits; a phone that belongs scans it ("They're here with me" in Invite someone, or "Set up a new phone of mine"
// in Phones and iPads), asks its person "Add a new iPhone to the Riveras?", admits it, and sends the household's
// copy and then its photos, with "Bringing in the Riveras' home…" and a real bar on both.

// MARK: The phone showing its code

/// Listening for the other phone, and what came of it.
@MainActor
@Observable
final class NearReceiving {
    enum State: Equatable {
        case showing
        case working(NearJoinStage)
        case arrived(NearJoinResult)
        case failed(NearFailure)
    }

    private(set) var state: State = .showing
    private(set) var code: NearCode?
    /// The household's name once the copy is in.
    private(set) var household: String?
    /// The core's refusal, said as it says it, when loading failed.
    private(set) var refusal: String?
    /// The six digits the other phone's question shows too ("481 205").
    private(set) var confirmation: String?
    @ObservationIgnored private var receiver: NearReceiver
    @ObservationIgnored private var task: Task<Void, Never>?

    /// Joining as a family screen rather than a person's phone.
    let asScreen: Bool

    init(asScreen: Bool = false) {
        self.asScreen = asScreen
        receiver = NearReceiver()
    }

    /// Listens, with a fresh code after a failure (each code's secret is used once).
    func start(store: HomeStore) {
        task?.cancel()
        if case .failed = state {
            receiver.stop()
            code = nil
            receiver = NearReceiver()
        }
        state = .showing
        refusal = nil
        confirmation = nil
        let receiver = receiver
        task = Task { [weak self, asScreen] in
            do {
                let code = try await receiver.start()
                self?.code = code
                let hello = try await NearConversation.hello(code: code, store: store)
                let link = try await receiver.connect(wait: .seconds(600))
                defer { link.close() }
                let result = try await NearConversation.join(link: link, hello: hello, code: code, core: StoreNearCore(store: store, asScreen: asScreen)) { s in
                    if case .askingOther(let d?) = s { self?.confirmation = d }
                    self?.state = .working(s)
                }
                // Refresh only after photos finish transferring so the receiving view isn't torn down mid-transfer.
                await store.refresh()
                // Someone's iPad that chose "Make this a family screen": apply after refresh so setup isn't re-entered.
                if asScreen, store.status?.role != "shared", let me = store.status?.device {
                    _ = try? await store.change { try await $0.setDeviceSettings(me, DeviceSettingsChange(familyScreen: true)) }
                }
                self?.household = store.household?.name
                Haptics.success()
                self?.state = .arrived(result)
            } catch let f as NearFailure {
                if !Task.isCancelled { self?.state = .failed(f) }
            } catch let r as CoreRefusal {
                self?.refusal = r.words(for: .joining)
                if !Task.isCancelled { self?.state = .failed(.otherSide(self?.refusal ?? NearWords.couldntLoad)) }
            } catch {
                if !Task.isCancelled { self?.state = .failed(.cut(have: 0)) }
            }
        }
    }

    func stop() {
        task?.cancel()
        receiver.stop()
    }

    /// Whether the link's way in shows under the code: not while the household is coming in or has come.
    var offersALink: Bool {
        switch state {
        case .showing, .failed: true
        case .working, .arrived: false
        }
    }
}

/// The code as a QR code, with the same as text under it (to type or paste where there's no camera).
struct NearCodeView: View {
    let code: NearCode
    @State private var asText = false
    @State private var copied = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            if let image = InviteCodeSheet.code(code.text) {
                Image(uiImage: image)
                    .interpolation(.none)
                    .resizable()
                    .scaledToFit()
                    .padding(Space.s)
                    .background(Color.white, in: RoundedRectangle(cornerRadius: 16))
                    .frame(maxWidth: 240)
                    .frame(maxWidth: .infinity)
                    .accessibilityLabel(NearWords.ownCodeLabel())
                    .coveredWhenAway()
            }
            if asText {
                Text(code.text).font(.system(.footnote, design: .monospaced)).foregroundStyle(Palette.ink)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity)
                Button(copied ? "Copied" : "Copy the code") {
                    // This phone only, and gone after a minute: the code lets someone pass for this phone.
                    UIPasteboard.general.setItems([[UTType.plainText.identifier: code.text]],
                                                  options: [.localOnly: true, .expirationDate: Date.now.addingTimeInterval(60)])
                    copied = true
                }
                .borderedCapsule()
                .frame(maxWidth: .infinity)
            } else {
                Button("Can't scan? Show it as text") { asText = true }.plainWords().frame(maxWidth: .infinity)
            }
        }
    }
}

/// "Hold your phones together" on the new phone (or on one waiting for a copy): the code, and what happens to it.
struct NearReceivePanel: View {
    @Bindable var near: NearReceiving
    /// Refilling a phone that already belongs (waiting for a copy), rather than joining.
    var refill = false
    /// The household is here.
    let arrived: (NearJoinResult) -> Void
    @Environment(HomeStore.self) private var store

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            switch near.state {
            case .showing:
                Text(NearWords.holdTogether).hfText(.display).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                Text(refill ? NearWords.refillLine : NearWords.holdTogetherLine)
                    .hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                if let code = near.code {
                    NearCodeView(code: code).padding(.top, Space.s)
                } else {
                    ProgressView().tint(Palette.ink).frame(maxWidth: .infinity).padding(.vertical, Space.l)
                }
            case .working(let s):
                Text(SetupWords.bringingIn(store.household?.name)).hfText(.display).foregroundStyle(Palette.ink)
                    .fixedSize(horizontal: false, vertical: true).accessibilityAddTraits(.isHeader)
                switch s {
                case .askingOther(_):
                    // The digits stay, large, until the other phone's person has answered: they're what to check.
                    Text(NearWords.askingOther).hfText(.body).foregroundStyle(Palette.ink2)
                    if let digits = near.confirmation {
                        ConfirmationDigits(digits: digits, line: NearWords.checkTheyMatch, large: true).padding(.vertical, Space.l)
                    }
                    ProgressView().tint(Palette.ink)
                case .copy(let have, let total):
                    NearProgressBar(have: have, total: total)
                    Text(NearWords.keepClose).hfText(.body).foregroundStyle(Palette.ink2)
                case .loading:
                    NearProgressBar(have: 1, total: 1)
                    Text(NearWords.keepClose).hfText(.body).foregroundStyle(Palette.ink2)
                case .photos(let done, let of):
                    NearProgressBar(have: done, total: max(of, 1))
                    Text(NearWords.photosComing(done, of: of)).hfText(.body).foregroundStyle(Palette.ink2)
                }
            case .arrived(let result):
                if case .refilled = result {
                    Text(NearWords.upToDate).hfText(.display).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                } else {
                    Text(NearWords.arrived(near.household)).hfText(.display).foregroundStyle(Palette.ink)
                        .fixedSize(horizontal: false, vertical: true).accessibilityAddTraits(.isHeader)
                }
                if result.photosOwed > 0 {
                    // Joined, but the photos stopped: said, and left to Phones and iPads to bring the rest.
                    Text(NearWords.photosLeft(result.photosOwed)).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                }
                Button(result.isRefill ? "Done" : "Next") { arrived(result) }.buttonStyle(.main).padding(.top, Space.s)
            case .failed(let f):
                Text(NearWords.holdTogether).hfText(.display).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                FailedLine(text: f.words)
                Button("Try again") { near.start(store: store) }.buttonStyle(.main)
            }
        }
        .animation(.easeInOut(duration: 0.25), value: near.state)
    }
}

/// The six digits, the same on both phones while the member phone's person decides.
struct ConfirmationDigits: View {
    let digits: String
    let line: String
    var large = false

    var body: some View {
        VStack(spacing: Space.xxs) {
            Text(line).hfText(.small).foregroundStyle(Palette.ink2).multilineTextAlignment(.center)
            Text(digits).font(.system(size: large ? 52 : 34, weight: .semibold, design: .rounded)).monospacedDigit()
                .foregroundStyle(Palette.ink).minimumScaleFactor(0.6).lineLimit(1)
                .accessibilityLabel(digits.map(String.init).joined(separator: " "))
        }
        .frame(maxWidth: .infinity)
        .padding(.top, Space.xs)
    }
}

/// The bar, with what it's at in words for VoiceOver.
struct NearProgressBar: View {
    let have: Int
    let total: Int

    var body: some View {
        let fraction = total > 0 ? Double(have) / Double(total) : 0
        ProgressView(value: fraction)
            .tint(Palette.ink)
            .animation(.linear(duration: 0.15), value: fraction)
            .accessibilityValue("\(Int(fraction * 100)) percent")
    }
}

// MARK: The phone that belongs

/// "They're here with me" and "Set up a new phone of mine": scan the other phone's code (or type it), say yes, and
/// the household goes across.
struct NearSendSheet: View {
    enum Purpose { case someoneHere, myNewPhone }
    let purpose: Purpose
    /// An adult's phone (a child's device, from Invite someone's "A child's device").
    var adult = true
    /// When true (from Invite someone → A child's device → They're here with me), offer only children.
    var childrenOnly = false
    /// Send a link instead (from Invite someone).
    var sendALink: (() -> Void)?
    let done: () -> Void

    @Environment(HomeStore.self) private var store
    @State private var step: Step = .code
    @State private var typed = ""
    @State private var scanning = false
    @State private var answer: CheckedContinuation<Bool, Never>?
    @State private var admittedOnce = false
    @State private var photosStarted = false
    @State private var confirmation: String?
    @State private var refilled = false
    @State private var task: Task<Void, Never>?
    /// "Whose is this?": someone here, or the household's, shared.
    @State private var whose: NearWhose?
    @State private var sharedName = NearWords.sharedNames[0]
    @State private var newDevice: RowID?
    @State private var settingCode = false
    @State private var codeWasSet = false

    enum Step: Equatable {
        case code
        case working(NearAdmitStage)
        case sent
        case failed(String, NearFailure?)
    }

    /// "the Riveras' home", or "your home".
    private var home: String { store.household?.name.map { "\(SetupWords.possessive(SetupWords.midSentence($0))) home" } ?? "your home" }

    private var sentHeading: String {
        if purpose == .myNewPhone { return "Your new device has \(home)." }
        if case .shared(let name) = whose {
            let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
            return "\(trimmed.isEmpty ? "The shared screen" : trimmed) has \(home)."
        }
        return "Their device has \(home)."
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.s) {
                    switch step {
                    case .code: codeStep
                    case .working(let s): working(s)
                    case .sent where refilled:
                        Text(NearWords.refilled).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                        Button("Done", action: done).buttonStyle(.main).padding(.top, Space.l)
                    case .sent:
                        Text(sentHeading)
                            .hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                        if purpose == .myNewPhone {
                            Text("Once it's working, remove this \(UIDevice.current.model) from Settings on the new one, if you're not keeping it.")
                                .hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                        }
                        if case .shared = whose, newDevice != nil {
                            if codeWasSet {
                                Label("Grown-ups' code set.", systemImage: "checkmark.circle.fill")
                                    .hfText(.body).foregroundStyle(Palette.ink)
                                    .padding(.top, Space.s)
                            } else {
                                Text("Set a 4-digit grown-ups' code so taking back a star or marking a reward given works on this screen.")
                                    .hfText(.body).foregroundStyle(Palette.ink2)
                                    .fixedSize(horizontal: false, vertical: true)
                                    .padding(.top, Space.xs)
                                Button("Set a grown-ups' code") { settingCode = true }
                                    .borderedCapsule()
                                    .padding(.top, Space.xs)
                            }
                        }
                        Button("Done", action: done).buttonStyle(.main).padding(.top, Space.l)
                    case .failed(let words, let f):
                        Text(title).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                        FailedLine(text: words)
                        Button("Scan again") { step = .code; typed = "" }.buttonStyle(.main).padding(.top, Space.s)
                        if let sendALink, f == .notFound { SkipButton("Send a link instead", action: sendALink) }
                    }
                }
                .sideMargins()
                .padding(.top, Space.l)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .sheetBackground()
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { task?.cancel(); answer?.resume(returning: false); answer = nil; done() } } }
            .fullScreenCover(isPresented: $scanning) {
                NavigationStack {
                    QRScanner(found: { text in scanning = false; use(text) }, accepts: { NearCode($0) != nil })
                        .ignoresSafeArea()
                        .navigationTitle("Scan their code")
                        .navigationBarTitleDisplayMode(.inline)
                        .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { scanning = false } } }
                }
            }
            .sheet(isPresented: $settingCode) {
                CodeSheet { code in
                    settingCode = false
                    if let code, let device = newDevice {
                        Task {
                            if (try? await store.change { try await $0.setScreenCode(device, code: code) }) != nil {
                                Haptics.success()
                                codeWasSet = true
                            }
                        }
                    }
                }
            }
        }
        .interactiveDismissDisabled(isWorking)
    }

    private var isWorking: Bool { if case .working = step { true } else { false } }

    private var title: String { purpose == .myNewPhone ? "Set up a new device of mine" : "Add a device side by side" }

    @ViewBuilder
    private func working(_ s: NearAdmitStage) -> some View {
        switch s {
        case .admitted:
            Text(SetupWords.bringingIn(store.household?.name)).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
            NearProgressBar(have: 0, total: 1).padding(.vertical, Space.s)
        case .finding:
            Text(title).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
            Text("Looking for the other device…").hfText(.body).foregroundStyle(Palette.ink2)
            ProgressView().tint(Palette.ink)
        case .asking(let name, let belongs):
            SheetWords(heading: belongs ? NearWords.refillQuestion(name) : NearWords.addQuestion(name, to: store.household?.name)) {
                if let digits = confirmation {
                    Text(NearWords.checkShows(digits)).hfText(.lead).foregroundStyle(Palette.ink)
                }
                if belongs {
                    Text("It's already one of your home's devices: this brings it up to date.").hfText(.body).foregroundStyle(Palette.ink2)
                } else {
                    whosePicker
                }
            } main: {
                Button(belongs ? "Bring it up to date" : NearWords.add) { answer?.resume(returning: true); answer = nil }
                    .buttonStyle(.main)
                    .disabled(!belongs && !whoseReady)
            } quiet: {
                Button(NearWords.notNow) { answer?.resume(returning: false); answer = nil }.borderedCapsule()
            }
            .padding(.horizontal, -Space.margin)
            .padding(.top, -Space.l)
        case .copy(let have, let total):
            Text(SetupWords.bringingIn(store.household?.name)).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
            NearProgressBar(have: have, total: total).padding(.vertical, Space.s)
            Text(NearWords.keepClose).hfText(.body).foregroundStyle(Palette.ink2)
        case .photos(let done, let of):
            Text(SetupWords.bringingIn(store.household?.name)).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
            NearProgressBar(have: done, total: max(of, 1)).padding(.vertical, Space.s)
            Text(NearWords.photosComing(done, of: of)).hfText(.body).foregroundStyle(Palette.ink2)
        }
    }

    private var whoseReady: Bool {
        switch whose {
        case .person: true
        case .shared(let name): !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        case nil: false
        }
    }

    /// "Whose is this?": the household's people (filtered to children when inviting a child's device), and the household's own, shared, with its name.
    @ViewBuilder
    private var whosePicker: some View {
        let candidates = NearWhosePicker.people(from: store.lists.people, childrenOnly: childrenOnly)
        Text("Whose is this?").hfText(.heading).foregroundStyle(Palette.ink).padding(.top, Space.s)
        FlowLayout(spacing: Space.xs) {
            ForEach(candidates) { p in
                let pick = NearWhose.person(p.id, adult: NearWhosePicker.isAdult(p), name: p.name)
                Chip(label: p.name, on: whose == pick) { whose = pick }
            }
            if !childrenOnly {
                Chip(label: "The household's, shared", on: { if case .shared = whose { return true } else { return false } }()) {
                    whose = .shared(name: sharedName)
                }
            }
        }
        if case .shared = whose {
            Text("Its name").hfText(.small).foregroundStyle(Palette.ink2).padding(.top, Space.xs)
            FlowLayout(spacing: Space.xs) {
                ForEach(NearWords.sharedNames, id: \.self) { n in
                    Chip(label: n, on: sharedName == n) { sharedName = n; whose = .shared(name: n) }
                }
            }
            TextField("Or type a name", text: $sharedName, prompt: FieldPrompt.of("Or type a name"))
                .font(.hf(.item))
                .padding(Space.s)
                .background(Palette.row, in: RoundedRectangle(cornerRadius: 12))
                .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Palette.hairline))
                .onChange(of: sharedName) { _, v in
                    if case .shared = whose { whose = .shared(name: v) }
                }
            Text("Shared by the household: it ticks chores, adds to lists and says who did a to-do. Anything more needs a grown-up's code or a phone.")
                .hfText(.small).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
        } else if case .person(_, let grown, _) = whose {
            Text(grown ? "It'll be a grown-up's, able to do everything you can." : "It'll be a child's.").hfText(.small).foregroundStyle(Palette.ink2)
        }
    }

    @ViewBuilder
    private var codeStep: some View {
        SheetWords(heading: title) {
            Text(purpose == .myNewPhone
                 ? "On your new device, open Homefellow and tap I have an invite. Then scan the code it shows."
                 : "On their device, open Homefellow and tap I have an invite, or Make this a family screen on an iPad. Then scan the code it shows.")
                .hfText(.body).foregroundStyle(Palette.ink2)
        } main: {
            Button("Scan the code") {
                if DataScannerViewController.isSupported { scanning = true }
            }
            .buttonStyle(.main)
            .disabled(!DataScannerViewController.isSupported)
        } quiet: {
            if !DataScannerViewController.isSupported {
                Text("This \(UIDevice.current.model) can't scan a code here: type or paste the code instead.").hfText(.small).foregroundStyle(Palette.ink2)
            }
        }
        .padding(.horizontal, -Space.margin)
        .padding(.top, -Space.l)
        VStack(alignment: .leading, spacing: Space.xs) {
            Text("Or type the code shown under it").hfText(.small).foregroundStyle(Palette.ink2)
            TextField("hfnear2:…", text: $typed, prompt: FieldPrompt.of("hfnear2:…"), axis: .vertical)
                .font(.system(.body, design: .monospaced))
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .padding(Space.s)
                .background(Palette.row, in: RoundedRectangle(cornerRadius: 12))
                .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Palette.hairline))
                .onSubmit { use(typed) }
            HStack {
                PasteButton(payloadType: String.self) { texts in if let t = texts.first { Task { @MainActor in typed = t; use(t) } } }
                    .buttonBorderShape(.capsule).tint(Palette.ink)
                Spacer()
                SkipButton("Go") { use(typed) }.fixedSize().disabled(NearCode(typed) == nil)
            }
            if !typed.trimmed.isEmpty, NearCode(typed) == nil {
                Text("That isn't a Homefellow phone's code.").hfText(.small).foregroundStyle(Palette.error)
            }
        }
        .padding(.top, Space.l)
        if let sendALink {
            SkipButton("Send a link instead", action: sendALink).padding(.top, Space.l)
        }
    }

    private func use(_ text: String) {
        guard let code = NearCode(text) else { return }
        step = .working(.finding)
        task = Task { await run(code) }
    }

    private func run(_ code: NearCode) async {
        do {
            let link = try await NearSender(code: code).connect()
            defer { link.close() }
            if purpose == .myNewPhone, let me = store.me { whose = .person(me, adult: true, name: store.entity(me)?.name) }
            try await NearConversation.admit(link: link, code: code, adult: adult, core: StoreNearCore(store: store), ask: { check in
                newDevice = check.device
                return await withCheckedContinuation { c in answer = c }
            }, whose: { whose }, confirmed: { confirmation = NearWords.digits($0) }, stage: { s in
                if case .admitted = s { admittedOnce = true }
                if case .asking(_, let belongs) = s { refilled = belongs }
                if case .photos = s { admittedOnce = false; photosStarted = true }
                step = .working(s)
            })
            Haptics.success()
            // The household's, shared: said for every device, with its name and the family-screen layout on.
            if case .shared(let name) = whose, let newDevice {
                let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
                _ = try? await store.change { try await $0.setDeviceSettings(newDevice, DeviceSettingsChange(shared: true, name: trimmed.isEmpty ? nil : trimmed, familyScreen: true)) }
            }
            await store.noteChanged()
            step = .sent
        } catch NearAdmitOutcome.notAdded(.declined) {
            done()
        } catch NearAdmitOutcome.notAdded(let f) {
            step = .failed(f.words, f)
        } catch NearAdmitOutcome.cancelled {
            step = .failed(NearWords.stoppedAfterAdmitting, nil)
        } catch NearAdmitOutcome.joinedWithoutAll {
            step = .failed(NearWords.joinedWithoutAll, nil)
        } catch let f as NearFailure {
            // Before anything was asked of the person: finding the phone, or its handshake.
            step = .failed(f.words, f)
        } catch let r as CoreRefusal {
            step = .failed(r.words(for: .saving) ?? NearWords.notAddable, nil)
        } catch {
            step = .failed(admittedOnce ? NearWords.stoppedAfterAdmitting : NearFailure.cut(have: 0).words, nil)
        }
        admittedOnce = false
        photosStarted = false
    }
}
