import SwiftUI

// The vehicles, side on: a body style for every car (so a dozen drawings cover every model), and a motorcycle, a
// bicycle, a boat and a trailer. A navy body with lit windows, like the house in the paintings; cream with sun
// windows in dark mode. Drawn from the mock's own paths (site/add-mock.html, `BODY`) on a 120 × 60 grid.

/// A body style, as the lists store it.
enum BodyStyle: String, CaseIterable, Codable, Sendable {
    case sedan, suv, minivan, pickup, hatchback, wagon, coupe, convertible, van, motorcycle, scooter, bicycle, boat, trailer, other

    /// What it's called on a model's line: "SUV", "Pickup".
    var label: String {
        switch self {
        case .suv: "SUV"
        case .van: "Van"
        default: rawValue.prefix(1).uppercased() + rawValue.dropFirst()
        }
    }

    /// As an entity's picture: "body-suv". A phone that doesn't know the drawing shows the letter.
    var picture: String { "body-\(rawValue)" }

    init?(picture: String) {
        guard picture.hasPrefix("body-"), let b = BodyStyle(rawValue: String(picture.dropFirst(5))) else { return nil }
        self = b
    }

    /// The drawing for a kind of vehicle before its model is known.
    static func of(kind: String?) -> BodyStyle {
        switch kind {
        case "car": .suv
        case "motorcycle": .motorcycle
        case "scooter": .scooter
        case "bicycle": .bicycle
        case "boat": .boat
        case "trailer": .trailer
        default: .other
        }
    }
}

/// SVG path data turned into a SwiftUI path: the commands the drawings use (M L H V Q T C S Z, absolute and
/// relative, with repeated arguments). Checked in AddFlowTests.swift.
enum SVGPath {
    static func path(_ d: String) -> Path {
        var p = Path()
        var nums: [CGFloat] = []
        var cmd: Character = "M"
        var cur = CGPoint.zero, start = CGPoint.zero, lastControl: CGPoint?
        var tokens: [String] = []
        var buf = ""
        for ch in d {
            if ch.isLetter && ch != "e" {
                if !buf.isEmpty { tokens.append(buf); buf = "" }
                tokens.append(String(ch))
            } else if ch == "-" && !buf.isEmpty && buf.last != "e" {
                tokens.append(buf); buf = "-"
            } else if ch == "." && buf.contains(".") {
                tokens.append(buf); buf = "."
            } else if ch == " " || ch == "," {
                if !buf.isEmpty { tokens.append(buf); buf = "" }
            } else {
                buf.append(ch)
            }
        }
        if !buf.isEmpty { tokens.append(buf) }

        func run() {
            let rel = cmd.isLowercase
            func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint { rel ? CGPoint(x: cur.x + x, y: cur.y + y) : CGPoint(x: x, y: y) }
            switch cmd.uppercased() {
            case "M":
                while nums.count >= 2 {
                    let q = pt(nums[0], nums[1]); nums.removeFirst(2)
                    if p.isEmpty || cmd == "M" || cmd == "m" { p.move(to: q); start = q } else { p.addLine(to: q) }
                    cur = q
                    // Pairs after the first are lines.
                    cmd = rel ? "l" : "L"
                }
            case "L":
                while nums.count >= 2 { let q = pt(nums[0], nums[1]); nums.removeFirst(2); p.addLine(to: q); cur = q }
                lastControl = nil
            case "H":
                while !nums.isEmpty { let x = rel ? cur.x + nums[0] : nums[0]; nums.removeFirst(); cur = CGPoint(x: x, y: cur.y); p.addLine(to: cur) }
                lastControl = nil
            case "V":
                while !nums.isEmpty { let y = rel ? cur.y + nums[0] : nums[0]; nums.removeFirst(); cur = CGPoint(x: cur.x, y: y); p.addLine(to: cur) }
                lastControl = nil
            case "Q":
                while nums.count >= 4 {
                    let c = pt(nums[0], nums[1]), q = pt(nums[2], nums[3]); nums.removeFirst(4)
                    p.addQuadCurve(to: q, control: c); cur = q; lastControl = c
                }
            case "T":
                while nums.count >= 2 {
                    let c = lastControl.map { CGPoint(x: 2 * cur.x - $0.x, y: 2 * cur.y - $0.y) } ?? cur
                    let q = pt(nums[0], nums[1]); nums.removeFirst(2)
                    p.addQuadCurve(to: q, control: c); cur = q; lastControl = c
                }
            case "C":
                while nums.count >= 6 {
                    let c1 = pt(nums[0], nums[1]), c2 = pt(nums[2], nums[3]), q = pt(nums[4], nums[5]); nums.removeFirst(6)
                    p.addCurve(to: q, control1: c1, control2: c2); cur = q; lastControl = c2
                }
            case "S":
                while nums.count >= 4 {
                    let c1 = lastControl.map { CGPoint(x: 2 * cur.x - $0.x, y: 2 * cur.y - $0.y) } ?? cur
                    let c2 = pt(nums[0], nums[1]), q = pt(nums[2], nums[3]); nums.removeFirst(4)
                    p.addCurve(to: q, control1: c1, control2: c2); cur = q; lastControl = c2
                }
            case "Z":
                p.closeSubpath(); cur = start; lastControl = nil
            default:
                nums.removeAll()
            }
        }

        for t in tokens {
            if let c = t.first, t.count == 1, c.isLetter {
                run()
                cmd = c
                // A close takes no numbers: done at once, and not again at the next letter.
                if c == "Z" || c == "z" { run(); cmd = " " }
            } else if let n = Double(t) {
                nums.append(CGFloat(n))
            }
        }
        run()
        return p
    }
}

/// One vehicle drawn on the 120 × 60 grid, scaled to fit.
struct VehicleArt: View {
    let style: BodyStyle
    /// Always the light colours: on a pastel picture.
    var onPastel = false
    @Environment(\.colorScheme) private var scheme

    private struct Ink {
        let body, window, tyre, hub, shadow: Color
    }

    private var ink: Ink {
        if scheme == .dark && !onPastel {
            return Ink(body: Color(hex: 0xEADFC6), window: Color(hex: 0xFFD766), tyre: Color(hex: 0x0E1630), hub: Color(hex: 0x8C92A1), shadow: .black.opacity(0.35))
        }
        return Ink(body: Color(hex: 0x2B3766), window: Color(hex: 0xFFE3A0), tyre: Color(hex: 0x14203A), hub: Color(hex: 0xE9DFCB),
                   shadow: Color(hex: 0x14203A).opacity(onPastel ? 0.10 : 0.13))
    }

    private struct Car {
        let body: String
        let windows: [String]
        let wheels: [CGFloat]
        var radius: CGFloat = 9
        var top: String?
        var seam: String?
    }

    private static let cars: [BodyStyle: Car] = [
        .sedan: Car(body: "M6 46V37q0-3.5 4-4l18-2 13-10.5q2-1.7 5-1.7h24q3 0 5 1.7l14 10.5 19 2q6 .8 6 6.5V46Z",
                    windows: ["M32.5 31l10.5-8.5h13V31Z", "M59.5 31v-8.5h12.5l11 8.5Z"], wheels: [28, 92]),
        .suv: Car(body: "M6 46V27q0-4 4-4.5l4-10q1-2.5 4-2.5h60q3 0 5 2.2L95 25l14 2q5 1 5 6V46Z",
                  windows: ["M17 24l3.5-9H38v9Z", "M41 24v-9h19v9Z", "M63 24v-9h14.5q1.5 0 2.5 1.2L88 24Z"], wheels: [28, 92], radius: 10),
        .minivan: Car(body: "M6 46V19q0-8 8-8h58q5 0 9 3.5L98 28l11 2q5 1 5 6V46Z",
                      windows: ["M12 26v-9q0-2 2-2h14v11Z", "M31 26V15h20v11Z", "M54 26V15h17q3 0 5 2l9 9Z"], wheels: [26, 94], seam: "M52 30v14"),
        .pickup: Car(body: "M6 46V30h46V14q0-3 3-3h22q3 0 5 2.5L93 28l16 2q5 1 5 6V46Z",
                     windows: ["M56 27V15h10v12Z", "M69 27V15h7.5q1.5 0 2.5 1.2L88 27Z"], wheels: [26, 94], radius: 10),
        .hatchback: Car(body: "M14 46V28q0-4 3-6.5l10-7.5q2-1.5 5-1.5h31q3 0 5 2l16 14 18 2q5 1 5 6V46Z",
                        windows: ["M21 27.5l8.5-11.5H44v11.5Z", "M47 27.5V16h16q2 0 3.5 1.5L77 27.5Z"], wheels: [32, 88]),
        .wagon: Car(body: "M6 46V30q0-5 3-8l5-4q2-1.5 5-1.5h52q3 0 5 1.7l14 12.3 19 2q5 1 5 6V46Z",
                    windows: ["M13 29.5V21l3-2.5h18v11Z", "M37 29.5v-11h17v11Z", "M57 29.5v-11h13q2 0 3.5 1.3l10 9.7Z"], wheels: [28, 92]),
        .coupe: Car(body: "M6 46V38q0-3.5 4-4l16-2q12-12 26-12h12q4 0 8 2.5L86 32l22 2.5q6 .8 6 6V46Z",
                    windows: ["M33 31.5q8-8.5 19-8.5h4v8.5Z", "M59 31.5V23h5q3 0 6 2l9.5 6.5Z"], wheels: [28, 92]),
        .convertible: Car(body: "M6 46V36q0-3 4-3h72l8-9.5h2.5L86 33l22 1.5q6 .5 6 6.5V46Z", windows: [], wheels: [28, 92],
                          top: "M12 33q2-6 9-6h11q4 0 5 6Z"),
        .van: Car(body: "M6 46V14q0-5 5-5h74q4 0 6 3l9 14 10 2q4 1 4 5V46Z", windows: ["M80 24V13h6q2 0 3 1.5L96 24Z"], wheels: [26, 94], radius: 10,
                  seam: "M60 12v32"),
    ]

    var body: some View {
        Canvas { ctx, size in
            let s = min(size.width / 120, size.height / 60)
            ctx.translateBy(x: (size.width - 120 * s) / 2, y: (size.height - 60 * s) / 2)
            ctx.scaleBy(x: s, y: s)
            draw(&ctx)
        }
        .aspectRatio(2, contentMode: .fit)
        .accessibilityHidden(true)
    }

    private func draw(_ ctx: inout GraphicsContext) {
        let i = ink
        func fill(_ d: String, _ c: Color) { ctx.fill(SVGPath.path(d), with: .color(c)) }
        func stroke(_ d: String, _ c: Color, _ w: CGFloat) {
            ctx.stroke(SVGPath.path(d), with: .color(c), style: StrokeStyle(lineWidth: w, lineCap: .round, lineJoin: .round))
        }
        func circle(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat, _ c: Color) {
            ctx.fill(Path(ellipseIn: CGRect(x: x - r, y: y - r, width: 2 * r, height: 2 * r)), with: .color(c))
        }
        func wheel(_ x: CGFloat, _ r: CGFloat, _ y: CGFloat = 46) { circle(x, y, r, i.tyre); circle(x, y, r * 0.38, i.hub) }
        func shadow(_ rx: CGFloat) { ctx.fill(Path(ellipseIn: CGRect(x: 60 - rx, y: 52.9, width: 2 * rx, height: 5.2)), with: .color(i.shadow)) }

        if let car = Self.cars[style] {
            shadow(52)
            fill(car.body, i.body)
            if let top = car.top { fill(top, i.tyre) }
            for w in car.windows { fill(w, i.window) }
            if let seam = car.seam { stroke(seam, i.tyre.opacity(0.35), 1.2) }
            stroke("M104 37h6", i.window, 2.4)
            for x in car.wheels { wheel(x, car.radius) }
            return
        }
        switch style {
        case .motorcycle:
            shadow(44)
            stroke("M26 46 46 34h22l26 12M80 22l14 24M77 15h10", i.tyre, 3.4)
            fill("M48 33q2-10 13-10h9q5 0 6 4l-3 6Z", i.body)
            fill("M28 30q1-4 6-4h14l-1 6H30Z", i.body)
            fill("M52 35h16l-3 8H55Z", i.body)
            circle(83, 25, 2.4, i.window)
            wheel(26, 10.5); wheel(94, 10.5)
        case .scooter:
            // A step-through scooter: small wheels, a low deck, the front shield and stem, a seat.
            shadow(42)
            stroke("M84 18 92 46M80 18h10", i.tyre, 3.2)
            fill("M30 40q0-9 9-11h12l4 7h22l6-14q2-3 5-2l2 1-8 23q-1 2-3 2H34q-4 0-4-6Z", i.body)
            fill("M30 26q1-4 5-4h17q3 0 3 3v2H32Z", i.tyre)
            circle(88, 20, 2.2, i.window)
            wheel(34, 8.5); wheel(92, 8.5)
        case .bicycle:
            shadow(46)
            ctx.stroke(Path(ellipseIn: CGRect(x: 15, y: 28, width: 26, height: 26)), with: .color(i.tyre), lineWidth: 3)
            ctx.stroke(Path(ellipseIn: CGRect(x: 79, y: 28, width: 26, height: 26)), with: .color(i.tyre), lineWidth: 3)
            stroke("M28 41h24l25-17M52 41 45 21M28 41l17-20h30M77 24l15 17M77 24l-2-7h8M40 19.5h10", i.body, 3.2)
            circle(52, 41, 2.6, i.body)
        case .trailer:
            shadow(48)
            stroke("M101 40h14", i.tyre, 3)
            fill("M16 43V17q0-3 3-3h79q3 0 3 3v26Z", i.body)
            stroke("M26 20h64", i.window.opacity(0.8), 2)
            wheel(52, 8); wheel(70, 8)
        case .boat:
            stroke("M4 54q7-3.5 14 0t14 0 14 0 14 0 14 0 14 0 14 0 14 0", i.shadow, 2.4)
            fill("M38 35l7-13h26q3 0 5 3l7 10Z", i.tyre)
            fill("M47 33l4-8h19l4 8Z", i.window)
            fill("M6 35h108l-10 13q-2 2-5 2H24q-3 0-5-2Z", i.body)
            stroke("M14 41h92", i.window.opacity(0.7), 1.8)
        default:
            let r = Path(roundedRect: CGRect(x: 30, y: 14, width: 60, height: 34), cornerRadius: 10)
            ctx.stroke(r, with: .color(Palette.ink3), style: StrokeStyle(lineWidth: 2, dash: [4, 4]))
            for x in [48.0, 60, 72] { circle(x, 31, 2.4, Palette.ink3) }
        }
    }
}
