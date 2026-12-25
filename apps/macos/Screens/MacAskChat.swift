import AppKit
import SwiftUI

// A chat on a Mac (docs/app.md section 19, "A chat"; the iPhone's AskChatView), the same in the Ask place and in Ask
// about Biscuit: the person's words at the right in an ink bubble; under them the trail of what Ask looked at, a
// chip a lookup (running ones breathing, found ones opening what they name, found-nothing ones dashed and quiet,
// folded past five); then the answer at the left in plain Onest, its words appearing as they're written. A sent
// question goes to the top and its answer grows down from under it. While it works, one line in plain words; a
// second after a long wait. An answer with no words says how it ended; a timed-out, cut-off or given-up one offers
// Try again; failures say what happened with Try again, Download it again and Ask uses… where they help. Older
// answers fold to six lines with More and Less. Right-click an answer for Copy and Ask again.
// The question box at the foot: the thing asked about as a chip with its ×, the field (Return sends, Shift-Return a
// new line, up to six lines), the mic (on this Mac alone) or send, Stop while it answers. While the model isn't here
// yet, one quiet line above the box says how it's going; on a Mac whose model is several GB, that line is the one
// Download. The state is the iPhone's AskSession.
// In the Ask place, a chat with nothing asked yet is a welcome on the paper rather than an empty card: the household's
// faces, "Ask about the Riveras" and one line on what it knows, then the question box in the middle of the place (the
// mic and Send in it), the three starter questions as cards under it, and under them one quiet line while the model
// isn't here yet. The first question sent, the chat takes its card and the box goes to the card's foot.

struct MacAskChat: View {
    let session: AskSession
    let store: HomeStore
    let router: MacRouter
    let dictation: AskDictation
    /// Asked from a page: the thing named in the question box, and its question asked about it.
    var named: String? = nil
    /// Asked from a page: a chip, or a way to Settings, closes the sheet first.
    var leaving: (() -> Void)? = nil
    /// The empty chat in the middle of the pane (the Ask place), or from its top (in the inspector, as an event's).
    var centresEmpty = true
    /// The chats column is beside it, its foot saying "Chats stay on this Mac.": the empty chat doesn't say it again.
    var chatsColumnSaysItStays = false
    /// In the Ask place, where the chat is a card on the paper under the place's own Gloock header: the empty chat's
    /// heading is Onest (the header holds the place's one Gloock), and the question box stands on the paper.
    var onCard = false
    /// In the Ask place: a chat with nothing asked yet is the welcome on the paper (the question box in the middle,
    /// the starters under it), not an empty card.
    var welcome = false
    /// The welcome's greeting in Gloock, where the place shows no header of its own over it.
    var welcomeGloock = true
    /// The place's own link to this chat's voice, where the place hosts the voice stage over its whole page (the Ask
    /// place); nil where the chat hosts it over itself (Ask about, in a sheet or the inspector).
    var voiceLink: MacVoiceLink? = nil
    #if DEBUG
    /// For the walk-through's pictures: a voice already in a state (ready for its phrase, in trouble), used as it is.
    var stagedVoice: VoiceSessionController? = nil
    #endif

    @Environment(\.openSettings) private var openSettings
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @SwiftUI.AppStorage(AskWorking.key) private var showWorking = AskWorking.shownByDefault
    @SwiftUI.AppStorage(AskTrail.showNothingKey) private var showNothing = AskTrail.showNothingByDefault
    @SwiftUI.AppStorage(AskReady.keepKey) private var keepStored: Bool?
    private var entry: AskSession.Draft { session.draft(store) }
    @State private var namedKept = true
    @State private var rechecking = false
    @State private var visibleHeight: CGFloat = 0
    /// The question box's width, for where the chip stands.
    @State private var boxWidth: CGFloat = 0
    @FocusState private var typing: Bool
    @Environment(\.scenePhase) private var scenePhase
    @State private var visible = false
    @State private var localVoice = LocalVoice()
    private var voiceController: VoiceSessionController? { localVoice.controller }
    @State private var ownVoice = MacVoiceLink()
    @State private var lastSpokenLineId: RowID?
    private var voice: MacVoiceLink { voiceLink ?? ownVoice }
    private var voicePack: VoicePackDownloader { VoicePackDownloader.shared }

    private var downloader: ModelDownloader { ModelDownloader.shared }
    private var onDevice: Bool { session.model?.isOnDevice == true }
    private var hub: HubAskChat? { session.showsHub(store) ? session.hubChat : nil }
    private var isWorking: Bool { hub?.working ?? session.working }
    private var keep: Bool { keepStored ?? AskReady.defaultKeep(for: downloader.model.bytes) }
    private var namedNow: String? { namedKept ? named : nil }
    private var canSend: Bool { !entry.submitting && !entry.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !isWorking }

    var body: some View {
        let lines = hub?.lines ?? session.lines
        let blank = welcome && MacAskChat.isBlank(session, store: store)
        return ZStack {
            if blank {
                welcomeBody
                    .transition(.opacity)
            } else {
                VStack(spacing: 0) {
                    conversation
                    readiness
                    if let vc = voiceController {
                        MacVoiceAmbient(controller: vc, link: voice, openVoiceSettings: openAskUses)
                    }
                    // Once there's a chat the box stays at the foot, so it never moves under an answer (Motion: the
                    // words never move).
                    questionBox
                }
                .transition(.opacity)
            }
        }
        // The welcome gives way to the chat in one short fade (nothing slides); with Reduce Motion, at once.
        .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: blank)
        .frame(minHeight: 0, maxHeight: .infinity)
        // A spoken turn's stage, over the chat itself where no place hosts it over its whole page.
        .overlay {
            if voiceLink == nil { MacVoiceStageHost(link: ownVoice, session: session, store: store) }
        }
        .onAppear { visible = true; voice.talk = startVoiceConversation }
        .onChange(of: scenePhase) { _, phase in
            if phase == .background { localVoice.close(); voice.controller = nil }
            if phase == .active && visible { Task { await configureVoice() } }
        }
        .onChange(of: voiceController?.isTurnActive ?? false) { _, on in
            // A turn starting takes the typing's focus (what's typed never goes into a box under the stage); a turn
            // ending forgets that the chat was chosen over the stage, so the next one opens the stage again.
            if on { typing = false } else { voice.chatChosen = false }
        }
        .modifier(SpeechLifecycle(access: store.accessGeneration, check: dictation.check, close: dictation.cancel))
        .task { await configureVoice() }
        .onChange(of: voicePack.installedIds) { Task { await configureVoice() } }
        .onReceive(NotificationCenter.default.publisher(for: .voiceSettingsChanged)) { _ in
            Task { await configureVoice() }
        }
        .onChange(of: session.partial) { _, newPartial in
            if !newPartial.isEmpty { voiceController?.onAskPartial(newPartial) }
        }
        .onChange(of: lines.last?.id) { _, _ in
            guard let last = lines.last, last.speaker == .homefellow else { return }
            if lastSpokenLineId == nil {
                lastSpokenLineId = last.id
                return
            }
            if last.id != lastSpokenLineId, !last.text.isEmpty {
                lastSpokenLineId = last.id
                voiceController?.onAskDone(last.text)
            }
        }
        .onDisappear {
            visible = false
            localVoice.close()
            voice.controller = nil
        }
    }

    /// Nothing asked yet in this chat, and nothing to say of one that stopped or failed: the Ask place's welcome.
    static func isBlank(_ session: AskSession, store: HomeStore) -> Bool {
        let hub = session.showsHub(store) ? session.hubChat : nil
        let lines = hub?.lines ?? session.lines
        guard lines.isEmpty, !(hub?.working ?? session.working) else { return false }
        if let hub { return hub.trouble == nil }
        return !session.waitingForModel && !session.pausedInBackground && !session.closedMidAnswer && session.failure == nil
    }

    // MARK: The welcome

    /// The Ask place before anything is asked, on the paper: the household's faces and the greeting, the question
    /// box, the starters, and how Ask is getting ready, one centred column a little above the place's middle.
    private var welcomeBody: some View {
        ScrollView {
            VStack(spacing: 0) {
                MacAskWelcomeHead(store: store, hub: hub != nil, gloock: welcomeGloock)
                    .padding(.bottom, MacSpace.l)
                if let vc = voiceController {
                    MacVoiceAmbient(controller: vc, link: voice, inline: true, openVoiceSettings: openAskUses)
                        .padding(.bottom, MacSpace.xs)
                }
                questionField(hero: true)
                MacAskStarters(store: store) { q in Task { await session.send(q, store) } }
                    .padding(.top, MacSpace.s)
                welcomeReadiness
                    .padding(.top, MacSpace.s)
            }
            .frame(maxWidth: MacAskLayout.welcome)
            .padding(.horizontal, MacSpace.xs)
            .padding(.top, MacSpace.m)
            // A little above the middle, where the eye rests.
            .padding(.bottom, MacSpace.xxl)
            .frame(maxWidth: .infinity, minHeight: visibleHeight, alignment: .center)
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize)
        .onScrollGeometryChange(for: CGFloat.self) { $0.containerSize.height } action: { _, h in visibleHeight = h }
    }

    /// Download is offered in the welcome: it is the place's sun until the model is here, and Send is ink beside it.
    private var offersDownload: Bool {
        session.loaded && hub == nil && session.model == nil && !SmallModel.fitting().isEmpty && MacAskReady.needsClick(keep: keep, model: downloader.model)
    }

    @ViewBuilder private var welcomeReadiness: some View {
        if session.loaded, hub == nil, session.model == nil, !SmallModel.fitting().isEmpty {
            MacAskReadiness(state: downloader.state, wait: AskReadyKeeper.shared.waiting, keep: keep, model: downloader.model,
                            download: startDownload, cancel: cancelDownload, useMobileData: { downloader.start(mobileData: true) },
                            openAskUses: openAskUses, banner: true)
        }
    }

    // MARK: The conversation

    private var conversation: some View {
        let lines = hub?.lines ?? session.lines
        let cut = lines.lastIndex { $0.speaker == .person } ?? lines.count
        let whole = AskChatRules.wholeAnswers(lines)
        return ScrollViewReader { scroller in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: MacSpace.l) {
                    if lines.isEmpty && !isWorking {
                        // The empty chat sits in the middle of the pane above the box, not at its top with a hole
                        // under it.
                        VStack(alignment: .leading, spacing: MacSpace.l) {
                            MacAskEmptyChat(store: store, hubFooter: hub != nil, saysItStays: !chatsColumnSaysItStays, gloock: !onCard, subject: namedNow) { q in
                                let question = AskAbout.question(q, about: namedNow)
                                Task { await session.send(question, store) }
                            }
                            // Getting Ask ready is the empty chat's own business, not a small line above the box.
                            readinessCard
                        }
                        .frame(maxWidth: .infinity, minHeight: centresEmpty ? max(visibleHeight - 2 * MacSpace.l, 0) : 0, alignment: .leading)
                    }
                    ForEach(Array(lines[..<cut].enumerated()), id: \.element.id) { n, line in
                        lineView(line, question: n > 0 ? lines[n - 1] : nil, folds: !whole.contains(line.id))
                    }
                    // The latest exchange, at least the pane's height: the question at the top, its answer under it.
                    VStack(alignment: .leading, spacing: MacSpace.l) {
                        Color.clear.frame(height: 1).id("latest")
                        ForEach(Array(lines[cut...].enumerated()), id: \.element.id) { n, line in
                            lineView(line, question: cut + n > 0 ? lines[cut + n - 1] : nil, folds: !whole.contains(line.id))
                        }
                        if !isWorking, let last = lines.last, last.speaker == .homefellow, AskChatRules.retried(last.ending),
                           let question = lines.last(where: { $0.speaker == .person })?.text {
                            MacAskTryAgain { Task { await session.send(question, store) } }
                        }
                        state
                    }
                    .frame(maxWidth: .infinity, minHeight: lines.isEmpty ? 0 : max(visibleHeight - 2 * MacSpace.l, 0), alignment: .topLeading)
                }
                .frame(maxWidth: MacAskLayout.column, alignment: .leading)
                .padding(MacSpace.l)
                .frame(maxWidth: .infinity)
            }
            .onScrollGeometryChange(for: CGFloat.self) { $0.containerSize.height } action: { _, h in visibleHeight = h }
            .frame(minHeight: 0, maxHeight: .infinity)
            .onChange(of: lines.count, initial: true) { showLatest(scroller, lines) }
            .onChange(of: session.chat) { showLatest(scroller, hub?.lines ?? session.lines) }
        }
    }

    private func showLatest(_ scroller: ScrollViewProxy, _ lines: [ChatLine]) {
        guard lines.contains(where: { $0.speaker == .person }) else { return }
        Task { @MainActor in scroller.scrollTo("latest", anchor: .top) }
    }

    private func lineView(_ line: ChatLine, question: ChatLine?, folds: Bool) -> some View {
        MacAskLineView(line: line, store: store, open: open, folds: folds, debug: showWorking, showNothing: showNothing,
                       modelName: AskWording.modelName(session.model),
                       askAgain: { q in Task { await session.send(q, store) } },
                       question: question?.speaker == .person ? question?.text : nil,
                       onConfirmProposal: { pid, edited in
                           guard await session.confirmProposal(messageId: line.id, proposalId: pid, editedPayload: edited, store: store) != nil else {
                               router.show(session.confirmationHint ?? "Couldn’t save this change. Check the details and try again.")
                               return
                           }
                       },
                       onConfirmAllProposals: {
                           guard await session.confirmAllProposals(messageId: line.id, store: store) else {
                               router.show(session.confirmationHint ?? "Some changes still need review.")
                               return
                           }
                       },
                       onDismissProposal: { pid in
                           guard await session.dismissProposal(messageId: line.id, proposalId: pid, store: store) else {
                               router.show("Couldn’t dismiss this change. Try again.")
                               return
                           }
                       },
                       onUndoProposal: { pid in
                           guard await session.undoProposal(messageId: line.id, proposalId: pid, store: store) else {
                               router.show("Couldn’t undo this change.")
                               return
                           }
                       })
            .id(line.id)
    }

    /// Under the latest exchange: the answer forming, the home hub's wait, a kept question, a close, or a failure.
    @ViewBuilder private var state: some View {
        if let hub {
            if hub.working {
                MacAskHubWorking(since: hub.since)
            } else if let trouble = hub.trouble {
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    Text(trouble.words).macText(.body).foregroundStyle(trouble.isWait ? MacPalette.ink2 : MacPalette.error)
                        .fixedSize(horizontal: false, vertical: true)
                    Button("Try again") { Task { await hub.retry(store) } }.buttonStyle(.macPush)
                }
            }
        } else if session.working {
            MacAskWorking(lookedUp: session.lookedUp, running: session.running, stage: session.stage, partial: session.partial,
                          first: session.firstSinceLaunch, since: session.workingSince, model: session.model,
                          today: store.today, store: store, debug: showWorking, showNothing: showNothing, open: open)
        } else if session.waitingForModel {
            Text(AskWording.kept).macText(.item).foregroundStyle(MacPalette.ink2)
        } else if session.pausedInBackground {
            carryOn(AskWording.pausedInBackground)
        } else if session.closedMidAnswer {
            carryOn(AskWording.closedMidAnswer)
        } else if let failure = session.failure, let words = AskWording.failure(failure, onDevice: onDevice) {
            failed(words, failure: failure)
        } else if session.failure == .noModel {
            // The model went (removed, or forgotten in Settings) as the question was asked: the setting is read again,
            // the readiness line above the box says why, and once a model is chosen again the question can be retried.
            Group {
                if session.model != nil { Button("Try again") { session.carryOn(store) }.buttonStyle(.macPush) }
            }
            .task { await MacAskSetting.reread(session, store) }
        }
    }

    private func carryOn(_ words: String) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            Text(words).macText(.body).foregroundStyle(MacPalette.ink2)
            Button("Carry on") { session.carryOn(store) }.buttonStyle(.macPush)
        }
    }

    private func failed(_ words: String, failure: AskFailure) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            if rechecking {
                MacCatchingUp(words: "Checking the download…")
            } else {
                Text(words).macText(.body).foregroundStyle(MacPalette.error).fixedSize(horizontal: false, vertical: true)
                HStack(spacing: MacSpace.s) {
                    if failure != .questionTooLong {
                        Button("Try again") { session.carryOn(store) }.buttonStyle(.macPush)
                    }
                    if AskChatRules.offersRedownload(failure, onDevice: onDevice, downloadAvailable: ModelDownloader.available) {
                        Button("Download it again") {
                            Task { await session.forgetModel(store, downloader: downloader, retry: true) }
                        }
                        .buttonStyle(.macPush)
                    }
                    if AskChatRules.offersAskUses(failure, onDevice: onDevice) {
                        Button("Ask uses…") { openAskUses() }.buttonStyle(.macPush)
                    }
                }
            }
        }
        // The model on this Mac wouldn't start: is the file what it should be? A bad one is thrown away.
        .task(id: failure) {
            guard failure == .modelBroken, onDevice, !rechecking else { return }
            rechecking = true
            let whole = await downloader.recheck()
            rechecking = false
            if !whole, !Task.isCancelled { await session.forgetModel(store, downloader: downloader, retry: false) }
        }
    }

    // MARK: Readiness

    /// While the model on this Mac isn't here: one quiet line with real progress or what to do, above the box.
    @ViewBuilder private var readinessCard: some View {
        if hub == nil, session.model == nil, !SmallModel.fitting().isEmpty {
            MacAskReadiness(state: downloader.state, wait: AskReadyKeeper.shared.waiting, keep: keep, model: downloader.model,
                            download: startDownload, cancel: cancelDownload, useMobileData: { downloader.start(mobileData: true) },
                            openAskUses: openAskUses, prominent: true, onCard: onCard)
                .padding(.top, MacSpace.xs)
        }
    }

    @ViewBuilder private var readiness: some View {
        let lines = hub?.lines ?? session.lines
        if hub == nil, session.model == nil, !SmallModel.fitting().isEmpty, !(lines.isEmpty && !isWorking) {
            MacAskReadiness(state: downloader.state, wait: AskReadyKeeper.shared.waiting, keep: keep, model: downloader.model,
                            download: startDownload, cancel: cancelDownload, useMobileData: { downloader.start(mobileData: true) },
                            openAskUses: openAskUses)
                .padding(.horizontal, MacSpace.l)
                .padding(.top, MacSpace.xs)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private func startDownload() {
        keepStored = true
        AskReadyKeeper.shared.start(store)
    }

    /// The Mac's Cancel download: what came is kept; it doesn't start again by itself.
    private func cancelDownload() {
        keepStored = false
        downloader.cancel()
    }

    // MARK: The question box

    /// The box at the conversation's foot, in the column.
    private var questionBox: some View {
        questionField()
            .frame(maxWidth: MacAskLayout.column)
            .padding(.horizontal, MacSpace.l)
            .padding(.top, MacSpace.s)
            .padding(.bottom, onCard ? MacSpace.m : MacSpace.s)
            .frame(maxWidth: .infinity)
    }

    /// The question box. `hero`: the welcome's, a card of its own on the paper with room round the typing, the mic
    /// and Send both in it from the start.
    private func questionField(hero: Bool = false) -> some View {
        let typeface: Font = hero ? .custom("Onest-Medium", size: 15, relativeTo: .body) : .mac(.item)
        // Beside the field while both fit on one line; in a narrow column (Ask about in the inspector) the chip
        // stands on its own line so the name and input both have room.
        let narrow = namedNow != nil && !dictation.isListening && boxWidth > 0 && boxWidth < MacQuestionBox.chipAboveUnder
        let stack = narrow ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0)) : AnyLayout(HStackLayout(alignment: .bottom, spacing: MacSpace.xs))
        return stack {
            if let n = namedNow, !dictation.isListening {
                // The thing asked about, as a chip; its × asks about the whole home instead.
                Button { namedKept = false } label: {
                    HStack(spacing: 4) {
                        Text(n).macText(.item).lineLimit(narrow ? 2 : 1)
                        Image(systemName: "xmark").font(.system(size: 9, weight: .bold))
                    }
                    .foregroundStyle(MacPalette.ink)
                    .padding(.horizontal, 10)
                    .frame(minHeight: 26)
                    .background(MacPalette.hairline, in: Capsule())
                }
                .buttonStyle(.macTileHover(.capsule))
                .help("Ask about the whole home instead")
                .accessibilityLabel("About \(n)")
                .accessibilityHint("Removes it, to ask about the whole home")
                .padding(.bottom, narrow ? 0 : 5)
                .padding(.top, narrow ? 6 : 0)
            }
            HStack(alignment: .bottom, spacing: MacSpace.xs) {
                if dictation.isListening {
                    Button { Task { await dictation.cancel() } } label: {
                        Image(systemName: "xmark").font(.system(size: 13, weight: .semibold)).foregroundStyle(MacPalette.ink)
                            .frame(width: 28, height: 28)
                    }
                    .buttonStyle(.macGlyphHover)
                    .help("Cancel")
                    .accessibilityLabel("Cancel")
                    .padding(.bottom, 4)
                }
                ZStack(alignment: .topLeading) {
                    if dictation.isListening {
                        listeningWords
                    } else {
                        if entry.text.isEmpty {
                            Text(namedNow == nil ? "Ask about your home or your week" : "Ask a question")
                                .font(typeface)
                                .foregroundStyle(MacPalette.ink3)
                                .allowsHitTesting(false)
                                .accessibilityHidden(true)
                        }
                        TextField("", text: Bindable(entry).text, axis: .vertical)
                            .textFieldStyle(.plain)
                            .font(typeface)
                            .foregroundStyle(MacPalette.ink)
                            .lineLimit(1...6)
                            .focused($typing)
                            .accessibilityLabel("Ask about your home or your week")
                            // Return sends, as a Mac's chat does; Shift-Return (or Option-Return) starts a new line.
                            .onKeyPress(.return, phases: .down) { press in
                                if press.modifiers.contains(.shift) || press.modifiers.contains(.option) {
                                    entry.text += "\n"
                                    return .handled
                                }
                                send()
                                return .handled
                            }
                    }
                }
                .padding(.vertical, hero ? 9 : 7)
                .frame(maxWidth: .infinity, alignment: .leading)
                trailing(hero: hero)
            }
        }
        .padding(.leading, hero ? MacSpace.m : MacSpace.s)
        .padding(.trailing, hero ? MacSpace.xs : 4)
        .padding(.vertical, hero ? MacSpace.xs : 2)
        // On a card's own white the box stands on the paper; on a sheet's cream, on the row's white; in the welcome
        // it is a card of its own.
        .modifier(MacQuestionBoxGround(hero: hero, onCard: onCard))
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { boxWidth = $0 }
        .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: dictation.isListening)
    }

    /// While listening: the settled words in ink, the guess in ink 2; "Listening…" before any.
    private var listeningWords: some View {
        Group {
            if case .listening(let final, let guess) = dictation.state, !(final.isEmpty && guess.isEmpty) {
                let gap = final.isEmpty || guess.isEmpty ? "" : " "
                Text("\(Text(final).foregroundStyle(MacPalette.ink))\(gap)\(Text(guess).foregroundStyle(MacPalette.ink2))")
            } else if case .preparing = dictation.state {
                Text("Getting speech ready…").foregroundStyle(MacPalette.ink3)
            } else {
                Text("Listening…").foregroundStyle(MacPalette.ink3)
            }
        }
        .font(.mac(.item))
        .fixedSize(horizontal: false, vertical: true)
        .accessibilityLabel("Listening")
    }

    @ViewBuilder private func trailing(hero: Bool) -> some View {
        if dictation.isListening {
            HStack(spacing: 3) {
                ForEach(0..<4, id: \.self) { i in
                    Capsule().fill(MacPalette.ink)
                        .frame(width: 3, height: reduceMotion ? 8 : 4 + 14 * CGFloat(dictation.level) * [0.6, 1, 0.8, 0.5][i])
                }
            }
            .frame(height: 30)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.12), value: dictation.level)
            .accessibilityHidden(true)
            disc("stop.fill", label: "Stop listening") {
                Task { [entry] in entry.text = AskDictation.appended(await dictation.stop(), to: entry.text) }
            }
        } else if isWorking {
            disc("stop.fill", label: "Stop") {
                voiceController?.cancelTurn()
                Task { await session.stop(store) }
            }
                .keyboardShortcut(".", modifiers: .command)
        } else if hero {
            // The welcome's box shows the mic (which types what's said), Voice (talking with Ask) and Send together:
            // Send in the sun (ink while Download is the sun).
            HStack(spacing: MacSpace.xxs) {
                if dictation.offered { micButton }
                voiceButton(height: 32)
                disc("arrow.up", label: "Send", sun: !offersDownload, side: 32, action: send)
                    .disabled(!canSend)
                    .opacity(canSend ? 1 : 0.4)
            }
        } else if canSend {
            disc("arrow.up", label: "Send", action: send)
        } else {
            // Nothing typed: the two ways to ask out loud, the quiet mic and Voice by name.
            if dictation.offered {
                Button(action: listen) {
                    Image(systemName: "mic").font(.system(size: 14, weight: .medium)).foregroundStyle(MacPalette.ink2)
                        .frame(width: 28, height: 28)
                }
                .buttonStyle(.macGlyphHover)
                .help("Dictate question")
                .accessibilityLabel("Dictate question")
            }
            voiceButton()
        }
    }

    /// Voice, by name: it opens the stage and a spoken turn; before the voice pack is here it says what it needs.
    @ViewBuilder private func voiceButton(height: CGFloat = 28) -> some View {
        if RustVoiceAudioRuntime.available {
            MacVoiceButton(ready: !voicePack.installedIds.isEmpty, height: height, talk: startVoiceConversation, openVoiceSettings: openAskUses)
        }
    }

    private var micButton: some View {
        Button(action: listen) {
            Image(systemName: "mic").font(.system(size: 15, weight: .medium)).foregroundStyle(MacPalette.ink)
                .frame(width: 30, height: 30)
        }
        .buttonStyle(.macGlyphHover)
        .help("Ask out loud")
        .accessibilityLabel("Ask out loud")
    }

    private func disc(_ symbol: String, label: String, sun: Bool = false, side: CGFloat = 28, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol).font(.system(size: side * 0.43, weight: .bold))
                .foregroundStyle(sun ? MacPalette.fixedInk : MacPalette.sheet)
                .frame(width: side, height: side)
                .background(sun ? MacPalette.sun : MacPalette.ink, in: Circle())
        }
        .buttonStyle(.macTileHover(.circle))
        .padding(1)
        .help(label)
        .accessibilityLabel(label)
    }

    private func listen() {
        dictation.begin(vocabulary: store.everyone.map(\.name))
        AskLog.memory("dictation_start", store: store)
        Task {
            try? await Task.sleep(for: .seconds(3))
            AskLog.memory("dictation_listening", store: store)
        }
    }

    private func send() {
        guard canSend else { return }
        voiceController?.onTextTurnStarted()
        session.submit(store, about: namedNow)
    }

    private func configureVoice(createIfNeeded: Bool = false, armWakeWord: Bool = true) async {
        #if DEBUG
        if let stagedVoice {
            localVoice.controller = stagedVoice
            voice.controller = stagedVoice
            return
        }
        #endif
        guard RustVoiceAudioRuntime.available else { return }
        let linesNow = hub?.lines ?? session.lines
        if lastSpokenLineId == nil, let lastReply = linesNow.last(where: { $0.speaker == .homefellow }) {
            lastSpokenLineId = lastReply.id
        }
        guard visible, scenePhase != .background else { return }
        await localVoice.configure(store, createIfNeeded: createIfNeeded, armWakeWord: armWakeWord) { transcript in
            Task { await session.send(transcript, store) }
        }
        voice.controller = localVoice.controller
    }

    private func startVoiceConversation() {
        Task {
            if let vc = voiceController, vc.isTurnActive {
                vc.cancelTurn()
                return
            }
            if voiceController == nil {
                await configureVoice(createIfNeeded: true, armWakeWord: false)
            }
            guard visible, scenePhase != .background else { return }
            await voiceController?.startTapToTalkAsync { transcript in
                Task { await session.send(transcript, store) }
            }
        }
    }

    /// A chip opens what it names: the day it read, a page, or the to-dos.
    private func open(_ l: LookedUp) {
        leaving?()
        MacAskChat.open(l, router: router)
    }

    static func open(_ l: LookedUp, router: MacRouter) {
        if let day = l.from {
            router.openDay(day)
        } else if let id = l.entity {
            router.openEntity(id)
        } else if l.lookup == "todos" {
            router.todayAllTodos = true
            router.section = .today
        }
    }

    /// Ask uses: the Settings window, on its Ask tab.
    private func openAskUses() {
        leaving?()
        router.settingsTab = "ask"
        openSettings()
    }
}

// MARK: - Pieces, each drawable on its own (and so for the walk-through's pictures)

/// The welcome's head: the faces of the household (who lives here, then its animals), "Ask about the Riveras" (the
/// place's one Gloock while it shows no header of its own), and one line on what Ask knows and where chats stay.
struct MacAskWelcomeHead: View {
    let store: HomeStore
    /// Asking through the home hub: the line says where the questions go.
    var hub = false
    var gloock = true

    /// Who's pictured: the people who live here, then the animals, five at most.
    static func faces(_ store: HomeStore) -> [EntitySummary] {
        Array((store.lists.people.filter { $0.livesHere != false } + store.lists.animals).prefix(5))
    }

    /// "Ask about the Riveras", or before the household has a name, "Ask about your home".
    static func greeting(_ household: String?) -> String {
        guard let name = household?.trimmed, !name.isEmpty else { return "Ask about your home" }
        return "Ask about \(SetupWords.midSentence(name))"
    }

    /// What it knows, then where what's asked stays (or goes).
    static func line(hub: Bool) -> String {
        let knows = MacSentenceLines.sentences(AskWording.emptyLine).first ?? AskWording.emptyLine
        return "\(knows) \(hub ? HubAskWords.emptyFooter : "Chats stay on this \(PlatformDevice.word).")"
    }

    var body: some View {
        let faces = Self.faces(store)
        VStack(spacing: 0) {
            HStack(spacing: -10) {
                ForEach(Array(faces.enumerated()), id: \.element.id) { n, face in
                    MacAvatarView(store: store, id: face.id, name: face.name, picture: face.picture, size: 44)
                        // Each face on a rim of the paper, so the ones side by side read as a family, not a smear.
                        .padding(2.5)
                        .background(MacPalette.paper, in: Circle())
                        .zIndex(Double(faces.count - n))
                }
            }
            .padding(.bottom, MacSpace.m)
            .accessibilityHidden(true)
            Text(Self.greeting(store.household?.name))
                .macText(gloock ? .display : .lead)
                .foregroundStyle(MacPalette.ink)
                .multilineTextAlignment(.center)
                .accessibilityAddTraits(.isHeader)
                .padding(.bottom, MacSpace.xxs)
            Text(Self.line(hub: hub))
                .macText(.body)
                .foregroundStyle(MacPalette.ink2)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity)
    }
}

/// The starter questions as cards under the welcome's question box, side by side where they fit: each with the face
/// of who it's about (or a symbol for days and to-dos); a click asks it.
struct MacAskStarters: View {
    let store: HomeStore
    let ask: (String) -> Void

    private static let radius: CGFloat = 14

    var body: some View {
        MacEqualGrid(minimum: 168, spacing: MacSpace.s, maxColumns: 3) {
            ForEach(AskChatRules.suggestions(store), id: \.self) { q in
                Button { ask(q) } label: {
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        MacAskStarterGlyph(store: store, question: q, side: 28)
                        Text(q).macText(.item).foregroundStyle(MacPalette.ink).multilineTextAlignment(.leading)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .padding(MacSpace.s)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .contentShape(RoundedRectangle(cornerRadius: Self.radius, style: .continuous))
                }
                .buttonStyle(.macTileHover(.rounded(Self.radius)))
                .macCard(radius: Self.radius)
                .accessibilityHint("Asks this")
            }
        }
    }
}

/// A starter question's picture: the face of the animal it names, or a symbol for days and to-dos.
struct MacAskStarterGlyph: View {
    let store: HomeStore
    let question: String
    var side: CGFloat = 26

    var body: some View {
        if let animal = store.lists.animals.first(where: { question.contains($0.name) }) {
            MacAvatarView(store: store, id: animal.id, name: animal.name, picture: animal.picture, size: side)
        } else {
            Image(systemName: AskWording.starterSymbol(question))
                .font(.system(size: side * 0.46, weight: .medium)).foregroundStyle(MacPalette.ink2)
                .frame(width: side, height: side)
                .background(MacPalette.ink.opacity(0.07), in: Circle())
        }
    }
}

/// The question box's ground: a quiet field with a hairline, or in the welcome a card of its own on the paper.
private struct MacQuestionBoxGround: ViewModifier {
    let hero: Bool
    let onCard: Bool

    func body(content: Content) -> some View {
        if hero {
            content.macCard(radius: 22)
        } else {
            content
                .background(RoundedRectangle(cornerRadius: 18, style: .continuous).fill(onCard ? MacPalette.paper.opacity(0.7) : MacPalette.row))
                .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1))
        }
    }
}

/// An empty chat: "Ask about your home" (the screen's one Gloock), the line on what it does, the three questions from
/// the household with their pictures, and that chats stay on this Mac. At the top.
struct MacAskEmptyChat: View {
    let store: HomeStore
    var hubFooter = false
    /// Off while the chats column's foot says it, so the promise is on screen once.
    var saysItStays = true
    /// The heading in Gloock (a sheet's, the inspector's); in the Ask place, whose header holds the Gloock, in Onest.
    var gloock = true
    var subject: String? = nil
    let ask: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(subject.map { "Ask about \($0)" } ?? "Ask about your home").macText(gloock ? .title : .lead).foregroundStyle(MacPalette.ink)
                .accessibilityAddTraits(.isHeader)
                .padding(.bottom, MacSpace.xxs)
            MacSentenceLines(subject == nil ? AskWording.emptyLine : AskWording.pageHint).macText(.body).foregroundStyle(MacPalette.ink2)
                .padding(.bottom, MacSpace.m)
            MacHairline()
            ForEach(subject == nil ? AskChatRules.suggestions(store) : AskWording.pageQuestions, id: \.self) { q in
                Button { ask(q) } label: {
                    HStack(spacing: MacSpace.s) {
                        MacAskStarterGlyph(store: store, question: q)
                        Text(q).macText(.item).foregroundStyle(MacPalette.ink).multilineTextAlignment(.leading)
                        Spacer(minLength: MacSpace.xs)
                        Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
                    }
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
                .accessibilityHint("Asks this")
                MacHairline()
            }
            if hubFooter || saysItStays {
                Text(hubFooter ? HubAskWords.emptyFooter : "Chats stay on this \(PlatformDevice.word).")
                    .macText(.small).foregroundStyle(MacPalette.ink2).padding(.top, MacSpace.s)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// The one quiet line while Ask isn't ready on this Mac, with what to do: Download (with A computer at home…) on a Mac
/// whose model waits for a click; how the download is going, with Cancel download; Use mobile data while it waits
/// for Wi-Fi; Ask uses while Keep Ask ready is off.
struct MacAskReadiness: View {
    let state: DownloadState
    let wait: AskReadyWait?
    let keep: Bool
    let model: SmallModel
    let download: () -> Void
    let cancel: () -> Void
    let useMobileData: () -> Void
    let openAskUses: () -> Void
    /// In the empty chat: the offer as the place's main content, Download its sun.
    var prominent = false
    /// On a card's own white (the Ask place), the offer's panel stands on the paper, in light and dark alike.
    var onCard = false
    /// Under the welcome's starters: one quiet banner on the paper, the words then what to do at its trailing end.
    var banner = false
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        if banner {
            if MacAskReady.needsClick(keep: keep, model: model), !isUnderWay {
                bannerGround {
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: MacSpace.s) {
                            bannerWords.fixedSize()
                            Spacer(minLength: MacSpace.xs)
                            bannerButtons
                        }
                        VStack(alignment: .leading, spacing: MacSpace.xs) {
                            bannerWords
                            bannerButtons
                        }
                    }
                }
            } else if AskWording.readiness(state: state, wait: wait, keep: keep) != nil {
                bannerGround { status }
            }
        } else {
            status
        }
    }

    private var bannerWords: some View {
        HStack(spacing: MacSpace.xs) {
            Image(systemName: "arrow.down.circle").font(.system(size: 14, weight: .regular)).foregroundStyle(MacPalette.ink2)
                .accessibilityHidden(true)
            Text(MacAskReady.offer(model)).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
        }
    }

    private var bannerButtons: some View {
        HStack(spacing: MacSpace.m) {
            Button("A computer at home…", action: openAskUses).buttonStyle(.macLink)
            if ModelDownloader.isAvailable(for: model) {
                Button("Download", action: download).buttonStyle(.macHeaderSun)
            }
        }
    }

    private func bannerGround<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
        return content()
            .padding(.leading, MacSpace.m)
            .padding(.trailing, MacSpace.s)
            .padding(.vertical, MacSpace.xs)
            .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
            .background(MacPalette.ink.opacity(0.04), in: shape)
            .overlay(shape.strokeBorder(MacPalette.hairline, lineWidth: 1 / max(displayScale, 1)))
    }

    @ViewBuilder private var status: some View {
        if MacAskReady.needsClick(keep: keep, model: model), !isUnderWay {
            if prominent {
                VStack(alignment: .leading, spacing: MacSpace.s) {
                    Text(MacAskReady.offer(model)).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                    HStack(spacing: MacSpace.m) {
                        if ModelDownloader.isAvailable(for: model) {
                            Button("Download", action: download).buttonStyle(.macHeaderSun)
                        }
                        Button("A computer at home…", action: openAskUses).buttonStyle(.macLink)
                    }
                }
                .padding(MacSpace.m)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(onCard ? MacPalette.paper.opacity(0.7) : MacPalette.row, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                .overlay {
                    if !onCard { RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1) }
                }
            } else {
                // Stacked when narrow: the words, then the buttons, which never wrap.
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: MacSpace.s) {
                        words(MacAskReady.offer(model)).fixedSize()
                        offerButtons
                        Spacer(minLength: 0)
                    }
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        words(MacAskReady.offer(model))
                        HStack(spacing: MacSpace.s) { offerButtons }
                    }
                }
            }
        } else if let line = AskWording.readiness(state: state, wait: wait, keep: keep) {
            HStack(spacing: MacSpace.s) {
                if case .downloading(let done, let total) = state, total > 0 {
                    ProgressView(value: Double(min(done, total)), total: Double(total))
                        .tint(MacPalette.ink).frame(width: 96).accessibilityHidden(true)
                }
                words(line)
                if case .downloading = state {
                    Button("Cancel download", action: cancel).buttonStyle(.macPush)
                } else if !keep {
                    Button("Ask uses", action: openAskUses).buttonStyle(.macPush)
                }
                // A Mac has no mobile data to offer: it waits for a connection.
                Spacer(minLength: 0)
            }
        }
    }

    @ViewBuilder private var offerButtons: some View {
        if ModelDownloader.isAvailable(for: model) {
            Button("Download", action: download).buttonStyle(.macPush)
        }
        Button("A computer at home…", action: openAskUses).buttonStyle(.macPush)
    }

    private var isUnderWay: Bool {
        switch state {
        case .downloading, .checking, .damaged, .notEnoughSpace: true
        default: false
        }
    }

    private func words(_ line: String) -> some View {
        Text(line).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
    }
}

/// While it works, laid out as the answer will be: the trail ("Looking", the running chip breathing), the line in
/// plain words, a second line after a long wait; then the words as they're written.
struct MacAskWorking: View {
    let lookedUp: [LookedUp]
    let running: [LookedUp]
    let stage: AskStage?
    let partial: String
    var first = false
    let since: Date?
    let model: AskModelChoice?
    let today: Day
    let store: HomeStore
    var debug = false
    var showNothing = true
    let open: (LookedUp) -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let writing = !partial.isEmpty
        let chips = AskTrail.chips(done: lookedUp, running: running, showNothing: showNothing, today: today)
        VStack(alignment: .leading, spacing: MacSpace.s) {
            MacAskTrailView(chips: chips, working: !writing, store: store, open: open, debug: debug)
            if writing {
                Text(AskWording.shown(partial)).macText(.item).foregroundStyle(MacPalette.ink).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    Text(debug
                         ? AskWording.doing(stage, afterLookups: !lookedUp.isEmpty) ?? AskWording.working(stage, running: running, lookedUp: lookedUp, today: today)
                         : AskWording.working(stage, running: running, lookedUp: lookedUp, first: first, today: today))
                        .macText(.body).foregroundStyle(MacPalette.ink2)
                        .fixedSize(horizontal: false, vertical: true)
                    if let since {
                        TimelineView(.periodic(from: since, by: 1)) { context in
                            if context.date.timeIntervalSince(since) >= AskWording.stillWorkingAfter {
                                Text(AskWording.stillWorking).macText(.body).foregroundStyle(MacPalette.ink2)
                            }
                        }
                    }
                    if debug, let name = AskWording.modelName(model) {
                        Text(name).font(.caption2.monospaced()).foregroundStyle(MacPalette.ink3)
                    }
                }
            }
        }
        .animation(reduceMotion ? nil : .easeOut(duration: 0.3), value: chips.map(\.id))
    }
}

/// While the home hub answers: "Asking your home hub…", and after a while "Still working on it…" under it.
struct MacAskHubWorking: View {
    let since: Date?

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.xxs) {
            Text(HubAskWords.asking).macText(.body).foregroundStyle(MacPalette.ink2)
            if let since {
                TimelineView(.periodic(from: since, by: 1)) { context in
                    if context.date.timeIntervalSince(since) >= HubAskWords.stillWorkingAfter {
                        Text(HubAskWords.stillWorking).macText(.body).foregroundStyle(MacPalette.ink2)
                    }
                }
            }
        }
    }
}

/// Try again, as the mock draws it: a hairline capsule with its arrow.
struct MacAskTryAgain: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Label("Try again", systemImage: "arrow.clockwise")
                .macText(.body)
                .foregroundStyle(MacPalette.ink)
                .padding(.horizontal, MacSpace.m)
                .frame(minHeight: 30)
                .overlay(Capsule().stroke(MacPalette.hairline, lineWidth: 1))
                .contentShape(Capsule())
        }
        .buttonStyle(.macTileHover(.capsule))
    }
}

/// One line: the person's in an ink bubble at the right; an answer under its trail, at the left, folding to six
/// lines with More (and Less) when it's an older one. Right-click it for Copy and Ask again (and, showing Ask's
/// working, Copy the workings).
struct MacAskLineView: View {
    let line: ChatLine
    let store: HomeStore
    let open: (LookedUp) -> Void
    var folds = false
    var debug = false
    var showNothing = true
    var modelName: String? = nil
    var askAgain: (String) -> Void = { _ in }
    var question: String? = nil
    var onConfirmProposal: (String, AskCardEdit?) async -> Void = { _, _ in }
    var onConfirmAllProposals: () async -> Void = {}
    var onDismissProposal: (String) async -> Void = { _ in }
    var onUndoProposal: (String) async -> Void = { _ in }
    @State private var expanded = false
    @State private var shownHeight: CGFloat = 0
    @State private var fullHeight: CGFloat = 0

    var body: some View {
        switch line.speaker {
        case .person:
            HStack {
                Spacer(minLength: 80)
                Text(line.text)
                    .macText(.item)
                    .foregroundStyle(MacPalette.sheet)
                    .textSelection(.enabled)
                    .padding(.horizontal, MacSpace.s)
                    .padding(.vertical, MacSpace.xs)
                    .background(MacPalette.ink, in: UnevenRoundedRectangle(topLeadingRadius: 16, bottomLeadingRadius: 16, bottomTrailingRadius: 4, topTrailingRadius: 16, style: .continuous))
            }
        case .homefellow:
            VStack(alignment: .leading, spacing: MacSpace.s) {
                MacAskTrailView(chips: AskTrail.chips(done: line.lookedUp, showNothing: showNothing, today: store.today), working: false,
                                store: store, open: open, debug: debug)
                answer
                    .contextMenu {
                        Button("Copy") { copy(answerText) }
                        if let question { Button("Ask again") { askAgain(question) } }
                        if debug { Button("Copy the workings") { copyWorkings() } }
                    }
                if let proposals = line.proposals, !proposals.isEmpty {
                    MacAskProposalsStackView(
                        messageId: line.id,
                        proposals: proposals,
                        onConfirm: onConfirmProposal,
                        onConfirmAll: onConfirmAllProposals,
                        onDismiss: onDismissProposal,
                        onUndo: onUndoProposal
                    )
                }
                if debug { workings }
            }
        }
    }

    private var answerText: String { AskChatRules.answerText(line) }

    private var answer: some View {
        let whole = expanded || !folds
        let cut = fullHeight > shownHeight + 1 && !whole
        // Folded, the answer's last shown line fades out (never cut with "…" after its own full stop).
        let fade = shownHeight > 0 ? max(0, 1 - 22 / shownHeight) : 1
        return VStack(alignment: .leading, spacing: MacSpace.xs) {
            Text(answerText).macText(.item)
                .foregroundStyle(AskChatRules.failedWords(line) ? MacPalette.error : MacPalette.ink)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: 640, alignment: .leading)
                .frame(height: cut && shownHeight > 0 ? shownHeight : nil, alignment: .top)
                .clipped()
                .mask {
                    LinearGradient(stops: [.init(color: .black, location: 0), .init(color: .black, location: cut ? fade : 1),
                                           .init(color: cut ? .clear : .black, location: 1)], startPoint: .top, endPoint: .bottom)
                }
                .background(alignment: .topLeading) {
                    ZStack(alignment: .topLeading) {
                        Text(answerText).macText(.item)
                            .lineLimit(AskWording.shownLines)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: 640, alignment: .leading)
                            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { shownHeight = $0 }
                        Text(answerText).macText(.item)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: 640, alignment: .leading)
                            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { fullHeight = $0 }
                    }
                    .hidden()
                    .accessibilityHidden(true)
                }
            if cut {
                Button { expanded = true } label: {
                    HStack(spacing: 3) {
                        Text("More")
                        Image(systemName: "chevron.down").font(.system(size: 9, weight: .semibold))
                    }
                }
                .buttonStyle(.macLink)
            } else if folds && expanded && fullHeight > 0 {
                Button("Less") { expanded = false }.buttonStyle(.macTextLink).macText(.body).foregroundStyle(MacPalette.ink)
            }
        }
    }

    private var workings: some View {
        VStack(alignment: .leading, spacing: MacSpace.xxs) {
            MacHairline()
            if let modelName { Text(modelName).font(.caption.monospaced()).foregroundStyle(MacPalette.ink3) }
            if let t = line.timings, !t.isEmpty {
                Text(t).font(.caption.monospaced()).foregroundStyle(MacPalette.ink3).fixedSize(horizontal: false, vertical: true)
            }
            Button("Copy the workings", action: copyWorkings).buttonStyle(.macTextLink).macText(.small).foregroundStyle(MacPalette.ink)
                .underline(color: MacPalette.hairline)
        }
        .frame(maxWidth: 640, alignment: .leading)
    }

    private func copy(_ s: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(s, forType: .string)
    }

    private func copyWorkings() { copy(AskTrail.workings(question: question, line: line, model: modelName)) }
}

/// A turn's trail: its label, the chips (folded past five), wrapping onto more rows.
struct MacAskTrailView: View {
    let chips: [TrailChip]
    let working: Bool
    let store: HomeStore
    let open: (LookedUp) -> Void
    var debug = false
    @State private var unfolded = false

    var body: some View {
        let (shown, more) = AskTrail.folded(chips, unfolded: unfolded)
        if !chips.isEmpty {
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                Text(AskTrail.label(working: working)).macText(.small).foregroundStyle(MacPalette.ink2)
                    .accessibilityAddTraits(.isHeader)
                MacFlowLayout(spacing: MacSpace.xs) {
                    ForEach(shown) { chip in
                        MacAskChipView(chip: chip, store: store, open: open, debug: debug)
                    }
                    if more > 0 {
                        Button { withAnimation(.easeOut(duration: 0.25)) { unfolded = true } } label: {
                            Text("+\(more)")
                                .macText(.small)
                                .foregroundStyle(MacPalette.ink)
                                .padding(.horizontal, MacSpace.s)
                                .frame(minHeight: 28)
                                .overlay(Capsule().stroke(MacPalette.hairline, lineWidth: 1))
                                .contentShape(Capsule())
                        }
                        .buttonStyle(.macTileHover(.capsule))
                        .accessibilityLabel("\(more) more")
                    }
                }
            }
        }
    }
}

/// One chip: the thing's face or a symbol, and its words. Running, its hairline breathes (still with Reduce
/// Motion); found, a click opens what it names; found nothing, it's dashed and quiet and opens nothing.
struct MacAskChipView: View {
    let chip: TrailChip
    let store: HomeStore
    let open: (LookedUp) -> Void
    var debug = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var breathe = false

    var body: some View {
        // A chip that opens nothing does nothing when clicked, but keeps its own ink (a disabled button would dim it).
        Button { if chip.opens { open(chip.lookup) } } label: { label }
            .buttonStyle(.macTileHover(.rounded(debug ? 12 : 14), active: chip.opens))
            .help(chip.opens ? "Open" : "")
            .accessibilityAddTraits(chip.opens ? .isButton : [])
            .accessibilityElement(children: .combine)
            .accessibilityLabel(chip.state == .running ? "\(chip.words), looking" : chip.state == .nothing ? "\(chip.words), found nothing" : chip.words)
            .accessibilityHint(chip.opens ? "Opens it" : "")
    }

    private var label: some View {
        HStack(alignment: debug ? .top : .center, spacing: MacSpace.xs) {
            glyph
            VStack(alignment: .leading, spacing: 1) {
                Text(chip.words)
                    .macText(.small)
                    .foregroundStyle(chip.state == .found ? MacPalette.ink : chip.state == .running ? MacPalette.ink2 : MacPalette.ink3)
                    .lineLimit(debug ? nil : 1)
                if debug {
                    ForEach(AskTrail.debugLines(chip.lookup), id: \.self) { line in
                        Text(line).font(.caption2.monospaced()).foregroundStyle(MacPalette.ink3)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        }
        .padding(.leading, 4)
        .padding(.trailing, 11)
        .padding(.vertical, debug ? 5 : 0)
        .frame(minHeight: 28)
        .background {
            let shape = RoundedRectangle(cornerRadius: debug ? 12 : 14, style: .continuous)
            switch chip.state {
            case .nothing:
                // Found nothing: a quiet solid chip, its words in ink 3 (a dashed outline read as a placeholder).
                shape.fill(MacPalette.ink.opacity(0.04))
            case .found:
                shape.strokeBorder(MacPalette.hairline, lineWidth: 1)
            case .running:
                shape.strokeBorder(MacPalette.ink.opacity(reduceMotion ? 0.5 : (breathe ? 0.62 : 0.12)), lineWidth: 1)
                    .animation(reduceMotion ? nil : .easeInOut(duration: 0.95).repeatForever(autoreverses: true), value: breathe)
                    .onAppear { breathe = !reduceMotion }
            }
        }
        .contentShape(Rectangle())
        .transition(.opacity.combined(with: .scale(scale: 0.94)))
    }

    @ViewBuilder private var glyph: some View {
        switch chip.glyph {
        case .face(let id, let name):
            let e = store.entity(id)
            MacAvatarView(store: store, id: id, name: e?.name ?? name, picture: e?.picture, size: 20)
        default:
            Image(systemName: chip.glyph.symbol)
                .font(.system(size: 10, weight: .medium))
                .foregroundStyle(chip.state == .nothing ? MacPalette.ink3 : MacPalette.ink2)
                .frame(width: 20, height: 20)
                .background(chip.state == .nothing ? Color.clear : MacPalette.ink.opacity(0.07), in: Circle())
        }
    }
}

/// Ask's one reading column: the intro, the chat and the question box share its edges, centred in the place.
/// The question box's own measure.
enum MacQuestionBox {
    /// Under this width the thing asked about stands on its own line over the field.
    static let chipAboveUnder: CGFloat = 320
}

enum MacAskLayout {
    static let column: CGFloat = 640
    /// The welcome's column: the greeting, the question box, the starters and the line under them.
    static let welcome: CGFloat = 660
}
