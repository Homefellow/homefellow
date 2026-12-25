import SwiftUI

// Hands-free "Hey Homefellow" and tap-to-talk Voice Assistant overlay for the iPad Family Screen
// (parity with Android `ScreenVoiceAssistant.kt`).
//
// - Runs completely on-device via `VoiceSessionController` (Silero VAD + Zipformer KWS + Moonshine
//   STT + Pocket TTS, with automatic `AppleSystemTts` fallback if Pocket TTS isn't installed).
// - Wakes the Family Screen immediately when "Hey Homefellow" is heard, even while resting on photos.
// - Renders a large, kitchen-readable floating card with the spoken question and streaming Ask reply.

struct ScreenVoiceOverlay: View {
    @Environment(HomeStore.self) private var store
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }
    private var voicePack: VoicePackDownloader { VoicePackDownloader.shared }

    @Environment(\.scenePhase) private var scenePhase
    @State private var visible = false
    @State private var localVoice = LocalVoice()
    private var controller: VoiceSessionController? { localVoice.controller }
    @State private var currentQuestion = ""
    @State private var currentAnswer = ""
    @State private var answerError: String?
    @State private var cardVisible = false
    @State private var activeChat: AskTurn?
    @State private var askTask: Task<Void, Never>?
    @State private var dismissTask: Task<Void, Never>?

    var body: some View {
        ZStack(alignment: .bottom) {
            // Subtle tap-to-talk Ask pill in the bottom-right corner when awake and voice pack is installed.
            if RustVoiceAudioRuntime.available && model.rest == .awake && !voicePack.installedIds.isEmpty && !cardVisible {
                HStack {
                    Spacer()
                    Button(action: startTapToTalk) {
                        Image(systemName: "waveform")
                            .font(.system(size: m.f(26), weight: .semibold))
                            .foregroundStyle(Palette.sheet)
                            .frame(width: m.p(58), height: m.p(58))
                            .background(Palette.ink, in: Circle())
                            .shadow(color: Palette.fixedInk.opacity(0.22), radius: 8, y: 3)
                    }
                    .accessibilityLabel("Talk to Ask")
                    .padding(.trailing, m.margin)
                    .padding(.bottom, m.p(m.short ? 16 : 26))
                }
            }

            if let vc = controller, cardVisible || vc.isTurnActive {
                floatingCard(vc)
                    .padding(.horizontal, m.margin)
                    .padding(.bottom, m.p(28))
                    .transition(.opacity)
            }
        }
        .onAppear { visible = true }
        .task { await configureVoice() }
        .onChange(of: scenePhase) { _, phase in
            if phase == .background { closeVoice() }
            if phase == .active { Task { await configureVoice() } }
        }
        .onChange(of: voicePack.installedIds) { Task { await configureVoice() } }
        .onChange(of: model.rest) { _, newRest in
            if newRest == .night {
                closeVoice()
            } else {
                Task { await configureVoice() }
            }
        }
        .onChange(of: controller?.phase) { _, phase in
            if phase == .listening {
                model.touched()
                cardVisible = true
            }
        }
        .onDisappear {
            visible = false
            closeVoice()
        }
    }

    private func floatingCard(_ vc: VoiceSessionController) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 12) {
                Image(systemName: "waveform")
                    .font(.system(size: 20, weight: .semibold))
                    .foregroundStyle(Palette.sheet)
                    .frame(width: 40, height: 40)
                    .background(Palette.ink, in: Circle())

                Text(vc.statusText.isEmpty ? "Ask" : vc.statusText)
                    .font(.screen(20, .semibold, m))
                    .foregroundStyle(Palette.ink)
                    .frame(maxWidth: .infinity, alignment: .leading)

                if vc.phase == .listening {
                    Button { vc.stopListeningAndTranscribe() } label: {
                        Image(systemName: "checkmark")
                            .font(.system(size: 18, weight: .semibold))
                            .foregroundStyle(Palette.ink)
                            .frame(width: 40, height: 40)
                    }
                    .accessibilityLabel("Send spoken question")
                }

                if vc.phase == .speaking || vc.phase == .thinking {
                    Button(action: dismissOverlay) {
                        Image(systemName: "stop.fill")
                            .font(.system(size: 16, weight: .bold))
                            .foregroundStyle(Palette.ink)
                            .frame(width: 40, height: 40)
                    }
                    .accessibilityLabel("Stop")
                } else {
                    Button(action: dismissOverlay) {
                        Image(systemName: "xmark")
                            .font(.system(size: 18, weight: .medium))
                            .foregroundStyle(Palette.ink2)
                            .frame(width: 40, height: 40)
                    }
                    .accessibilityLabel("Close")
                }
            }

            if !currentQuestion.isEmpty {
                Text("\"\(currentQuestion)\"")
                    .font(.screen(22, .medium, m))
                    .foregroundStyle(Palette.ink2)
            }

            if let err = answerError {
                Text(err)
                    .font(.screen(20, .regular, m))
                    .foregroundStyle(Palette.error)
            } else if !currentAnswer.isEmpty {
                Text(currentAnswer)
                    .font(.screen(24, .regular, m))
                    .foregroundStyle(Palette.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.horizontal, 24)
        .padding(.vertical, 20)
        .frame(maxWidth: 760, alignment: .leading)
        .background(Palette.sheet, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 28, style: .continuous)
                .stroke(Palette.hairline, lineWidth: 1.5)
        )
        .shadow(color: Palette.fixedInk.opacity(0.22), radius: 18, y: 6)
    }

    private var canListen: Bool { visible && scenePhase != .background && model.rest != .night }

    private func configureVoice(armWakeWord: Bool = true) async {
        guard canListen else { return }
        await localVoice.configure(store, createIfNeeded: true, armWakeWord: armWakeWord) { transcript in
            if canListen { submitSpokenQuestion(transcript) }
        }
    }

    private func closeVoice() {
        dismissOverlay()
        localVoice.close()
        activeChat = nil
    }

    private func startTapToTalk() {
        model.touched()
        dismissTask?.cancel()
        if controller?.isTurnActive == true {
            dismissOverlay()
            return
        }
        Task {
            if controller == nil { await configureVoice(armWakeWord: false) }
            guard canListen, let controller else { return }
            cardVisible = true
            await controller.startTapToTalkAsync { transcript in
                if canListen { submitSpokenQuestion(transcript) }
            }
        }
    }

    private func dismissOverlay() {
        dismissTask?.cancel()
        askTask?.cancel()
        askTask = nil
        if let cid = activeChat {
            Task { _ = try? await store.read { try await $0.askStop(cid) } }
        }
        controller?.cancelTurn()
        cardVisible = false
        currentQuestion = ""
        currentAnswer = ""
        answerError = nil
    }

    private func submitSpokenQuestion(_ question: String) {
        model.touched()
        dismissTask?.cancel()
        askTask?.cancel()
        currentQuestion = question
        currentAnswer = ""
        answerError = nil
        cardVisible = true

        let today = store.today
        askTask = Task { @MainActor in
            let chatId: AskTurn
            do {
                chatId = try await store.read { [activeChat] in try await $0.ask(question, in: activeChat?.chat) }
            } catch {
                guard !Task.isCancelled else { return }
                answerError = "Ask isn't set up on this screen yet."
                controller?.cancelTurn()
                return
            }
            guard !Task.isCancelled else { return }
            activeChat = chatId

            while !Task.isCancelled {
                let step: AskProgress
                do {
                    step = try await store.read {
                        try await $0.askStep(chatId, today: today, modelsFolder: ModelDownloader.folder)
                    }
                } catch {
                    guard !Task.isCancelled else { return }
                    answerError = "Ask couldn't answer right now."
                    controller?.cancelTurn()
                    return
                }
                guard !Task.isCancelled else { return }
                switch step {
                case .working(_, let words, _, _):
                    if !words.isEmpty && words != currentAnswer {
                        currentAnswer = words
                        controller?.onAskPartial(words)
                    }
                case .done(let line):
                    let finalText = line.text.trimmingCharacters(in: .whitespacesAndNewlines)
                    if !finalText.isEmpty {
                        currentAnswer = finalText
                        controller?.onAskDone(finalText)
                    } else {
                        controller?.cancelTurn()
                    }
                    dismissTask = Task { @MainActor in
                        try? await Task.sleep(for: .seconds(14))
                        if controller?.isTurnActive != true {
                            cardVisible = false
                        }
                    }
                    return
                }
                try? await Task.sleep(for: .milliseconds(180))
            }
        }
    }
}
