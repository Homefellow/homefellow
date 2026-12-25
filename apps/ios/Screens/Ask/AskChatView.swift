import SwiftUI

// docs/app.md section 19, "A chat", as drawn in site/ask-mock.html: the person's words at the right in an ink bubble;
// under them the trail (AskTrail.swift), what Ask is looking at as it goes, a chip a lookup, then the answer in
// plain Onest, its words appearing as they're written. While it works, one line in plain words under the trail; a
// second after a long wait. "Show Ask's working" (For testing) adds the numbers, each chip's lookup, and under each
// answer the model, where the time went and "Copy the workings". Long-press an answer for Copy and Ask again. The
// question box at the foot is glass: Hide keyboard while typing, the mic (on this iPhone only) or send, Stop while it
// answers; Return is a new line. An empty chat offers three questions made from the household. The home hub's chat
// (Ask through Home hub, Core/HubAsk.swift) is drawn the same way: its trail from the lookups the hub ran, and while
// it's waited on, "Asking your home hub…".

struct AskChatView: View {
    let session: AskSession
    let downloader: ModelDownloader
    let dictation: AskDictation
    let chooseModel: () -> Void
    /// Asked from a page (AskAboutSheet.swift): the thing named in the question box, and its question asked about it.
    var named: String? = nil
    /// Asked from a page: a chip opening a page or a day closes the sheet first.
    var leaving: (() -> Void)? = nil
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var rechecking = false
    @SwiftUI.AppStorage(AskWorking.key) private var showWorking = AskWorking.shownByDefault
    @SwiftUI.AppStorage(AskTrail.showNothingKey) private var showNothing = AskTrail.showNothingByDefault

    private var onDevice: Bool { session.model?.isOnDevice == true }
    /// The home hub's chat, when it's the one on screen; nil for this iPhone's own.
    private var hub: HubAskChat? { session.showsHub(store) ? session.hubChat : nil }
    /// A question is being answered now, here or by the home hub.
    private var isWorking: Bool { hub?.working ?? session.working }
    private var entry: AskSession.Draft { session.draft(store) }
    /// The thing named stays in the box until its × is tapped.
    @State private var namedKept = true
    @FocusState private var typing: Bool
    @State private var localVoice = LocalVoice()
    private var voiceController: VoiceSessionController? { localVoice.controller }
    @State private var awaitingReply = false
    @State private var chatChosen = false
    @Environment(\.scenePhase) private var scenePhase
    @State private var visible = false
    #if DEBUG
    @State private var previewVoice = UserDefaults.standard.bool(forKey: "HFPreview")
        && UserDefaults.standard.bool(forKey: "HFVoiceStage")
    #endif
    private var stageUp: Bool {
        #if DEBUG
        if previewVoice { return true }
        #endif
        return !chatChosen && voiceController?.isTurnActive == true
    }
    private let voicePack = VoicePackDownloader.shared

    /// The height the chat can show between the bars, so the latest exchange can fill it.
    @State private var visibleHeight: CGFloat = 0
    @Environment(\.widthTier) private var tier

    var body: some View {
        // The latest question and what follows it are laid out together, at least the screen's height: when a question
        // is sent it goes to the top, and its answer grows down from under it, so nothing on screen moves as the
        // answer forms or arrives (a chat pinned to its foot pushed everything up with each new line).
        let lines = hub?.lines ?? session.lines
        let welcoming = lines.isEmpty && !isWorking && named == nil && session.failure == nil &&
            !session.waitingForModel && hub?.trouble == nil
        let cut = lines.lastIndex { $0.speaker == .person } ?? lines.count
        // The answers you're reading are whole; only those three or more answers back fold to "More".
        let recent = AskChatRules.wholeAnswers(lines)
        ScrollViewReader { scroller in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: Space.l) {
                    if welcoming { welcome }
                    else if lines.isEmpty && !isWorking { empty }
                    ForEach(Array(lines[..<cut].enumerated()), id: \.element.id) { n, line in
                        lineView(line, question: n > 0 ? lines[n - 1] : nil, folds: !recent.contains(line.id)).id(line.id)
                    }
                    VStack(alignment: .leading, spacing: Space.l) {
                        // Where the latest exchange is scrolled to: a little page above the question, clear of the bar.
                        Color.clear.frame(height: Space.s).id("latest")
                        ForEach(Array(lines[cut...].enumerated()), id: \.element.id) { n, line in
                            lineView(line, question: cut + n > 0 ? lines[cut + n - 1] : nil, folds: !recent.contains(line.id)).id(line.id)
                        }
                        // An answer that ran out of time, ran too long or gave up: the question can be asked again.
                        if !isWorking, let last = lines.last, last.speaker == .homefellow, AskChatRules.retried(last.ending),
                           let question = lines.last(where: { $0.speaker == .person })?.text {
                            tryAgain { Task { await session.send(question, store) } }
                        }
                        if let hub {
                            if hub.working {
                                hubWorking(since: hub.since).id("working")
                            } else if let trouble = hub.trouble {
                                hubTrouble(trouble)
                            }
                        } else if session.working {
                            working.id("working")
                        } else if session.waitingForModel {
                            Text(AskWording.kept).hfText(.item).foregroundStyle(Palette.ink2)
                        } else if session.pausedInBackground {
                            paused
                        } else if session.closedMidAnswer {
                            closed
                        } else if let failure = session.failure, let words = AskWording.failure(failure, onDevice: onDevice) {
                            failed(words, failure: failure)
                        }
                    }
                    .frame(maxWidth: .infinity, minHeight: lines.isEmpty ? 0 : max(visibleHeight - 2 * Space.m, 0), alignment: .topLeading)
                }
                .id("chatStart")
                .sideMargins()
                .padding(.vertical, Space.m)
                // An empty chat is one block standing in the middle of the room between the bar and the question box
                // (docs/app.md 19, on every width); a chat reads from the top.
                .frame(maxWidth: .infinity, minHeight: visibleHeight, alignment: lines.isEmpty && !isWorking ? .leading : .topLeading)
                // A tap anywhere in the chat lowers the keyboard: a UIKit recogniser on the scroll view (AskKeyboardTap).
                .background(AskKeyboardTap { typing = false; AskKeyboardTap.lowerKeyboard() })
            }
            // Ways out of the keyboard: drag the chat down (a short one too), tap anywhere in it (beside the chips and
            // buttons, which keep their own taps), Hide keyboard in the question box, sending, the drawer, a chip.
            .scrollDismissesKeyboard(.interactively)
            .scrollBounceBehavior(.always)
            .defaultScrollAnchor(.top)
            .onChange(of: router.toTop[.ask]) {
                typing = false
                scroller.scrollTo("chatStart", anchor: .top)
            }
            .onScrollGeometryChange(for: CGFloat.self) { $0.containerSize.height - $0.contentInsets.top - $0.contentInsets.bottom } action: { _, h in
                visibleHeight = h
            }
            // The first measure too (the scroll geometry reports changes only).
            .onGeometryChange(for: CGFloat.self) { $0.size.height - $0.safeAreaInsets.top - $0.safeAreaInsets.bottom } action: { h in
                if visibleHeight == 0 { visibleHeight = h }
            }
            .onChange(of: lines.count, initial: true) { showLatest(scroller, lines) }
            .onChange(of: session.chat) { showLatest(scroller, hub?.lines ?? session.lines) }
        }
        #if DEBUG
        // Screenshots only: `-HFAskFocus YES` opens the chat with the keyboard up; `-HFAskDraft words` types them.
        .task {
            if let words = UserDefaults.standard.string(forKey: "HFAskDraft") { entry.text = words }
            if UserDefaults.standard.bool(forKey: "HFAskFocus") {
                try? await Task.sleep(for: .milliseconds(600))
                typing = true
            }
            if UserDefaults.standard.bool(forKey: "HFAskListen") {
                // `-HFAskListenAfter 40`: later, once a question has loaded the model, to measure the two together.
                let after = UserDefaults.standard.double(forKey: "HFAskListenAfter")
                try? await Task.sleep(for: .seconds(after > 0 ? after : 0.6))
                listen()
            }
        }
        #endif
        .modifier(SpeechLifecycle(access: store.accessGeneration, check: dictation.check, close: dictation.cancel))
        .onAppear { visible = true }
        .task { await configureVoice() }
        .onChange(of: scenePhase) { _, phase in
            if phase == .background { releaseVoice() }
            if phase == .active && visible { Task { await configureVoice() } }
        }
        .onChange(of: voiceController?.isTurnActive) { _, active in
            if active == true { typing = false }
            else { chatChosen = false }
        }
        .onChange(of: voicePack.installedIds) { Task { await configureVoice() } }
        .onChange(of: session.partial) { _, newPartial in
            if !newPartial.isEmpty { voiceController?.onAskPartial(newPartial) }
        }
        .onChange(of: lines.last?.id) { _, _ in
            guard awaitingReply, let last = lines.last, last.speaker == .homefellow else { return }
            awaitingReply = false
            voiceController?.onAskDone(last.text)
        }
        .onChange(of: session.failure != nil || session.waitingForModel || hub?.trouble != nil) { _, blocked in
            if blocked { cancelVoice() }
        }
        .onDisappear { visible = false; releaseVoice() }
        .background(welcoming ? Palette.paper : Palette.sheet)
        .safeAreaInset(edge: .bottom) {
            VStack(alignment: .leading, spacing: 0) {
                if !welcoming { readiness }
                if let vc = voiceController, !stageUp {
                    if chatChosen, vc.isTurnActive {
                        Button { chatChosen = false } label: {
                            Label("Back to voice", systemImage: "waveform").hfText(.heading)
                                .frame(maxWidth: .infinity, minHeight: 44)
                        }
                    }
                    AskVoiceBar(controller: vc, onOpenVoiceSettings: chooseModel)
                }
                if !welcoming { field }
            }
            .background(Palette.sheet)
        }
        .allowsHitTesting(!stageUp)
        .accessibilityHidden(stageUp)
        .overlay {
            #if DEBUG
            // The preview household can exercise the real stage with no microphone or model.
            if previewVoice {
                VoiceStage(phase: .speaking, household: store.household?.name,
                           heard: "When is Biscuit’s appointment?", answer: "Tomorrow at 10 am, at Paws & Claws.",
                           chips: [], level: { 0.5 }, send: {}, stop: { previewVoice = false },
                           chat: { previewVoice = false }, still: 1.8)
            }
            #endif
            if stageUp, let vc = voiceController, let phase = VoiceStage.phase(vc.phase) {
                VoiceStage(phase: phase, household: store.household?.name, heard: vc.lastTranscript,
                           answer: session.working ? session.partial : (lines.last?.text ?? ""),
                           chips: AskTrail.chips(done: session.lookedUp, running: session.running, showNothing: false, today: store.today),
                           level: { Double(vc.audioLevel) }, send: { vc.stopListeningAndTranscribe() },
                           stop: {
                               cancelVoice()
                               if isWorking { Task { await session.stop(store) } }
                           }, chat: { chatChosen = true })
                    .transition(.opacity)
            }
        }
        .animation(reduceMotion ? nil : .easeInOut(duration: 0.30), value: stageUp)
    }

    private func cancelVoice() {
        awaitingReply = false
        voiceController?.cancelTurn()
    }

    private func releaseVoice() {
        awaitingReply = false
        localVoice.close()
    }

    /// A new chat puts the field between the family and its suggested questions. It moves
    /// to the bottom once the first exchange begins. The same draft and dictation survive.
    private var welcome: some View {
        VStack(spacing: Space.m) {
            let faces = Array((store.lists.people.filter { $0.livesHere != false } + store.lists.animals).prefix(5))
            HStack(spacing: -9) {
                ForEach(Array(faces.enumerated()), id: \.element.id) { index, face in
                    PictureView(picture: face.picture, name: face.name, id: face.id, size: .row)
                        .padding(2).background(Palette.paper, in: Circle()).zIndex(Double(faces.count - index))
                }
            }.accessibilityHidden(true)
            VStack(spacing: Space.xs) {
                Text(VoiceStage.greeting(store.household?.name)).hfText(.display)
                    .foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                let about = AskWording.emptyLine.components(separatedBy: ". ").first ?? AskWording.emptyLine
                let privacy = hub != nil ? HubAskWords.emptyFooter : "Chats stay on this \(PlatformDevice.word)."
                Text("\(about). \(privacy)").hfText(.body).foregroundStyle(Palette.ink2)
            }.multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
            field
            let across = tier != .compact && !typeSize.isAccessibilitySize
            let layout = across ? AnyLayout(HStackLayout(alignment: .top, spacing: Space.s)) :
                AnyLayout(VStackLayout(spacing: Space.xs))
            layout {
                ForEach(suggestions, id: \.self) { question in
                    Button {
                        typing = false
                        ask(question)
                    } label: {
                        let content = across ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.s)) :
                            AnyLayout(HStackLayout(spacing: Space.s))
                        content {
                            starterGlyph(question)
                            Text(question).hfText(.item).multilineTextAlignment(.leading)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        .padding(Space.s)
                        .frame(maxWidth: .infinity, minHeight: across ? 124 : 54, alignment: across ? .topLeading : .leading)
                        .foregroundStyle(Palette.ink).background(Palette.row, in: RoundedRectangle(cornerRadius: 16))
                    }.buttonStyle(.plain)
                }
            }
            readiness
        }.frame(maxWidth: 660).frame(maxWidth: .infinity)
    }

    /// The latest question at the top of the screen, its answer (or the answer forming) under it.
    private func showLatest(_ scroller: ScrollViewProxy, _ lines: [ChatLine]) {
        guard lines.contains(where: { $0.speaker == .person }) else { return }
        // After this pass's layout, so the exchange's height is known.
        Task { @MainActor in scroller.scrollTo("latest", anchor: .top) }
    }

    @ViewBuilder private func lineView(_ line: ChatLine, question: ChatLine?, folds: Bool) -> some View {
        AskLineView(
            line: line, today: store.today, open: open, folds: folds, debug: showWorking, showNothing: showNothing,
            modelName: AskWording.modelName(session.model),
            askAgain: { q in Task { await session.send(q, store) } },
            question: question?.speaker == .person ? question?.text : nil,
            onConfirmProposal: { pid, edited in
                if await session.confirmProposal(messageId: line.id, proposalId: pid, editedPayload: edited, store: store) != nil {
                    Haptics.success()
                } else {
                    router.show(session.confirmationHint ?? "Couldn’t save this change. Check the details and try again.")
                }
            },
            onConfirmAllProposals: {
                if await session.confirmAllProposals(messageId: line.id, store: store) {
                    Haptics.success()
                } else {
                    router.show(session.confirmationHint ?? "Some changes still need review.")
                }
            },
            onDismissProposal: { pid in
                guard await session.dismissProposal(messageId: line.id, proposalId: pid, store: store) else {
                    router.show("Couldn’t dismiss this change. Try again.")
                    return
                }
            },
            onUndoProposal: { pid in
                if await session.undoProposal(messageId: line.id, proposalId: pid, store: store) {
                    Haptics.success()
                } else {
                    router.show("Couldn’t undo this change.")
                }
            }
        )
    }

    // MARK: Pieces

    private var suggestions: [String] {
        if namedNow != nil { return AskWording.pageQuestions }
        return AskChatRules.suggestions(store)
    }

    /// An empty chat: "Ask about your home" in Gloock, a line on what it does, three questions from the household,
    /// each with its picture, and that chats stay on this iPhone; centred between the bar and the question box.
    private var empty: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(namedNow.map { "Ask about \($0)" } ?? "Ask about your home").hfText(.title).foregroundStyle(Palette.ink)
                .accessibilityAddTraits(.isHeader)
                .padding(.bottom, Space.xxs)
            // Two sentences that each fit a line break between them (docs/app.md, Type); else one paragraph with
            // "It" kept with "looks", never left alone at the end of the first line.
            let hint = namedNow == nil ? AskWording.emptyLine : AskWording.pageHint
            ViewThatFits(in: .horizontal) {
                Text(hint.replacingOccurrences(of: ". It looks", with: ".\nIt looks")).fixedSize()
                Text(hint.replacingOccurrences(of: "It looks", with: "It\u{00A0}looks"))
                    .fixedSize(horizontal: false, vertical: true)
            }
            .hfText(.body).foregroundStyle(Palette.ink2)
            .padding(.bottom, Space.m)
            Hairline()
            ForEach(suggestions, id: \.self) { q in
                Button {
                    typing = false
                    let question = AskAbout.question(q, about: namedNow)
                    Task { await session.send(question, store) }
                } label: {
                    HStack(spacing: Space.s) {
                        starterGlyph(q)
                        Text(q).hfText(.item).foregroundStyle(Palette.ink).multilineTextAlignment(.leading)
                        Spacer(minLength: Space.xs)
                        Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                    }
                    .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
                .accessibilityHint("Asks this")
                Hairline()
            }
            // At wide the chats' column says where chats stay, at its foot: not said twice.
            if tier != .wide || hub != nil {
                Text(hub != nil ? HubAskWords.emptyFooter : "Chats stay on this \(PlatformDevice.word).").hfText(.small).foregroundStyle(Palette.ink2).padding(.top, Space.s)
            }
        }
    }

    /// A starter's picture: the animal it names, else a calendar for days or a list for what needs doing.
    @ViewBuilder private func starterGlyph(_ q: String) -> some View {
        if let animal = store.lists.animals.first(where: { q.contains($0.name) }) {
            PictureView(picture: animal.picture, name: animal.name, id: animal.id, size: .row)
        } else {
            // An ink symbol on a 28 pt warm disc, the faces' own size and shape, so the column of pictures matches.
            Image(systemName: AskWording.starterSymbol(q))
                .font(.system(size: 14, weight: .semibold)).foregroundStyle(Palette.ink)
                .frame(width: 28, height: 28)
                .background(Palette.paper, in: Circle())
                .overlay(Circle().strokeBorder(Palette.hairline))
        }
    }

    /// While it works, laid out as the answer will be, so nothing moves when it arrives: the trail ("Looking", a chip
    /// a lookup, the running one breathing), the line in plain words under it, a second line after a long wait; then
    /// the words as they're written.
    private var working: some View {
        let writing = !session.partial.isEmpty
        let chips = AskTrail.chips(done: session.lookedUp, running: session.running, showNothing: showNothing, today: store.today)
        return VStack(alignment: .leading, spacing: Space.s) {
            // The trail makes its room first and fades in once the line under it has moved down (rowRoom's order),
            // so the line and the trail's words never share a spot.
            if !chips.isEmpty {
                AskTrailView(chips: chips, working: !writing, open: open, debug: showWorking)
                    .transition(.opacity.animation(reduceMotion ? Motion.reduced : Motion.settle(0.3).delay(0.2)))
            }
            if writing {
                Text(AskWording.shown(session.partial)).hfText(.item).foregroundStyle(Palette.ink).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                VStack(alignment: .leading, spacing: Space.xxs) {
                    Text(showWorking
                         ? AskWording.doing(session.stage, afterLookups: !session.lookedUp.isEmpty) ?? AskWording.working(session.stage, running: session.running, lookedUp: session.lookedUp, today: store.today)
                         : AskWording.working(session.stage, running: session.running, lookedUp: session.lookedUp, first: session.firstSinceLaunch, today: store.today))
                        .hfText(.body).foregroundStyle(Palette.ink2)
                        .fixedSize(horizontal: false, vertical: true)
                        // A new line takes the old one's place at once, never printed over it as a crossfade.
                        .contentTransition(.identity)
                        .accessibilityAddTraits(.updatesFrequently)
                    if let since = session.workingSince {
                        TimelineView(.periodic(from: since, by: 1)) { context in
                            if context.date.timeIntervalSince(since) >= AskWording.stillWorkingAfter {
                                Text(AskWording.stillWorking).hfText(.body).foregroundStyle(Palette.ink2)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                        }
                    }
                    if showWorking, let name = AskWording.modelName(session.model) {
                        Text(name).font(.caption2.monospaced()).foregroundStyle(Palette.ink3)
                            .accessibilityIdentifier("ask:model-name")
                    }
                }
            }
        }
        .animation(reduceMotion ? nil : Motion.settle(0.3), value: chips.map(\.id))
    }

    /// While the home hub answers: "Asking your home hub…", and after a while "Still working on it…". The hub says
    /// what it looked at only once it's done, so its trail comes with the answer.
    private func hubWorking(since: Date?) -> some View {
        VStack(alignment: .leading, spacing: Space.xxs) {
            Text(HubAskWords.asking).hfText(.body).foregroundStyle(Palette.ink2)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.updatesFrequently)
                .accessibilityIdentifier("ask:hub-asking")
            if let since {
                TimelineView(.periodic(from: since, by: 1)) { context in
                    if context.date.timeIntervalSince(since) >= HubAskWords.stillWorkingAfter {
                        Text(HubAskWords.stillWorking).hfText(.body).foregroundStyle(Palette.ink2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        }
    }

    /// What went wrong asking the home hub: an ordinary wait quietly, anything else in error red; with Try again.
    private func hubTrouble(_ trouble: HubAskTrouble) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            if trouble.isWait {
                Text(trouble.words).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
            } else {
                FailedLine(text: trouble.words).fixedSize(horizontal: false, vertical: true)
            }
            Button("Try again") { Task { await hub?.retry(store) } }.borderedCapsule()
        }
        .accessibilityIdentifier("ask:hub-trouble")
    }

    /// Try again, as the mock draws it: a hairline capsule with its arrow.
    private func tryAgain(_ action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Label("Try again", systemImage: "arrow.clockwise")
                .hfText(.body)
                .foregroundStyle(Palette.ink)
                .padding(.horizontal, Space.m)
                .frame(minHeight: 40)
                .overlay(Capsule().stroke(Palette.hairline, lineWidth: 1))
                .contentShape(Capsule())
        }
        .buttonStyle(.padRow)
        .frame(minHeight: Space.tapTarget)
    }

    private var paused: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            Text(AskWording.pausedInBackground).hfText(.body).foregroundStyle(Palette.ink2)
            Button("Carry on") { session.carryOn(store) }.borderedCapsule()
        }
    }

    private var closed: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            Text(AskWording.closedMidAnswer).hfText(.body).foregroundStyle(Palette.ink2)
            Button("Carry on") { session.carryOn(store) }.borderedCapsule()
        }
    }

    private func failed(_ words: String, failure: AskFailure) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            if rechecking {
                Text("Checking the download…").hfText(.body).foregroundStyle(Palette.ink2)
            } else {
                FailedLine(text: words).fixedSize(horizontal: false, vertical: true)
                ViewThatFits {
                    HStack(spacing: Space.l) { failureButtons(failure) }
                    VStack(alignment: .leading, spacing: 0) { failureButtons(failure) }
                }
            }
        }
        // The model on this iPhone wouldn't start: is the file what it should be? A bad one is thrown away and the
        // first time offers Download again.
        .task(id: failure) {
            guard failure == .modelBroken, onDevice, !rechecking else { return }
            rechecking = true
            let whole = await downloader.recheck()
            rechecking = false
            if !whole, !Task.isCancelled { await session.forgetModel(store, downloader: downloader, retry: false) }
        }
    }

    @ViewBuilder private func failureButtons(_ failure: AskFailure) -> some View {
        // A question that is too long would only be refused again: it says so, with nothing to tap.
        if failure != .questionTooLong {
            Button("Try again") { session.carryOn(store) }.borderedCapsule()
        }
        if AskChatRules.offersRedownload(failure, onDevice: onDevice, downloadAvailable: ModelDownloader.available) {
            Button("Download it again") {
                Task { await session.forgetModel(store, downloader: downloader, retry: true) }
            }
            .borderedCapsule()
        }
        if AskChatRules.offersAskUses(failure, onDevice: onDevice) {
            Button("Ask uses…") { chooseModel() }.borderedCapsule()
        }
    }

    /// While Ask isn't ready on this iPhone: one quiet line, with real progress or what to do, above the field; with
    /// a way to use mobile data when it waits for Wi-Fi, since it never does that by itself.
    @ViewBuilder private var readiness: some View {
        if hub == nil, session.model == nil, !SmallModel.fitting().isEmpty {
            // What the keeper last found it waiting for: nothing is measured here, as the screen draws.
            let wait = AskReadyKeeper.shared.waiting
            if let line = AskWording.readiness(state: downloader.state, wait: wait, keep: AskReady.keep) {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: Space.s) { readinessWords(line); readinessAction(wait) }
                    VStack(alignment: .leading, spacing: 0) { readinessWords(line); readinessAction(wait) }
                }
                .sideMargins()
                .padding(.top, Space.xs)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Palette.sheet)
                .accessibilityIdentifier("ask:readiness")
            }
        }
    }

    private func readinessWords(_ line: String) -> some View {
        Text(line).hfText(.small).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
            .accessibilityAddTraits(.updatesFrequently)
    }

    @ViewBuilder private func readinessAction(_ wait: AskReadyWait?) -> some View {
        if !AskReady.keep {
            Button("Ask uses") { chooseModel() }.borderedCapsule()
        } else if wait == .forWiFi || wait == .lowDataMode {
            Button("Use mobile data") { downloader.start(mobileData: true) }.borderedCapsule()
        }
    }

    private var namedNow: String? { namedKept ? named : nil }

    private var canSend: Bool { !entry.submitting && !entry.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    /// The question box: glass, as the iPhone's own. While typing, Hide keyboard at its left; while listening,
    /// Cancel there. The field, its placeholder drawn so it wraps; Return is a new line. At its right: the mic (with
    /// nothing typed, on a phone that can turn speech into words by itself), send once there's text, Stop while it
    /// answers; while listening, a small meter and Stop.
    private var field: some View {
        HStack(alignment: .bottom, spacing: Space.xs) {
            if dictation.isListening {
                roundButton("xmark", label: "Cancel", id: "ask:cancel-dictation") { Task { await dictation.cancel() } }
            } else if typing {
                roundButton("chevron.down", label: "Hide keyboard", id: "ask:hide-keyboard") { typing = false }
            }
            VStack(alignment: .leading, spacing: 0) {
                if let n = namedNow, !dictation.isListening {
                    // The thing asked about, as a chip; its × asks about the whole home instead.
                    Button { namedKept = false } label: {
                        HStack(spacing: 4) {
                            Text(n).font(.onest(15, .medium, follows: .subheadline)).lineLimit(2).multilineTextAlignment(.leading)
                            Image(systemName: "xmark").font(.caption2.weight(.bold))
                        }
                        .foregroundStyle(Palette.ink)
                        .padding(.horizontal, 10).frame(minHeight: 30)
                        .background(Palette.hairline, in: Capsule())
                    }
                    .buttonStyle(.padRow)
                    .accessibilityLabel("About \(n)")
                    .accessibilityHint("Removes it, to ask about the whole home")
                    .padding(.top, Space.xs)
                }
                HStack(alignment: .bottom, spacing: Space.xs) {
                    ZStack(alignment: .topLeading) {
                        if dictation.isListening {
                            listeningWords
                        } else {
                            if entry.text.isEmpty {
                                // One line, whatever the field's width: the whole prompt where it fits, else the shorter
                                // words, so the field never re-wraps (two layouts crossfading) as Hide keyboard slides in.
                                // At the largest sizes the whole line would take four lines: the shorter words, whole.
                                Group {
                                    if typeSize.isAccessibilitySize {
                                        Text("Ask").fixedSize(horizontal: false, vertical: true)
                                    } else if namedNow != nil {
                                        Text("Ask a question").lineLimit(1)
                                    } else {
                                        ViewThatFits(in: .horizontal) {
                                            Text("Ask about your home or your week").lineLimit(1).fixedSize()
                                            Text("Ask about your home").lineLimit(1)
                                        }
                                    }
                                }
                                .font(.onest(17, follows: .body))
                                .foregroundStyle(Palette.ink2)
                                .transaction { $0.animation = nil }
                                .allowsHitTesting(false)
                                .accessibilityHidden(true)
                            }
                            TextField("", text: Bindable(entry).text, axis: .vertical)
                                .accessibilityLabel(namedNow == nil ? "Ask about your home or your week" : "Ask a question")
                                .font(.onest(17, follows: .body))
                                .foregroundStyle(Palette.ink)
                                .lineLimit(1...(typeSize.isAccessibilitySize ? 2 : 6))
                                .focused($typing)
                                // Return starts a new line, as its key says; only the button sends.
                                .submitLabel(.return)
                        }
                    }
                    .padding(.vertical, Space.s)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    trailing
                }
            }
            .padding(.leading, Space.m)
            .padding(.trailing, Space.xxs)
            .frame(minHeight: Space.tapTarget + 4)
            // On the row colour under the glass, so in dark it's the lifted navy, never a near-black hole.
            .background(Palette.row.opacity(0.6), in: RoundedRectangle(cornerRadius: 24, style: .continuous))
            .glassSurface(in: RoundedRectangle(cornerRadius: 24, style: .continuous))
        }
        .sideMargins()
        .padding(.top, Space.xs)
        // Clear of the tab bar beneath it: two capsules never stack 8 pt apart.
        .padding(.bottom, Space.m)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.25), value: typing)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.25), value: dictation.isListening)
    }

    /// While listening: the words so far, the settled ones in ink and the guess in ink 2; "Listening…" before any.
    private var listeningWords: some View {
        Group {
            if case .listening(let final, let guess) = dictation.state, !(final.isEmpty && guess.isEmpty) {
                let gap = final.isEmpty || guess.isEmpty ? "" : " "
                Text("\(Text(final).foregroundStyle(Palette.ink))\(gap)\(Text(guess).foregroundStyle(Palette.ink2))")
            } else if case .preparing = dictation.state {
                Text("Getting speech ready…").foregroundStyle(Palette.ink3)
            } else {
                Text("Listening…").foregroundStyle(Palette.ink3)
            }
        }
        .font(.onest(17, follows: .body))
        .fixedSize(horizontal: false, vertical: true)
        .accessibilityLabel("Listening")
        .accessibilityAddTraits(.updatesFrequently)
    }

    @ViewBuilder private var trailing: some View {
        if dictation.isListening {
            // At the largest sizes the words need the width: no meter.
            if !typeSize.isAccessibilitySize {
            HStack(spacing: 3) {
                ForEach(0..<4, id: \.self) { i in
                    Capsule().fill(Palette.ink)
                        .frame(width: 3, height: reduceMotion ? 8 : 4 + 16 * CGFloat(dictation.level) * [0.6, 1, 0.8, 0.5][i])
                }
            }
            .frame(height: 38)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.12), value: dictation.level)
            .accessibilityHidden(true)
            }
            filledButton("stop.fill", label: "Stop listening", id: "ask:stop-dictation") {
                Task { [entry] in
                    let words = await dictation.stop()
                    if !words.isEmpty { entry.text = AskDictation.appended(words, to: entry.text) }
                }
            }
        } else if isWorking {
            filledButton("stop.fill", label: "Stop", id: "ask:stop") {
                cancelVoice()
                Task { await session.stop(store) }
            }
        } else if canSend {
            filledButton("arrow.up", label: "Send", id: "ask:send", action: send)
        } else if RustVoiceAudioRuntime.available && !voicePack.installedIds.isEmpty {
            if dictation.offered {
                Button(action: listen) {
                    Image(systemName: "mic").font(.system(size: 18, weight: .medium)).foregroundStyle(Palette.ink2)
                        .frame(width: 34, height: 34)
                }
                .frame(width: 40, height: Space.tapTarget)
                .accessibilityLabel("Dictate question")
                .accessibilityIdentifier("ask:mic")
            }
            filledButton("waveform", label: "Talk to Ask", id: "ask:voice-mode", action: startVoiceConversation)
        } else if dictation.offered {
            Button(action: listen) {
                Image(systemName: "mic").font(.system(size: 19, weight: .medium)).foregroundStyle(Palette.ink)
                    .frame(width: 38, height: 38)
            }
            .frame(width: Space.tapTarget, height: Space.tapTarget)
            .accessibilityLabel("Ask out loud")
            .accessibilityIdentifier("ask:mic")
        } else {
            filledButton("arrow.up", label: "Send", id: "ask:send", action: send).disabled(true).opacity(0.35)
        }
    }

    private func roundButton(_ symbol: String, label: String, id: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol).font(.system(size: 17, weight: .semibold)).foregroundStyle(Palette.ink)
                .frame(width: Space.tapTarget, height: Space.tapTarget)
        }
        .glassSurface(interactive: true, in: Circle())
        .accessibilityLabel(label)
        .accessibilityIdentifier(id)
        .transition(.opacity.combined(with: .scale(scale: 0.8)))
    }

    private func filledButton(_ symbol: String, label: String, id: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol).font(.system(size: 16, weight: .bold)).foregroundStyle(Palette.sheet)
                .frame(width: 38, height: 38)
                .background(Palette.ink, in: Circle())
        }
        .frame(width: Space.tapTarget, height: Space.tapTarget)
        .accessibilityLabel(label)
        .accessibilityIdentifier(id)
    }

    /// The mic: the keyboard goes, and it listens with the family's names as words to expect.
    private func listen() {
        typing = false
        Haptics.selection()
        dictation.begin(vocabulary: store.everyone.map(\.name))
        // Ask's log: the app's memory as listening starts and once it has settled, beside the model.
        AskLog.memory("dictation_start", store: store)
        Task {
            try? await Task.sleep(for: .seconds(3))
            AskLog.memory("dictation_listening", store: store)
        }
    }

    private func send() {
        guard canSend, !isWorking else { return }
        typing = false
        voiceController?.onTextTurnStarted()
        awaitingReply = true
        session.submit(store, about: namedNow)
    }

    private func ask(_ question: String, spoken: Bool = false) {
        guard !isWorking else { return }
        if !spoken { voiceController?.onTextTurnStarted() }
        awaitingReply = true
        Task { await session.send(question, store) }
    }

    private func configureVoice(createIfNeeded: Bool = false, armWakeWord: Bool = true) async {
        guard RustVoiceAudioRuntime.available else { return }
        guard visible, scenePhase != .background else { return }
        await localVoice.configure(store, createIfNeeded: createIfNeeded, armWakeWord: armWakeWord) { transcript in
            ask(transcript, spoken: true)
        }
    }

    private func startVoiceConversation() {
        typing = false
        Haptics.selection()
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
                ask(transcript, spoken: true)
            }
        }
    }

    /// A chip opens what it names (the keyboard goes): the days it looked at (someone's events included), a page,
    /// or the to-dos.
    private func open(_ l: LookedUp) {
        typing = false
        leaving?()
        if let day = l.from {
            router.place = .today
            router.todayPath.append(DayRoute(day: day))
        } else if let id = l.entity {
            router.place = .home
            router.open(id)
        } else if l.lookup == "todos" {
            router.place = .today
            router.todayPath.append(TodosRoute())
        }
    }
}

/// One line: the person's in an ink bubble at the right; an answer under the trail of what it looked at, in plain
/// Onest at the left, its first lines with "More" when it runs longer. Long-press it for Copy and Ask again (and,
/// showing Ask's working, Copy the workings).
struct AskLineView: View {
    let line: ChatLine
    let today: Day
    let open: (LookedUp) -> Void
    /// Folds to a few lines and "More" when long: only answers well back in the chat.
    var folds = false
    /// "Show Ask's working": each chip's lookup, and under the answer the model, the time split and Copy the workings.
    var debug = false
    var showNothing = true
    var modelName: String? = nil
    var askAgain: (String) -> Void = { _ in }
    /// The question it answers, for Ask again and the workings.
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
                Spacer(minLength: Space.xxl)
                Text(line.text)
                    .hfText(.item)
                    .foregroundStyle(Palette.sheet)
                    .textSelection(.enabled)
                    .padding(.horizontal, Space.m)
                    .padding(.vertical, Space.s)
                    .background(Palette.ink, in: UnevenRoundedRectangle(topLeadingRadius: 20, bottomLeadingRadius: 20, bottomTrailingRadius: 6, topTrailingRadius: 20, style: .continuous))
            }
        case .homefellow:
            VStack(alignment: .leading, spacing: Space.s) {
                AskTrailView(chips: AskTrail.chips(done: line.lookedUp, showNothing: showNothing, today: today), working: false, open: open, debug: debug,
                             idPrefix: "chip:\(line.id)")
                answer
                    .contextMenu {
                        Button("Copy", systemImage: "doc.on.doc") { UIPasteboard.general.string = answerText }
                        if let question { Button("Ask again", systemImage: "arrow.clockwise") { askAgain(question) } }
                        if debug { Button("Copy the workings", systemImage: "doc.on.clipboard") { copyWorkings() } }
                    }
                if let proposals = line.proposals, !proposals.isEmpty {
                    AskProposalsStackView(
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

    /// Under the answer, showing Ask's working: the model, where the time went, and Copy the workings.
    private var workings: some View {
        VStack(alignment: .leading, spacing: Space.xxs) {
            Hairline()
            if let modelName { Text(modelName).font(.caption.monospaced()).foregroundStyle(Palette.ink3) }
            if let t = line.timings, !t.isEmpty {
                Text(t).font(.caption.monospaced()).foregroundStyle(Palette.ink3).fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("timings:\(line.id)")
            }
            Button("Copy the workings", action: copyWorkings)
                .hfText(.small)
                .foregroundStyle(Palette.ink)
                .underline(color: Palette.hairline)
                .frame(minHeight: Space.tapTarget, alignment: .leading)
        }
    }

    private func copyWorkings() {
        UIPasteboard.general.string = AskTrail.workings(question: question, line: line, model: modelName)
        Haptics.success()
    }

    /// The answer, cut at a few lines with "More" under it when there's more; the whole is measured unseen.
    private var answer: some View {
        let whole = expanded || !folds
        let cut = fullHeight > shownHeight + 1 && !whole
        let failedWords = AskChatRules.failedWords(line)
        return VStack(alignment: .leading, spacing: Space.xs) {
            Text(answerText).hfText(.item).foregroundStyle(failedWords ? Palette.error : Palette.ink).textSelection(.enabled)
                .lineLimit(whole ? nil : AskWording.shownLines)
                .frame(maxWidth: .infinity, alignment: .leading)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { shownHeight = $0 }
                .background(alignment: .topLeading) {
                    Text(answerText).hfText(.item)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .hidden()
                        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { fullHeight = $0 }
                        .accessibilityHidden(true)
                }
            if cut {
                Button("More") { expanded = true }
                    .hfText(.body)
                    .foregroundStyle(Palette.ink)
                    .frame(minHeight: Space.tapTarget)
                    .accessibilityIdentifier("more:\(line.id)")
            } else if folds && expanded && fullHeight > 0 {
                // An older answer opened with More folds again with Less.
                Button("Less") { expanded = false }
                    .hfText(.body)
                    .foregroundStyle(Palette.ink)
                    .frame(minHeight: Space.tapTarget)
                    .accessibilityIdentifier("less:\(line.id)")
            }
        }
    }

    /// An answer that ended without words says how it ended, never a guess; a stopped one keeps what it had.
    private var answerText: String { AskChatRules.answerText(line) }
}

/// Lays chips out in rows, wrapping to the next row when one doesn't fit.
struct ChipFlow: Layout {
    var spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? .infinity
        var x: CGFloat = 0, y: CGFloat = 0, row: CGFloat = 0, widest: CGFloat = 0
        for s in subviews {
            let size = s.sizeThatFits(ProposedViewSize(width: width, height: nil))
            if x > 0 && x + size.width > width {
                y += row + spacing
                x = 0
                row = 0
            }
            x += size.width + spacing
            row = max(row, size.height)
            widest = max(widest, x - spacing)
        }
        return CGSize(width: min(widest, width), height: y + row)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX, y = bounds.minY, row: CGFloat = 0
        for s in subviews {
            let size = s.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil))
            if x > bounds.minX && x + size.width > bounds.maxX {
                y += row + spacing
                x = bounds.minX
                row = 0
            }
            s.place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(width: min(size.width, bounds.width), height: size.height))
            x += size.width + spacing
            row = max(row, size.height)
        }
    }
}
