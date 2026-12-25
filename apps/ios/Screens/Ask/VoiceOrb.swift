import SwiftUI

#if os(macOS)
private typealias OrbPalette = MacPalette
#else
private enum OrbPalette {
    static let sun = SunUse.mainButton.colour
    static let cream = Palette.cream
    static let night = Palette.night
    static let controlOn = Color(hex: 0x7783B4)
    static let gold = Palette.gold
    static func person(_ name: String) -> Color { Palette.person(name) }
}
#endif

// Ask's voice, drawn (docs/app.md, "Talking with Ask"). A small sun: a warm body of light whose edge is
// never quite still, a glow round it, and what it's doing said in light before it's said in words:
// - listening: rings of light leave it as sound leaves a voice, and fine arcs round it lengthen with the
//   microphone's level, so it visibly hears;
// - understanding: it gathers inward inside a halo that turns, amber into indigo;
// - thinking: three fine orbits round it, a bead of light on each, passing behind it and in front;
// - speaking: it swells and settles in the rhythm of speech, slow rings going out from it.
// It is the sun of the sun button and the lit window of the house, never a cold machine's light: the palette's own
// sun, cream, gold and warm orange, with the night's indigo only where the halo turns. With Reduce Motion nothing
// moves: the same light, still, brightening with the level.

/// What the light is doing.
enum MacOrbPhase: Equatable {
    case listening, understanding, thinking, speaking
}

/// The orb's measures and its motion, as numbers.
enum MacOrbLook {
    /// The body's radius as a share of the canvas's side: the rest is room for its glow and its rings.
    static let body: CGFloat = 0.21
    /// How long one phase takes to become the next.
    static let turn: Double = 0.55

    /// The rhythm of speech, 0 to 1: three slow waves that never line up, so it reads as a voice and not a metronome.
    static func cadence(_ t: Double) -> Double {
        let wave = 0.5 + 0.27 * sin(2 * .pi * 1.9 * t) + 0.17 * sin(2 * .pi * 3.3 * t + 1.1) + 0.12 * sin(2 * .pi * 0.7 * t + 0.4)
        return min(1, max(0, wave))
    }

    /// The body's size in a phase, as a share of its resting radius.
    static func scale(_ phase: MacOrbPhase, level: Double, t: Double) -> Double {
        switch phase {
        case .listening: 0.96 + 0.13 * level
        case .understanding: 0.80 + 0.012 * sin(t * 2.2)
        case .thinking: 0.87 + 0.028 * sin(t * 1.5)
        case .speaking: 0.93 + 0.10 * cadence(t)
        }
    }

    /// How far the body's edge moves from a circle, as a share of its radius.
    static func wobble(_ phase: MacOrbPhase, level: Double, t: Double) -> Double {
        switch phase {
        case .listening: 0.012 + 0.05 * level
        case .understanding: 0.008
        case .thinking: 0.014
        case .speaking: 0.012 + 0.024 * cadence(t)
        }
    }

    /// How bright the glow round it is, 0 to 1.
    static func glow(_ phase: MacOrbPhase, level: Double, t: Double) -> Double {
        switch phase {
        case .listening: 0.45 + 0.55 * level
        case .understanding: 0.30
        case .thinking: 0.42 + 0.14 * sin(t * 1.5)
        case .speaking: 0.45 + 0.50 * cadence(t)
        }
    }
}

/// The level and the phase as the orb follows them: the level on a spring (it rises quickly and settles without a
/// jolt), one phase easing into the next.
final class MacOrbMotion {
    private(set) var level = 0.0
    private var speed = 0.0
    private var last: Date?
    private(set) var from: MacOrbPhase?
    private(set) var to: MacOrbPhase?
    private var changed = Date.distantPast

    /// The level now, a step nearer `target`.
    func follow(_ target: Double, at now: Date) -> Double {
        defer { last = now }
        guard let last else {
            level = target
            return level
        }
        // A frame's worth at most, so a paused window doesn't leap when it comes back.
        let dt = min(1.0 / 20, max(0, now.timeIntervalSince(last)))
        let pull = 170.0, drag = 21.0
        speed += (pull * (min(1, max(0, target)) - level) - drag * speed) * dt
        level = min(1.2, max(0, level + speed * dt))
        return level
    }

    /// The phase it's leaving, the one it's becoming, and how far along (0 to 1, eased).
    func phases(_ phase: MacOrbPhase, at now: Date) -> (from: MacOrbPhase, to: MacOrbPhase, mix: Double) {
        if to == nil {
            from = phase
            to = phase
        } else if to != phase {
            from = to
            to = phase
            changed = now
        }
        let x = min(1, max(0, now.timeIntervalSince(changed) / MacOrbLook.turn))
        return (from ?? phase, phase, x * x * (3 - 2 * x))
    }
}

/// Draws the orb at one moment.
struct MacOrbPainter {
    let from: MacOrbPhase
    let to: MacOrbPhase
    /// How far `from` has become `to`, 0 to 1.
    let mix: Double
    /// The microphone's level, 0 to 1 (already eased).
    let level: Double
    /// Seconds, for everything that moves.
    let t: Double
    let dark: Bool
    /// Whether anything moves (not with Reduce Motion: the level shows as light alone).
    let moves: Bool

    private var amber: Color { OrbPalette.person("orange") }
    private var indigo: Color { dark ? OrbPalette.controlOn : OrbPalette.night }
    /// The colour of a fine line of light: the sun on the night; on the parchment gold warmed toward orange (the
    /// sun's own yellow is lost on cream).
    private var line: Color { dark ? OrbPalette.sun : OrbPalette.gold.mix(with: amber, by: 0.45) }
    private var tt: Double { moves ? t : 0 }

    private func blend(_ value: (MacOrbPhase) -> Double) -> Double {
        value(from) + (value(to) - value(from)) * mix
    }

    func draw(_ context: inout GraphicsContext, size: CGSize) {
        let side = min(size.width, size.height)
        let c = CGPoint(x: size.width / 2, y: size.height / 2)
        let r = side * MacOrbLook.body
        let scale = blend { MacOrbLook.scale($0, level: level, t: tt) }
        let glow = blend { MacOrbLook.glow($0, level: level, t: tt) }
        let wobble = blend { MacOrbLook.wobble($0, level: level, t: tt) }

        aura(&context, c, r, glow)
        // What each phase draws round the body: the one it's leaving fades as the next comes.
        let settled = from == to || mix >= 0.995
        if settled {
            behind(&context, to, c, r)
        } else {
            var leaving = context
            leaving.opacity = 1 - mix
            behind(&leaving, from, c, r)
            var coming = context
            coming.opacity = mix
            behind(&coming, to, c, r)
        }
        body(&context, c, r * scale, wobble)
        // The halves of the orbits that pass in front of the body.
        if settled {
            if to == .thinking { orbits(&context, c, r, front: true) }
        } else {
            if from == .thinking {
                var leaving = context
                leaving.opacity = 1 - mix
                orbits(&leaving, c, r, front: true)
            }
            if to == .thinking {
                var coming = context
                coming.opacity = mix
                orbits(&coming, c, r, front: true)
            }
        }
    }

    private func behind(_ ctx: inout GraphicsContext, _ phase: MacOrbPhase, _ c: CGPoint, _ r: CGFloat) {
        switch phase {
        case .listening:
            ripples(&ctx, c, r, count: 3, speed: 0.42, strength: 0.10 + 0.62 * level)
            filaments(&ctx, c, r)
        case .understanding:
            halo(&ctx, c, r)
        case .thinking:
            orbits(&ctx, c, r, front: false)
        case .speaking:
            ripples(&ctx, c, r, count: 3, speed: 0.24, strength: 0.20 + 0.40 * MacOrbLook.cadence(tt))
        }
    }

    // MARK: The glow

    private func aura(_ ctx: inout GraphicsContext, _ c: CGPoint, _ r: CGFloat, _ glow: Double) {
        var layer = ctx
        if dark { layer.blendMode = .plusLighter }
        let reach = r * (2.0 + 0.32 * glow)
        let near = OrbPalette.sun.opacity(dark ? 0.34 + 0.26 * glow : 0.50 + 0.30 * glow)
        let far = amber.opacity(dark ? 0.13 + 0.10 * glow : 0.16 + 0.12 * glow)
        layer.fill(disc(c, reach), with: .radialGradient(Gradient(stops: [
            .init(color: near, location: 0),
            .init(color: near, location: 0.36),
            .init(color: far, location: 0.60),
            .init(color: amber.opacity(dark ? 0.04 : 0.05), location: 0.82),
            .init(color: amber.opacity(0), location: 1),
        ]), center: c, startRadius: 0, endRadius: reach))
    }

    // MARK: Listening

    /// Rings of light leaving the body, each fading as it goes; stronger the louder the room.
    private func ripples(_ ctx: inout GraphicsContext, _ c: CGPoint, _ r: CGFloat, count: Int, speed: Double, strength: Double) {
        var layer = ctx
        if dark { layer.blendMode = .plusLighter }
        for i in 0..<count {
            let step = Double(i) / Double(count)
            // Still (Reduce Motion): the rings stand at rest round it.
            let p = moves ? (tt * speed + step).truncatingRemainder(dividingBy: 1) : (Double(i) + 0.55) / Double(count + 1)
            let fade = pow(1 - p, 1.7) * strength
            guard fade > 0.004 else { continue }
            let path = ring(c, r * (1.10 + 1.02 * p), wobble: 0.010, turn: tt * 0.8 + Double(i) * 1.3)
            layer.stroke(path, with: .color(line.opacity(fade * 0.30)), lineWidth: 7)
            layer.stroke(path, with: .color(line.opacity(min(1, fade * (dark ? 1 : 1.25)))), lineWidth: 1.4)
        }
    }

    /// Fine arcs round the body, each on its own slow turn, lengthening with the level.
    private func filaments(_ ctx: inout GraphicsContext, _ c: CGPoint, _ r: CGFloat) {
        var layer = ctx
        if dark { layer.blendMode = .plusLighter }
        for i in 0..<7 {
            let n = Double(i)
            let radius = r * (1.19 + 0.052 * n)
            let turn = tt * (0.20 + 0.045 * n) * (i.isMultiple(of: 2) ? 1 : -1) + n * 0.93
            let sweep = 0.28 + 1.0 * level * (0.55 + 0.45 * sin(tt * 2.3 + n * 1.7))
            var arc = Path()
            arc.addArc(center: c, radius: radius, startAngle: .radians(turn), endAngle: .radians(turn + sweep), clockwise: false)
            let bright = 0.16 + 0.50 * min(1, level)
            layer.stroke(arc, with: .color(line.opacity(bright * 0.3)), style: StrokeStyle(lineWidth: 5, lineCap: .round))
            layer.stroke(arc, with: .color((dark ? OrbPalette.cream : OrbPalette.gold).opacity(bright)),
                         style: StrokeStyle(lineWidth: 1.5, lineCap: .round))
        }
    }

    // MARK: Understanding

    /// A halo that turns round the gathered body, amber into the night's indigo and back, with one fine ring inside
    /// it turning the other way.
    private func halo(_ ctx: inout GraphicsContext, _ c: CGPoint, _ r: CGFloat) {
        let spin = tt * 2.4
        let circle = disc(c, r * 1.30)
        let shade = GraphicsContext.Shading.conicGradient(Gradient(colors: [
            amber.opacity(0.06), OrbPalette.sun, dark ? OrbPalette.cream : OrbPalette.sun, amber, indigo, indigo.opacity(0.12), amber.opacity(0.06),
        ]), center: c, angle: .radians(spin))
        var soft = ctx
        if dark { soft.blendMode = .plusLighter }
        soft.opacity *= 0.22
        soft.stroke(circle, with: shade, lineWidth: 16)
        ctx.stroke(circle, with: shade, style: StrokeStyle(lineWidth: 4.5, lineCap: .round))
        let fine = GraphicsContext.Shading.conicGradient(Gradient(colors: [
            line.opacity(0), line.opacity(0.85), line.opacity(0), line.opacity(0), line.opacity(0.5), line.opacity(0),
        ]), center: c, angle: .radians(-spin * 0.7))
        ctx.stroke(disc(c, r * 1.52), with: fine, lineWidth: 1.2)
    }

    // MARK: Thinking

    /// Three orbits, each tilted its own way and turning slowly, a bead of light going round each with its trail
    /// behind it (the orbit itself is only just there). What passes behind the body is drawn before it and fainter;
    /// what passes in front, after.
    private func orbits(_ ctx: inout GraphicsContext, _ c: CGPoint, _ r: CGFloat, front: Bool) {
        let rings: [(flat: Double, turn: Double, speed: Double, start: Double)] = [
            (0.34, -0.42, 1.15, 0.3), (0.50, 0.66, -0.86, 2.1), (0.28, 1.42, 0.66, 4.0),
        ]
        var layer = ctx
        if dark { layer.blendMode = .plusLighter }
        func wrapped(_ angle: Double) -> Double {
            let a = angle.truncatingRemainder(dividingBy: 2 * .pi)
            return a < 0 ? a + 2 * .pi : a
        }
        for (n, ringOf) in rings.enumerated() {
            let rx = r * (1.36 + 0.11 * Double(n)), ry = rx * ringOf.flat
            let turn = ringOf.turn + tt * 0.07 * (n.isMultiple(of: 2) ? 1 : -1)
            func point(_ angle: Double) -> CGPoint {
                let x = rx * cos(angle), y = ry * sin(angle)
                return CGPoint(x: c.x + x * cos(turn) - y * sin(turn), y: c.y + x * sin(turn) + y * cos(turn))
            }
            // The orbit, only just there.
            var half = Path()
            let steps = 48
            for s in 0...steps {
                let angle = (front ? 0 : Double.pi) + Double.pi * Double(s) / Double(steps)
                if s == 0 { half.move(to: point(angle)) } else { half.addLine(to: point(angle)) }
            }
            layer.stroke(half, with: .color(line.opacity(front ? (dark ? 0.16 : 0.22) : (dark ? 0.08 : 0.12))), lineWidth: 1)
            // The bead's trail: a little over a quarter of the orbit behind it, thinning and fading as it goes.
            let at = wrapped(tt * ringOf.speed + ringOf.start)
            let behind = ringOf.speed >= 0 ? -1.0 : 1.0
            let length = 1.7, pieces = 26
            for s in 0..<pieces {
                let a0 = at + behind * length * Double(s) / Double(pieces)
                let a1 = at + behind * length * Double(s + 1) / Double(pieces)
                guard (wrapped((a0 + a1) / 2) < .pi) == front else { continue }
                let fade = pow(1 - Double(s) / Double(pieces), 1.6)
                var piece = Path()
                piece.move(to: point(a0))
                piece.addLine(to: point(a1))
                layer.stroke(piece, with: .color(line.opacity(fade * (front ? 0.95 : 0.42))),
                             style: StrokeStyle(lineWidth: 1 + 1.8 * fade, lineCap: .round))
            }
            guard (at < .pi) == front else { continue }
            let bead = point(at)
            let pulse = 0.8 + 0.2 * sin(tt * 3.1 + Double(n))
            let reach = r * 0.22 * pulse
            layer.fill(disc(bead, reach), with: .radialGradient(Gradient(colors: [
                OrbPalette.sun.opacity(front ? 0.85 : 0.4), amber.opacity(front ? 0.25 : 0.1), amber.opacity(0),
            ]), center: bead, startRadius: 0, endRadius: reach))
            layer.fill(disc(bead, max(2.2, r * 0.035)), with: .color((dark ? OrbPalette.cream : OrbPalette.sun).opacity(front ? 1 : 0.55)))
        }
    }

    // MARK: The body

    /// The body is light, not a ball: its edge is soft (a skirt of itself round it, fading outward), its heart is cream and
    /// wanders a little about its middle, and inside it slow currents of paler and warmer light turn past each other.
    private func body(_ ctx: inout GraphicsContext, _ c: CGPoint, _ rb: CGFloat, _ wobble: Double) {
        let shape = ring(c, rb, wobble: wobble, turn: tt * 0.9, harmonics: true)
        if !dark {
            // On the parchment it throws a little warmth under itself, so it floats over the page.
            let under = CGRect(x: c.x - rb * 0.95, y: c.y + rb * 0.80, width: rb * 1.9, height: rb * 0.5)
            ctx.fill(Path(ellipseIn: under), with: .radialGradient(Gradient(colors: [amber.opacity(0.18), amber.opacity(0)]),
                                                                    center: CGPoint(x: under.midX, y: under.midY), startRadius: 0, endRadius: rb * 0.95))
        }
        // Its soft edge: a skirt of its own shape, a little larger, fading from the body outward (one smooth fall,
        // never a band).
        var soft = ctx
        if dark { soft.blendMode = .plusLighter }
        let warm = OrbPalette.sun.mix(with: amber, by: 0.35)
        soft.fill(ring(c, rb * 1.24, wobble: wobble * 0.8, turn: tt * 0.9, harmonics: true), with: .radialGradient(Gradient(stops: [
            .init(color: warm.opacity(dark ? 0.50 : 0.55), location: 0),
            .init(color: warm.opacity(dark ? 0.20 : 0.24), location: 0.45),
            .init(color: warm.opacity(0), location: 1),
        ]), center: c, startRadius: rb * 0.94, endRadius: rb * 1.24))
        let heart = CGPoint(x: c.x - rb * 0.06 + rb * 0.10 * cos(tt * 0.50), y: c.y - rb * 0.10 + rb * 0.10 * sin(tt * 0.37))
        ctx.fill(shape, with: .radialGradient(Gradient(stops: [
            .init(color: OrbPalette.cream, location: 0),
            .init(color: OrbPalette.sun.mix(with: OrbPalette.cream, by: 0.5), location: 0.22),
            .init(color: OrbPalette.sun, location: 0.56),
            .init(color: OrbPalette.sun.mix(with: amber, by: 0.24), location: 0.86),
            .init(color: OrbPalette.sun.mix(with: amber, by: dark ? 0.42 : 0.56), location: 1),
        ]), center: heart, startRadius: 0, endRadius: rb * 1.2))
        // The currents inside it.
        var inner = ctx
        inner.clip(to: shape)
        let currents: [(far: Double, reach: Double, speed: Double, start: Double, pale: Bool)] = [
            (0.46, 0.62, 0.31, 0.4, true), (0.52, 0.52, -0.23, 2.6, false), (0.30, 0.70, 0.17, 4.4, true),
        ]
        for current in currents {
            let angle = tt * current.speed + current.start
            let at = CGPoint(x: c.x + rb * current.far * cos(angle), y: c.y + rb * current.far * sin(angle))
            let reach = rb * current.reach
            let colour = current.pale ? OrbPalette.cream.opacity(0.34) : amber.opacity(dark ? 0.20 : 0.13)
            inner.fill(disc(at, reach), with: .radialGradient(Gradient(colors: [colour, colour.opacity(0)]), center: at, startRadius: 0, endRadius: reach))
        }
        // On the parchment its edge is held by a breath of warm orange; on the night it melts into its own glow.
        if !dark { ctx.stroke(shape, with: .color(amber.opacity(0.22)), lineWidth: 1) }
    }

    // MARK: Shapes

    private func disc(_ c: CGPoint, _ radius: CGFloat) -> Path {
        Path(ellipseIn: CGRect(x: c.x - radius, y: c.y - radius, width: 2 * radius, height: 2 * radius))
    }

    /// A circle whose edge wanders a little: one slow wave, or (`harmonics`, the body) three that never line up.
    private func ring(_ c: CGPoint, _ radius: CGFloat, wobble: Double, turn: Double, harmonics: Bool = false) -> Path {
        var path = Path()
        let steps = 96
        for s in 0..<steps {
            let a = 2 * Double.pi * Double(s) / Double(steps)
            let wave = harmonics
                ? 0.60 * sin(2 * a + turn) + 0.30 * sin(3 * a - 1.4 * turn + 1.7) + 0.20 * sin(5 * a + 2.3 * turn)
                : sin(3 * a + turn)
            let rr = radius * (1 + wobble * wave)
            let p = CGPoint(x: c.x + rr * cos(a), y: c.y + rr * sin(a))
            if s == 0 { path.move(to: p) } else { path.addLine(to: p) }
        }
        path.closeSubpath()
        return path
    }
}

/// The orb, alive: redrawn each frame from the phase and the microphone's level.
struct MacVoiceOrb: View {
    let phase: MacOrbPhase
    /// The microphone's level now (0 to 1), read as each frame is drawn (never through the view's own state, so a
    /// level that changes thirty times a second redraws the light and nothing else).
    var level: () -> Double = { 0 }
    /// A moment to draw and hold, for a picture of it; nil while it's alive.
    var still: Double? = nil

    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var motion = MacOrbMotion()
    @State private var began = Date()

    var body: some View {
        Group {
            if let still {
                Canvas { context, size in
                    MacOrbPainter(from: phase, to: phase, mix: 1, level: level(), t: still, dark: scheme == .dark, moves: true)
                        .draw(&context, size: size)
                }
            } else {
                // With Reduce Motion the light is still and only brightens: a few frames a second is plenty.
                TimelineView(.animation(minimumInterval: reduceMotion ? 0.12 : nil)) { timeline in
                    Canvas { context, size in
                        let now = timeline.date
                        let heard = motion.follow(level(), at: now)
                        let phases = motion.phases(phase, at: now)
                        MacOrbPainter(from: phases.from, to: phases.to, mix: phases.mix, level: heard, t: now.timeIntervalSince(began),
                                      dark: scheme == .dark, moves: !reduceMotion)
                            .draw(&context, size: size)
                    }
                }
            }
        }
        .accessibilityHidden(true)
    }
}

/// The small light of the ready pill ("Hey Homefellow"): the sun at rest, breathing slowly; still with Reduce Motion.
struct MacVoiceEmber: View {
    var side: CGFloat = 10
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var breathing = false

    var body: some View {
        ZStack {
            Circle()
                .fill(RadialGradient(colors: [OrbPalette.sun.opacity(0.55), OrbPalette.person("orange").opacity(0)], center: .center,
                                     startRadius: 0, endRadius: side * 1.3))
                .frame(width: side * 2.6, height: side * 2.6)
                .scaleEffect(breathing ? 1 : 0.62)
                .opacity(breathing ? 1 : 0.45)
            Circle()
                .fill(RadialGradient(colors: [OrbPalette.cream, OrbPalette.sun, OrbPalette.sun.mix(with: OrbPalette.person("orange"), by: 0.5)],
                                     center: UnitPoint(x: 0.38, y: 0.34), startRadius: 0, endRadius: side * 0.62))
                .frame(width: side, height: side)
        }
        .frame(width: side * 1.6, height: side * 1.6)
        .animation(reduceMotion ? nil : .easeInOut(duration: 2.4).repeatForever(autoreverses: true), value: breathing)
        .onAppear { breathing = !reduceMotion }
        .accessibilityHidden(true)
    }
}

/// An answer as the stage shows it while it's spoken.
enum VoiceCaption {
    /// How much of an answer the stage holds at once: about five lines of its measure.
    static let most = 260

    /// The answer's words as they're read out: its marks for bold, headings and lists gone, its lines run together.
    static func words(_ answer: String) -> String {
        let lines = answer.split(whereSeparator: \.isNewline).map { line -> String in
            var text = line.trimmingCharacters(in: .whitespaces)
            for mark in ["* ", "- ", "• ", "### ", "## ", "# "] where text.hasPrefix(mark) {
                text = String(text.dropFirst(mark.count))
                break
            }
            return text.replacingOccurrences(of: "**", with: "").replacingOccurrences(of: "__", with: "").replacingOccurrences(of: "`", with: "")
        }
        // A line that ends without a stop is given one, so a list reads as sentences.
        return lines.filter { !$0.isEmpty }.map { line in
            guard let last = line.last, !".!?:;,…".contains(last) else { return line }
            return line + "."
        }.joined(separator: " ")
    }

    /// The end of a long answer that the stage has room for: from the start of a sentence where one starts near
    /// enough, else from the start of a word, with "…" before it.
    static func tail(_ words: String, most: Int = most) -> String {
        guard words.count > most else { return words }
        let end = String(words.suffix(most))
        if let stop = end.range(of: ". "), end.distance(from: end.startIndex, to: stop.upperBound) <= most / 2 {
            return String(end[stop.upperBound...])
        }
        guard let space = end.firstIndex(of: " ") else { return "…" + end }
        return "… " + String(end[end.index(after: space)...])
    }
}
