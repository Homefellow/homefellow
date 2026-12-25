import SwiftUI

// docs/app.md, "Motion": the words never move; pictures and the things Homefellow does move, each because of
// something the person did. At most one moment plays on a screen at a time. Nothing loops on Today, Home, Ask or
// Settings. Reduce Motion gets a designed still: the end state, reached by a 0.2 s fade.

/// The design's moments, with their timings and curves.
enum Motion {
    /// The curve most moments use: `(.3,.7,.2,1)`.
    static func settle(_ duration: Double) -> Animation { .timingCurve(0.3, 0.7, 0.2, 1, duration: duration) }

    /// The hour turns while the app is open: the new painting dissolves over the old (1.2 s).
    static let hourTurns = Animation.easeInOut(duration: 1.2)
    /// The day's words swapped as the hour turns: out 0.25 s, then in 0.4 s after 0.55 s.
    static let hourWordsOut = Animation.easeInOut(duration: 0.25)
    static let hourWordsIn = Animation.easeInOut(duration: 0.4).delay(0.55)
    /// A name is typed in setup: its letter fills its circle.
    static let letterFills = settle(0.25)
    /// Someone joins setup's page: the row makes room and their circle slides in, then their line fades in.
    static let joinsRoom = settle(0.48)
    static let joinsLine = settle(0.35).delay(0.48)
    /// A face is chosen: it paints into the circle.
    static let facePaints = Animation.timingCurve(0.2, 0.7, 0.3, 1, duration: 0.52)
    /// Then a ring of light grows from it and fades: 1.25 s, peak at 18%, scale 0.12 to 1.3.
    static let ringDuration = 1.25
    /// Setup turns to the week: the page lifts from its leading edge.
    static let pageTurns = Animation.timingCurve(0.42, 0, 0.6, 1, duration: 0.82)
    /// The week fills in: each day's events appear, 0.5 s a day, 0.18 s apart.
    static func weekFills(day index: Int) -> Animation { settle(0.5).delay(Double(index) * 0.18) }
    /// Done: the line strikes through (0.45 s), the row holds (0.9 s), then the list closes over it (0.55 s).
    static let doneStrike = settle(0.45)
    static let doneHold = 0.9
    static let doneClose = settle(0.55)
    /// Something is added: its title's ground flashes sun pale and fades, 1.7 s, held for the first quarter.
    static let addedFlashDuration = 1.7
    /// A row arrives or leaves: the list makes room (0.5 s), then the row fades in after 0.1 s.
    static let rowRoom = settle(0.5)
    static let rowFades = settle(0.5).delay(0.1)
    /// Home's question is answered: the answer fills with sun (0.2 s), then the card lifts up and away (0.6 s).
    static let answerFills = Animation.timingCurve(0.45, 0, 0.7, 0.6, duration: 0.2)
    static let questionLifts = Animation.timingCurve(0.45, 0, 0.7, 0.6, duration: 0.6)
    /// Nothing needs you: one window breathes once, its glow from 0.18 to 0.40, resting at 0.30, over 2.8 s.
    static let windowBreathes = Animation.easeInOut(duration: 1.4)
    /// What every moment becomes with Reduce Motion: a 0.2 s fade to its end state.
    static let reduced = Animation.easeInOut(duration: 0.2)

    /// `animation`, or the reduced fade when Reduce Motion is on.
    static func or(_ animation: Animation, reduce: Bool) -> Animation { reduce ? reduced : animation }

    /// Reduce Motion, read where no view's environment is at hand (a scroll asked for from a task).
    @MainActor static var reduce: Bool { UIAccessibility.isReduceMotionEnabled }
    /// A movement (a scroll to something, a group opening): none with Reduce Motion, which crossfades and never moves.
    @MainActor static func moving(_ animation: Animation = .default) -> Animation? { reduce ? nil : animation }
}

// MARK: The moments as modifiers and views

/// Something just added: its ground flashes sun pale and fades (1.7 s, held for the first quarter). Change
/// `trigger` to play it.
struct AddedFlash<T: Equatable>: ViewModifier {
    let trigger: T
    @State private var lit = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .background(SunUse.justAdded.colour.opacity(lit ? 1 : 0))
            .onChange(of: trigger) { _, _ in
                lit = true
                let hold = reduceMotion ? 0.2 : Motion.addedFlashDuration / 4
                let fade = reduceMotion ? Motion.reduced : .easeOut(duration: Motion.addedFlashDuration * 3 / 4)
                DispatchQueue.main.asyncAfter(deadline: .now() + hold) {
                    withAnimation(fade) { lit = false }
                }
            }
    }
}

/// The ring of light when a face is chosen: grows from the circle (scale 0.12 to 1.3) and fades, peaking at 18%
/// of its 1.25 s. With Reduce Motion it doesn't play; the face is simply there.
struct RingOfLight<T: Equatable>: ViewModifier {
    let trigger: T
    @State private var progress: CGFloat = 1
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content.overlay {
            // A gold stroke under a sun glow: it reads on cream and on navy.
            ZStack {
                Circle().stroke(SunUse.ringOfLight.colour, lineWidth: 10).blur(radius: 6)
                Circle().stroke(Palette.gold, lineWidth: 2.5)
            }
                .scaleEffect(0.12 + 1.18 * progress)
                .opacity(progress < 0.18 ? Double(progress / 0.18) : Double(max(0, 1 - (progress - 0.18) / 0.82)))
                .allowsHitTesting(false)
                .accessibilityHidden(true)
        }
        .onChange(of: trigger) { _, _ in
            guard !reduceMotion else { return }
            progress = 0
            withAnimation(.linear(duration: Motion.ringDuration)) { progress = 1 }
        }
    }
}

/// The row handles dimming once for all its contents. Here the struck title is uncovered from the leading
/// edge over 0.45 s. With Reduce Motion the line fades in over 0.2 s.
struct DoneStrike: ViewModifier {
    let done: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var drawn: CGFloat = 0

    func body(content: Content) -> some View {
        content
            .overlay(alignment: .topLeading) {
                content
                    .strikethrough(true, color: Palette.ink)
                    .mask(alignment: .leading) {
                        GeometryReader { g in Rectangle().frame(width: g.size.width * (reduceMotion ? 1 : drawn)) }
                    }
                    .opacity(reduceMotion ? drawn : 1)
                    .accessibilityHidden(true)
                    .allowsHitTesting(false)
            }
            .animation(Motion.or(Motion.doneStrike, reduce: reduceMotion), value: done)
            .onChange(of: done, initial: true) { was, now in
                guard now != (drawn == 1) else { return }
                // Already done when first drawn: struck at once. Un-ticked: the line goes at once.
                if !now || was == now { drawn = now ? 1 : 0; return }
                withAnimation(Motion.or(Motion.doneStrike, reduce: reduceMotion)) { drawn = 1 }
            }
    }
}

extension View {
    /// Flashes sun pale behind this when `trigger` changes: something just added.
    func addedFlash<T: Equatable>(trigger: T) -> some View { modifier(AddedFlash(trigger: trigger)) }
    /// Plays the ring of light around this circle when `trigger` changes: a face just chosen.
    func ringOfLight<T: Equatable>(trigger: T) -> some View { modifier(RingOfLight(trigger: trigger)) }
    /// Strikes a done row's title.
    func doneStrike(_ done: Bool) -> some View { modifier(DoneStrike(done: done)) }
}

/// One window in the painting breathing once when nothing needs you: its glow rises from 0.18 to 0.40 and rests at
/// 0.30 over 2.8 s, once. With Reduce Motion it simply glows at 0.30. Place it over the painting.
struct BreathingWindow: View {
    /// Plays once each time this becomes true.
    let breathing: Bool
    /// The painting it glows on (the same house in all six); placed through `PaintingView`'s own placement.
    var painting: Painting = .night
    /// As the painting's own (a painting heading Today or Home sits under the toolbar).
    var clearOfBars: CGFloat = PaintingHeader<EmptyView>.clearance
    /// As the painting's own, on a large screen's board.
    var windowAbove: CGFloat?
    @State private var glow: Double = 0.18
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        GeometryReader { geo in
            // On the house's own lit window, never from the frame's proportions.
            let r = PaintingView.placement(painting, in: geo.size, clearOfBars: clearOfBars, windowAbove: windowAbove).rect
            let w = painting.litWindow
            let size = CGSize(width: r.width * Painting.litWindowSize.width, height: r.height * Painting.litWindowSize.height)
            Ellipse()
                .fill(RadialGradient(colors: [Palette.windowLight.opacity(glow), Palette.windowLight.opacity(glow * 0.4), .clear],
                                     center: .center, startRadius: 0, endRadius: max(size.width, size.height) * 0.6))
                .frame(width: size.width * 1.3, height: size.height * 1.3)
                .position(x: r.minX + r.width * w.x, y: r.minY + r.height * w.y)
                .blendMode(.plusLighter)
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .onChange(of: breathing, initial: true) { _, now in
            guard now else { glow = 0.18; return }
            if reduceMotion {
                withAnimation(Motion.reduced) { glow = 0.30 }
                return
            }
            withAnimation(Motion.windowBreathes) { glow = 0.40 }
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.4) {
                withAnimation(Motion.windowBreathes) { glow = 0.30 }
            }
        }
    }
}

/// The only repeating motion in the app: six to ten stars twinkling on setup's night sky, each on its own slow
/// cycle of 3.8 to 7 s. Paused when Reduce Motion is on, and SwiftUI stops a `TimelineView` when the screen is
/// covered or the app is in the background.
struct TwinklingStars: View {
    /// Where each star is, across and down the sky, and its cycle in seconds.
    private static let stars: [(x: CGFloat, y: CGFloat, period: Double, size: CGFloat)] = [
        (0.12, 0.10, 4.6, 2.0), (0.28, 0.22, 6.1, 1.5), (0.44, 0.07, 3.8, 2.2), (0.63, 0.17, 5.3, 1.6),
        (0.81, 0.09, 6.8, 2.0), (0.91, 0.27, 4.2, 1.4), (0.07, 0.31, 7.0, 1.6), (0.55, 0.30, 5.0, 1.3),
    ]
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 15, paused: reduceMotion || scenePhase != .active)) { context in
            Canvas { g, size in
                let t = context.date.timeIntervalSinceReferenceDate
                for star in Self.stars {
                    let phase = (sin(t * 2 * .pi / star.period) + 1) / 2
                    let alpha = reduceMotion ? 0.7 : 0.35 + 0.6 * phase
                    let rect = CGRect(x: star.x * size.width, y: star.y * size.height, width: star.size, height: star.size)
                    g.fill(Path(ellipseIn: rect), with: .color(Palette.cream.opacity(alpha)))
                }
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// Celebrate only a gain. Appearing, switching children and taking back a star stay quiet.
struct EarnedStar: ViewModifier {
    let count: Int
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var gains = 0

    func body(content: Content) -> some View {
        content
            .phaseAnimator([1.0, 1.18, 1.0], trigger: gains) { star, scale in
                star.scaleEffect(scale).rotationEffect(.degrees((1 - scale) * 50))
            } animation: { _ in .easeOut(duration: 0.16) }
            .onChange(of: count) { previous, current in
                if current > previous && !reduceMotion { gains += 1 }
            }
    }
}
