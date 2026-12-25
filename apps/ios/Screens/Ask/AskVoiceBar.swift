import SwiftUI

// Calm paper-and-ink voice status bar shown above Ask's question box while Voice Mode is active,
// hands-free "Hey Homefellow" listening is armed, or a voice setup message needs attention
// (parity with Android `AskVoiceBar.kt`).

struct AskVoiceBar: View {
    let controller: VoiceSessionController
    let onOpenVoiceSettings: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        if controller.phase != .idle {
            HStack(spacing: Space.s) {
                switch controller.phase {
                case .listening, .speaking:
                    levelBars
                default:
                    Image(systemName: "waveform")
                        .font(.system(size: 15, weight: .medium))
                        .foregroundStyle(isError ? Palette.error : Palette.ink2)
                }

                Text(controller.statusText)
                    .hfText(.small)
                    .foregroundStyle(isError ? Palette.error : Palette.ink)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)

                trailingControls
            }
            .padding(.horizontal, Space.m)
            .padding(.vertical, Space.xs)
            .background(
                controller.phase == .armedWakeWord ? Palette.cream : Palette.sheet,
                in: RoundedRectangle(cornerRadius: 18, style: .continuous)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 18, style: .continuous)
                    .stroke(Palette.hairline, lineWidth: 1)
            )
            .sideMargins()
            .padding(.bottom, Space.xxs)
        }
    }

    private var isError: Bool {
        if case .error = controller.phase { return true }
        return false
    }

    private var levelBars: some View {
        let weights: [CGFloat] = [0.55, 1.0, 0.78, 0.48]
        let clamped = CGFloat(min(max(controller.audioLevel, 0), 1))
        return HStack(spacing: 3) {
            ForEach(0..<weights.count, id: \.self) { i in
                Capsule()
                    .fill(Palette.ink)
                    .frame(width: 3, height: reduceMotion ? 8 : 4 + 16 * clamped * weights[i])
            }
        }
        .frame(height: 22)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.1), value: controller.audioLevel)
        .accessibilityHidden(true)
    }

    @ViewBuilder
    private var trailingControls: some View {
        switch controller.phase {
        case .listening:
            Button { controller.stopListeningAndTranscribe() } label: {
                Image(systemName: "checkmark")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(Palette.ink)
                    .frame(width: 32, height: 32)
            }
            .accessibilityLabel("Send spoken question")

            Button { controller.cancelTurn() } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(Palette.ink2)
                    .frame(width: 32, height: 32)
            }
            .accessibilityLabel("Cancel")
        case .transcribing, .thinking, .speaking:
            Button { controller.cancelTurn() } label: {
                Image(systemName: "stop.fill")
                    .font(.system(size: 13, weight: .bold))
                    .foregroundStyle(Palette.ink)
                    .frame(width: 32, height: 32)
            }
            .accessibilityLabel("Stop voice")
        case .armedWakeWord:
            Button { controller.cancelTurn() } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(Palette.ink3)
                    .frame(width: 28, height: 28)
            }
            .accessibilityLabel("Pause hands-free listening")
        case .error:
            Button("Voice settings", action: onOpenVoiceSettings)
                .hfText(.small)
                .foregroundStyle(Palette.ink)
            Button { controller.cancelTurn() } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(Palette.ink3)
                    .frame(width: 28, height: 28)
            }
            .accessibilityLabel("Dismiss")
        case .idle:
            EmptyView()
        }
    }
}
