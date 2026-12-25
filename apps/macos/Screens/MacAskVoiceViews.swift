import SwiftUI

// macOS Settings → Ask → Voice sections and Ask chat Voice Mode status bar (parity with iOS
// `AskVoiceSettingsScreen` / `AskVoiceBar` and Android `AskVoiceSettingsSection` / `AskVoiceBar`).

extension Notification.Name {
    static let voiceSettingsChanged = Notification.Name("org.homefellow.app.voiceSettingsChanged")
}

/// Grouped Settings sections for managing Ask's local voice pack and preferences on this Mac.
struct MacAskVoiceSettingsSection: View {
    let store: HomeStore
    let askDownloader: ModelDownloader
    private var downloader: VoicePackDownloader { VoicePackDownloader.shared }

    @State private var settings: VoiceSettings = .defaults
    @State private var catalog: VoiceCatalogReply?
    @State private var confirmRemove = false

    private var packEntries: [VoiceModelEntry] {
        if let catalog, let plan = catalog.plan {
            return VoicePackPlanner.entries(for: plan, in: catalog.models)
        }
        return VoicePackPlanner.defaultEntries()
    }

    private var missingBytes: Int64 {
        VoicePackPlanner.missingBytes(entries: packEntries, installedIds: downloader.installedIds)
    }

    private var voices: [VoicePreset] {
        if let list = catalog?.voices, !list.isEmpty { return list }
        return VoiceModelEntry.bundled.first(where: { $0.role == .tts })?.voices ?? []
    }

    private var isBusy: Bool {
        switch downloader.state {
        case .downloading, .installing: true
        default: false
        }
    }

    var body: some View {
        Group {
            if RustVoiceAudioRuntime.available {
                voiceSettings
            } else if !downloader.installedIds.isEmpty {
                Section("Voice on this Mac") {
                    Button("Remove voice downloads", role: .destructive) { confirmRemove = true }
                }
            }
        }
        .confirmationDialog(
            "Remove voice downloads from this Mac?",
            isPresented: $confirmRemove,
            titleVisibility: .visible
        ) {
            Button("Remove voice downloads", role: .destructive) { downloader.removeAll() }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var voiceSettings: some View {
        Group {
            Section {
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    Text(VoicePackPlanner.statusLine(
                        state: downloader.state,
                        missingBytes: missingBytes,
                        deviceWord: "Mac"
                    ))
                    .macText(.item)
                    .foregroundStyle(MacPalette.ink)
                    .fixedSize(horizontal: false, vertical: true)

                    if case .downloading(_, _, _, let done, let total) = downloader.state, total > 0 {
                        ProgressView(value: Double(min(done, total)), total: Double(total))
                            .tint(MacPalette.ink)
                            .accessibilityLabel("Voice pack download")
                    }
                }

                // The two stand side by side where they fit and one under the other where they don't: never a row
                // wider than the form, which would push every section's card past the window's edges.
                MacFlowLayout(spacing: MacSpace.xs) {
                    if isBusy {
                        Button("Cancel download") { downloader.cancel() }
                            .buttonStyle(.macPush)
                    } else if downloader.state != .ready {
                        Button("Download voice pack (\(VoicePackPlanner.sizeLabel(bytes: max(missingBytes, 1))))") {
                            downloader.downloadRecommendedPack(
                                plan: catalog?.plan,
                                catalog: catalog?.models ?? VoiceModelEntry.bundled
                            )
                        }
                        .buttonStyle(.macPrimary)

                        if askDownloader.state != .ready && ModelDownloader.available {
                            Button("Download all recommended Ask and Voice models") {
                                askDownloader.start(mobileData: false)
                                downloader.downloadRecommendedPack(
                                    plan: catalog?.plan,
                                    catalog: catalog?.models ?? VoiceModelEntry.bundled
                                )
                            }
                            .buttonStyle(.macPush)
                        }
                    }

                    if !downloader.installedIds.isEmpty && !isBusy {
                        Button("Remove voice downloads", role: .destructive) { confirmRemove = true }
                            .buttonStyle(.macPush)
                    }
                }
            } header: {
                Text("Voice on this Mac")
            } footer: {
                MacFooter("Downloads once and stays on this Mac. Nothing you say leaves your home.")
            }

            Section("Spoken answers") {
                Picker("Read answers aloud", selection: Binding(
                    get: { settings.readAloud },
                    set: { newValue in
                        settings.readAloud = newValue
                        save()
                    }
                )) {
                    Text("Off").tag(VoiceReadAloud.off)
                    Text("When I ask out loud").tag(VoiceReadAloud.voiceTurns)
                    Text("Always").tag(VoiceReadAloud.always)
                }

                if !voices.isEmpty {
                    Picker("Ask's voice", selection: Binding(
                        get: { settings.voiceId },
                        set: { newValue in
                            settings.voiceId = newValue
                            save()
                        }
                    )) {
                        ForEach(voices) { preset in
                            Text("\(preset.name) — \(preset.line)").tag(preset.id)
                        }
                    }
                }
            }

            Section {
                Toggle("Listen for \"\(settings.wakePhrase)\"", isOn: Binding(
                    get: { settings.wakeWordEnabled },
                    set: { on in
                        settings.wakeWordEnabled = on
                        save()
                    }
                ))
            } header: {
                Text("Hands-free")
            } footer: {
                MacFooter("Listens on this Mac only while Homefellow is open.")
            }

            if !packEntries.isEmpty {
                Section("Included in the voice pack") {
                    ForEach(packEntries) { entry in
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(entry.name).macText(.item).foregroundStyle(MacPalette.ink)
                                Text(entry.line).macText(.small).foregroundStyle(MacPalette.ink2)
                            }
                            Spacer()
                            if downloader.isInstalled(entry) {
                                Image(systemName: "checkmark.circle.fill")
                                    .foregroundStyle(MacPalette.ink2)
                                    .accessibilityLabel("Downloaded")
                            } else {
                                Text(entry.sizeWords).macText(.small).foregroundStyle(MacPalette.ink3)
                            }
                        }
                    }
                }
            }
        }
        .task {
            if let loaded = try? await store.read({ try await $0.voiceSettings() }) {
                settings = loaded
            }
            catalog = try? await store.read { try await $0.voiceCatalog() }
            await downloader.refreshInstalledAsync(entries: packEntries)
        }
    }

    private func save() {
        let updated = settings
        Task {
            if let kept = try? await store.read({ try await $0.setVoiceSettings(updated) }) {
                settings = kept
                NotificationCenter.default.post(name: .voiceSettingsChanged, object: nil)
            }
        }
    }
}

// MARK: - Over the question box

/// What stands over Ask's question box for its voice, when the stage isn't up: the ready pill while "Hey Homefellow"
/// is listened for; the turn's bar when the written chat was chosen over the stage; and what went wrong, with the
/// way to put it right. Nothing while voice rests.
struct MacVoiceAmbient: View {
    let controller: VoiceSessionController
    let link: MacVoiceLink
    /// Inside the centred welcome column, which already keeps its width.
    var inline = false
    let openVoiceSettings: () -> Void

    var body: some View {
        switch controller.phase {
        case .idle:
            EmptyView()
        case .armedWakeWord:
            // Ready, and out of the way: the chat under it is whole and usable.
            placed(MacVoiceReadyPill(phrase: controller.wakePhrase, talk: link.talk) { controller.releaseAll() })
        case .listening, .transcribing, .thinking, .speaking:
            if link.chatChosen {
                placed(MacVoiceTurnBar(controller: controller, link: link))
            }
        case .error(let words):
            placed(MacVoiceTroubleCard(words: words, retry: link.talk, openVoiceSettings: openVoiceSettings) { controller.cancelTurn() })
        }
    }

    @ViewBuilder private func placed<V: View>(_ view: V) -> some View {
        if inline {
            view.frame(maxWidth: .infinity)
        } else {
            view
                .frame(maxWidth: MacAskLayout.column)
                .padding(.horizontal, MacSpace.l)
                .padding(.bottom, MacSpace.xxs)
                .frame(maxWidth: .infinity)
        }
    }
}

/// "Hey Homefellow" is being listened for: one small pill with a light that breathes, the phrase to say, a click to
/// talk now instead, and its own quiet way to pause.
struct MacVoiceReadyPill: View {
    let phrase: String
    let talk: () -> Void
    let pause: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            Button(action: talk) {
                HStack(spacing: MacSpace.xs) {
                    MacVoiceEmber()
                    Text(MacVoiceWords.say(phrase)).macText(.small).foregroundStyle(MacPalette.ink)
                    Text(MacVoiceWords.orClick).macText(.small).foregroundStyle(MacPalette.ink2)
                }
                .padding(.leading, MacSpace.xs)
                .padding(.trailing, MacSpace.s)
                .frame(height: MacVoiceReadyPill.height)
                .contentShape(Rectangle())
            }
            .buttonStyle(.macTileHover(.capsule))
            .help("Talk with Ask now")
            .accessibilityLabel("\(MacVoiceWords.say(phrase)), \(MacVoiceWords.orClick)")
            Rectangle().fill(MacPalette.hairline).frame(width: 1, height: 14).accessibilityHidden(true)
            Button(action: pause) {
                Image(systemName: "xmark").font(.system(size: 9, weight: .bold)).foregroundStyle(MacPalette.ink3)
                    .frame(width: 30, height: MacVoiceReadyPill.height)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.macTileHover(.capsule))
            .help("Stop listening for \u{201C}\(phrase)\u{201D} for now")
            .accessibilityLabel("Stop listening for \(phrase) for now")
        }
        .background(MacPalette.row, in: Capsule(style: .continuous))
        .overlay(Capsule(style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1))
        .clipShape(Capsule(style: .continuous))
        .fixedSize()
    }

    static let height: CGFloat = 30
}

/// A turn carrying on while the written chat is read: what it's doing, the way back to the stage, and its button.
struct MacVoiceTurnBar: View {
    let controller: VoiceSessionController
    let link: MacVoiceLink

    var body: some View {
        HStack(spacing: MacSpace.s) {
            MacVoiceEmber()
            Text(MacVoiceTurnBar.words(controller.phase))
                .macText(.small)
                .foregroundStyle(MacPalette.ink)
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            Button { link.chatChosen = false } label: { MacHeaderLabel(MacVoiceWords.backToVoice, symbol: "waveform") }
                .buttonStyle(.macPush)
                .help("Back to the voice stage")
            if controller.phase == .listening {
                Button { controller.stopListeningAndTranscribe() } label: {
                    Image(systemName: "arrow.up").font(.system(size: 12, weight: .bold)).foregroundStyle(MacPalette.fixedInk)
                        .frame(width: 28, height: 28)
                        .background(MacPalette.sun, in: Circle())
                }
                .buttonStyle(.macTileHover(.circle))
                .help("Send what you've said")
                .accessibilityLabel("Send what you've said")
            }
            Button { controller.cancelTurn() } label: {
                Image(systemName: controller.phase == .listening ? "xmark" : "stop.fill")
                    .font(.system(size: 11, weight: .bold)).foregroundStyle(MacPalette.ink)
                    .frame(width: 28, height: 28)
            }
            .buttonStyle(.macGlyphHover)
            .help(controller.phase == .listening ? "Cancel" : "Stop voice")
            .accessibilityLabel(controller.phase == .listening ? "Cancel" : "Stop voice")
        }
        .padding(.leading, MacSpace.s)
        .padding(.trailing, MacSpace.xs)
        .padding(.vertical, MacSpace.xxs + 2)
        .macCard(radius: MacCard.inner)
    }

    /// What the turn is doing, in the bar's one line.
    static func words(_ phase: VoiceTurnPhase) -> String {
        switch phase {
        case .listening: MacVoiceWords.listening
        case .transcribing: MacVoiceWords.understanding
        case .thinking: MacVoiceWords.thinking
        case .speaking: MacVoiceWords.interrupt
        case .idle, .armedWakeWord: ""
        case .error(let words): words
        }
    }
}

/// What kept voice from starting, by what puts it right.
enum MacVoiceTrouble: Equatable {
    /// The microphone isn't allowed: System Settings has the switch.
    case microphone
    /// The voice pack isn't on this Mac yet: Settings has the download.
    case pack
    /// Anything else (the microphone couldn't be opened, a model wouldn't open): Settings, and another try.
    case other

    static func kind(_ words: String) -> MacVoiceTrouble {
        if words.localizedCaseInsensitiveContains("microphone access") { return .microphone }
        if words.localizedCaseInsensitiveContains("voice pack") { return .pack }
        return .other
    }

    var title: String {
        switch self {
        case .microphone: "Ask can't hear you yet"
        case .pack: "Voice needs its download first"
        case .other: "Voice couldn't start"
        }
    }

    var symbol: String {
        switch self {
        case .microphone: "mic.slash"
        case .pack: "arrow.down.circle"
        case .other: "waveform.badge.exclamationmark"
        }
    }

    /// The pane of System Settings with the microphone's switches.
    static let microphoneSettings = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
}

/// What went wrong, said warmly, with the one thing that puts it right first: System Settings for the microphone,
/// Voice settings for everything else; then Try again, and a way to put the card away.
struct MacVoiceTroubleCard: View {
    let words: String
    let retry: () -> Void
    let openVoiceSettings: () -> Void
    let dismiss: () -> Void

    var body: some View {
        let kind = MacVoiceTrouble.kind(words)
        HStack(alignment: .top, spacing: MacSpace.s) {
            Image(systemName: kind.symbol)
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(MacPalette.ink)
                .frame(width: 32, height: 32)
                .background(MacPalette.sunPale, in: Circle())
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: MacSpace.xxs) {
                Text(kind.title).macText(.heading).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                Text(words).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                MacFlowLayout(spacing: MacSpace.xs) {
                    if kind == .microphone {
                        Button("Open System Settings") {
                            if let url = MacVoiceTrouble.microphoneSettings { NSWorkspace.shared.open(url) }
                        }
                        .buttonStyle(.macPush)
                    } else {
                        Button("Voice settings", action: openVoiceSettings).buttonStyle(.macPush)
                    }
                    if kind != .pack {
                        Button("Try again", action: retry).buttonStyle(.macPush)
                    }
                }
                .padding(.top, MacSpace.xs)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Button(action: dismiss) {
                Image(systemName: "xmark").font(.system(size: 10, weight: .bold)).foregroundStyle(MacPalette.ink3)
                    .frame(width: 26, height: 26)
            }
            .buttonStyle(.macGlyphHover)
            .help("Dismiss")
            .accessibilityLabel("Dismiss")
        }
        .padding(MacSpace.s)
        .macCard(radius: MacCard.inner)
    }
}

// MARK: - The way in

/// Voice, in the question box: a small lit capsule with its own name, so talking with Ask is never mistaken for the
/// microphone beside it (which only types what's said). Before the voice pack is on this Mac a click says what it
/// is and where its download is, rather than doing nothing.
struct MacVoiceButton: View {
    /// Whether the voice pack is on this Mac.
    let ready: Bool
    var height: CGFloat = 28
    let talk: () -> Void
    let openVoiceSettings: () -> Void
    @State private var explaining = false

    var body: some View {
        Button { if ready { talk() } else { explaining = true } } label: {
            HStack(spacing: 5) {
                Image(systemName: "waveform").font(.system(size: 11, weight: .bold)).accessibilityHidden(true)
                Text("Voice").font(.custom("Onest-SemiBold", size: 12, relativeTo: .caption))
            }
            .foregroundStyle(MacPalette.ink)
            .padding(.horizontal, 10)
            .frame(height: height)
            .background(MacPalette.sunPale, in: Capsule(style: .continuous))
            .overlay(Capsule(style: .continuous).strokeBorder(MacPalette.gold.opacity(0.55), lineWidth: 1))
        }
        .buttonStyle(.macTileHover(.capsule))
        .padding(1)
        .help(ready ? "Talk with Ask" : "Talk with Ask (needs the voice pack)")
        .accessibilityLabel("Talk with Ask")
        .popover(isPresented: $explaining, arrowEdge: .top) {
            MacVoiceNeedsPack {
                explaining = false
                openVoiceSettings()
            }
        }
    }
}

/// What Voice is and what it needs, where the voice pack isn't on this Mac yet.
struct MacVoiceNeedsPack: View {
    let openVoiceSettings: () -> Void
    private var pack: VoicePackDownloader { VoicePackDownloader.shared }

    /// How big the download still is, in the pack's own words ("about 230 MB").
    static func size(installed: Set<String>) -> String {
        VoicePackPlanner.sizeLabel(bytes: max(VoicePackPlanner.missingBytes(entries: VoicePackPlanner.defaultEntries(), installedIds: installed), 1))
    }

    static func line(size: String) -> String {
        "Ask listens and answers out loud, all on this \(PlatformDevice.word). It needs its voice pack first: a download of \(size), once."
    }

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            HStack(spacing: MacSpace.xs) {
                MacVoiceEmber()
                Text("Talk with Ask").macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
            }
            Text(MacVoiceNeedsPack.line(size: MacVoiceNeedsPack.size(installed: pack.installedIds)))
                .macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            if pack.state != .notStarted {
                Text(VoicePackPlanner.statusLine(state: pack.state, missingBytes: 0, deviceWord: PlatformDevice.word))
                    .macText(.small).foregroundStyle(MacPalette.ink).fixedSize(horizontal: false, vertical: true)
            }
            Button("Voice settings", action: openVoiceSettings)
                .buttonStyle(.macPrimary)
                .keyboardShortcut(.defaultAction)
                .padding(.top, MacSpace.xs)
        }
        .padding(MacSpace.m)
        .frame(width: 300, alignment: .leading)
        .background(MacPalette.sheet)
    }
}
