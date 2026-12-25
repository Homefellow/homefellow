import AppKit
import SwiftUI

// Settings › Ask on a Mac (docs/app.md section 20, "Ask uses"; the iPhone's AskModelScreen; "On a Mac"): Where Ask
// runs, On this Mac or A computer at home, each with its line, one checked. On this Mac there's nothing to pick: the
// model made for this Mac's memory, one section saying where it stands with a track while it comes, Keep Ask ready
// on this Mac, and (a Mac exception, its model is several GB) one Download button, with Cancel download
// while it comes. A computer at home: Address and Model with their examples, the address as it will be used, a line
// naming what leaves the Mac, and Test (sun), which keeps the address once it answers. Ask through Home hub where it
// applies; then How Ask works. The models to choose from, Thinking and Remove download are under For testing
// (About). The words are the iPhone's (AskWording).

struct MacAskSettingsTab: View {
    let store: HomeStore

    @State private var choice: AskModelChoice?
    @State private var place: AskPlace = .phone
    @State private var keep = AskReady.keep
    @State private var changesMode: AskChangesMode = .confirmAll
    @State private var address = ""
    @State private var modelName = ""
    @State private var testing = false
    @State private var testJob: Task<Void, Never>?
    @State private var saveFailed = false
    @State private var tested: String?
    @State private var testFailed = false
    @State private var helping = false

    private var downloader: ModelDownloader { ModelDownloader.shared }

    var body: some View {
        Form {
            Section("Where Ask runs") {
                ForEach(MacAskSettings.places(downloadAvailable: ModelDownloader.available), id: \.self) { p in
                    Button { choosePlace(p) } label: {
                        HStack(spacing: MacSpace.s) {
                            Image(systemName: place == p ? "largecircle.fill.circle" : "circle")
                                .foregroundStyle(place == p ? MacPalette.ink : MacPalette.ink2)
                                .accessibilityHidden(true)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(AskWording.placeName(p)).macText(.item).foregroundStyle(MacPalette.ink)
                                // On this Mac said by its size, as the chat offers it, never "a small model" for
                                // many gigabytes; said once, by the model's own row below while that row offers it.
                                if p != .phone || !offerRowShown {
                                    Text(p == .phone ? MacAskReady.offer(downloader.model) : AskWording.placeLine(p))
                                        .macText(.small).foregroundStyle(MacPalette.ink2)
                                }
                            }
                            Spacer()
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover)
                    .accessibilityAddTraits(place == p ? [.isButton, .isSelected] : .isButton)
                }
                // How Ask works, on the two ways: a row of the group that chooses between them, not a card of its own.
                Button { helping = true } label: {
                    HStack(spacing: MacSpace.s) {
                        Text("How Ask works").macText(.item).foregroundStyle(MacPalette.ink)
                        Spacer(minLength: 0)
                        Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3).accessibilityHidden(true)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
            }

            switch place {
            case .phone: onThisMac
            case .home: atHome
            }

            if HubAskChat.offered(hub: store.hub) {
                Section {
                    Toggle(HubAskWords.toggle, isOn: Binding(get: { HubAskChat.shared.enabled }, set: { HubAskChat.shared.setEnabled($0) }))
                } footer: {
                    MacFooter(HubAskWords.toggleLine(device: "Mac"))
                }
            }

            MacAskVoiceSettingsSection(store: store, askDownloader: downloader)

            Section("Changes Ask proposes") {
                ForEach(AskChangesMode.allCases, id: \.self) { mode in
                    Button {
                        Task {
                            do {
                                let saved = try await store.read { try await $0.setAskChangesPolicy(mode) }
                                changesMode = saved.mode
                            } catch { saveFailed = true }
                        }
                    } label: {
                        HStack(spacing: MacSpace.s) {
                            Image(systemName: changesMode == mode ? "largecircle.fill.circle" : "circle")
                                .foregroundStyle(changesMode == mode ? MacPalette.ink : MacPalette.ink2)
                                .accessibilityHidden(true)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(mode.title).macText(.item).foregroundStyle(MacPalette.ink)
                                Text(mode.detail).macText(.small).foregroundStyle(MacPalette.ink2)
                            }
                            Spacer()
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover)
                }
            }

        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .background(MacPalette.paper)
        .task { await load() }
        .onDisappear { testJob?.cancel() }
        .alert("Couldn’t save the Ask setting", isPresented: $saveFailed) {
            Button("OK") {}
        } message: {
            Text("Reopen Ask settings and try again.")
        }
        .onChange(of: downloader.state) { _, state in
            // Here now, and this Mac is where Ask runs: Ask uses it.
            if state == .ready, place == .phone, choice?.onDeviceFile != downloader.model.file { use(downloader.model) }
        }
        .onChange(of: keep) { _, on in
            AskReady.keep = on
            if on { AskReadyKeeper.shared.start(store) }
            // Turned off, a download under way stops, keeping what came.
            else if AskWording.stopsOnKeepOff(downloader.state) { downloader.cancel() }
        }
        .sheet(isPresented: $helping) { MacHowAskWorksSheet() }
        // Forgotten or chosen in For testing: read the choice again.
        .onReceive(NotificationCenter.default.publisher(for: .askModelChanged)) { _ in
            Task { choice = try? await store.read { try await $0.askModel() } }
        }
    }

    /// Whether the model's row below is the download's offer ("A download, about 16.7 GB…" with Download).
    private var offerRowShown: Bool {
        place == .phone && !SmallModel.fitting().isEmpty
            && MacAskSetting.offersDownload(state: downloader.state, keep: keep, available: ModelDownloader.isAvailable(for: downloader.model))
    }

    /// Where the model on this Mac stands, in words, with a track while it comes.
    @ViewBuilder
    private var onThisMac: some View {
        if SmallModel.fitting().isEmpty {
            Section { Text(AskWording.cantRun).macText(.body).foregroundStyle(MacPalette.ink2) }
        } else {
            Section {
                // Not here yet, with nothing under way: one clear state, the chat's own offer ("A download, about
                // 16.7 GB. Nothing you ask leaves it.") with Download trailing in its row, not "Off. Turn on…" over
                // a Download button.
                if MacAskSetting.offersDownload(state: downloader.state, keep: keep, available: ModelDownloader.isAvailable(for: downloader.model)) {
                    HStack(spacing: MacSpace.s) {
                        Text(MacAskReady.offer(downloader.model)).macText(.item).foregroundStyle(MacPalette.ink)
                            .fixedSize(horizontal: false, vertical: true)
                        Spacer(minLength: MacSpace.s)
                        Button("Download") {
                            keep = true
                            AskReady.keep = true
                            AskReadyKeeper.shared.start(store)
                        }
                    }
                } else {
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    Text(AskWording.phoneStatus(state: downloader.state, wait: AskReadyKeeper.shared.waiting, keep: keep))
                        .macText(.item).foregroundStyle(MacPalette.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    if case .downloading(let done, let total) = downloader.state, total > 0 {
                        ProgressView(value: Double(min(done, total)), total: Double(total)).accessibilityLabel("Download")
                    }
                    HStack {
                        switch downloader.state {
                        case .downloading:
                            Button("Cancel download") { downloader.cancel() }
                        case .notStarted, .stopped, .waitingForWiFi:
                            // Once Keep Ask ready is on, the keeper has it in hand (waiting for Wi-Fi, say): no second Download.
                            if ModelDownloader.isAvailable(for: downloader.model), !keep {
                                Button("Download") {
                                    // On Wi-Fi or a wire, never a hotspot by itself: the keeper starts it, or says
                                    // what it waits for (the chat offers Use mobile data then).
                                    keep = true
                                    AskReady.keep = true
                                    AskReadyKeeper.shared.start(store)
                                }
                            }
                        default:
                            EmptyView()
                        }
                    }
                }
                }
                Toggle("Keep Ask ready on this Mac", isOn: $keep)
                // The iPhone's way past the wait for Wi-Fi, on a hotspot or in Low Data Mode.
                if MacAskSetting.offersMobileData(state: downloader.state, keep: keep, network: downloader.network) {
                    Button("Download now on mobile data") { downloader.start(mobileData: true) }
                }
            } header: {
                Text("Ask's model")
            } footer: {
                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    MacFooter(AskWording.keepLine)
                    if let waits = MacAskSettings.waitsForDownload(model: downloader.model) {
                        Text(waits).macText(.small).foregroundStyle(MacPalette.ink2)
                    }
                }
            }
        }
    }

    /// A computer at home: its address and model, what leaves the Mac, and Test.
    @ViewBuilder
    private var atHome: some View {
        Section {
            TextField("Address", text: $address, prompt: Text(MacAskSettings.addressExample))
                .autocorrectionDisabled()
            TextField("Model", text: $modelName, prompt: Text(MacAskSettings.modelExample))
                .autocorrectionDisabled()
        } header: {
            Text("Computer at home")
        } footer: {
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                if let used = AskWording.addressAsUsed(address), used != address.trimmed {
                    Text("Ask will use \(used)").macText(.small).foregroundStyle(MacPalette.ink2)
                }
                Text(AskWording.addressLine(names: store.everyone.map(\.name))).macText(.small).foregroundStyle(MacPalette.ink2)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        Section {
            HStack {
                Button(testing ? "Testing…" : "Test") { testJob = Task { await test() } }
                    .buttonStyle(.macPrimary)
                    .disabled(testing || address.trimmed.isEmpty || modelName.trimmed.isEmpty)
                if let tested {
                    Text(tested).macText(.body).foregroundStyle(testFailed ? MacPalette.error : MacPalette.ink2)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }

    private func load() async {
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

    /// On this Mac: the model here is used at once, or (nothing here yet) the computer's address is forgotten so it
    /// comes, and Ask uses it once it's here. At home: Ask goes on as it is until an address answers Test.
    private func choosePlace(_ p: AskPlace) {
        guard p != place else { return }
        testJob?.cancel()
        place = p
        tested = nil
        guard p == .phone, choice?.isOnDevice != true else { return }
        if downloader.state == .ready { use(downloader.model); return }
        Task {
            if case .address? = choice {
                do {
                    choice = try await AskModelActions.update(nil, replacing: choice, store: store)
                } catch {
                    place = AskPlace(choice)
                    saveFailed = true
                    return
                }
                MacAskSetting.changed()
            }
            if !keep { keep = true; AskReady.keep = true }
            AskReadyKeeper.shared.start(store)
        }
    }

    private func use(_ m: SmallModel) {
        Task {
            do {
                choice = try await AskModelActions.use(m, replacing: choice, downloader: downloader, store: store)
                MacAskSetting.changed()
            } catch is CancellationError {
                return
            } catch {
                place = AskPlace(choice)
                saveFailed = true
            }
        }
    }

    /// Tests the address; when it answers, Ask uses it from now on.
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
            MacAskSetting.changed()
        } catch is CancellationError {
            return
        } catch {
            tested = AskWording.tested(seconds: nil, failure: AskFailure(error))
            testFailed = true
        }
    }
}

/// How Ask works: the two ways, what kind of computer and program a computer at home needs, and where to find its
/// address. The part about this Mac says the size of the model made for its memory.
struct MacHowAskWorksSheet: View {
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        // Something to read: its Done (Return) and its × (Escape) close it.
        MacModalSheet("How Ask works", width: 480, height: 540, scroll: .fills, spacing: MacSpace.l, escapes: true, close: { dismiss() }) {
            ForEach(MacHowAskWorks.parts(downloadAvailable: ModelDownloader.available, model: SmallModel.forPhone()), id: \.heading) { part in
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    Text(part.heading).macText(.heading).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                    Text(part.text).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                }
            }
        } foot: {
            MacSheetFoot(done: "Done") { dismiss() }
        }
    }
}

enum MacHowAskWorks {
    /// The iPhone's parts, with this Mac's own model in the first.
    static func parts(downloadAvailable: Bool, model: SmallModel?) -> [(heading: String, text: String)] {
        var parts = AskWording.computerHelp(downloadAvailable: downloadAvailable)
        if downloadAvailable, let model, let i = parts.firstIndex(where: { $0.heading == "On this Mac" }) {
            parts[i].text = "Ask gets the model made for this Mac's memory, \(model.name), \(model.sizeWords), the first time you choose Download. It runs on this Mac, and nothing you ask leaves it. Answers take longer than with a computer at home that has more memory."
        }
        return parts
    }
}
