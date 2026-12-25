import AppKit
import SwiftUI
import UniformTypeIdentifiers

// docs/app.md section 21, "Recovering", on a Mac: "Enter your recovery code", and on one card "Your 24 words" with
// Paste for all 24 at once and 24 numbered fields in three columns filled downwards (1 to 8, 9 to 16, 17 to 24), so
// the whole code is in view at once; the word list's suggestions under the field
// being filled (Tab or a click takes one); a word that isn't on the list is underlined in error red once the next
// field is reached; Recover (the sun) waits for all 24 and, pressed with a wrong word, goes to it instead of sending.
// "Attach a backup file (optional)" brings a backup in with the same words right after. Then "Bringing in your
// home…" and "Which one are you?". When the household's key followed the person through iCloud Keychain, it asks
// first: "Bring back the Riveras?" and "Is this Mac a grown-up's?", with "Enter the 24 words instead". Refused, one
// honest sentence with Try other words and I have an invite. The words are hidden from screenshots
// and screen sharing while they show.

struct MacRecoverView: View {
    let store: HomeStore
    @Bindable var model: MacSetupModel
    var back: (() -> Void)?

    @State private var words = Array(repeating: "", count: 24)
    @State private var left: Set<Int> = []
    @FocusState private var focus: Int?
    @State private var working = false
    @State private var failure: String?
    @State private var attachedBackup: URL?
    @State private var attachedBackupName: String?
    /// Boxes Recover pointed to: marked even while being corrected, until their word changes.
    @State private var flagged: Set<Int> = []
    @State private var kept: [KeptHousehold] = []
    @State private var chosenKept: KeptHousehold?
    @State private var typingWords = false
    @State private var notAGrownUp = false

    private var refused: Bool { store.phase == .recovering(refused: true) }
    private var admitted: Bool { store.phase == .recovering(refused: false) }
    private var complete: Bool { words.allSatisfy { !$0.trimmed.isEmpty } }
    private var keptKey: KeptHousehold? { chosenKept ?? (kept.count == 1 ? kept[0] : nil) }
    private var showsKept: Bool { !kept.isEmpty && !typingWords && !refused && !working && !admitted }

    /// While the household comes in, once the words (or a kept key) were taken.
    private var bringingIn: Bool { (working || admitted) && !refused }

    /// The page's name: the code's own, what a kept key asks, or the household coming in.
    private var title: String {
        if bringingIn { return SetupWords.bringingIn(nil) }
        guard showsKept else { return "Enter your recovery code" }
        return keptKey.map { NearWords.bringBack($0.name) } ?? NearWords.keptKeyFound
    }

    /// Whether the page has anything to ask at its foot: not while a kept key is asked about (its answers are on
    /// the page), nor while the household comes in. Without, there's no strip, and so no rule over an empty one.
    private var hasStrip: Bool { !showsKept && !bringingIn }

    private var line: String? {
        guard showsKept else { return nil }
        return keptKey == nil ? NearWords.whichHome : NearWords.keptKeyLine
    }

    var body: some View {
        MacSetupWindow {
            let wayBack = working || admitted || refused ? nil : back
            if hasStrip {
                MacSetupPage(back: wayBack, title: title, line: line) { page } strip: { strip }
            } else {
                MacSetupPage(back: wayBack, title: title, line: line) { page } strip: { EmptyView() }
            }
        }
        .macHiddenFromCapture()
        .task { kept = (try? await store.read { try await $0.keptHouseholds() }) ?? [] }
        .onChange(of: focus) { old, _ in if let old { left.insert(old) } }
        .onDisappear { if let url = attachedBackup { try? FileManager.default.removeItem(at: url) } }
        .onChange(of: store.phase) { _, phase in
            // A recovery checked later (by keeping in step) lands on the same question as one checked at once.
            if phase == .member, !working {
                MacSetupModel.recovered(store: store)
                model.joinResume = .which
                model.stage = .join
            }
        }
    }

    /// What the page holds under its name.
    private var page: some View {
        VStack(alignment: .leading, spacing: MacSpace.m) {
            if showsKept {
                keptKeyPanel
            } else if refused {
                MacSetupLine(text: RecoverRules.refused)
            } else if bringingIn {
                // The page is named for it; a bar under the name, as joining's has.
                ProgressView().progressViewStyle(.linear).tint(MacPalette.controlOn).frame(maxWidth: 320)
                    .accessibilityLabel(SetupWords.bringingIn(nil))
            } else {
                codeCard
                backupAttachRow
            }
        }
    }

    // MARK: The 24 fields

    /// How the 24 stand: three columns of eight, filled downwards, so the whole code is in view at once.
    static let columns = 3
    static var rows: Int { 24 / columns }

    /// The code's card: its name with Paste at its trailing end, over the 24 fields.
    private var codeCard: some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            HStack(spacing: MacSpace.s) {
                Text("Your 24 words").macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                Spacer(minLength: MacSpace.xs)
                Button("Paste") { pasteAll() }.buttonStyle(.macPush).help("Fills all 24 from what was copied")
            }
            fields
        }
        .macSetupCard()
    }

    private var fields: some View {
        HStack(alignment: .top, spacing: MacSpace.s) {
            ForEach(0..<Self.columns, id: \.self) { c in
                VStack(spacing: MacSpace.xs) {
                    ForEach(c * Self.rows..<(c + 1) * Self.rows, id: \.self) { i in field(i) }
                }
            }
        }
    }

    private func field(_ i: Int) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: MacSpace.xs) {
                Text("\(i + 1)").macText(.body).monospacedDigit().foregroundStyle(MacPalette.ink2).frame(minWidth: 22, alignment: .trailing)
                TextField("", text: Binding(get: { words[i] }, set: { typed in
                    let (spread, next) = RecoverRules.spread(typed, at: i, into: words)
                    for j in spread.indices where spread[j] != words[j] { flagged.remove(j); words[j] = spread[j] }
                    if let next, next != i { focus = next }
                }))
                .textFieldStyle(.plain)
                .font(.mac(.item))
                .autocorrectionDisabled()
                .focused($focus, equals: i)
                .onSubmit { take(i) }
                .underline(isUnknown(i), color: MacPalette.error)
                .foregroundStyle(isUnknown(i) ? MacPalette.error : MacPalette.ink)
                .accessibilityLabel("Word \(i + 1)")
            }
            .padding(.horizontal, MacSpace.xs)
            .frame(minHeight: 30)
            // The field's own box at a word's size: its edge deepens while it's typed in, red for a word that isn't one.
            .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(MacPalette.row))
            .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous)
                .strokeBorder(isUnknown(i) ? MacPalette.error : MacPalette.ink.opacity(focus == i ? MacFieldBox.typingEdge : MacFieldBox.edge),
                              lineWidth: focus == i ? 1.5 : 1))
            .contentShape(Rectangle())
            .onTapGesture { focus = i }
            if isUnknown(i) {
                Text("Not a word from the list").macText(.small).foregroundStyle(MacPalette.error)
            } else if focus == i {
                // The list's suggestions for what's typed: a click fills the field and moves on.
                let s = RecoverRules.suggestions(words[i])
                if !s.isEmpty, s != [words[i].trimmed.lowercased()] {
                    MacFlowLayout(spacing: MacSpace.xxs) {
                        ForEach(s, id: \.self) { w in
                            Button { words[i] = w; focus = i == 23 ? nil : i + 1 } label: {
                                Text(w)
                                    .macText(.small)
                                    .foregroundStyle(MacPalette.ink)
                                    .padding(.horizontal, MacSpace.xs)
                                    .padding(.vertical, 2)
                                    .background(Capsule().fill(MacPalette.sunPale))
                            }
                            .buttonStyle(.macTileHover(.capsule))
                        }
                    }
                }
            }
        }
    }

    /// Return in a field: the only suggestion fills it; then on to the next.
    private func take(_ i: Int) {
        let s = RecoverRules.suggestions(words[i])
        if s.count == 1 { words[i] = s[0] }
        focus = i == 23 ? nil : i + 1
    }

    private func isUnknown(_ i: Int) -> Bool {
        let w = words[i].trimmed
        return (flagged.contains(i) || (left.contains(i) && focus != i)) && !w.isEmpty && !RecoveryWords.known.contains(w)
    }

    /// Paste: all 24 from what was copied, numbers and punctuation left out.
    private func pasteAll() {
        guard let text = NSPasteboard.general.string(forType: .string) else { return }
        let pasted = SetupWords.pastedWords(text)
        for (i, w) in pasted.prefix(24).enumerated() { words[i] = w }
        left = Set(0..<min(24, pasted.count))
    }

    // MARK: The strip

    @ViewBuilder
    private var strip: some View {
        if refused {
            HStack(spacing: MacSpace.s) {
                Button("Try other words") { Task { await abandon(join: false) } }.buttonStyle(.macPrimary)
                Button("I have an invite") { Task { await abandon(join: true) } }.buttonStyle(.macPush)
            }
        } else {
            if let failure { MacSetupLine(text: failure, failed: !MacSetupLine.isWait(failure)) }
            Button("Recover") {
                focus = nil
                left = Set(0..<24)
                // Not until every box holds a word from the list: the first that doesn't is shown instead.
                let wrong = RecoverRules.notOnTheList(words)
                if let first = wrong.first {
                    flagged = Set(wrong)
                    focus = first
                    return
                }
                Task { await recover() }
            }
            .buttonStyle(.macPrimary)
            .keyboardShortcut(.defaultAction)
            .disabled(!complete)
        }
    }

    // MARK: A kept key

    @ViewBuilder
    private var keptKeyPanel: some View {
        if keptKey != nil {
            Text(NearWords.keptKeyGrownUp).macText(.lead).foregroundStyle(MacPalette.ink)
            if notAGrownUp {
                Text(NearWords.keptKeyChild).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            } else {
                HStack(spacing: MacSpace.xs) {
                    MacTapChoice(title: "Yes") { Task { await recoverWithKeptKey() } }
                    MacTapChoice(title: "No") { notAGrownUp = true }
                }
            }
            if let failure { MacSetupLine(text: failure, failed: !MacSetupLine.isWait(failure)) }
        } else {
            MacRowsCard {
                ForEach(kept, id: \.household) { k in
                    Button { chosenKept = k } label: {
                        HStack {
                            Text(NearWords.keptLabel(k, among: kept)).macText(.item).foregroundStyle(MacPalette.ink).multilineTextAlignment(.leading)
                            Spacer()
                            Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover)
                    .macRow()
                }
            }
        }
        Button(NearWords.useWordsInstead) { typingWords = true }.buttonStyle(.macPush)
        backupAttachRow
    }

    @ViewBuilder
    private var backupAttachRow: some View {
        if let name = attachedBackupName {
            HStack(spacing: MacSpace.xs) {
                Image(systemName: "doc.fill").foregroundStyle(MacPalette.ink2)
                Text(name).macText(.small).foregroundStyle(MacPalette.ink).lineLimit(1)
                Spacer()
                Button("Remove") {
                    if let url = attachedBackup { try? FileManager.default.removeItem(at: url) }
                    attachedBackup = nil
                    attachedBackupName = nil
                }
                .buttonStyle(.macPush)
            }
            .padding(.leading, MacSpace.s)
            .padding(.trailing, MacSpace.xs)
            .padding(.vertical, MacSpace.xs)
            .macCard(radius: MacModal.cardRadius)
        } else {
            Button("Attach a backup file (optional)") { pickBackup() }.buttonStyle(.macPush)
        }
    }

    private func pickBackup() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [UTType(filenameExtension: "hfbackup") ?? .data]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.begin { response in
            guard response == .OK, let source = panel.url else { return }
            Task { @MainActor in
                let dest = FileManager.default.temporaryDirectory.appendingPathComponent("recover-\(UUID().uuidString).hfbackup")
                do {
                    try FileManager.default.copyItem(at: source, to: dest)
                    if let previous = attachedBackup { try? FileManager.default.removeItem(at: previous) }
                    attachedBackup = dest
                    attachedBackupName = source.lastPathComponent
                    failure = nil
                } catch {
                    failure = "Couldn't open that backup file."
                }
            }
        }
    }

    // MARK: Recovering

    private func recoverWithKeptKey() async {
        guard let keptKey, let mailbox = AppleChannel.current.independent?.mailbox ?? keptKey.mailbox ?? SetupApply.mailbox else {
            failure = RecoverRules.needsConnection
            return
        }
        working = true
        failure = nil
        do {
            _ = try await store.read { try await $0.recoverWithKeptKey(mailbox: mailbox, household: keptKey.household, person: nil, newName: nil, deviceName: "Mac", adultsDevice: true, deviceType: PlatformDevice.coreDeviceType) }
            await bringInBackup(words: nil)
            MacSetupModel.recovered(store: store)
            model.joinResume = .which
            model.stage = .join
            await store.noteChanged()
        } catch {
            await refusedOrNot(error)
        }
    }

    private func recover() async {
        guard complete else { return }
        guard let mailbox = SetupApply.mailbox else {
            failure = RecoverRules.needsConnection
            return
        }
        working = true
        failure = nil
        let text = words.map(\.trimmed).joined(separator: " ")
        do {
            _ = try await store.read { try await $0.recover(mailbox: mailbox, words: text, deviceName: "Mac", deviceType: PlatformDevice.coreDeviceType) }
            await bringInBackup(words: text)
            MacSetupModel.recovered(store: store)
            model.joinResume = .which
            model.stage = .join
            await store.noteChanged()
        } catch {
            await refusedOrNot(error)
        }
    }

    private func bringInBackup(words: String?) async {
        guard let backup = attachedBackup else { return }
        _ = try? await store.read { try await $0.loadBackup(path: backup, words: words) }
        try? FileManager.default.removeItem(at: backup)
        attachedBackup = nil
        attachedBackupName = nil
    }

    private func refusedOrNot(_ error: Error) async {
        await store.refresh()
        working = false
        if case .recovering = store.phase { return }
        await MacSetupModel.leaveNothingBehind(store)
        failure = MacWords.failure(error, doing: .recovering)
    }

    /// Gives up a refused recovery: the Mac is as new, for other words or an invite.
    private func abandon(join: Bool) async {
        try? await store.read { try await $0.abandonRecovery() }
        store.finishSetup()
        await store.refresh()
        working = false
        model.stage = join ? .join : .recover
    }
}

extension View {
    /// The window this view is in is left out of screenshots, screen recordings and screen sharing while it shows
    /// (the 24 words); put back as it was when it goes.
    func macHiddenFromCapture() -> some View { background(MacCaptureShield()) }
}

private struct MacCaptureShield: NSViewRepresentable {
    final class Shield: NSView {
        private weak var shielded: NSWindow?
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let window {
                shielded = window
                window.sharingType = .none
            }
        }
        override func viewWillMove(toWindow newWindow: NSWindow?) {
            if newWindow == nil { shielded?.sharingType = .readOnly }
            super.viewWillMove(toWindow: newWindow)
        }
    }
    func makeNSView(context: Context) -> NSView { Shield() }
    func updateNSView(_ nsView: NSView, context: Context) {}
}
