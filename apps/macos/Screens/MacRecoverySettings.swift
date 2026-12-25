import AppKit
import LocalAuthentication
import SwiftUI
import UniformTypeIdentifiers

// Settings, Keeping it safe, on a Mac (docs/app.md section 20): the Recovery code page and
// Backups. The page opens freely; Touch ID or the login password is asked each time words are shown or made.
// "No recovery code yet" with Make one; or "Your household has a recovery code." with who made it and when, where
// its key is kept, the warning about making a new one, Write down the recovery words, and Make a new code (asked
// first). Words made here and not yet kept are shown first. The words are two numbered columns of twelve, with I've
// kept them safe, Save or print, and Later (not for new words, which must be kept); they're hidden from screenshots
// and screen sharing. Until a code's words are kept a quiet line says so. Then Backups: when the last was
// made, that backups have no photos, Save a backup, and Bring in a backup (its header read first).

struct MacRecoveryCodeTab: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    @State private var words: [String]?
    /// Words made just now must be kept (no Later).
    @State private var fresh = false
    /// What Touch ID or the password was asked for and not given.
    @State private var locked: Asked?
    private enum Asked { case writeDown, make }
    @State private var asking = false
    @State private var making = false
    @State private var failure: String?
    @State private var hasCode = true
    @State private var follows: Bool?
    @State private var otherGrownUpPhones: [String] = []
    /// Who made the code and when, as the core says (`recovery_made`).
    @State private var made: RecoveryMaker?
    @State private var openedOnWords = false

    private var canManage: Bool { !store.cannotChange && !store.isChildsDevice }

    var body: some View {
        Form {
            if RecoveryNudge.shows(store.status), canManage, words == nil {
                Section { Text(RecoveryNudge.banner).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true) }
            }
            // The copy state is shown once, above the Settings window's tabs.
            Section(RecoveryCodeWords.title) {
                if !canManage {
                    Text("A grown-up can do that on their phone.").macText(.small).foregroundStyle(MacPalette.ink2)
                } else if let words {
                    wordsView(words)
                } else if locked != nil {
                    Text(MacAskFirst.locked).macText(.body).foregroundStyle(MacPalette.ink2)
                    Button("Unlock") { Task { if locked == .make { await make() } else { await writeDown() } } }
                } else if hasCode {
                    // A grouped form: the status rows, the words' button trailing the
                    // first; Make a new code alone in its own group below.
                    LabeledContent {
                        Button("\(RecoveryCodeWords.showWords)…") { Task { await writeDown() } }
                    } label: {
                        Label {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(RecoveryCodeWords.hasOne).macText(.item).foregroundStyle(MacPalette.ink)
                                Text(MacRecoveryLines.made(made, zone: store.zone, note: RecoveryMade.note, otherGrownUpPhones: otherGrownUpPhones))
                                    .macText(.body).foregroundStyle(MacPalette.ink2)
                            }
                        } icon: { Image(systemName: "checkmark.shield").foregroundStyle(MacPalette.ink2) }
                    }
                    Label {
                        Text("Its key is kept: \(RecoveryCodeWords.keptInLower(follows: follows, signedIn: FileManager.default.ubiquityIdentityToken != nil))")
                            .macText(.body).foregroundStyle(MacPalette.ink)
                    } icon: { Image(systemName: "key").foregroundStyle(MacPalette.ink2) }
                    if store.status?.recoveryWordsChanged == true {
                        LabeledContent {
                            Button("Got it") { Task { await RecoveryWordsChanged.seen(store) } }
                        } label: {
                            Text(NearWords.wordsChanged(store.status?.recoveryWordsChange)).macText(.body).foregroundStyle(MacPalette.ink)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                    if store.status?.recoveryKeyPending == true {
                        Text(NearWords.keyPending).macText(.body).foregroundStyle(MacPalette.ink2)
                    }
                    if let failure { MacSetupLine(text: failure, failed: !MacSetupLine.isWait(failure)) }
                } else {
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        Text(RecoveryCodeWords.noCodeYet).macText(.item).foregroundStyle(MacPalette.ink)
                        Text(RecoveryCodeWords.noCodeLine).macText(.body).foregroundStyle(MacPalette.ink2)
                    }
                    if let failure { MacSetupLine(text: failure, failed: !MacSetupLine.isWait(failure)) }
                    Button("Make one") { Task { await make() } }.disabled(making)
                }
            }
            // A child's device has no recovery code and no backups to make (as the iPhone, where the row isn't there).
            if canManage, hasCode, words == nil {
                MacBackupsSection(store: store, router: router)
            }
            // Irreversible, so asked first; alone at the foot, in ink.
            if canManage, hasCode, words == nil, locked == nil {
                Section {
                    Button("\(RecoveryCodeWords.makeNew)…") { asking = true }
                        .buttonStyle(.macRowHover)
                        .macText(.item)
                        .foregroundStyle(MacPalette.ink)
                        .disabled(making)
                } footer: {
                    MacFooter(RecoveryCodeWords.newWarning)
                }
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .background(MacPalette.paper)
        .confirmationDialog(RecoveryCodeWords.makeNewQuestion, isPresented: $asking, titleVisibility: .visible) {
            Button(RecoveryCodeWords.makeNewButton, role: .destructive) { Task { await make() } }
            Button("Cancel", role: .cancel) {}
        }
        .task(id: store.revision) { await load() }
    }

    @ViewBuilder
    private func wordsView(_ words: [String]) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            Text(RecoveryCodeWords.wordsHeading).macText(.lead).foregroundStyle(MacPalette.ink)
            Text(RecoveryCodeWords.wordsLine).macText(.body).foregroundStyle(MacPalette.ink2)
            MacRecoveryWordsGrid(words: words)
            if !MacLocalAuth.hasPassword() {
                Text(MacRecoveryLines.noPassword).macText(.small).foregroundStyle(MacPalette.ink2)
            }
            HStack {
                Button("I've kept them safe") {
                    Task {
                        try? await store.read { try await $0.recoveryShown() }
                        self.words = nil
                        fresh = false
                        await RecoveryWordsChanged.seen(store)
                        await store.noteChanged()
                    }
                }
                .buttonStyle(.macPrimary)
                Button("Save or print…") { MacRecoveryPrint.saveOrPrint(SetupWords.wordsAsText(words)) }
                if !fresh {
                    Button("Later") { self.words = nil }
                }
            }
        }
        .macHiddenFromCapture()
    }

    private func load() async {
        let status = try? await store.read { try await $0.status() }
        hasCode = status?.hasRecoveryCode ?? true
        follows = status?.recoveryKeyPending == true ? nil : (status?.recoveryKeyFollows ?? false)
        made = (try? await store.read { try await $0.recoveryMade() }) ?? nil
        let devices = (try? await store.read { try await $0.devices() }) ?? []
        otherGrownUpPhones = devices.filter { $0.adult && !$0.thisDevice }.compactMap(\.name)
        if canManage, !openedOnWords, RecoveryCodeWords.opensOnWords(status) {
            openedOnWords = true
            // Waiting words come first, with Later (they stay waiting), as the iPhone's.
            fresh = !MacRecoveryLines.offersLater(.waiting)
            await writeDown()
        }
    }

    /// Touch ID or the password, then the words this Mac keeps.
    private func writeDown() async {
        failure = nil
        do {
            switch try await MacRecovery.show(store: store, unlock: { await MacLocalAuth.unlock(reason: MacAskFirst.unlockReason) },
                                              words: { try await store.read { try await $0.recoveryWords() } }) {
            case .locked: locked = .writeDown
            case .none: locked = nil; failure = RecoveryCodeWords.newStops
            case .words(let text): locked = nil; words = text.split(whereSeparator: \.isWhitespace).map(String.init)
            }
        } catch {
            failure = MacWords.failure(error)
        }
    }

    /// Touch ID or the password, then new words for the household; they must be kept.
    private func make() async {
        making = true
        failure = nil
        defer { making = false }
        do {
            let shown = try await MacRecovery.make(store: store, unlock: { await MacLocalAuth.unlock(reason: MacAskFirst.unlockReason) },
                                                   make: { try await store.read { try await $0.setRecovery() } })
            guard case .words(let text) = shown else { locked = .make; return }
            RecoveryMade.madeHere()
            locked = nil
            hasCode = true
            fresh = !MacRecoveryLines.offersLater(.madeNow)
            words = text.split(whereSeparator: \.isWhitespace).map(String.init)
            await store.refresh()
        } catch let r as CoreRefusal where r.code.isNoConnection {
            failure = RecoveryCodeWords.needsConnection
        } catch {
            failure = MacWords.failure(error, doing: .newRecoveryCode)
        }
    }
}

/// What a backup's header says before it's loaded, as the iPhone says it: another household's, one whose maker was
/// removed, or one from before the recovery words changed (`current_key` false) is said so and not loaded.
enum MacBackupCheck {
    static func refusal(_ info: BackupInfo) -> String? {
        if !info.thisHousehold { return NearWords.otherHousehold }
        if !info.makerBelongs { return NearWords.makerGone }
        if info.currentKey == false { return NearWords.backupEarlierKey }
        return nil
    }
}

/// The Recovery code page's lines that are the Mac's own way of saying the iPhone's.
enum MacRecoveryLines {
    /// "Sam made it on November 23." from the core; before it can say, this Mac's own note.
    static func made(_ maker: RecoveryMaker?, zone: TimeZone, note: RecoveryMade.Note?, otherGrownUpPhones: [String]) -> String {
        RecoveryMade.line(maker, zone: zone) ?? RecoveryMade.line(note, otherGrownUpPhones: otherGrownUpPhones, day: RecoveryCodeWords.day)
    }

    /// How the words came to be shown: made just now (they must be kept, no Later), waiting from before (opened
    /// first, with Later), or asked for with Write down the recovery words (with Later).
    enum Opened { case madeNow, waiting, writeDown }
    static func offersLater(_ opened: Opened) -> Bool { opened != .madeNow }

    static let noPassword = "This Mac has no password, so the code opens without one."
}

extension MacLocalAuth {
    /// Whether this Mac has a login password to ask for (a Mac with none opens the words without one, and says so).
    static func hasPassword() -> Bool {
        let context = LAContext()
        var error: NSError?
        if context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &error) { return true }
        return (error as? LAError)?.code != .passcodeNotSet
    }
}

/// The 24 words in two columns of twelve, numbered 1 to 24, with tabular numbers.
struct MacRecoveryWordsGrid: View {
    let words: [String]

    var body: some View {
        let perColumn = (words.count + 1) / 2
        HStack(alignment: .top, spacing: MacSpace.xl) {
            ForEach(0..<2, id: \.self) { c in
                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    ForEach(c * perColumn..<min(words.count, (c + 1) * perColumn), id: \.self) { i in
                        HStack(alignment: .firstTextBaseline, spacing: MacSpace.xs) {
                            Text("\(i + 1)").macText(.body).monospacedDigit().foregroundStyle(MacPalette.ink2).frame(minWidth: 24, alignment: .trailing)
                            Text(words[i]).macText(.item).foregroundStyle(MacPalette.ink)
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
            }
        }
        .textSelection(.disabled)
    }
}

/// Save or print: the Mac's share menu has nowhere to put words but Notes and Mail, so the words go to the print
/// panel, whose PDF menu saves them as a file too.
enum MacRecoveryPrint {
    @MainActor
    static func saveOrPrint(_ text: String) {
        let view = NSTextView(frame: NSRect(x: 0, y: 0, width: 468, height: 648))
        view.string = "Your recovery code\n\n" + text
        view.font = NSFont.monospacedSystemFont(ofSize: 13, weight: .regular)
        let info = NSPrintInfo.shared
        info.jobDisposition = .spool
        let op = NSPrintOperation(view: view, printInfo: info)
        op.jobTitle = "Recovery code"
        op.run()
    }
}

/// Backups, under the recovery code: when the last was made and where, that backups have no photos, Save a backup,
/// and Bring in a backup.
struct MacBackupsSection: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    @State private var working = false
    @State private var line: String?
    @State private var iCloud = false

    var body: some View {
        // A status row with Save a backup trailing it, then Bring in a backup as its own row.
        // The footer explains that backups exclude photos.
        Section {
            LabeledContent {
                Button("\(NearWords.saveBackup)…") { Task { await save() } }.disabled(working)
            } label: {
                Label {
                    Group {
                        if let last = store.backupHistory?.last {
                            Text(NearWords.lastBackup(last.at.formatted(.relative(presentation: .named)), where: last.place))
                        } else {
                            Text(iCloud ? NearWords.noBackupYet : NearWords.iCloudOff)
                        }
                    }
                    .macText(.body).foregroundStyle(MacPalette.ink).fixedSize(horizontal: false, vertical: true)
                } icon: { Image(systemName: "icloud").foregroundStyle(MacPalette.ink2) }
            }
            if store.backupHistory?.needsDelivery == true {
                Text(NearWords.deliveryPending).macText(.body).foregroundStyle(MacPalette.ink)
            } else if let last = store.backupHistory?.last, last.generation == nil {
                Text(NearWords.unverifiedBackup).macText(.body).foregroundStyle(MacPalette.ink)
            }
            if store.backupHistory?.handSavedOutOfDate == true {
                Text(NearWords.handSavedOld).macText(.body).foregroundStyle(MacPalette.ink)
            }
            if let line { Text(line).macText(.body).foregroundStyle(MacPalette.ink) }
            MacBringInBackup(store: store, asRow: true)
        } header: {
            Text("Backups")
        } footer: {
            MacFooter(NearWords.backupNoPhotos)
        }
        .task { iCloud = await Task.detached { Backups.iCloudFolder() != nil }.value }
    }

    private func save() async {
        working = true
        defer { working = false }
        do {
            let file = try await Backups.prepare(store)
            defer { file.discard() }
            let warning = NearWords.coverageWarning(file.file.coverage)
            if let warning {
                let alert = NSAlert()
                alert.messageText = NearWords.incompleteBackup
                alert.informativeText = warning
                alert.addButton(withTitle: "Save a separate copy")
                alert.addButton(withTitle: "Cancel")
                guard alert.runModal() == .alertFirstButtonReturn, file.isCurrent(in: store) else { return }
            }
            let panel = NSSavePanel()
            panel.nameFieldStringValue = file.url.lastPathComponent
            panel.allowedContentTypes = [UTType(filenameExtension: "hfbackup") ?? .data]
            let response = await panel.begin()
            guard response == .OK, let dest = panel.url else { return }
            try await file.save(to: dest, in: store)
            line = warning
            router.showToast(file.ready ? "Saved a backup" : "Saved a partial backup")
        } catch {
            line = MacWords.failure(error)
        }
    }
}

/// "Bring in a backup": pick a file, read its header first (another household's, one whose maker was removed, or one
/// from before the words changed is said so, not loaded), then "Bring it in". Settings and the waiting screen.
struct MacBringInBackup: View {
    let store: HomeStore
    /// In Settings' grouped form: a row with a chevron, not a push button.
    var asRow = false
    @State private var working = false
    @State private var line: String?
    @State private var pending: (url: URL, info: BackupInfo)?
    @State private var devices: [DeviceInfo] = []

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            if let p = pending {
                Text(NearWords.backupFrom(p.info.madeAt.date.formatted(date: .abbreviated, time: .shortened), maker: makerName(p.info.madeBy)))
                    .macText(.body).foregroundStyle(MacPalette.ink).fixedSize(horizontal: false, vertical: true)
                HStack {
                    Button("Bring it in") { Task { await load(p.url) } }.disabled(working)
                    Button("Cancel") { try? FileManager.default.removeItem(at: p.url); pending = nil }
                }
            } else if asRow {
                Button { pick() } label: {
                    HStack {
                        Label { Text("\(NearWords.loadBackup)…").macText(.item).foregroundStyle(MacPalette.ink) } icon: {
                            Image(systemName: "square.and.arrow.down").foregroundStyle(MacPalette.ink2)
                        }
                        Spacer()
                        Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
                .disabled(working)
            } else {
                Button("\(NearWords.loadBackup)…") { pick() }.disabled(working)
            }
            if let line { Text(line).macText(.body).foregroundStyle(MacPalette.ink).fixedSize(horizontal: false, vertical: true) }
        }
        .onDisappear { if let p = pending { try? FileManager.default.removeItem(at: p.url) } }
    }

    private func makerName(_ device: String) -> String {
        guard let d = devices.first(where: { $0.device == device }) else { return "a phone of your household's" }
        return d.thisDevice ? "this Mac" : (d.name ?? "a phone of your household's")
    }

    private func pick() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [UTType(filenameExtension: "hfbackup") ?? .data]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.begin { response in
            guard response == .OK, let picked = panel.url else { return }
            Task { @MainActor in await check(picked) }
        }
    }

    private func check(_ picked: URL) async {
        working = true
        defer { working = false }
        var copy: URL?
        do {
            let url = try Backups.readable(picked)
            copy = url
            let info = try await store.read { try await $0.backupInfo(path: url) }
            devices = (try? await store.read { try await $0.devices() }) ?? []
            line = MacBackupCheck.refusal(info)
            if line == nil { pending = (url, info); return }
        } catch {
            line = "That isn't a Homefellow backup."
        }
        if let copy { try? FileManager.default.removeItem(at: copy) }
    }

    private func load(_ url: URL) async {
        working = true
        defer {
            working = false
            try? FileManager.default.removeItem(at: url)
        }
        do {
            let loaded = try await store.read { try await $0.loadBackup(path: url, words: nil) }
            pending = nil
            line = NearWords.backupAdded(loaded.added)
            await store.noteChanged()
        } catch let r as CoreRefusal where r.code == .backupFromEarlierKey {
            pending = nil
            line = NearWords.backupEarlierKey
        } catch let r as CoreRefusal {
            pending = nil
            line = r.words(for: .saving) ?? "That backup couldn't be loaded."
        } catch {
            pending = nil
            line = "That backup couldn't be loaded."
        }
    }
}
