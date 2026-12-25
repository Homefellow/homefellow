import SwiftUI

// Settings → Ask uses → Voice: one-tap download of all recommended on-device voice models
// (Silero VAD, "Hey Homefellow" wake word, Moonshine speech recognition, and Pocket TTS),
// curated voice preset picker, read-aloud mode, and local wake-word toggle.

struct AskVoiceSettingsScreen: View {
    let downloader: VoicePackDownloader
    let askDownloader: ModelDownloader
    @Environment(HomeStore.self) private var store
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
        Form {
            if RustVoiceAudioRuntime.available {
                packSection
                readAloudSection
                voicePresetSection
                wakeWordSection
                componentsSection
            } else if !downloader.installedIds.isEmpty {
                Button("Remove voice downloads", role: .destructive) { confirmRemove = true }
            }
        }
        .paperList()
        .navigationTitle("Voice")
        .navigationBarTitleDisplayMode(.inline)
        .task {
            guard RustVoiceAudioRuntime.available else { return }
            if let loaded = try? await store.read({ try await $0.voiceSettings() }) {
                settings = loaded
            }
            catalog = try? await store.read { try await $0.voiceCatalog() }
            downloader.refreshInstalled(entries: packEntries)
        }
        .confirmationDialog(
            "Remove voice downloads from this \(PlatformDevice.word)?",
            isPresented: $confirmRemove,
            titleVisibility: .visible
        ) {
            Button("Remove voice downloads", role: .destructive) { downloader.removeAll() }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var packSection: some View {
        Section {
            VStack(alignment: .leading, spacing: Space.xs) {
                Text(VoicePackPlanner.statusLine(
                    state: downloader.state,
                    missingBytes: missingBytes,
                    deviceWord: PlatformDevice.word
                ))
                .hfText(.item)
                .foregroundStyle(Palette.ink)
                .fixedSize(horizontal: false, vertical: true)

                if case .downloading(_, _, _, let done, let total) = downloader.state, total > 0 {
                    ProgressView(value: Double(min(done, total)), total: Double(total))
                        .tint(Palette.ink)
                        .accessibilityLabel("Voice pack download")
                }
            }
            .padding(.vertical, Space.xxs)

            if isBusy {
                Button("Cancel download") { downloader.cancel() }
                    .foregroundStyle(Palette.ink)
            } else if downloader.state != .ready {
                Button("Download voice pack (\(VoicePackPlanner.sizeLabel(bytes: max(missingBytes, 1))))") {
                    downloader.downloadRecommendedPack(plan: catalog?.plan, catalog: catalog?.models ?? VoiceModelEntry.bundled)
                }
                .foregroundStyle(Palette.ink)

                if askDownloader.state != .ready && ModelDownloader.available {
                    Button("Download all recommended Ask and Voice models") {
                        askDownloader.start(mobileData: false)
                        downloader.downloadRecommendedPack(plan: catalog?.plan, catalog: catalog?.models ?? VoiceModelEntry.bundled)
                    }
                    .foregroundStyle(Palette.ink)
                }

                if downloader.network == .mobileOnly || downloader.network == .lowData {
                    Button("Download now on mobile data") {
                        downloader.downloadRecommendedPack(
                            plan: catalog?.plan,
                            catalog: catalog?.models ?? VoiceModelEntry.bundled,
                            mobileData: true
                        )
                    }
                    .foregroundStyle(Palette.ink)
                }
            }

            if !downloader.installedIds.isEmpty && !isBusy {
                Button("Remove voice downloads", role: .destructive) { confirmRemove = true }
            }
        } header: {
            Text("Voice on this \(PlatformDevice.word)")
        } footer: {
            Text("Downloads once over Wi-Fi and stays on this \(PlatformDevice.word). Nothing you say leaves your home.")
                .hfText(.small)
                .foregroundStyle(Palette.ink2)
        }
        .listRowBackground(Palette.row)
    }

    private var readAloudSection: some View {
        Section {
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
            .foregroundStyle(Palette.ink)
        } header: {
            Text("Spoken answers")
        }
        .listRowBackground(Palette.row)
    }

    private var voicePresetSection: some View {
        Section {
            ForEach(voices) { preset in
                Button {
                    settings.voiceId = preset.id
                    save()
                } label: {
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(preset.name).hfText(.item).foregroundStyle(Palette.ink)
                            Text(preset.line).hfText(.small).foregroundStyle(Palette.ink2)
                        }
                        Spacer()
                        if settings.voiceId == preset.id {
                            Image(systemName: "checkmark")
                                .foregroundStyle(Palette.ink)
                        }
                    }
                }
            }
        } header: {
            Text("Ask's voice")
        }
        .listRowBackground(Palette.row)
    }

    private var wakeWordSection: some View {
        Section {
            Toggle("Listen for \"\(settings.wakePhrase)\"", isOn: Binding(
                get: { settings.wakeWordEnabled },
                set: { on in
                    settings.wakeWordEnabled = on
                    save()
                }
            ))
            .foregroundStyle(Palette.ink)
        } header: {
            Text("Hands-free")
        } footer: {
            Text("Listens on this \(PlatformDevice.word) only while Homefellow is open. Turn on for a kitchen display or desk.")
                .hfText(.small)
                .foregroundStyle(Palette.ink2)
        }
        .listRowBackground(Palette.row)
    }

    private var componentsSection: some View {
        Section {
            ForEach(packEntries) { entry in
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(entry.name).hfText(.item).foregroundStyle(Palette.ink)
                        Text(entry.line).hfText(.small).foregroundStyle(Palette.ink2)
                    }
                    Spacer()
                    if downloader.isInstalled(entry) {
                        Image(systemName: "checkmark.circle.fill")
                            .foregroundStyle(Palette.ink2)
                            .accessibilityLabel("Downloaded")
                    } else {
                        Text(entry.sizeWords).hfText(.small).foregroundStyle(Palette.ink3)
                    }
                }
            }
        } header: {
            Text("Included in the voice pack")
        }
        .listRowBackground(Palette.row)
    }

    private func save() {
        let updated = settings
        Task {
            if let kept = try? await store.read({ try await $0.setVoiceSettings(updated) }) {
                settings = kept
            }
        }
    }
}
