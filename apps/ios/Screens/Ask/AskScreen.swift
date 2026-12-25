import SwiftUI
import os

// docs/app.md section 19, "Ask": the Ask tab, always the chat: there's nothing to choose here. The model on this
// iPhone gets itself ready (AskReady.swift); until it is, one quiet line says how it's going, and a question asked
// meanwhile is kept and answered as soon as it's ready. Choosing how Ask answers is Settings' "Ask uses"
// (AskModelScreen). A phone that can run no model says so, with a way to Settings. The toolbar has Chats at the left
// and a compose button at the right. With "Ask through Home hub" on, a new chat is the home hub's (Core/HubAsk.swift),
// asked after again whenever Ask comes back on screen.

struct AskScreen: View {
    @Environment(HomeStore.self) private var store
    @State private var session = AskSession(hubChat: .shared)
    @State private var downloader = ModelDownloader.shared
    /// The chats drawer, slid in over the chat (never over the tab bar).
    @State private var drawerOpen = false
    @State private var dictation = AskDictation(recogniser: AskScreen.recogniser())
    @State private var showingModel = false
    @Environment(Router.self) private var router
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.widthTier) private var tier
    private var keeper: AskReadyKeeper { AskReadyKeeper.shared }

    var body: some View {
        Group {
            // Nothing drawn while another tab is on screen, so the download and the keeper never redraw Ask under
            // another tab's scrolling; on coming back the chat is made again, at its latest exchange.
            if !session.loaded || router.place != .ask {
                Color.clear
            } else if cantRun {
                AskCantRun { router.present(.settings) }
            } else if tier == .wide {
                // At wide, the chats are a column beside the chat (300 pt), never a drawer over it.
                HStack(spacing: 0) {
                    chatsColumn
                        .frame(width: 300)
                        .background(Palette.paper.ignoresSafeArea())
                    Rectangle().fill(Palette.hairline).frame(width: 1).ignoresSafeArea()
                    AskChatView(session: session, downloader: downloader, dictation: dictation, chooseModel: { showingModel = true })
                }
            } else {
                AskChatView(session: session, downloader: downloader, dictation: dictation, chooseModel: { showingModel = true })
                    .offset(x: drawerOpen && !reduceMotion ? 28 : 0)
                    .overlay {
                        // The chat dims behind the drawer; a tap on it closes the drawer.
                        Color.black.opacity(drawerOpen ? 0.25 : 0)
                            .ignoresSafeArea(edges: .top)
                            .allowsHitTesting(drawerOpen)
                            .onTapGesture { setDrawer(false) }
                            .accessibilityHidden(true)
                    }
                    .overlay(alignment: .leading) { drawer }
                    // A swipe in from the leading edge opens it.
                    .overlay(alignment: .leading) {
                        Color.clear.frame(width: 20).contentShape(Rectangle())
                            .gesture(DragGesture(minimumDistance: 20).onEnded { g in
                                if g.translation.width > 40, abs(g.translation.height) < g.translation.width { setDrawer(true) }
                            })
                            .allowsHitTesting(!drawerOpen)
                    }
            }
        }
        .sheetBackground()
        .onChange(of: router.toTop[.ask]) { if drawerOpen { setDrawer(false) } }
        .toolbar(drawerOpen ? .hidden : .visible, for: .navigationBar)
        .toolbar {
            if session.loaded && !cantRun && tier != .wide {
                ToolbarItem(placement: .topBarLeading) {
                    // The chats so far, as iOS shows a history: the clock, not a hamburger.
                    Button("Chats", systemImage: "clock.arrow.circlepath") { setDrawer(true) }
                        .accessibilityIdentifier("ask:chats")
                }
                // New chat only when there's a chat to start over from, in ink: never a grey glyph that looks broken.
                if canStartNew {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("New chat", systemImage: "square.and.pencil") { session.newChat() }
                    }
                }
            }
        }
        .task {
            #if DEBUG
            // Walk-throughs only: `-HFAskModelURL http://127.0.0.1:11434 -HFAskModelName qwen3.8:27b-mlx` points Ask
            // at a model before the tab shows, as Settings' Ask uses would.
            if let url = UserDefaults.standard.string(forKey: "HFAskModelURL"), let name = UserDefaults.standard.string(forKey: "HFAskModelName") {
                _ = try? await store.read { try await $0.setAskModel(.address(url: url, model: name)) }
            }
            if UserDefaults.standard.bool(forKey: "HFAskOnDevice") {
                _ = try? await store.read { [file = downloader.model.file] in try await $0.setAskModel(.onDevice(file: file)) }
            }
            // Walk-throughs only: `-HFAskAwayAt 5 -HFAskAwayFor 40` goes to Today 5 s after the tab opens and comes back
            // 40 s later, as someone switching tabs while an answer forms.
            let awayAt = UserDefaults.standard.double(forKey: "HFAskAwayAt"), awayFor = UserDefaults.standard.double(forKey: "HFAskAwayFor")
            if awayAt > 0, awayFor > 0, !AskPlaces.awayDone {
                AskPlaces.awayDone = true
                Task { @MainActor [router] in
                    try? await Task.sleep(for: .seconds(awayAt))
                    router.place = .today
                    try? await Task.sleep(for: .seconds(awayFor))
                    router.place = .ask
                }
            }
            #endif
            await session.load(store)
            await warm()
            switch AskPlaces.take() {
            #if DEBUG
            case "seed-untagged"?:
                await AskUntaggedSeed.runOnce(store)
            #endif
            case "new"?: session.newChat()
            case "download"?:
                keeper.look()
            case "chats"?: setDrawer(true)
            case "model"?: showingModel = true
            case "demo"?:
                session.newChat()
                await session.send(AskWording.suggestions(animals: store.lists.animals.map(\.name), hasVet: true)[0], store)
            case let other? where other.hasPrefix("q-"):
                session.newChat()
                await session.send(String(other.dropFirst(2)).removingPercentEncoding ?? "", store)
            default: break
            }
        }
        // The keeper set the model (the download is here): read it, answer a kept question, and load the model; only
        // while Ask is the tab on screen (otherwise when it's next opened), never under another tab's scrolling.
        .onChange(of: keeper.changed) {
            guard router.place == .ask else { return }
            Task {
                await session.reloadModel(store)
                await warm()
            }
        }
        // Nothing of Ask's runs while another tab is on screen: an answer forming waits in the core and is collected
        // when Ask is shown again.
        .onChange(of: router.place) { _, place in
            if place == .ask {
                Task {
                    await session.reloadModel(store)
                    session.resume(store)
                    await warm()
                }
            } else {
                session.pause()
            }
        }
        // iOS lets no app use the graphics processor in the background: a question running is paused (the chat says
        // so on return, with Carry on) and the model let go.
        .onChange(of: scenePhase) { _, phase in
            if phase == .background { Task { await session.wentToBackground(store) } }
            // Back from the background: a question left with the home hub meanwhile is asked after again.
            if phase == .active, router.place == .ask { session.cameToFront(store) }
        }
        // "Ask through Home hub" turned on or off, or the hub's address saved or forgotten: the hub's chat is asked
        // after only while it's the chat on screen.
        .onChange(of: session.showsHub(store)) { _, hub in
            if hub, router.place == .ask { session.hubChat?.resume(store) } else if !hub { session.hubChat?.pause() }
        }
        // Low memory: the model on this iPhone is let go; the next question loads it again.
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.didReceiveMemoryWarningNotification)) { _ in
            Task { try? await store.read { try await $0.askReleaseModel() } }
        }
        // Leaving the tab stops a warm-up still running.
        .onDisappear { Task { try? await store.read { try await $0.askWarmStop() } } }
        .sheet(isPresented: $showingModel, onDismiss: { Task { await session.reloadModel(store); await warm() } }) {
            NavigationStack {
                AskModelScreen(downloader: downloader)
                    .toolbar {
                        ToolbarItem(placement: .topBarTrailing) { Button("Done") { showingModel = false } }
                    }
            }
            .presentationDragIndicator(.visible)
        }
    }
}

/// The first time: "Ask about your home", then two ways in of equal weight, each saying what it means: a small
/// model downloaded to this iPhone (nothing leaves it), or a computer at home (and what goes to it). A build with no
/// download address says the small model isn't available and leads with the computer. Once a download starts, its
extension AskScreen {
    /// The drawer, at the leading edge over the chat: 85% of the width (on an iPad, no wider than 420 pt, as a
    /// sidebar is), sliding in (fading, with Reduce Motion).
    @ViewBuilder var drawer: some View {
        GeometryReader { geo in
            if drawerOpen {
                AskDrawer(
                    current: session.chat,
                    placeName: session.hubChat?.isOn(store) == true ? "through your home hub"
                        : session.model?.isOnDevice == false ? "on a computer at home" : "on this \(PlatformDevice.word)",
                    newChat: { session.newChat(); setDrawer(false) },
                    choose: { id in Task { await session.open(id, store) }; setDrawer(false) },
                    onDeleted: { id in session.forgetDraft(id); if id == session.chat { session.newChat(forgettingHub: false) } },
                    openAskUses: { setDrawer(false); showingModel = true }
                )
                .frame(width: min(geo.size.width * 0.85, 420))
                .frame(maxHeight: .infinity)
                .background {
                    Rectangle().fill(Palette.sheet)
                        .shadow(color: .black.opacity(0.22), radius: 20, x: 12)
                        .ignoresSafeArea(edges: .top)
                }
                .transition(reduceMotion ? .opacity : .move(edge: .leading))
                .gesture(DragGesture(minimumDistance: 20).onEnded { g in
                    if g.translation.width < -50 { setDrawer(false) }
                })
                .accessibilityAddTraits(.isModal)
                .accessibilityAction(.escape) { setDrawer(false) }
                .onKeyPress(.escape) { setDrawer(false); return .handled }
            }
        }
    }

    /// At wide, the chats as a column of their own beside the chat: read again when a chat starts or changes.
    var chatsColumn: some View {
        AskDrawer(
            current: session.chat,
            placeName: session.hubChat?.isOn(store) == true ? "through your home hub"
                : session.model?.isOnDevice == false ? "on a computer at home" : "on this \(PlatformDevice.word)",
            newChat: { session.newChat() },
            choose: { id in Task { await session.open(id, store) } },
            onDeleted: { id in session.forgetDraft(id); if id == session.chat { session.newChat(forgettingHub: false) } },
            openAskUses: { showingModel = true }
        )
        .id("\(session.chat ?? "")|\(session.lines.count)")
    }

    /// A phone that can run no model, with no model chosen and no home hub to ask instead.
    var cantRun: Bool { session.model == nil && SmallModel.fitting().isEmpty && !session.showsHub(store) }

    /// New chat is offered once there's something to start again from: a chat open, an answer forming, or the home
    /// hub's chat with a question in it.
    var canStartNew: Bool {
        if session.chat != nil || session.working { return true }
        guard session.showsHub(store), let hub = session.hubChat else { return false }
        return !hub.exchanges.isEmpty || hub.openQuestion != nil
    }

    /// Opens or closes the drawer; opening it lowers the keyboard.
    func setDrawer(_ open: Bool) {
        if open {
            UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
        }
        withAnimation(reduceMotion ? .easeOut(duration: 0.2) : .smooth(duration: 0.38)) { drawerOpen = open }
    }

    /// The recogniser for the mic: a scripted one in walk-throughs (`-HFAskSpeechScript "When is…"`), else Apple's
    /// speech on this iPhone only.
    static func recogniser() -> SpeechRecogniser? {
        #if DEBUG
        if let script = UserDefaults.standard.string(forKey: "HFAskSpeechScript") {
            return ScriptedSpeech(script.split(separator: " ").map(String.init), gap: .milliseconds(450))
        }
        #endif
        return OnDeviceSpeech()
    }

    /// Has the chosen model read the guidance while the person looks at the tab, so the first question doesn't pay
    /// for loading the model (on this iPhone) or for the computer reading the guidance (at home). Not while a model
    /// is downloading, nor on the device when the phone is short of memory; stopped when the tab is left.
    func warm() async {
        #if DEBUG
        if UserDefaults.standard.object(forKey: "HFAskWarm") != nil, !UserDefaults.standard.bool(forKey: "HFAskWarm") { return }
        #endif
        guard let model = session.model, !session.showsHub(store) else { return }
        switch downloader.state {
        case .downloading, .waitingForWiFi, .checking: return
        default: break
        }
        if model.isOnDevice, !AskWarming.enoughMemory(for: downloader.model) { return }
        _ = try? await store.read { try await $0.askWarm(today: store.today, modelsFolder: ModelDownloader.folder) }
    }
}

/// When there's room to load a model ahead of a question.
enum AskWarming {
    /// Room for the model and as much again for working, as iOS says this app may still use. The simulator says
    /// nothing (0): it has the computer's memory.
    static func enoughMemory(for model: SmallModel, available: Int = Int(os_proc_available_memory())) -> Bool {
        available == 0 || Int64(available) > model.bytes * 2
    }
}

/// A phone with too little memory for any model on it: says so plainly, with the one way on.
struct AskCantRun: View {
    let openSettings: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.m) {
                Text("Ask about your home").hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                Text(AskWording.cantRun).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                Button("Open Settings") { openSettings() }.buttonStyle(.main)
            }
            .padding(.top, Space.l)
            .sideMargins()
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// "How Ask works": one short page on the two ways: a model on this iPhone, and what "a computer at home" means
/// (what kind, the program it needs, where its address is); in a build with no download, that a model on this
/// iPhone is coming.
struct AskComputerHelp: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.l) {
                Text("How Ask works").hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                ForEach(AskWording.computerHelp(downloadAvailable: ModelDownloader.available), id: \.heading) { part in
                    VStack(alignment: .leading, spacing: Space.xs) {
                        Text(part.heading).hfText(.item).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                        Text(part.text).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
            .sideMargins()
            .padding(.vertical, Space.l)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .sheetBackground()
        .navigationBarTitleDisplayMode(.inline)
    }
}

#Preview("First time") {
    NavigationStack { AskScreen() }.environment(HomeStore.preview()).environment(Router())
}
