import SwiftUI

// docs/app.md section 20, Settings' "Ask uses", the one place to choose how Ask answers, kept on this iPhone only.
// First where Ask runs: On this iPhone, or A computer at home. On this iPhone there's nothing to pick: the model
// recommended for its memory downloads by itself, and one section says where it stands (a line, and a progress bar
// while it comes), with "Keep Ask ready on this iPhone". A computer at home: Address, Model and Test (sun), with a
// line naming what leaves the phone. How Ask works is the last row of Where Ask runs. For testing (Settings → About), the same screen with
// `forTesting` lists the models this iPhone can run, with Thinking and Remove download. In a household with a home
// hub this iPhone knows the address of (and only then), "Ask through Home hub" (Core/HubAsk.swift), off until turned on.

struct AskModelScreen: View {
    let downloader: ModelDownloader
    /// For testing: the models this iPhone can run to choose from, Thinking and Remove download, and nothing else.
    var forTesting = false
    @Environment(HomeStore.self) private var store
    @State private var choice: AskModelChoice?
    @State private var address = ""
    @State private var modelName = ""
    @State private var testing = false
    @State private var testJob: Task<Void, Never>?
    @State private var saveFailed = false
    @State private var tested: String?
    @State private var testFailed = false
    @State private var confirmRemove = false
    /// A model tapped while it downloads: Ask uses it once it's here.
    @State private var waitingFor: SmallModel?
    @State private var keep = AskReady.keep
    @State private var changesMode: AskChangesMode = .confirmAll
    @SwiftUI.AppStorage(SmallModel.testingShowAllKey) private var showAllModels = false

    /// Where Ask runs, as shown: on this iPhone, or a computer at home (an address).
    @State private var place: AskPlace = .phone

    var body: some View {
        ScrollViewReader { scroller in
        Form {
            if forTesting {
                onPhone
            } else {
                Section {
                    ForEach(AskWording.placesOffered(downloadAvailable: ModelDownloader.available), id: \.self) { p in
                        Button { choosePlace(p) } label: {
                            row(title: AskWording.placeName(p), detail: AskWording.placeLine(p), chosen: place == p)
                        }
                        .accessibilityIdentifier("ask:place:\(p.rawValue)")
                    }
                    // The help sits with the choice it explains (docs/app.md 20): the last row of Where Ask runs,
                    // with a chevron, never a lone one-row group closing the page.
                    NavigationLink("How Ask works") { AskComputerHelp() }
                        .foregroundStyle(Palette.ink)
                } header: {
                    Text("Where Ask runs")
                }
                .listRowBackground(Palette.row)

                switch place {
                case .phone: phoneStatus
                case .home: atHome
                }

                throughHub

                if RustVoiceAudioRuntime.available || !VoicePackDownloader.shared.installedIds.isEmpty {
                    voiceSection
                }

                Section {
                    ForEach(AskChangesMode.allCases, id: \.self) { mode in
                        Button {
                            Task {
                                do {
                                    let saved = try await store.read { try await $0.setAskChangesPolicy(mode) }
                                    changesMode = saved.mode
                                } catch { saveFailed = true }
                            }
                        } label: {
                            row(title: mode.title, detail: mode.detail, chosen: changesMode == mode)
                        }
                        .accessibilityIdentifier("ask:changes:\(mode.rawValue)")
                    }
                } header: {
                    Text("Changes Ask proposes")
                }
                .listRowBackground(Palette.row)
            }
        }
        .paperList()
        #if DEBUG
        // Screenshots only: `-HFAskSettingsScroll thinking` shows the Thinking setting.
        .task(id: choice) {
            if UserDefaults.standard.string(forKey: "HFAskSettingsScroll") == "thinking", choice != nil {
                try? await Task.sleep(for: .milliseconds(300))
                scroller.scrollTo("thinking", anchor: .center)
            }
        }
        #endif
        }
        .navigationTitle(forTesting ? "Ask's model" : "Ask uses")
        .navigationBarTitleDisplayMode(.inline)
        .task {
            choice = try? await store.read { try await $0.askModel() }
            if let policy = try? await store.read({ try await $0.askChangesPolicy() }) {
                changesMode = policy.mode
            }
            place = AskPlace(choice)
            if !ModelDownloader.available { place = .home }
            if case .address(let url, let model)? = choice {
                place = .home
                address = url
                modelName = model
            }
        }
        .onDisappear { testJob?.cancel() }
        .alert("Couldn’t save the Ask setting", isPresented: $saveFailed) {
            Button("OK") {}
        } message: {
            Text("Reopen Ask settings and try again.")
        }
        .onChange(of: downloader.state) {
            if downloader.state == .ready, let m = waitingFor, m == downloader.model { use(m) }
        }
        .onChange(of: keep) { _, on in
            AskReady.keep = on
            if on { AskReadyKeeper.shared.start(store) }
            // Turned off, a download under way stops, keeping what came, so it carries on from there when turned
            // on again (phones have no Cancel download).
            else if AskWording.stopsOnKeepOff(downloader.state) { downloader.cancel() }
        }
        .confirmationDialog("Remove the small model from this \(PlatformDevice.word)?", isPresented: $confirmRemove, titleVisibility: .visible) {
            Button("Remove download", role: .destructive) { remove() }
            Button("Cancel", role: .cancel) {}
        }
    }

    /// On this iPhone, as a person sees it: nothing to pick. Where the recommended model stands, in a line, with a
    /// progress bar while it comes; and keeping it ready.
    @ViewBuilder private var phoneStatus: some View {
        if SmallModel.fitting().isEmpty {
            Section {
                Text(AskWording.cantRun).hfText(.body).foregroundStyle(Palette.ink2)
            }
            .listRowBackground(Palette.row)
        } else {
            Section {
                VStack(alignment: .leading, spacing: Space.xs) {
                    Text(AskWording.phoneStatus(state: downloader.state, wait: AskReadyKeeper.shared.waiting, keep: keep))
                        .hfText(.item).foregroundStyle(Palette.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    if case .downloading(let done, let total) = downloader.state, total > 0 {
                        ProgressView(value: Double(min(done, total)), total: Double(total))
                            .tint(Palette.ink)
                            .accessibilityLabel("Download")
                    }
                }
                .padding(.vertical, Space.xxs)
                .accessibilityElement(children: .combine)
                .accessibilityIdentifier("ask:phone-status")
                Toggle("Keep Ask ready on this \(PlatformDevice.word)", isOn: $keep)
                    .font(.onest(17, follows: .body))
                    .foregroundStyle(Palette.ink)
                    .accessibilityIdentifier("ask:keep")
                if downloader.state != .ready, keep, downloader.network == .mobileOnly || downloader.network == .lowData {
                    Button("Download now on mobile data") { downloader.start(mobileData: true) }
                }
            } header: {
                Text("Ask's model")
            } footer: {
                Text(AskWording.keepLine).hfText(.small).foregroundStyle(Palette.ink2)
            }
            .listRowBackground(Palette.row)
        }
    }

    /// "Voice" section: opens `AskVoiceSettingsScreen` for one-tap voice pack download, voice picker, and wake word.
    private var voiceSection: some View {
        let voice = VoicePackDownloader.shared
        return Section {
            NavigationLink {
                AskVoiceSettingsScreen(downloader: voice, askDownloader: downloader)
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Voice").hfText(.item).foregroundStyle(Palette.ink)
                    Text(!RustVoiceAudioRuntime.available ? "Manage earlier downloads" :
                         voice.state == .ready ? "Ready on this \(PlatformDevice.word)" : "Speak to Ask and hear answers aloud")
                        .hfText(.small)
                        .foregroundStyle(Palette.ink2)
                }
            }
            .accessibilityIdentifier("ask:voice-settings")
        } header: {
            Text("Voice")
        }
        .listRowBackground(Palette.row)
    }

    /// "Ask through Home hub", for this iPhone only: shown only with a home hub this iPhone knows the address of.
    @ViewBuilder private var throughHub: some View {
        if HubAskChat.offered(hub: store.hub) {
            let hubChat = HubAskChat.shared
            Section {
                Toggle(HubAskWords.toggle, isOn: Binding(get: { hubChat.enabled }, set: { hubChat.setEnabled($0) }))
                    .font(.onest(17, follows: .body))
                    .foregroundStyle(Palette.ink)
                    .accessibilityIdentifier("ask:through-hub")
            } footer: {
                Text(HubAskWords.toggleLine(device: UIDevice.current.model)).hfText(.small).foregroundStyle(Palette.ink2)
            }
            .listRowBackground(Palette.row)
        }
    }

    /// For testing: device RAM + default tier diagnostics, an optional override to list models above this
    /// device's RAM tier, the models to choose from, Thinking for the one in use when it can think, keeping
    /// it ready, and removing it.
    @ViewBuilder private var onPhone: some View {
        let recommended = SmallModel.forPhone()
        Section {
            LabeledContent("Detected RAM", value: SmallModel.formattedMemory())
                .foregroundStyle(Palette.ink)
            LabeledContent("Default tier", value: recommended?.name ?? "None")
                .foregroundStyle(Palette.ink)
            Toggle("Show models above this \(PlatformDevice.word)'s RAM tier", isOn: $showAllModels)
                .font(.onest(17, follows: .body))
                .foregroundStyle(Palette.ink)
        } header: {
            Text("Device")
        } footer: {
            Text("Benchmark larger models to test speed and memory limits. Models above this \(PlatformDevice.word)'s RAM tier may crash.")
                .hfText(.small).foregroundStyle(Palette.ink2)
        }
        .listRowBackground(Palette.row)

        // A build with no download has no small model to offer: only one already here is listed.
        let models = SmallModel.allForTesting(includeAboveTier: showAllModels)
            .filter { ModelDownloader.available || ModelDownloader.isHere($0) }
        if models.isEmpty {
            Section {
                Text(AskWording.cantRun).hfText(.body).foregroundStyle(Palette.ink2)
            }
            .listRowBackground(Palette.row)
        } else {
            Section {
                ForEach(models) { m in
                    Button { chooseOnPhone(m) } label: {
                        row(title: AskWording.modelRow(m, recommended: m == recommended), detail: detail(m), chosen: choice?.onDeviceFile == m.file)
                    }
                }
                Toggle("Keep Ask ready on this \(PlatformDevice.word)", isOn: $keep)
                    .font(.onest(17, follows: .body))
                    .foregroundStyle(Palette.ink)
                    .accessibilityIdentifier("ask:keep")
                if downloader.state != .ready, keep, downloader.network == .mobileOnly || downloader.network == .lowData {
                    Button("Download now on mobile data") { downloader.start(mobileData: true) }
                }
                if downloader.state == .ready {
                    Button("Remove download", role: .destructive) { confirmRemove = true }
                }
            } header: {
                Text("Model")
            } footer: {
                Text(AskWording.keepLine).hfText(.small).foregroundStyle(Palette.ink2)
            }
            .listRowBackground(Palette.row)

            // Thinking, for the model in use on this iPhone when it can think.
            if let m = models.first(where: { $0.file == choice?.onDeviceFile }), m.canThink {
                let current = choice?.thinking ?? AskWording.defaultThinking
                Section {
                    Picker("Thinking", selection: Binding(get: { current }, set: { setThinking($0, m) })) {
                        ForEach(AskThinking.allCases, id: \.self) { Text(AskWording.thinkingName($0)).tag($0) }
                    }
                    .font(.onest(17, follows: .body))
                    .foregroundStyle(Palette.ink)
                    .accessibilityIdentifier("ask:thinking")
                } footer: {
                    Text(AskWording.thinkingLine(current)).hfText(.small).foregroundStyle(Palette.ink2)
                }
                .listRowBackground(Palette.row)
                .id("thinking")
            }
        }
    }

    /// A computer at home: its address and model, Test (sun), and what leaves the phone, naming the home's names.
    @ViewBuilder private var atHome: some View {
        Section {
            // A placeholder that reads as one: grey words saying "for example", never a link already filled in.
            TextField("Address", text: $address, prompt: Text("For example, http://192.0.2.20:8080").foregroundStyle(Palette.ink3))
                .keyboardType(.URL)
                .textContentType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .accessibilityLabel("Address")
            TextField("Model", text: $modelName, prompt: Text("Model name").foregroundStyle(Palette.ink3))
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .accessibilityLabel("Model")
        } header: {
            Text("Computer at home")
        } footer: {
            VStack(alignment: .leading, spacing: Space.xs) {
                // The address as it will be used, "/v1" and all, so nothing is added without a word.
                if let used = AskWording.addressAsUsed(address), used != address.trimmingCharacters(in: .whitespacesAndNewlines) {
                    Text("Ask will use \(used)").hfText(.small).foregroundStyle(Palette.ink2)
                }
                Text(AskWording.addressLine(names: store.everyone.map(\.name))).hfText(.small).foregroundStyle(Palette.ink2)
            }
        }
        .listRowBackground(Palette.row)

        Section {
            Button(testing ? "Testing…" : "Test") { testJob = Task { await test() } }
                .buttonStyle(.main)
                .disabled(testing || address.trimmingCharacters(in: .whitespaces).isEmpty || modelName.trimmingCharacters(in: .whitespaces).isEmpty)
                .listRowInsets(EdgeInsets())
                .listRowBackground(Color.clear)
            if let tested {
                Group {
                    if testFailed { FailedLine(text: tested) } else { Text(tested).hfText(.body).foregroundStyle(Palette.ink2) }
                }
                .listRowBackground(Color.clear)
            }
        }
    }

    /// Choosing where Ask runs: on this iPhone, the model here (if one is) is used at once; at home, Ask goes on as
    /// it is until an address answers Test.
    private func choosePlace(_ p: AskPlace) {
        guard p != place else { return }
        testJob?.cancel()
        Haptics.selection()
        place = p
        tested = nil
        guard p == .phone, choice?.isOnDevice != true else { return }
        if downloader.state == .ready { use(downloader.model); return }
        // Nothing here yet: the computer's address is forgotten so the model here comes (the keeper never downloads
        // while an address is set), and Ask uses it once it's here.
        Task {
            if case .address? = choice {
                do {
                    choice = try await AskModelActions.update(nil, replacing: choice, store: store)
                } catch {
                    place = AskPlace(choice)
                    saveFailed = true
                    return
                }
            }
            if !keep { keep = true; AskReady.keep = true }
            AskReadyKeeper.shared.start(store)
        }
    }

    private func row(title: String, detail: String?, chosen: Bool) -> some View {
        HStack(spacing: Space.s) {
            VStack(alignment: .leading, spacing: Space.xxs) {
                Text(title).hfText(.item).foregroundStyle(Palette.ink)
                if let detail { Text(detail).hfText(.small).foregroundStyle(Palette.ink2) }
            }
            Spacer(minLength: Space.s)
            if chosen { Image(systemName: "checkmark").foregroundStyle(Palette.ink).accessibilityHidden(true) }
        }
        .frame(minHeight: Space.tapTarget)
        // At the very largest sizes a long word ("Recommended") would break in two: these rows stop a size short.
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(chosen ? [.isButton, .isSelected] : .isButton)
    }

    /// Its name, small, or how its download stands. Nothing about it changes what Ask uses.
    private func detail(_ m: SmallModel) -> String {
        let inUse = choice?.onDeviceFile == m.file
        let base: String
        if m != downloader.model {
            base = ModelDownloader.isHere(m) ? "\(m.name), \(m.sizeWords) on this \(PlatformDevice.word)" : m.name
        } else {
            switch downloader.state {
            case .ready: base = inUse ? "In use. \(m.name), \(m.sizeWords) on this \(PlatformDevice.word)" : "\(m.name), \(m.sizeWords) on this \(PlatformDevice.word)"
            case .downloading(let done, let total): base = AskWording.progress(done, of: total)
            case .checking: base = "Checking the download…"
            case .waitingForWiFi: base = "Waiting for Wi-Fi"
            default: base = m.name
            }
        }
        guard m.exceedsTier() else { return base }
        let tag = ProcessInfo.processInfo.physicalMemory < m.memoryNeeded ? "Above RAM tier (may crash)" : "Other platform tier"
        return "\(base) · \(tag)"
    }

    /// A model on this iPhone: chosen at once when it's here. Otherwise its download starts (a download of another
    /// stops, keeping what came), and whatever Ask uses now stays in use until it's here; then Ask uses it.
    private func chooseOnPhone(_ m: SmallModel) {
        tested = nil
        Haptics.selection()
        downloader.select(m)
        // The keeper watches again, and puts it in use when it's here even if this screen has closed.
        AskReadyKeeper.shared.start(store)
        guard downloader.state == .ready else {
            if case .downloading = downloader.state { return }
            waitingFor = m
            downloader.start()
            return
        }
        use(m)
    }

    private func use(_ m: SmallModel) {
        place = .phone
        waitingFor = nil
        Task {
            do {
                choice = try await AskModelActions.use(m, replacing: choice, downloader: downloader, store: store)
            } catch is CancellationError {
                return
            } catch {
                place = AskPlace(choice)
                saveFailed = true
            }
        }
    }

    /// The person's own thinking choice for the model on this iPhone, kept on this iPhone and given to every call.
    private func setThinking(_ t: AskThinking, _ m: SmallModel) {
        Haptics.selection()
        Task {
            do {
                choice = try await AskModelActions.update(.onDevice(file: m.file, thinking: t), replacing: choice, store: store)
            } catch { saveFailed = true }
        }
    }

    /// Tests the address, in the background, asking a few times a second how it went; when it answers, Ask uses
    /// it from now on. Nothing waits on the model meanwhile.
    private func test() async {
        testing = true
        defer { testing = false }
        let candidate = AskModelChoice.address(url: address, model: modelName)
        do {
            let result = try await AskModelActions.test(candidate, replacing: choice, store: store) {
                !Task.isCancelled && place == .home && candidate == .address(url: address, model: modelName)
            }
            choice = result.model
            if case .address(let url, _)? = choice { address = url }
            tested = AskWording.tested(seconds: result.seconds)
            testFailed = false
            Haptics.success()
        } catch is CancellationError {
            return
        } catch {
            tested = AskWording.tested(seconds: nil, failure: AskFailure(error))
            testFailed = true
        }
    }

    /// Removes the download; it doesn't come back by itself until "Keep Ask ready" is on again.
    private func remove() {
        Task {
            do {
                choice = try await AskModelActions.remove(downloader, store: store)
                keep = false
            } catch { saveFailed = true }
        }
    }
}
