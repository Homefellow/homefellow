import SwiftUI

/// One live conversation, with either the written transcript or the voice stage in front.
struct VoiceStage: View {
    let phase: MacOrbPhase
    let household: String?
    let heard: String
    let answer: String
    let chips: [TrailChip]
    let level: () -> Double
    let send: () -> Void
    let stop: () -> Void
    let chat: () -> Void
    var still: Double? = nil

    @Environment(\.colorScheme) private var scheme
    @Environment(\.dynamicTypeSize) private var size
    @Environment(\.accessibilityReduceMotion) private var reduce

    static func phase(_ phase: VoiceTurnPhase) -> MacOrbPhase? {
        switch phase {
        case .listening: .listening
        case .transcribing: .understanding
        case .thinking: .thinking
        case .speaking: .speaking
        case .armedWakeWord, .error, .idle: nil
        }
    }

    static func greeting(_ household: String?) -> String {
        guard let name = household?.trimmed, !name.isEmpty else { return "Ask about your home" }
        return "Ask about \(SetupWords.midSentence(name))"
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Button(action: chat) {
                    Label("Back to chat", systemImage: "keyboard").hfText(.heading)
                        .padding(.horizontal, 16).frame(minHeight: 44)
                        .background(Palette.row, in: Capsule())
                }
                .accessibilityIdentifier("ask:back-to-chat")
                .keyboardShortcut(.cancelAction)
                Spacer(minLength: 0)
            }.padding(.horizontal).padding(.top, 8)
            GeometryReader { proxy in
                let side = min(460, max(156, min(proxy.size.width * 0.85, proxy.size.height * 0.64)))
                ScrollView {
                    scene(side)
                        .frame(maxWidth: .infinity, minHeight: proxy.size.height)
                }
                .scrollBounceBehavior(.basedOnSize)
            }
            HStack(spacing: Space.s) {
                if phase == .listening {
                    Button("Cancel", action: stop)
                        .hfText(.heading).padding(.horizontal, 20).frame(minHeight: 52)
                        .background(Palette.row, in: Capsule())
                    Button(action: send) {
                        Label("Send", systemImage: "arrow.up").hfText(.heading)
                            .foregroundStyle(Palette.fixedInk).padding(.horizontal, 22).frame(minHeight: 52)
                            .background(SunUse.mainButton.colour, in: Capsule())
                    }
                    .accessibilityLabel("Send spoken question")
                } else {
                    Button(action: stop) {
                        Label("Stop", systemImage: "stop.fill").hfText(.heading)
                            .foregroundStyle(Palette.sheet).padding(.horizontal, 26).frame(minHeight: 52)
                            .background(Palette.ink, in: Capsule())
                    }
                }
            }
            .padding(.horizontal).padding(.vertical, Space.m)
        }
        .foregroundStyle(Palette.ink).buttonStyle(.plain)
        .background { ground.ignoresSafeArea() }
        .accessibilityAction(.escape, chat)
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
        .animation(reduce ? nil : .easeInOut(duration: 0.32), value: phase)
    }

    private func scene(_ side: CGFloat) -> some View {
        VStack(spacing: -side * 0.085) {
            MacVoiceOrb(phase: phase, level: level, still: still)
                .frame(width: side, height: side)
            VStack(spacing: Space.s) {
                switch phase {
                case .listening:
                    Text(Self.greeting(household)).hfText(.title)
                    quiet("Listening…")
                case .understanding:
                    Text("Understanding…").hfText(.title)
                case .thinking:
                    if !heard.isEmpty { Text("“\(heard)”").hfText(.title) }
                    if chips.isEmpty { quiet("Thinking…") }
                    else {
                        quiet(AskTrail.label(working: true))
                        ForEach(chips.suffix(3)) { chip in
                            Text(chip.words).hfText(.heading).padding(.vertical, 6)
                                .padding(.horizontal, 14).background(Palette.row, in: Capsule())
                        }
                    }
                case .speaking:
                    if !heard.isEmpty { quiet("“\(heard)”") }
                    Text(VoiceCaption.tail(VoiceCaption.words(answer))).hfText(.item)
                    quiet("Speak anytime to interrupt")
                }
            }
            .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 20).frame(maxWidth: 560, minHeight: size.isAccessibilitySize ? 0 : 142, alignment: .top)
            .id(phase).transition(.opacity)
        }
    }

    private func quiet(_ text: String) -> some View {
        Text(text).hfText(.body).foregroundStyle(Palette.ink2)
    }

    @ViewBuilder private var ground: some View {
        if scheme == .dark {
            LinearGradient(colors: [Palette.paper, Palette.sheet, Palette.night], startPoint: .top, endPoint: .bottom)
                .overlay {
                    Canvas { ctx, bounds in
                        for i in 0..<46 {
                            let x = CGFloat(i * 47 % 101) / 101
                            let y = CGFloat(i * i * 27 % 103) / 170
                            let r = CGFloat(1 + i % 3)
                            let star = CGRect(x: x * bounds.width, y: y * bounds.height, width: r, height: r)
                            ctx.fill(Path(ellipseIn: star), with: .color(Palette.cream.opacity(0.24)))
                        }
                    }.accessibilityHidden(true)
                }
        } else {
            LinearGradient(colors: [Palette.sheet, Palette.paper], startPoint: .top, endPoint: .bottom)
                .overlay {
                    GeometryReader { g in
                        RadialGradient(colors: [Palette.sunPale, Palette.sunPale.opacity(0)], center: .center,
                                       startRadius: 0, endRadius: min(g.size.width, g.size.height) * 0.65)
                    }
                }
        }
    }
}
