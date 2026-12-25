import AppKit
import SwiftUI

// Ask on a Mac (docs/app.md section 19, "Ask"; "On a Mac"): the iPhone's chat and behaviour, in the Mac's shape. The
// chats are a column at the left where the iPhone has its drawer: a search of their titles and questions (⌘F), the
// chats grouped Today, Yesterday, Earlier this week and Earlier, each with the faces of who and what it was about
// (and a calendar mark for days) and when it was last asked; right-click or Delete to delete, at once; "No chats
// yet."; at its foot, that chats stay on this Mac and where Ask runs, which opens Settings on its Ask tab. Beside it,
// the place's bar (Ask, and New chat, ⌘N, shown only once there's something to start again from) over the chat
// (MacAskChat.swift). Ask opens on the latest chat; an answer forming goes on while another place is on screen. With
// "Ask through Home hub" on, a new chat is the home hub's. The state is the iPhone's own AskSession, kept for as long
// as the app runs.

/// The Ask place's chat and mic, kept while other places are on screen.
@MainActor
enum MacAsk {
    static private(set) var session = AskSession(hubChat: .shared)
    static private(set) var dictation = AskDictation(recogniser: OnDeviceSpeech())

    static func accessChanged() {
        session.newChat(forgettingHub: false)
        session = AskSession(hubChat: .shared)
        let old = dictation
        dictation = AskDictation(recogniser: OnDeviceSpeech())
        Task { await old.cancel() }
        loaded = false
    }

    /// The latest chat has been opened once, at the first showing.
    static var loaded = false
}

struct MacAskView: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    @Environment(\.openSettings) private var openSettings
    @State private var chats: [ChatSummary]?
    @State private var search = ""
    /// Moves on to put the typing in the chats' search (⌘F).
    @State private var searching = 0

    private var session: AskSession { MacAsk.session }
    private var keeper: AskReadyKeeper { AskReadyKeeper.shared }
    /// The chat's voice, for the stage this place hosts over its whole page.
    @State private var voice = MacVoiceLink()

    var body: some View {
        // Nothing asked yet: the welcome, on the paper. Render it immediately on frame 1 rather than blocking behind
        // a blank Color.clear while `askModel()` / `askChats()` hydrate from Core.
        let welcome = MacAskChat.isBlank(session, store: store)
        let showsHeader = !(welcome && !showsChatsColumn)
        return VStack(alignment: .leading, spacing: MacPage.gutter) {
            // The place's name in Gloock, as every place's, with its promise under it; New chat once there's
            // something to start again from (never a dimmed button that looks broken).
            if showsHeader {
                MacPageHeader("Ask", subtitle: "Chats stay on this \(PlatformDevice.word).") {
                    if canStartNew {
                        Button { newChat() } label: { MacHeaderLabel("New chat", symbol: "square.and.pencil") }
                            .buttonStyle(.macHeaderQuiet)
                            .keyboardShortcut("n", modifiers: .command)
                            .help("New chat (⌘N)")
                    }
                }
            }
            // The chat is one card on the paper; the chats are a card of their own beside it once there's a first
            // chat (until then the chat has the place's width).
            if !showsChatsColumn {
                chatPane(welcome: welcome, header: showsHeader)
            } else {
                GeometryReader { geo in
                    HStack(alignment: .top, spacing: MacPage.gutter) {
                        MacAskChatsColumn(chats: chats, search: $search, searching: $searching, current: session.chat, store: store,
                                          placeName: AskChatRules.placeName(hub: session.hubChat?.isOn(store) == true, model: session.model),
                                          choose: { id in Task { await open(id) } },
                                          delete: { id in Task { await delete(id) } },
                                          openAskUses: openAskUses)
                            // The chats give way first in a narrow window, as a list column does.
                            .frame(width: MacColumnsWidth.list(preferred: 260, available: geo.size.width - MacPage.gutter))
                            .macCard(clips: true)
                        chatPane(welcome: welcome, header: showsHeader)
                    }
                }
            }
        }
        .macPage(sidebarShown: router.sidebarShown)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(MacPalette.paper)
        // A spoken turn's stage, over the whole place (its header, the chats and the chat), beside the navigation
        // column: the chat is whole under it and shows again as the turn ends.
        .overlay { MacVoiceStageHost(link: voice, session: session, store: store, underToolbar: true) }
        .ignoresSafeArea(.container, edges: .top)
        .navigationTitle("Ask")
        .modifier(MacHidesToolbarTitle(hidden: true))
        .task { await appeared() }
        // The keeper set the model (the download is here): read it, answer a kept question, and load it.
        .onChange(of: keeper.changed) {
            Task {
                await session.reloadModel(store)
                await warm()
            }
        }
        // Ask's setting changed in the Settings window, with Ask on screen: read it again, as the iPhone does when Ask
        // uses closes (the readiness line, a kept question, "Ask runs…" and the failure words follow).
        .onReceive(NotificationCenter.default.publisher(for: .askModelChanged)) { _ in
            Task {
                await MacAskSetting.reread(session, store)
                await warm()
            }
        }
        .onChange(of: session.chat) { _, chat in
            if router.selectedChatID != chat { router.selectedChatID = chat }
            Task { await loadChats() }
        }
        .onChange(of: session.lines.count) { Task { await loadChats() } }
        .onChange(of: router.selectedChatID) { _, id in
            // Open in Ask from a page's sheet, or the chats column.
            guard id != session.chat, let id else { return }
            Task { await open(id) }
        }
        .onChange(of: session.showsHub(store)) { _, hub in
            if hub { session.hubChat?.resume(store) } else { session.hubChat?.pause() }
        }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            session.cameToFront(store)
        }
        .onDisappear {
            // The answer goes on being stepped along, quietly, while another place is on screen.
            session.pause()
            Task { _ = try? await store.read { try await $0.askWarmStop() } }
        }
    }

    /// The chats column comes once there's a first chat (or a search under way).
    private var showsChatsColumn: Bool { !((chats ?? []).isEmpty && search.isEmpty) }

    /// The chat: a card on the paper once something's asked; before that the welcome, on the paper itself.
    @ViewBuilder
    private func chatPane(welcome: Bool, header: Bool) -> some View {
        let pane = VStack(spacing: 0) {
            // The place's header says chats stay here: the empty chat doesn't say it again.
            MacAskChat(session: session, store: store, router: router, dictation: MacAsk.dictation, chatsColumnSaysItStays: true,
                       onCard: true, welcome: true, welcomeGloock: !header, voiceLink: voice)
        }
        .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity)
        if welcome {
            pane
        } else {
            pane.macCard(clips: true)
        }
    }

    /// Ask shown: the first time, the model and the latest chat; after, the model again and the answer brought back
    /// on screen. A chat asked for from elsewhere (Open in Ask) is opened. Then the model is loaded ahead, once.
    private func appeared() async {
        MacAskMemory.start(store) { MacAsk.session.working }
        if !MacAsk.loaded {
            MacAsk.loaded = true
            await session.load(store)
        } else {
            await session.reloadModel(store)
        }
        if let asked = router.selectedChatID, asked != session.chat {
            await session.open(asked, store)
        } else if router.selectedChatID == nil, session.chat != nil {
            router.selectedChatID = session.chat
        }
        session.resume(store)
        await loadChats()
        await warm()
    }

    /// Has the chosen model read the guidance while the person looks at Ask, so the first question is quicker; not
    /// while a download runs, nor without room for it on this Mac.
    private func warm() async {
        let downloader = ModelDownloader.shared
        let room = MacAskMemory.enoughMemory(for: downloader.model)
        guard MacAskMemory.shouldWarm(model: session.model, hub: session.showsHub(store), state: downloader.state, enoughRoom: room) else { return }
        _ = try? await store.read { [today = store.today] in try await $0.askWarm(today: today, modelsFolder: ModelDownloader.folder) }
    }

    /// New chat is offered once there's something to start again from: a chat open, an answer forming, or the home
    /// hub's chat with a question in it.
    private var canStartNew: Bool {
        if session.chat != nil || session.working { return true }
        guard session.showsHub(store), let hub = session.hubChat else { return false }
        return !hub.exchanges.isEmpty || hub.openQuestion != nil
    }

    private func newChat() {
        session.newChat()
        router.selectedChatID = nil
    }

    private func open(_ id: RowID) async {
        await session.open(id, store)
        router.selectedChatID = session.chat
    }

    private func loadChats() async {
        chats = (try? await store.read { try await $0.askChats() }) ?? []
    }

    /// A chat goes at once, with no question; the one on screen becomes a new, empty chat.
    private func delete(_ id: RowID) async {
        chats?.removeAll { $0.id == id }
        _ = try? await store.read { try await $0.askDeleteChat(id) }
        session.forgetDraft(id)
        if id == session.chat {
            session.newChat(forgettingHub: false)
            router.selectedChatID = nil
        }
        await loadChats()
    }

    private func openAskUses() {
        router.settingsTab = "ask"
        openSettings()
    }
}

/// The chats, in a column: search, the groups, and the foot.
struct MacAskChatsColumn: View {
    let chats: [ChatSummary]?
    @Binding var search: String
    @Binding var searching: Int
    let current: RowID?
    let store: HomeStore
    let placeName: String
    let choose: (RowID) -> Void
    let delete: (RowID) -> Void
    let openAskUses: () -> Void

    var body: some View {
        let shown = AskDrawerList.matching(chats ?? [], search)
        let groups = AskDrawerList.groups(shown, today: store.today, zone: store.zone)
        VStack(alignment: .leading, spacing: 0) {
            if let chats, chats.isEmpty {
                // Nothing to search or list yet: one quiet line in the middle of the column, under a chat symbol, in
                // place of the field and the list (as the phones' drawer).
                VStack(spacing: MacSpace.s) {
                    Image(systemName: "text.bubble").font(.system(size: 28, weight: .regular)).foregroundStyle(MacPalette.ink3)
                        .accessibilityHidden(true)
                    Text(AskDrawerList.noChats).macText(.body).foregroundStyle(MacPalette.ink2)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                chatList(groups: groups, shown: shown.count)
            }

            // The column's foot: where Ask runs (the place's header holds the privacy promise; docs/app.md section 19).
            VStack(alignment: .leading, spacing: MacSpace.xxs) {
                MacHairline().padding(.bottom, MacSpace.xxs)
                Button(action: openAskUses) {
                    HStack {
                        Text("Ask runs \(placeName)").macText(.body).foregroundStyle(MacPalette.ink)
                        Spacer()
                        Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
                    }
                    .frame(minHeight: 32)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
            }
            .padding(.horizontal, MacSpace.m)
            .padding(.bottom, MacSpace.xs)
        }
    }

    /// A search over the chats, and the chats grouped by when; a search that finds none says so.
    private func chatList(groups: [(name: String, chats: [ChatSummary])], shown: Int) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            searchField.padding(MacSpace.s)
            MacHairline()
            // The chosen chat on the app's ink wash (as the sidebar's place), never the system's cool grey bar.
            List {
                if let empty = AskDrawerList.emptyLine(all: chats, shown: shown, search: search) {
                    Text(empty).macText(.body).foregroundStyle(MacPalette.ink2)
                }
                ForEach(groups, id: \.name) { group in
                    Section {
                        ForEach(group.chats) { chat in
                            Button { if chat.id != current { choose(chat.id) } } label: {
                                row(chat)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .contentShape(Rectangle())
                                    .background(
                                        RoundedRectangle(cornerRadius: MacCard.inner, style: .continuous)
                                            .fill(chat.id == current ? MacPalette.selection : .clear)
                                            .padding(.horizontal, -MacSpace.xs)
                                    )
                            }
                            .buttonStyle(.macRowHover(chosen: chat.id == current, vertical: 0, radius: MacCard.inner))
                            .accessibilityAddTraits(chat.id == current ? .isSelected : [])
                                .contextMenu { Button("Delete", role: .destructive) { delete(chat.id) } }
                        }
                    } header: {
                        Text(group.name).macText(.small).foregroundStyle(MacPalette.ink2)
                    }
                }
            }
            .listStyle(.sidebar)
            .scrollContentBackground(.hidden)
            .onDeleteCommand { if let current { delete(current) } }
            .frame(minHeight: 0, maxHeight: .infinity)
        }
    }

    /// The Mac's own search field; ⌘F reaches it from anywhere in Ask.
    private var searchField: some View {
        MacSearchField(text: $search, prompt: "Search chats", focusRequest: searching)
            .background {
                Button("") { searching += 1 }
                    .keyboardShortcut("f", modifiers: .command)
                    .opacity(0)
                    .frame(width: 0, height: 0)
                    .accessibilityHidden(true)
            }
    }

    private func row(_ chat: ChatSummary) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(chat.title.isEmpty ? "New chat" : chat.title).macText(.item).foregroundStyle(MacPalette.ink).lineLimit(2)
            HStack(spacing: MacSpace.xs) {
                faces(chat)
                Text(AskDrawerList.when(chat.lastAt, today: store.today, zone: store.zone)).macText(.small).foregroundStyle(MacPalette.ink2)
            }
        }
        .padding(.vertical, MacSpace.xxs)
    }

    @ViewBuilder private func faces(_ chat: ChatSummary) -> some View {
        let about = chat.about ?? []
        if !about.isEmpty || chat.days == true {
            // Side by side, each whole: never a badge sitting on a face.
            HStack(spacing: 3) {
                ForEach(about.prefix(3), id: \.entity) { a in
                    let e = store.entity(a.entity)
                    MacAvatarView(store: store, id: a.entity, name: e?.name ?? a.name, picture: e?.picture, size: 18)
                }
                if chat.days == true {
                    Image(systemName: "calendar").font(.system(size: 9, weight: .medium)).foregroundStyle(MacPalette.ink2)
                        .frame(width: 18, height: 18)
                        .background(MacPalette.ink.opacity(0.07), in: Circle())
                }
            }
            .accessibilityHidden(true)
        }
    }
}
