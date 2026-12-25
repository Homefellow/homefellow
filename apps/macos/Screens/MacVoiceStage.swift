import AppKit
import SwiftUI

// Talking with Ask on a Mac (docs/app.md, On a Mac, "Talking with Ask"). While a spoken turn is on, the Ask place
// gives way to a stage of its own, in one short fade: the orb (`MacVoiceOrb`) in its middle, under it what is being
// said in words (the question as it was heard, what Ask is looking at for it, the answer as it's spoken), and at
// its foot the turn's one or two buttons. The written chat is under it the whole time, untouched: Back to chat (the
// corner's pill, Escape) shows it again with the turn carrying on in a bar over the question box, and when the turn
// ends the stage fades away onto the chat with everything in it. The navigation column stays where it is.

/// What joins a chat's voice to the place it's in: the controller the chat made, whether the written chat was chosen
/// over the stage for this turn, and the chat's own way to start talking.
@MainActor
@Observable
final class MacVoiceLink {
    var controller: VoiceSessionController?
    /// Back to chat, during a turn: the chat shows and the turn goes on in the bar over the question box. Cleared as
    /// the turn ends, so the next one opens the stage again.
    var chatChosen = false
    /// Starts a turn (the Voice button's own action), for Try again.
    @ObservationIgnored var talk: () -> Void = {}

    /// Whether the stage is up: a turn is on, and the chat wasn't chosen over it.
    var stageUp: Bool { MacVoiceLink.stageUp(turnActive: controller?.isTurnActive ?? false, chatChosen: chatChosen) }

    nonisolated static func stageUp(turnActive: Bool, chatChosen: Bool) -> Bool { turnActive && !chatChosen }
}

/// The stage's words.
enum MacVoiceWords {
    static let listening = "Listening…"
    static let understanding = "Understanding…"
    static let thinking = "Thinking…"
    static let interrupt = "Speak anytime to interrupt"
    static let backToChat = "Back to chat"
    static let backToVoice = "Back to voice"

    /// The question as it was heard, in its quotation marks.
    static func heard(_ question: String) -> String { "\u{201C}\(question.trimmed)\u{201D}" }

    /// The ready pill: "Say “Hey Homefellow”".
    static func say(_ phrase: String) -> String { "Say \u{201C}\(phrase)\u{201D}" }
    static let orClick = "or click to talk"
}

typealias MacVoiceCaption = VoiceCaption

/// What the stage shows: a turn's phase and what's known of it. Read from the controller and the chat while a turn is
/// on (`now`), or made by hand for a picture of it.
struct MacVoiceScene {
    var phase: MacOrbPhase
    /// The household, for "Ask about the Riveras".
    var household: String?
    /// The question as it was heard (once it's understood).
    var heard = ""
    /// What Ask has looked at for it, and is looking at.
    var chips: [TrailChip] = []
    /// Ask's answer as far as it has come, in the words it's read out in.
    var caption = ""

    /// The scene for a turn that's on; nil when none is.
    @MainActor
    static func now(_ controller: VoiceSessionController, session: AskSession, store: HomeStore) -> MacVoiceScene? {
        guard let phase = phase(controller.phase) else { return nil }
        let hub = session.showsHub(store) ? session.hubChat : nil
        let lines = hub?.lines ?? session.lines
        // The question shows once it's understood; a turn that's listening again keeps the stage clear.
        let asked = phase == .thinking || phase == .speaking
        let answer = session.working ? session.partial : (lines.last { $0.speaker == .homefellow }?.text ?? "")
        return MacVoiceScene(phase: phase, household: store.household?.name,
                             heard: asked ? controller.lastTranscript : "",
                             chips: phase == .thinking ? AskTrail.chips(done: session.lookedUp, running: session.running, showNothing: false, today: store.today) : [],
                             caption: phase == .speaking ? MacVoiceCaption.words(answer) : "")
    }

    /// The orb's phase for the controller's; nil when no turn is on (resting, ready for its phrase, or in trouble).
    static func phase(_ turn: VoiceTurnPhase) -> MacOrbPhase? {
        switch turn {
        case .listening: .listening
        case .transcribing: .understanding
        case .thinking: .thinking
        case .speaking: .speaking
        case .idle, .armedWakeWord, .error: nil
        }
    }
}

/// The stage's measures.
enum MacVoiceStageLook {
    /// The words' measure under the orb.
    static let measure: CGFloat = 560
    /// How far the words tuck up into the orb's canvas (its outer glow is all but clear there).
    static let tuck: CGFloat = 0.13
    /// Room kept over the orb, as a share of the stage's height: half of it is how far the orb and its words stand
    /// under the middle.
    static let drop: CGFloat = 0.06

    /// The orb's canvas: about half the stage's shorter side, within bounds, so its body is 100 to 190 pt across.
    static func orb(in size: CGSize) -> CGFloat {
        min(460, max(240, min(size.width * 0.5, size.height * 0.52).rounded()))
    }

    /// The room the words keep, whatever they say, so the orb stands in one spot through a whole turn.
    static func words(in size: CGSize) -> CGFloat { size.height < 620 ? 132 : 168 }
}

/// The stage: its ground, the orb, the turn's words and its buttons.
struct MacVoiceStage: View {
    let scene: MacVoiceScene
    /// The microphone's level now, for the orb.
    var level: () -> Double = { 0 }
    let store: HomeStore
    /// In the Ask place the window's toolbar band is over the stage's top: its corner pill starts under it.
    var underToolbar = false
    /// A moment to draw and hold, for a picture of it.
    var still: Double? = nil
    /// Finishes listening now, without waiting for a pause.
    let send: () -> Void
    /// Stops the turn: what's being heard, thought about or said.
    let stop: () -> Void
    /// Back to the written chat, the turn carrying on.
    let chat: () -> Void

    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        GeometryReader { geo in
            let side = MacVoiceStageLook.orb(in: geo.size)
            VStack(spacing: 0) {
                // A little under the middle of the room over the buttons, where the words under it balance it.
                Color.clear.frame(height: (geo.size.height * MacVoiceStageLook.drop).rounded())
                Spacer(minLength: 0)
                MacVoiceOrb(phase: scene.phase, level: level, still: still)
                    .frame(width: side, height: side)
                words
                    .id(scene.phase)
                    .transition(.opacity)
                    .frame(maxWidth: MacVoiceStageLook.measure)
                    .frame(height: MacVoiceStageLook.words(in: geo.size), alignment: .top)
                    .padding(.top, -side * MacVoiceStageLook.tuck)
                Spacer(minLength: 0)
                dock
                    .padding(.bottom, geo.size.height < 620 ? MacSpace.l : MacSpace.xl)
            }
            .padding(.horizontal, MacSpace.l)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .animation(reduceMotion ? nil : .easeInOut(duration: 0.3), value: scene.phase)
        }
        .background { MacVoiceGround() }
        .overlay(alignment: .topTrailing) {
            Button(action: chat) { MacHeaderLabel(MacVoiceWords.backToChat, symbol: "keyboard") }
                .buttonStyle(.macHeaderQuiet)
                .keyboardShortcut(.cancelAction)
                .help("Back to the written chat (Esc)")
                .padding(.trailing, MacPage.margin)
                .padding(.top, underToolbar ? MacSplit.actionTop : MacSpace.m)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Talking with Ask")
    }

    // MARK: The words

    @ViewBuilder private var words: some View {
        VStack(spacing: MacSpace.s) {
            switch scene.phase {
            case .listening:
                headline(MacAskWelcomeHead.greeting(scene.household))
                quiet(MacVoiceWords.listening)
            case .understanding:
                headline(MacVoiceWords.understanding)
            case .thinking:
                if !scene.heard.trimmed.isEmpty { headline(MacVoiceWords.heard(scene.heard), lines: 3) }
                trail
            case .speaking:
                if !scene.heard.trimmed.isEmpty {
                    Text(MacVoiceWords.heard(scene.heard))
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                        .lineLimit(1)
                }
                if !scene.caption.isEmpty {
                    // The answer as it's spoken: the end of a long one, so the newest words are always in sight.
                    Text(MacVoiceCaption.tail(scene.caption))
                        .font(.custom("Onest-Medium", size: 19, relativeTo: .title3))
                        .lineSpacing(7)
                        .foregroundStyle(MacPalette.ink)
                        .lineLimit(5)
                        .truncationMode(.head)
                        .fixedSize(horizontal: false, vertical: true)
                        .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: scene.caption)
                        .accessibilityLabel(scene.caption)
                }
                quiet(MacVoiceWords.interrupt)
            }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity)
    }

    private func headline(_ text: String, lines: Int = 2) -> some View {
        Text(text)
            .macText(.display)
            .foregroundStyle(MacPalette.ink)
            .lineLimit(lines)
            .minimumScaleFactor(0.8)
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityAddTraits(.isHeader)
    }

    private func quiet(_ text: String) -> some View {
        Text(text).macText(.item).foregroundStyle(MacPalette.ink2)
    }

    /// What Ask is looking at for the question, as the chat's own chips: watched, not clicked (a click would leave the
    /// turn). Before the first, "Thinking…".
    @ViewBuilder private var trail: some View {
        let (shown, more) = AskTrail.folded(scene.chips, unfolded: false)
        if shown.isEmpty {
            quiet(MacVoiceWords.thinking)
        } else {
            VStack(spacing: MacSpace.xs) {
                Text(AskTrail.label(working: true)).macText(.small).foregroundStyle(MacPalette.ink2)
                ViewThatFits(in: .horizontal) {
                    chipRow(shown, more: more)
                    chipRow(Array(shown.prefix(2)), more: more + max(0, shown.count - 2))
                }
            }
            .padding(.top, MacSpace.xxs)
        }
    }

    private func chipRow(_ chips: [TrailChip], more: Int) -> some View {
        HStack(spacing: MacSpace.xs) {
            ForEach(chips) { chip in
                MacAskChipView(chip: chip, store: store, open: { _ in })
                    .allowsHitTesting(false)
            }
            if more > 0 {
                Text("+\(more)").macText(.small).foregroundStyle(MacPalette.ink2)
                    .padding(.horizontal, MacSpace.xs)
                    .accessibilityLabel("\(more) more")
            }
        }
        .fixedSize()
    }

    // MARK: The dock

    /// The turn's buttons: while it listens, Cancel and Send (Return: no need to wait for a pause); otherwise the
    /// way back to the chat and Stop (⌘.).
    private var dock: some View {
        HStack(spacing: MacSpace.s) {
            if scene.phase == .listening {
                Button("Cancel", action: stop)
                    .buttonStyle(MacVoiceDockStyle(kind: .quiet))
                    .keyboardShortcut(".", modifiers: .command)
                    .help("Cancel (⌘.)")
                Button(action: send) { MacVoiceDockLabel("Send", symbol: "arrow.up") }
                    .buttonStyle(MacVoiceDockStyle(kind: .sun))
                    .keyboardShortcut(.defaultAction)
                    .help("Send what you've said (Return)")
            } else {
                Button(action: chat) {
                    Image(systemName: "keyboard").font(.system(size: 16, weight: .medium))
                        .frame(width: MacVoiceDockStyle.height - 2 * MacVoiceDockStyle.inset)
                }
                .buttonStyle(MacVoiceDockStyle(kind: .quiet))
                .help(MacVoiceWords.backToChat)
                .accessibilityLabel(MacVoiceWords.backToChat)
                Button(action: stop) { MacVoiceDockLabel("Stop", symbol: "stop.fill") }
                    .buttonStyle(MacVoiceDockStyle(kind: .ink))
                    .keyboardShortcut(".", modifiers: .command)
                    .help("Stop (⌘.)")
            }
        }
    }
}

/// A dock button's words after its symbol.
struct MacVoiceDockLabel: View {
    let words: String
    let symbol: String

    init(_ words: String, symbol: String) {
        self.words = words
        self.symbol = symbol
    }

    var body: some View {
        HStack(spacing: MacSpace.xs) {
            Image(systemName: symbol).font(.system(size: 12, weight: .bold)).accessibilityHidden(true)
            Text(words)
        }
    }
}

/// The stage's buttons: one size, a little larger than a header's, so they're easy to reach without looking. The sun
/// for Send, ink for Stop, the row's white with an ink edge for the quiet one. Pressed, each gives a little.
struct MacVoiceDockStyle: ButtonStyle {
    enum Kind { case sun, ink, quiet }
    var kind: Kind

    static let height: CGFloat = 50
    static let inset: CGFloat = 16

    func makeBody(configuration: Configuration) -> some View {
        let shape = Capsule(style: .continuous)
        configuration.label
            .font(.custom("Onest-SemiBold", size: 15, relativeTo: .body))
            .lineLimit(1)
            .fixedSize()
            .foregroundStyle(kind == .sun ? MacPalette.fixedInk : kind == .ink ? MacPalette.sheet : MacPalette.ink)
            .padding(.horizontal, kind == .quiet ? Self.inset : MacSpace.l + MacSpace.xxs)
            .frame(minWidth: Self.height, minHeight: Self.height)
            .background {
                shape.fill(kind == .sun ? MacPalette.sun : kind == .ink ? MacPalette.ink : MacPalette.row)
                    .shadow(color: MacPalette.fixedInk.opacity(kind == .quiet ? 0.05 : 0.14), radius: 8, x: 0, y: 3)
            }
            .overlay { if kind == .quiet { shape.strokeBorder(MacPalette.ink.opacity(MacFieldBox.edge), lineWidth: 1) } }
            .macHoverLayer(.tile(.capsule), pressed: configuration.isPressed)
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .contentShape(shape)
    }
}

/// The stage's ground. In the light look, the parchment with the warmth of a morning behind the orb; in the dark
/// one, the night of the house's painting (deep indigo lifting toward its horizon, a few faint stars high up), which
/// the orb lights as the sun.
struct MacVoiceGround: View {
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        if scheme == .dark {
            LinearGradient(colors: [MacPalette.paper, MacPalette.sheet, MacPalette.night], startPoint: .top, endPoint: .bottom)
                .overlay { stars }
        } else {
            LinearGradient(colors: [MacPalette.sheet, MacPalette.paper], startPoint: .top, endPoint: .bottom)
                .overlay {
                    GeometryReader { geo in
                        RadialGradient(colors: [MacPalette.sunPale.opacity(0.95), MacPalette.sunPale.opacity(0.32), MacPalette.sunPale.opacity(0)],
                                       center: UnitPoint(x: 0.5, y: 0.44), startRadius: 0, endRadius: min(geo.size.width, geo.size.height) * 0.60)
                    }
                }
        }
    }

    /// A few stars, the same every time, high in the sky where the painting has them.
    private var stars: some View {
        Canvas { context, size in
            var seed: UInt64 = 0x9E37_79B9_7F4A_7C15
            func next() -> Double {
                seed = seed &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
                return Double((seed >> 33) % 10_000) / 10_000
            }
            for _ in 0..<46 {
                let x = next() * size.width
                let y = pow(next(), 1.5) * size.height * 0.6
                let radius = 0.5 + next() * 0.8
                let light = 0.10 + next() * 0.30
                context.fill(Path(ellipseIn: CGRect(x: x - radius, y: y - radius, width: 2 * radius, height: 2 * radius)),
                             with: .color(MacPalette.cream.opacity(light)))
            }
        }
        .accessibilityHidden(true)
        .allowsHitTesting(false)
    }
}

/// The stage where a place or a chat hosts it: up while a turn is on (and the chat wasn't chosen over it), in one
/// short fade either way; at once with Reduce Motion.
struct MacVoiceStageHost: View {
    let link: MacVoiceLink
    let session: AskSession
    let store: HomeStore
    var underToolbar = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let controller = link.controller
        let scene = link.stageUp ? controller.flatMap { MacVoiceScene.now($0, session: session, store: store) } : nil
        ZStack {
            if let controller, let scene {
                MacVoiceStage(scene: scene, level: { Double(controller.audioLevel) }, store: store, underToolbar: underToolbar,
                              send: { controller.stopListeningAndTranscribe() },
                              stop: {
                                  // As the chat's own Stop: the voice, and the answer it was waiting on.
                                  controller.cancelTurn()
                                  if session.working { Task { await session.stop(store) } }
                              },
                              chat: { link.chatChosen = true })
                    .transition(.opacity)
            }
        }
        .animation(reduceMotion ? nil : .easeInOut(duration: 0.35), value: scene != nil)
    }
}
