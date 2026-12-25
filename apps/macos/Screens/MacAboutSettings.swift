import AppKit
import SwiftUI

// Settings › Reminders and About on a Mac (docs/app.md section 20; the iPhone's SettingsScreen, AboutRows,
// LicencesPage and ForTesting): Reminders, a switch on unless turned off, and Each morning at, 8:00 am unless changed,
// with the line about the Mac's permission. About: a removed Mac's own name, Version and its build (seven clicks show
// For testing), Last caught up, Copy diagnostics, then the licences in the page (each of Ask's models' maker and
// licence, then the fonts, each opening to its text). For testing: Show Ask's working, Ask's model (the models, Thinking, Remove download), the Ask log, the
// speed check, and Put the model away.

struct MacRemindersSettingsTab: View {
    let store: HomeStore
    @State private var on = true
    @State private var morning = Date()
    @State private var allowed: Bool?

    var body: some View {
        Form {
            Section {
                Toggle("Reminders", isOn: Binding(get: { on }, set: { on = $0; store.reminders.isOn = $0 }))
                // Any time of the day, in the app's own style ("8:00 am"): every quarter hour, and the time already
                // set when it falls between them.
                Picker("Each morning at", selection: Binding(get: {
                    let c = Calendar.current.dateComponents([.hour, .minute], from: morning)
                    return (c.hour ?? 8) * 60 + (c.minute ?? 0)
                }, set: { m in
                    morning = Calendar.current.date(bySettingHour: m / 60, minute: m % 60, second: 0, of: Date()) ?? morning
                    store.reminders.morning = (m / 60, m % 60)
                })) {
                    ForEach(MacRemindersWords.times(including: {
                        let c = Calendar.current.dateComponents([.hour, .minute], from: morning)
                        return (c.hour ?? 8) * 60 + (c.minute ?? 0)
                    }()), id: \.self) { m in
                        Text(MacRemindersWords.time(m)).tag(m)
                    }
                }
                .disabled(!on)
            } header: {
                Text("Reminders")
            } footer: {
                if on, allowed == true, let warning = store.reminderWarning {
                    Text(warning).macText(.small).foregroundStyle(MacPalette.ink2)
                }
                if let line = MacRemindersWords.footer(on: on, allowed: allowed) {
                    VStack(alignment: .leading, spacing: MacSpace.xxs) {
                        Text(line).macText(.small).foregroundStyle(MacPalette.ink2)
                        if allowed == false { Button("Open System Settings") { MacSystemSettings.openNotifications() } }
                    }
                }
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .background(MacPalette.paper)
        .task { await load() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in Task { await load() } }
    }

    private func load() async {
        on = store.reminders.isOn
        allowed = await store.reminders.allowed()
        let (h, m) = store.reminders.morning
        morning = Calendar.current.date(bySettingHour: h, minute: m, second: 0, of: .now) ?? .now
    }
}

struct MacAboutSettingsTab: View {
    let store: HomeStore
    @SwiftUI.AppStorage(MacForTesting.unlockedKey) private var unlocked = false
    @State private var taps: [Date] = []
    @State private var copied = false
    @State private var thisMacName = ""

    private var version: String { MacAbout.version(MacAbout.info("CFBundleShortVersionString"), label: MacAbout.info("HFBuildLabel")) }
    private var build: String { MacAbout.info("CFBundleVersion") ?? "" }
    private var mailbox: String { MacAbout.mailboxHost(store.status?.mailbox ?? MacAbout.info("HFMailboxAddress")) }
    /// Pre-release labeled builds (e.g. staging) show For testing without seven clicks on Version.
    private var showsForTesting: Bool { unlocked || !(MacAbout.info("HFBuildLabel")?.isEmpty ?? true) }

    var body: some View {
        Form {
            if store.isReadOnly {
                Section { MacSettingsValue(label: "This Mac", value: thisMacName) }
            }
            // No heading: the page's title over it already says About.
            Section {
                // The version and its build on one line.
                MacSettingsValue(label: "Version", value: build.isEmpty ? version : "\(version) (\(build))")
                    .contentShape(Rectangle())
                    .onTapGesture {
                        let r = MacForTesting.tap(at: .now, after: taps)
                        taps = r.taps
                        if r.shows { unlocked = true }
                    }
                // Version, then when this Mac last caught up (the guide's About: no mailbox's address, which is
                // in the diagnostics it copies).
                MacSettingsValue(label: "Last caught up", value: MacAbout.lastCaughtUp(store.lastCaughtUp, connection: store.connection))
                LabeledContent {
                    Button(copied ? "Copied" : "Copy diagnostics") { Task { await copyDiagnostics() } }
                } label: {
                    Text(MacAbout.diagnosticsLine).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                }
            }
            // The licences in the page itself, as sections (never a reading sheet): each of Ask's models with its maker
            // and licence, then each font, whose licence opens in place, set as paragraphs.
            Section("Licences") {
                ForEach(MacAbout.modelNotices(SmallModel.platformModels), id: \.self) { notice in
                    Text(notice).macText(.body).foregroundStyle(MacPalette.ink).fixedSize(horizontal: false, vertical: true)
                }
                ForEach(MacLicencesSheet.fonts, id: \.file) { font in
                    DisclosureGroup {
                        MacLicenceText(file: font.file).padding(.vertical, MacSpace.xs)
                    } label: {
                        Text("\(font.name), SIL Open Font License 1.1").macText(.body).foregroundStyle(MacPalette.ink)
                    }
                }
            }
            if showsForTesting {
                MacForTestingSection(store: store)
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .background(MacPalette.paper)
        .task(id: store.revision) {
            thisMacName = ((try? await store.read { try await $0.devices() }) ?? []).first(where: \.thisDevice)?.name ?? ""
        }
    }

    private func copyDiagnostics() async {
        let devices = ((try? await store.read { try await $0.devices() }) ?? []).filter { $0.removedAt == nil }.count
        let text = MacAbout.diagnostics(version: version, build: build, address: mailbox, role: store.status?.role ?? "none",
                                        familyScreen: store.status?.familyScreen == true, devices: devices,
                                        lastCaughtUp: MacAbout.lastCaughtUp(store.lastCaughtUp, connection: store.connection))
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        copied = true
        try? await Task.sleep(for: .seconds(2))
        copied = false
    }
}

/// A font's licence file set as text: each part a paragraph, its headings in SemiBold, the file's ASCII rules out.
struct MacLicenceText: View {
    let file: String

    var body: some View {
        if let url = Bundle.main.url(forResource: file, withExtension: "txt"), let text = try? String(contentsOf: url, encoding: .utf8) {
            VStack(alignment: .leading, spacing: MacSpace.s) {
                ForEach(Array(MacLicencesSheet.paragraphs(text).enumerated()), id: \.offset) { _, p in
                    if MacLicencesSheet.isHeading(p) {
                        Text(p).macText(.small).fontWeight(.semibold).foregroundStyle(MacPalette.ink)
                            .fixedSize(horizontal: false, vertical: true)
                            .padding(.top, MacSpace.xs)
                            .accessibilityAddTraits(.isHeader)
                    } else {
                        Text(p).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
            .textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// The licences' text rules: the bundled fonts, and a licence file read as paragraphs and headings.
enum MacLicencesSheet {
    /// The bundled fonts and their licence files.
    static let fonts: [(name: String, file: String)] = [("Gloock", "OFL-gloock"), ("Onest", "OFL-onest")]

    /// A licence file's paragraphs: its lines joined, blank lines between, rules of dashes or equals signs left out.
    /// A heading that opens a part ("PREAMBLE", "PERMISSION & CONDITIONS") stays a line of its own, as the licence
    /// sets it.
    static func paragraphs(_ text: String) -> [String] {
        text.components(separatedBy: "\n\n").flatMap { block -> [String] in
            var lines = block.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }
                .filter { line in !line.isEmpty && !line.allSatisfy { "-=_*".contains($0) } }
            guard let first = lines.first else { return [] }
            var parts: [String] = []
            if isHeading(first) {
                parts.append(first)
                lines.removeFirst()
            }
            if !lines.isEmpty { parts.append(lines.joined(separator: " ")) }
            return parts
        }
    }

    /// A licence's heading: a short line opening in capitals ("DEFINITIONS", "SIL OPEN FONT LICENSE Version 1.1 -
    /// 26 February 2007"), never a paragraph set in capitals (the disclaimer).
    static func isHeading(_ line: String) -> Bool {
        let words = line.split(separator: " ")
        guard line.count <= 60, let first = words.first, first.count > 1, first.contains(where: \.isLetter) else { return false }
        return words.prefix(2).allSatisfy { w in w.allSatisfy { !$0.isLowercase } }
    }
}

/// For testing, once unlocked: Ask's switches and model, its log, the speed check, and putting the model away.
struct MacForTestingSection: View {
    let store: HomeStore
    @SwiftUI.AppStorage(AskWorking.key) private var showWorkings = AskWorking.shownByDefault
    @Environment(\.dismiss) private var dismiss
    @State private var choice: AskModelChoice?
    @State private var confirmRemove = false
    @State private var confirmResetHousehold = false
    @State private var resetAccess: Int?
    @State private var resettingHousehold = false
    @SwiftUI.AppStorage(SmallModel.testingShowAllKey) private var showAllModels = false
    @State private var line: String?
    @State private var check: (running: Bool, done: Int, total: Int) = (false, 0, 0)

    private var downloader: ModelDownloader { ModelDownloader.shared }
    private var present: [SmallModel] { SmallModel.all.filter { ModelDownloader.isHere($0) } }

    var body: some View {
        let recommended = SmallModel.forPhone()
        let models = SmallModel.allForTesting(includeAboveTier: showAllModels)
        Section("For testing") {
            Toggle("Show Ask's working", isOn: $showWorkings)
            MacAskTestingRows()
            LabeledContent("Detected RAM", value: SmallModel.formattedMemory())
            LabeledContent("Default tier", value: recommended?.name ?? "None")
            Toggle("Show models above this Mac's RAM tier", isOn: $showAllModels)
            // Ask's model: the models this Mac can run (or all catalog models when override is enabled), each with
            // where it stands; a click chooses it (and starts its download); Thinking for the one in use; Remove download.
            Picker("Ask's model", selection: Binding(get: { choice?.onDeviceFile }, set: { file in
                if let m = models.first(where: { $0.file == file }) { choose(m) }
            })) {
                ForEach(models) { m in
                    let line = detail(m)
                    MacRadioLabel(title: m == recommended ? AskWording.modelRow(m, recommended: true) : "\(m.name), \(m.sizeWords)",
                                  detail: line == m.name ? nil : line)
                        .tag(Optional(m.file))
                }
            }
            .pickerStyle(.radioGroup)
            .labelsHidden()
            if let m = models.first(where: { $0.file == choice?.onDeviceFile }), m.canThink {
                let current = choice?.thinking ?? AskWording.defaultThinking
                Picker("Thinking", selection: Binding(get: { current }, set: { setThinking($0, m) })) {
                    ForEach(AskThinking.allCases, id: \.self) { Text(AskWording.thinkingName($0)).tag($0) }
                }
                Text(AskWording.thinkingLine(current)).macText(.small).foregroundStyle(MacPalette.ink2)
            }
            if downloader.state == .ready {
                Button("Remove download", role: .destructive) { confirmRemove = true }
            }
            if FileManager.default.fileExists(atPath: MacForTesting.askLog.path) {
                ShareLink(item: MacForTesting.askLog) { Text("Share the Ask log") }
            } else {
                Text("Share the Ask log").foregroundStyle(MacPalette.ink3)
            }
            Button { Task { await runCheck() } } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Run Ask's speed check")
                    Text(checkDetail).macText(.small).foregroundStyle(MacPalette.ink2)
                }
            }
            .disabled(check.running || present.isEmpty)
            Button("Put the model away") {
                Task {
                    try? await store.read { try await $0.askReleaseModel() }
                    line = "Put away. It opens again with the next question."
                }
            }
            if let line { Text(line).macText(.small).foregroundStyle(MacPalette.ink2) }
            Button("Reset local household…", role: .destructive) {
                resetAccess = store.accessGeneration
                confirmResetHousehold = true
            }
                .disabled(resettingHousehold || store.isPreview)
            Text("Erases this Mac's local copy and returns to setup so you can start a fresh household. Other devices keep their copies.")
                .macText(.small)
                .foregroundStyle(MacPalette.ink2)
                .fixedSize(horizontal: false, vertical: true)
        }
        .task { choice = try? await store.read { try await $0.askModel() } }
        // Chosen elsewhere meanwhile (the Ask tab, the keeper): read it again.
        .onReceive(NotificationCenter.default.publisher(for: .askModelChanged)) { _ in Task { choice = try? await store.read { try await $0.askModel() } } }
        .onChange(of: AskReadyKeeper.shared.changed) { Task { choice = try? await store.read { try await $0.askModel() } } }
        .confirmationDialog(MacAskFirst.removeModel, isPresented: $confirmRemove, titleVisibility: .visible) {
            Button("Remove download", role: .destructive) { Task { await remove() } }
            Button("Cancel", role: .cancel) {}
        }
        .confirmationDialog("Reset this Mac's local household?", isPresented: $confirmResetHousehold, titleVisibility: .visible) {
            Button("Reset local household", role: .destructive) { Task { await resetLocalHousehold() } }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("This erases the local copy, unsent changes, photo frame copies and device keys on this Mac and returns to setup. Other family devices are unaffected.")
        }
    }

    private func resetLocalHousehold() async {
        resettingHousehold = true
        defer { resettingHousehold = false }
        guard let resetAccess, await store.resetOpenCopy(access: resetAccess) else {
            line = "The local copy couldn’t be reset. Check this Mac and try again."
            return
        }
        MacSetupModel.shared.startOver()
        dismiss()
    }

    private var checkDetail: String {
        if check.running { return "Running: \(check.done) of \(check.total) questions. Keep Homefellow open." }
        if present.isEmpty { return "No model is on this Mac yet." }
        return present.map(\.name).joined(separator: ", ") + ": 3 questions, as shipped and with thinking off. A few minutes."
    }

    private func detail(_ m: SmallModel) -> String {
        let inUse = choice?.onDeviceFile == m.file
        let base: String
        if m != downloader.model {
            base = ModelDownloader.isHere(m) ? "\(m.name), \(m.sizeWords) on this Mac" : m.name
        } else {
            switch downloader.state {
            case .ready: base = inUse ? "In use. \(m.name), \(m.sizeWords) on this Mac" : "\(m.name), \(m.sizeWords) on this Mac"
            case .downloading(let done, let total): base = AskWording.progress(done, of: total)
            case .checking: base = "Checking the download…"
            case .waitingForWiFi: base = "Waiting for Wi-Fi"
            default: base = m.name
            }
        }
        guard m.exceedsTier() else { return base }
        let tag = ProcessInfo.processInfo.physicalMemory < m.memoryNeeded ? "Above RAM tier (may crash)" : "Mobile tier"
        return "\(base) · \(tag)"
    }

    /// Chosen at once when it's here; otherwise its download starts and Ask keeps what it uses until it's here.
    private func choose(_ m: SmallModel) {
        downloader.select(m)
        AskReadyKeeper.shared.start(store)
        guard downloader.state == .ready else {
            if case .downloading = downloader.state { return }
            downloader.start()
            return
        }
        Task {
            do {
                choice = try await AskModelActions.use(m, replacing: choice, downloader: downloader, store: store)
                MacAskSetting.changed()
            } catch is CancellationError {
                return
            } catch { line = MacWords.failure(error) }
        }
    }

    private func setThinking(_ t: AskThinking, _ m: SmallModel) {
        Task {
            do {
                choice = try await AskModelActions.update(.onDevice(file: m.file, thinking: t), replacing: choice, store: store)
            } catch { line = MacWords.failure(error); return }
            MacAskSetting.changed()
        }
    }

    /// Removes the download, and Ask forgets it as its model (it doesn't come back by itself until Keep Ask ready
    /// is on again).
    private func remove() async {
        do {
            choice = try await AskModelActions.remove(downloader, store: store)
            line = nil
        } catch {
            line = MacWords.failure(error)
        }
        MacAskSetting.changed()
    }

    private func runCheck() async {
        let files = present.map(\.file)
        _ = try? await store.read { [today = store.today] in try await $0.askSpeedCheck(files: files, today: today, modelsFolder: ModelDownloader.folder) }
        check.running = true
        while check.running {
            try? await Task.sleep(for: .seconds(1))
            if let s = try? await store.read({ try await $0.askSpeedCheckState() }) { check = s } else { break }
        }
    }
}
