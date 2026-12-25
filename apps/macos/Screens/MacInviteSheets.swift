import AppKit
import SwiftUI

// docs/app.md section 5, "Inviting the other parent", and Settings' Invite someone (section 20), on a Mac: "Invite
// Jo" when there's exactly one other grown-up, otherwise "Invite someone"; "Send Jo a link. It works once, for a
// day."; what a grown-up will be able to do; Send a link (the Mac's share menu, with "Join the Riveras on
// Homefellow" and the link); They're here with me (side by side); Show a code to scan (the code large, with Done);
// Later. Inviting needs a connection, and says so at its button. While it's open, a device that joins replaces it
// with "Jo's iPhone joined.". And the side-by-side add from the device that belongs (SideBySideViews.swift): the new
// device's code pasted (a Mac has no camera), "Add a new iPhone to the Riveras?" with the digits to check, Whose is
// this?, then the home goes across with a thin track.

/// The invite itself, in setup's panel and in Settings' Invite someone.
struct MacInviteContent: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    /// A grown-up's phone, or a child's device.
    let adult: Bool
    /// The link went, Done on the code, or Later.
    let finished: () -> Void

    @State private var link: InviteLink?
    @State private var failure: String?
    @State private var asking = false
    @State private var showingCode = false
    @State private var nearby = false
    @State private var copied = false
    @State private var sharer = MacSharer()
    /// The devices here when the invite opened; one that's new and has said whose it is has joined.
    @State private var devicesAtOpen: Set<String>?
    /// "Sam's iPhone joined.", said in place of the invite once the join arrives.
    @State private var joined: String?

    private var otherGrownUps: [String] { InviteRules.otherGrownUps(store.lists.people, me: store.me) }
    private var words: (heading: String, line: String) { SetupWords.invite(otherGrownUps: otherGrownUps, child: !adult) }

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            if let joined {
                Text(joined).macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                Button("Done", action: finished).buttonStyle(.macPrimary).keyboardShortcut(.defaultAction)
            } else {
                Text(words.heading).macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                Text(words.line).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                if adult {
                    Text(SetupWords.grownUpCan).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                }
                if let failure { MacSetupLine(text: failure, failed: !MacSetupLine.isWait(failure)) }
                if copied { Text("Copied").macText(.body).foregroundStyle(MacPalette.ink2) }
                // Send a link is the one sun; the other ways are option rows under it; Later is quiet words.
                HStack(spacing: MacSpace.m) {
                    Button("Send a link") { Task { await send() } }
                        .buttonStyle(.macPrimary)
                        .disabled(asking)
                        .background(MacSharerAnchor(sharer: sharer))
                    Button("Later", action: finished).buttonStyle(.macLink)
                }
                MacRows {
                    MacOptionRow("Show a code to scan", symbol: "qrcode") { Task { if await ready() { showingCode = true } } }
                        .disabled(asking)
                    if !AppleChannel.current.isolated {
                        MacOptionRow("They're here with me", symbol: "person.2") { nearby = true }
                    }
                }
                .overlay(alignment: .top) { MacHairline() }
                .frame(maxWidth: 400)
                .padding(.top, MacSpace.xs)
            }
        }
        .task(id: store.revision) { await lookForTheJoin() }
        .sheet(isPresented: $showingCode) {
            if let link {
                // A grown-up's is named for them when there's one to name; a child's keeps its own line.
                let name = otherGrownUps.count == 1 ? otherGrownUps[0] : nil
                MacInviteCodeSheet(title: adult ? InviteCodeWords.title(name: name) : InviteCodeWords.childsTitle, url: link.url,
                                   line: adult ? InviteCodeWords.line(name: name, household: store.household?.name)
                                       : InviteRules.scanLine(otherGrownUps: otherGrownUps, child: true)) { showingCode = false }
            }
        }
        .sheet(isPresented: $nearby) {
            MacSideBySideAdmitSheet(store: store, router: router, adult: adult, childrenOnly: !adult,
                                    sendALink: { nearby = false; Task { await send() } }, done: { nearby = false })
        }
    }

    /// Send a link: the invite, made the first time it's needed, in the Mac's share menu with its message.
    private func send() async {
        guard await ready(), let link else { return }
        sharer.share([SetupWords.shareMessage(store.household?.name), link.url]) { service in
            // Copied: said, and the invite stays, so the link can be pasted where it's going.
            if service.localizedCaseInsensitiveContains("copy") { copied = true } else { finished() }
        }
    }

    private func lookForTheJoin() async {
        guard joined == nil, let devices = try? await store.read({ try await $0.devices() }) else { return }
        let named = devices.filter { !$0.thisDevice && $0.removedAt == nil && $0.person != nil }
        guard let before = devicesAtOpen else {
            devicesAtOpen = Set(named.map(\.device))
            return
        }
        if let new = named.first(where: { !before.contains($0.device) }) {
            withAnimation(.easeOut(duration: 0.3)) { joined = "\(new.name ?? "A new phone") joined." }
            JoinedNotices.markAnnounced(new.device)
            store.joinedNotice = nil
        }
    }

    /// Makes the invite the first time it's needed; says so in one line when there's no connection.
    private func ready() async -> Bool {
        if link != nil { return true }
        asking = true
        defer { asking = false }
        do {
            let text = try await store.read { [adult] in try await $0.invite(adult: adult) }
            link = InviteLink(invite: text)
            failure = nil
            return true
        } catch {
            failure = InviteRules.inviteFailure(error)
            return false
        }
    }
}

/// Settings' Invite someone: "Who's it for?" first, then the same invite as setup's.
struct MacInviteLinkSheet: View {
    let store: HomeStore
    var router = MacRouter()
    @Environment(\.dismiss) private var dismiss
    @State private var adult: Bool?

    var body: some View {
        // Something to choose, then the invite itself: its × (Escape) leaves at either.
        MacModalSheet("Invite someone", width: 560, close: { dismiss() }) {
            if let adult {
                MacInviteContent(store: store, router: router, adult: adult) { dismiss() }
            } else {
                // The question, the two choices as option rows in one card.
                Text("Who's it for?").macText(.lead).foregroundStyle(MacPalette.ink)
                MacRowsCard {
                    MacOptionRow("A grown-up's phone", symbol: "iphone") { adult = true }
                    MacOptionRow("A child's device", symbol: "ipad") { adult = false }
                }
            }
        }
    }
}

/// "Show a code to scan": the code large in the middle, the line under it, and Done.
/// An invite's code for a phone to scan: named for whose phone it is ("Scan with Jo's phone"), with one line under
/// the code saying what to do.
struct MacInviteCodeSheet: View {
    let title: String
    let url: URL
    let line: String
    let done: () -> Void

    var body: some View {
        MacModalSheet(title, width: 400, escapes: true, close: done) {
            VStack(spacing: MacSpace.m) {
                MacQRCodeView(text: url.absoluteString, size: 260).accessibilityLabel("The invite's code")
                Text(line).macText(.body).foregroundStyle(MacPalette.ink2).multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .frame(maxWidth: .infinity)
        } foot: {
            MacSheetFoot(done: "Done", action: done)
        }
    }
}

// MARK: The Mac's share menu

/// Shows the Mac's share menu from a button, and says which way it went.
@MainActor
final class MacSharer: NSObject, NSSharingServicePickerDelegate {
    weak var anchor: NSView?
    private var chose: ((String) -> Void)?

    func share(_ items: [Any], chose: @escaping (String) -> Void) {
        guard let anchor else { return }
        self.chose = chose
        let picker = NSSharingServicePicker(items: items)
        picker.delegate = self
        picker.show(relativeTo: anchor.bounds, of: anchor, preferredEdge: .minY)
    }

    nonisolated func sharingServicePicker(_ picker: NSSharingServicePicker, didChoose service: NSSharingService?) {
        let title = service?.title ?? ""
        let picked = service != nil
        Task { @MainActor in
            guard picked else { return }
            self.chose?(title)
        }
    }
}

struct MacSharerAnchor: NSViewRepresentable {
    let sharer: MacSharer
    func makeNSView(context: Context) -> NSView {
        let v = NSView()
        sharer.anchor = v
        return v
    }
    func updateNSView(_ nsView: NSView, context: Context) { sharer.anchor = nsView }
}

// MARK: Side by side, from the device that belongs

/// "They're here with me" and "Set up a new device of mine": the other device's code pasted (or typed), say yes,
/// and the household goes across.
struct MacSideBySideAdmitSheet: View {
    enum Purpose { case someoneHere, myNewPhone }

    let store: HomeStore
    @Bindable var router: MacRouter
    var purpose: Purpose = .someoneHere
    /// A grown-up's device (a child's device, from Invite someone's "A child's device").
    var adult = true
    /// From Invite someone, A child's device, They're here with me: only the children are offered.
    var childrenOnly = false
    /// Send a link instead (from Invite someone).
    var sendALink: (() -> Void)?
    var done: (() -> Void)?

    @Environment(\.dismiss) private var dismiss
    enum Step: Equatable {
        case code
        case working(NearAdmitStage)
        case sent
        case failed(String, notFound: Bool)
    }
    @State private var step: Step = .code
    @State private var typed = ""
    @State private var answer: CheckedContinuation<Bool, Never>?
    @State private var confirmation: String?
    @State private var refilled = false
    @State private var admittedOnce = false
    @State private var task: Task<Void, Never>?
    @State private var whose: NearWhose?
    @State private var sharedName = NearWords.sharedNames[0]
    @State private var newDevice: RowID?
    @State private var settingCode = false
    @State private var codeWasSet = false

    private var title: String { purpose == .myNewPhone ? "Set up a new device of mine" : "Add a device side by side" }

    /// The step's own name, in the modal's head.
    private var heading: String {
        switch step {
        case .code, .failed, .working(.finding):
            return title
        case .working(.asking(let name, let belongs)):
            return belongs ? NearWords.refillQuestion(name) : NearWords.addQuestion(name, to: store.household?.name)
        case .working:
            return SetupWords.bringingIn(store.household?.name)
        case .sent:
            return refilled ? NearWords.refilled
                : InviteRules.sentHeading(household: store.household?.name, shared: sharedChosen, mine: purpose == .myNewPhone)
        }
    }

    /// The home is going across: nothing here stops it, so there's no close.
    private var carrying: Bool {
        guard case .working(let s) = step else { return false }
        switch s {
        case .admitted, .copy, .photos: return true
        default: return false
        }
    }

    private var isSent: Bool { if case .sent = step { true } else { false } }

    var body: some View {
        MacModalSheet(heading, width: 520, spacing: MacSpace.s, escapes: isSent, close: { close() }) {
            switch step {
            case .code:
                codeStep
            case .working(let s):
                working(s)
            case .sent where refilled:
                EmptyView()
            case .sent:
                if purpose == .myNewPhone {
                    Text("Once it's working, remove this Mac from Settings on the new one, if you're not keeping it.")
                        .macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                }
                if sharedChosen != nil, newDevice != nil {
                    if codeWasSet {
                        Label("Grown-ups' code set.", systemImage: "checkmark.circle.fill").macText(.body).foregroundStyle(MacPalette.ink)
                    } else {
                        Text("Set a 4-digit grown-ups' code so taking back a star or marking a reward given works on this screen.")
                            .macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                        Button("Set a grown-ups' code") { settingCode = true }.buttonStyle(.macPush)
                    }
                }
            case .failed(let words, _):
                MacSetupLine(text: words)
            }
        } foot: {
            foot
        }
        .closeHidden(carrying)
        .interactiveDismissDisabled(isWorking)
        .sheet(isPresented: $settingCode) {
            MacScreenCodeEntry { code in
                settingCode = false
                if let code, let device = newDevice {
                    Task { if (try? await store.change { try await $0.setScreenCode(device, code: code) }) != nil { codeWasSet = true } }
                }
            }
        }
    }

    /// The modal kit's foot for each step: what's set apart (Send a link instead) leading; Cancel and the sun.
    @ViewBuilder private var foot: some View {
        switch step {
        case .code:
            MacSheetFoot(leading: {
                if let sendALink { Button("Send a link instead", action: sendALink).buttonStyle(.macPush) }
            }, cancel: { close() }, main: {
                ("Go", NearCode(typed.trimmed) != nil, { use(typed) })
            })
        case .working(.finding):
            MacSheetFoot(cancel: { close() }) { nil }
        case .working(.asking(_, let belongs)):
            MacSheetFoot(cancelTitle: NearWords.notNow, cancel: { answer?.resume(returning: false); answer = nil }) {
                (belongs ? "Bring it up to date" : NearWords.add, belongs || purpose == .myNewPhone || whoseReady,
                 { answer?.resume(returning: true); answer = nil })
            }
        case .working:
            EmptyView()
        case .sent:
            MacSheetFoot(done: "Done") { close() }
        case .failed(_, let notFound):
            MacSheetFoot(leading: {
                if let sendALink, notFound { Button("Send a link instead", action: sendALink).buttonStyle(.macPush) }
            }, cancel: { close() }, main: {
                (InviteRules.tryAgain, true, { step = .code; typed = "" })
            })
        }
    }

    private var isWorking: Bool { if case .working = step { true } else { false } }
    private var sharedChosen: String? { if case .shared(let n) = whose { n } else { nil } }

    private func close() {
        task?.cancel()
        answer?.resume(returning: false)
        answer = nil
        if let done { done() } else { dismiss() }
    }

    @FocusState private var typingCode: Bool

    @ViewBuilder
    private var codeStep: some View {
        // A Mac has no camera: the code is pasted from "Can't scan? Show it as text" on the other device.
        Text(purpose == .myNewPhone
             ? "On your new device, open Homefellow and tap I have an invite. Under its code, tap Can't scan? Show it as text."
             : "On their device, open Homefellow and tap I have an invite. Under its code, tap Can't scan? Show it as text.")
            .macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
        VStack(alignment: .leading, spacing: 6) {
            Text("Type the code shown under it").macText(.small).foregroundStyle(MacPalette.ink2)
            HStack(spacing: MacSpace.xs) {
                TextField("", text: $typed, prompt: Text("hfnear2:…").foregroundStyle(MacPalette.ink3))
                    .textFieldStyle(.plain)
                    .font(.system(.body, design: .monospaced))
                    .foregroundStyle(MacPalette.ink)
                    .autocorrectionDisabled()
                    .onSubmit { use(typed) }
                    .accessibilityLabel("Its code")
                    .focused($typingCode)
                    .macFieldBox(typing: typingCode)
                Button("Paste") {
                    if let t = NSPasteboard.general.string(forType: .string) { typed = t.trimmed; use(typed) }
                }
                .buttonStyle(.macPush)
            }
            if !typed.trimmed.isEmpty, NearCode(typed.trimmed) == nil {
                Text(InviteRules.notACode).macText(.small).foregroundStyle(MacPalette.error)
            }
        }
        .padding(.top, MacSpace.xxs)
    }

    @ViewBuilder
    private func working(_ s: NearAdmitStage) -> some View {
        switch s {
        case .finding:
            Text("Looking for the other device…").macText(.body).foregroundStyle(MacPalette.ink2)
        case .asking(_, let belongs):
            if let digits = confirmation {
                Text(NearWords.checkShows(digits)).macText(.lead).foregroundStyle(MacPalette.ink)
            }
            if belongs {
                Text("It's already one of your home's devices: this brings it up to date.").macText(.body).foregroundStyle(MacPalette.ink2)
            } else if purpose != .myNewPhone {
                whosePicker
            }
        case .admitted:
            ProgressView(value: 0).tint(MacPalette.controlOn)
            Text(NearWords.keepClose).macText(.body).foregroundStyle(MacPalette.ink2)
        case .copy(let have, let total):
            ProgressView(value: total > 0 ? Double(have) / Double(total) : 0).tint(MacPalette.controlOn)
            Text(NearWords.keepClose).macText(.body).foregroundStyle(MacPalette.ink2)
        case .photos(let done, let of):
            ProgressView(value: of > 0 ? Double(done) / Double(of) : 1).tint(MacPalette.controlOn)
            Text(NearWords.photosComing(done, of: of)).macText(.body).foregroundStyle(MacPalette.ink2)
        }
    }

    private var whoseReady: Bool {
        switch whose {
        case .person: true
        case .shared(let name): !name.trimmed.isEmpty
        case nil: false
        }
    }

    /// "Whose is this?": the household's people who live here (only the children for a child's device), and the
    /// household's own, shared, with its name.
    @ViewBuilder
    private var whosePicker: some View {
        let candidates = NearWhosePicker.people(from: store.lists.people, childrenOnly: childrenOnly)
        Text("Whose is this?").macText(.heading).foregroundStyle(MacPalette.ink).padding(.top, MacSpace.s)
        MacFlowLayout(spacing: MacSpace.xs) {
            ForEach(candidates) { p in
                let pick = NearWhose.person(p.id, adult: NearWhosePicker.isAdult(p), name: p.name)
                MacTapChoice(title: p.name, chosen: whose == pick) { whose = pick }
            }
            if !childrenOnly {
                MacTapChoice(title: "The household's, shared", chosen: sharedChosen != nil) { whose = .shared(name: sharedName) }
            }
        }
        if sharedChosen != nil {
            Text("Its name").macText(.small).foregroundStyle(MacPalette.ink2).padding(.top, MacSpace.xs)
            MacFlowLayout(spacing: MacSpace.xs) {
                ForEach(NearWords.sharedNames, id: \.self) { n in
                    MacTapChoice(title: n, chosen: sharedName == n) { sharedName = n; whose = .shared(name: n) }
                }
            }
            MacField("Or type a name", text: Binding(get: { sharedName }, set: { sharedName = $0; whose = .shared(name: $0) }))
            Text(InviteRules.sharedLine).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
        } else if case .person(_, let grown, _) = whose {
            Text(InviteRules.whoseLine(adult: grown)).macText(.small).foregroundStyle(MacPalette.ink2)
        }
    }

    private func use(_ text: String) {
        guard let code = NearCode(text.trimmed) else { return }
        step = .working(.finding)
        task = Task { await run(code) }
    }

    private func run(_ code: NearCode) async {
        do {
            let link = try await NearSender(code: code).connect()
            defer { link.close() }
            if purpose == .myNewPhone, let me = store.me { whose = .person(me, adult: true, name: store.entity(me)?.name) }
            try await NearConversation.admit(link: link, code: code, adult: adult, core: StoreNearCore(store: store, asScreen: false), ask: { check in
                newDevice = check.device
                return await withCheckedContinuation { c in answer = c }
            }, whose: { whose }, confirmed: { confirmation = NearWords.digits($0) }, stage: { s in
                if case .admitted = s { admittedOnce = true }
                if case .asking(_, let belongs) = s { refilled = belongs }
                if case .photos = s { admittedOnce = false }
                step = .working(s)
            })
            if let name = sharedChosen, let newDevice {
                let trimmed = name.trimmed
                _ = try? await store.change { try await $0.setDeviceSettings(newDevice, DeviceSettingsChange(shared: true, name: trimmed.isEmpty ? nil : trimmed, familyScreen: true)) }
            }
            await store.noteChanged()
            step = .sent
        } catch {
            // Declined: it closes quietly; the rest are said with Paste the code again.
            if let f = InviteRules.admitFailure(error, admittedOnce: admittedOnce) {
                step = .failed(f.words, notFound: f.notFound)
            } else {
                close()
            }
        }
        admittedOnce = false
    }
}

/// The four-digit grown-ups' code for a shared screen, typed twice.
struct MacScreenCodeEntry: View {
    let done: (String?) -> Void
    @State private var code = ""
    @State private var again = ""
    /// The field being typed in: the first, or the second.
    @FocusState private var typing: Int?

    private var valid: Bool { code.count == 4 && code.allSatisfy(\.isNumber) && code == again }

    var body: some View {
        MacModalSheet("Set a grown-ups' code", width: 360, spacing: MacSpace.s, close: { done(nil) }) {
            SecureField("4 digits", text: $code).textFieldStyle(.plain).font(.mac(.body)).focused($typing, equals: 1)
                .macFieldBox(typing: typing == 1)
            SecureField("Again", text: $again).textFieldStyle(.plain).font(.mac(.body)).focused($typing, equals: 2)
                .macFieldBox(typing: typing == 2)
        } foot: {
            MacSheetFoot(cancel: { done(nil) }) {
                ("Set code", valid, { done(code) })
            }
        }
    }
}
