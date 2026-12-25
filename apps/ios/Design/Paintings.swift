import SwiftUI
import UIKit

// The six house paintings used in setup, the removed-device screen, Family Screen and Today’s photos and forecast.

/// One of the six paintings.
enum Painting: String, CaseIterable {
    /// Morning, from 5 am.
    case morning = "hero-plate"
    /// Late morning, from 10 am.
    case lateMorning = "plate-day"
    /// Afternoon, from 1 pm.
    case afternoon = "plate-midday"
    /// Evening, from 5 pm.
    case evening = "golden-plate"
    /// Night, from 9 pm; also setup's sky.
    case night = "plate-night"
    /// Night, when nothing needs you: the day's things set down by the porch, the dog asleep.
    case nightAtRest = "ending-night"

    /// The painting for an hour (0 to 23) in the household's zone.
    static func forHour(_ hour: Int, nothingNeedsYou: Bool = false) -> Painting {
        switch hour {
        case 5..<10: .morning
        case 10..<13: .lateMorning
        case 13..<17: .afternoon
        case 17..<21: .evening
        default: nothingNeedsYou ? .nightAtRest : .night
        }
    }

    /// The painting for now at the household's hour.
    static func now(in zone: TimeZone, nothingNeedsYou: Bool = false, at date: Date = .now) -> Painting {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = zone
        #if DEBUG
        // Walk-throughs: `-HFHour 18` shows the evening's painting whatever the clock says.
        if let hour = UserDefaults.standard.object(forKey: "HFHour") as? Int ?? (UserDefaults.standard.string(forKey: "HFHour")).flatMap(Int.init) {
            return forHour(hour, nothingNeedsYou: nothingNeedsYou)
        }
        #endif
        return forHour(calendar.component(.hour, from: date), nothingNeedsYou: nothingNeedsYou)
    }

    /// The image, from the app's bundle.
    var image: UIImage? { UIImage(named: "\(rawValue).jpg") }

    /// Where the house's middle is across each painting (measured: the same house in all six).
    static let houseInPainting: CGFloat = 0.73
    /// Where the phone shows the house's middle: about 62% across.
    static let houseOnPhone: CGFloat = 0.62
    /// Where the house's roof (the chimney's top) is down each painting, and the bottom of its lit window
    /// (measured: the same house in all six).
    static let roofInPainting: CGFloat = 0.27
    static let windowBottomInPainting: CGFloat = 0.74
    /// The middle of the house's big lit ground-floor window, as a share of the painting's width and height,
    /// measured from each JPEG; the breathing window glows there.
    var litWindow: CGPoint {
        switch self {
        case .morning: CGPoint(x: 0.767, y: 0.652)
        case .lateMorning: CGPoint(x: 0.771, y: 0.646)
        case .afternoon: CGPoint(x: 0.767, y: 0.643)
        case .evening: CGPoint(x: 0.771, y: 0.643)
        case .night: CGPoint(x: 0.769, y: 0.643)
        case .nightAtRest: CGPoint(x: 0.771, y: 0.643)
        }
    }

    /// Where each painting's painted ground ends, down it: below this (the last 15% or so) every painting is one flat
    /// colour (measured from each JPEG, the highest of the six is 83.4%), which must never show as a band.
    static let paintedFoot: CGFloat = 0.83

    /// The lit window's size, as a share of the painting's width and height.
    static let litWindowSize = CGSize(width: 0.14, height: 0.13)

    /// Where the house's left edge (its porch) is across each painting.
    static let houseLeftInPainting: CGFloat = 0.54

    /// The colour of the painting's foot: the ground continued below it in a tall frame.
    var ground: Color {
        switch self {
        case .morning: Color(hex: 0x161B41)
        case .lateMorning: Color(hex: 0x244B1F)
        case .afternoon: Color(hex: 0x35482A)
        case .evening: Color(hex: 0x381939)
        case .night: Color(hex: 0x10163A)
        case .nightAtRest: Color(hex: 0x101443)
        }
    }

    /// The colour of the painting's top edge: the sky continued above it when a frame is taller than it.
    var sky: Color {
        switch self {
        case .morning: Color(hex: 0x2B3172)
        case .lateMorning: Color(hex: 0x4E9BDF)
        case .afternoon: Color(hex: 0x5490CB)
        case .evening: Color(hex: 0xF59958)
        case .night: Color(hex: 0x0E163B)
        case .nightAtRest: Color(hex: 0x101444)
        }
    }
}

/// A painting filling its frame, cut so the house's middle sits about 62% across, never leaving a gap. A wide
/// frame (the top of Today or Home) is covered by the painting; a tall one (setup, the removed phone) shows it
/// a little over half the frame's height, standing above the buttons at the foot, with its sky continued above
/// and its ground below.
struct PaintingView: View {
    let painting: Painting
    /// For a painting under the status bar and a toolbar: how far down the roof must start, so the toolbar's
    /// controls sit on sky. The painting moves down (its plain ground cut at the foot); the sky continues above.
    var clearOfBars: CGFloat = 0
    /// In a tall frame, whether the house stands a little above the frame's foot (16% of it, over buttons laid on
    /// the frame) or right on it (a frame that already ends above its buttons, as setup's does).
    var lifted = true
    /// A wide frame framed on the house: the foot of its lit window this far above the frame's foot (the painting
    /// covering the frame, its sky and ground cut as needed), so the house shows the same at every width.
    var windowAbove: CGFloat?

    /// Where the painting sits in a frame of `size`: the one placement every painting and its lit window share.
    static func placement(_ painting: Painting, in size: CGSize, clearOfBars: CGFloat = 0, lifted: Bool = true,
                          windowAbove: CGFloat? = nil) -> (rect: CGRect, tall: Bool, lift: CGFloat, underBars: Bool) {
        let aspect = painting.image.map { $0.size.width / max($0.size.height, 1) } ?? 2
        if let windowAbove, size.height <= size.width * 0.8 {
            let height = max(size.height, size.width / aspect)
            let width = height * aspect
            let y = min(0, max(size.height - height, size.height - windowAbove - Painting.windowBottomInPainting * height))
            let ideal = size.width * Painting.houseOnPhone - width * Painting.houseInPainting
            let x = min(0, max(size.width - width, ideal))
            return (CGRect(x: x, y: y, width: width, height: height), false, 0, false)
        }
        let tall = size.height > size.width * 0.8
        // Covering: as tall as the frame, or wider if the frame is wider than the painting at that height.
        // Under a toolbar, just as wide as the frame (never zoomed by a taller frame, which would push the
        // house left into the words), its ground continued below.
        let underBars = !tall && clearOfBars > 0
        // Under a toolbar it is as wide as the frame, or a little larger where that would leave the frame's foot
        // (under the sheet's rounded corners) without painting: it always reaches the foot, so no flat band of its
        // ground shows in the corners.
        let reachFoot = (size.height - clearOfBars) / max(0.1, 1 - Painting.roofInPainting)
        let height = tall ? size.height * 0.55 : underBars ? max(size.width / aspect, reachFoot) : max(size.height, size.width / aspect)
        // In a tall frame the house stands above the foot's buttons; the ground fills below.
        let lift = tall && lifted ? size.height * 0.16 : 0
        let width = height * aspect
        // Its foot on the frame's foot; under a toolbar, moved down until the roof starts below the toolbar's
        // row (the plain ground is cut at the foot, the sky continues above).
        let foot = size.height - height - lift
        let y = tall ? foot : max(foot, clearOfBars - Painting.roofInPainting * height)
        // The house's middle at 62% across, then the painting kept covering both edges.
        let ideal = size.width * Painting.houseOnPhone - width * Painting.houseInPainting
        let x = min(0, max(size.width - width, ideal))
        return (CGRect(x: x, y: y, width: width, height: height), tall, lift, underBars)
    }

    var body: some View {
        GeometryReader { geo in
            if let image = painting.image {
                let p = Self.placement(painting, in: geo.size, clearOfBars: clearOfBars, lifted: lifted, windowAbove: windowAbove)
                let (x, y, width, height, tall, lift, underBars) = (p.rect.minX, p.rect.minY, p.rect.width, p.rect.height, p.tall, p.lift, p.underBars)
                Image(uiImage: image)
                    .resizable()
                    .frame(width: width, height: height)
                    .offset(x: x, y: y)
                // Each painting ends in a flat band of its ground colour. Where a frame shows below the painted
                // ground (under the sheet's rounded corners), the last strip of painted grass is drawn on down over it,
                // drawn out tall (a soft run of the same grass, never a seam or a flat band), melting into the
                // ground colour if a pull reaches far.
                let painted = y + Painting.paintedFoot * height
                let below = geo.size.height - painted
                if !tall, below > 0 {
                    // The strip just above the painted foot, drawn out from where it starts (so its top meets the
                    // painting row for row) down over the band.
                    let run = min(below, height * 0.12)
                    let strip = height * 0.03
                    let k = (strip + run) / strip
                    Color.clear
                        .frame(width: geo.size.width, height: strip + run)
                        .overlay(alignment: .topLeading) {
                            Image(uiImage: image)
                                .resizable()
                                .frame(width: width, height: height * k)
                                .offset(x: x, y: -(Painting.paintedFoot * height - strip) * k)
                        }
                        .overlay(alignment: .bottom) {
                            if below > run {
                                LinearGradient(colors: [painting.ground.opacity(0), painting.ground], startPoint: .top, endPoint: .bottom)
                                    .frame(height: run * 0.5)
                            }
                        }
                        .clipped()
                        .offset(y: painted - strip)
                }
                // Where the frame runs on below the painting, its foot melts into the ground over 40 pt (a soft
                // continuation, never a hard horizontal seam where the painting's own foot meets a flat band).
                let gap = geo.size.height - (y + height)
                if tall || (underBars && gap > 0) {
                    let melt = min(40, height * 0.15)
                    LinearGradient(colors: [painting.ground.opacity(0), painting.ground], startPoint: .top, endPoint: .bottom)
                        .frame(width: geo.size.width, height: melt)
                        .offset(y: y + height - melt)
                    painting.ground.frame(height: max(0, gap) + 1).offset(y: y + height - 1)
                }
            } else {
                Palette.night
            }
        }
        .clipped()
        .background(painting.sky)
        .accessibilityHidden(true)
    }
}

/// The painting at the top of Today or Home, inside a scroll view: pulled down past the top, its sky goes on above
/// it. No parallax. It grows taller than `height` when its words need it (the largest text sizes), so
/// they never run under the toolbar's `+` and picture. Put it in a screen with `.paintingScreen()`.
struct PaintingHeader<Overlay: View>: View {
    let painting: Painting
    let height: CGFloat
    /// How much of its foot is covered (the sheet's corner; Home's portraits standing on its edge cover more):
    /// the house's lit window stays above it.
    var footCovered: CGFloat = Space.sheetCorner
    @ViewBuilder var overlay: Overlay
    @State private var wordsHeight: CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// What the status bar and the toolbar take at the top: the words stay below it.
    static var clearance: CGFloat { 116 }
    /// How far the sky goes on above the painting, for pulling down past the top: more than a pull can reach.
    static var skyAbove: CGFloat { 1200 }

    /// How wide the words on a painting under the toolbar may be, so they stop short of the house: the painting is
    /// as wide as the frame there, so its porch is at a fixed share of the width.
    static func wordsWidth(frameWidth: CGFloat) -> CGFloat {
        max(0, frameWidth * Painting.houseLeftInPainting - Space.margin - Space.s)
    }

    /// The height that holds the house between the toolbar's row and the sheet's corner, for a frame `width`
    /// wide: the roof below the bars, the lit window above the sheet.
    static func houseFits(width: CGFloat, painting: Painting, footCovered: CGFloat = Space.sheetCorner) -> CGFloat {
        guard let image = painting.image, image.size.height > 0 else { return 0 }
        let h = width / (image.size.width / image.size.height)
        return clearance + (Painting.windowBottomInPainting - Painting.roofInPainting) * h + footCovered
    }

    /// The frame's width, updated from layout geometry.
    @State private var width: CGFloat = 390

    var body: some View {
        let tall = max(height, wordsHeight + Self.clearance + Space.xs + footCovered, Self.houseFits(width: width, painting: painting, footCovered: footCovered))
        // The new hour's painting dissolves over the old (1.2 s); the words stay put.
        PaintingView(painting: painting, clearOfBars: Self.clearance)
            .id(painting)
            .transition(.opacity)
            .animation(reduceMotion ? nil : Motion.hourTurns, value: painting)
            .frame(height: tall)
            // Pulled down past the top, the sky goes on above it. Drawn once, above the frame, so nothing here is
            // worked out again as the list scrolls (it was read from the scroll position on every frame).
            .background(alignment: .bottom) {
                painting.sky.frame(height: tall + Self.skyAbove)
                    .animation(reduceMotion ? nil : Motion.hourTurns, value: painting)
            }
            // The veil behind the clock stays under the status bar as the painting scrolls up, and goes with the
            // painting (drawn inside its frame only).
            .overlay(alignment: .top) {
                Color.clear.overlay(alignment: .top) {
                    ClockVeil().visualEffect { veil, proxy in veil.offset(y: max(0, -proxy.frame(in: .scrollView).minY)) }
                }
                .clipped()
            }
            .overlay(alignment: .topLeading) {
                // High on the sky, just under the toolbar's row, where every painting is open sky; gone before they
                // reach the clock as the list scrolls up.
                overlay.onGeometryChange(for: CGFloat.self) { $0.size.height } action: { wordsHeight = $0 }
                    .clearOfClock()
                    .padding(.top, Self.clearance + Space.xs)
            }
            .frame(height: tall)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }
}

extension View {
    /// A screen headed by a painting (Today, Home): the painting runs under the status bar and the toolbar (unless
    /// `edgeToEdge` is false, as while searching), and the toolbar's softening of what scrolls under it is off at
    /// the top so the painting's words stay crisp, and back once the painting has scrolled away, so rows never
    /// run bare under the clock. The list's foot has room to scroll its last row clear of the tab bar.
    func paintingScreen(edgeToEdge: Bool = true) -> some View {
        modifier(PaintingScreen(edgeToEdge: edgeToEdge))
    }

    /// The softening and the room at the foot of `paintingScreen`, for a screen that lays out its own painting
    /// (Today).
    func paintingSoftening(system: Bool = false, ownInk: Bool = false) -> some View { modifier(PaintingSoftening(system: system, ownInk: ownInk)) }
}

extension EnvironmentValues {
    /// The tab a screen is in (MainTabs sets it), so a tab's toolbar knows whether its painting is under it.
    @Entry var placeTab: Place? = nil
}

/// Which tabs have their painting under the toolbar now: their toolbar's glyphs are drawn cream, everywhere else
/// in the system's own colour. Kept in step by `PaintingSoftening`.
@MainActor
@Observable
final class PaintingBars {
    static let shared = PaintingBars()
    private(set) var over: Set<Place> = []

    func set(_ tab: Place?, over isOver: Bool) {
        guard let tab else { return }
        if isOver { over.insert(tab) } else { over.remove(tab) }
    }

    /// Paper tabs such as Home use dark ink until a real painting is behind the controls.
    func paintingUnder(_ tab: Place, pages: Int) -> Bool {
        pages == 0 && over.contains(tab)
    }
}

/// Where a screen that draws its own painting (Today) says its painting has gone from under the bars: the one point
/// at which its band, the bar's ground, the clock's ink and the toolbar's buttons all change together
/// (`PaintingSoftening`). Nil leaves it to the scroll's own measure.
struct PaintingAwayKey: PreferenceKey {
    static let defaultValue: Bool? = nil
    static func reduce(value: inout Bool?, nextValue: () -> Bool?) { value = nextValue() ?? value }
}

/// The 0.2 s crossfade the painting's band and the bars change in when the painting scrolls away or back: one
/// moment, never three cuts. The same with Reduce Motion (it is already the reduced fade).
enum PaintingAway {
    static let fade = Motion.reduced
    static let duration = 0.2
    /// The stretch of scrolling a board's painting dissolves into the sheet over, ending at the toolbar's point.
    static let ramp: CGFloat = 48

    /// How far a board's painting has dissolved, `scrolled` from the top: wholly by the toolbar's point, so the bar's
    /// ground that comes in there lands on the sheet alone, never over a strip of painting still half there (cut in one
    /// frame, ipad-003).
    static func board(scrolled: CGFloat) -> Double {
        Double(min(1, max(0, (scrolled - (PaintingSoftening.awayAfter - ramp)) / ramp)))
    }
}

/// The toolbar's softening off over the painting and back once it has scrolled away.
struct PaintingSoftening: ViewModifier {
    /// The bar is the system's whatever the scroll (while searching: the field and its words in the system's
    /// colours).
    var system = false
    /// The screen's own ground, which the bar takes once the painting has scrolled away.
    var ground: Color = Palette.sheet
    /// The bar keeps the screen's own colour scheme throughout (Today): the status bar's ink is set apart from it
    /// (`StatusBarInk`), so nothing in the bar is laid out again as the painting scrolls away.
    var ownInk = false
    @State private var away = false
    /// The screen's own word on it (`PaintingAwayKey`), which wins over the scroll's measure.
    @State private var told: Bool?
    /// A page is pushed over this screen: the painting isn't under the bar, so the clock goes back to the screen's
    /// own colours (it stayed light over a cream page).
    @State private var covered = false
    @Environment(\.placeTab) private var tab
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.widthTier) private var tier
    /// How far the list scrolls before the painting counts as gone: about its height less the bars.
    static let awayAfter: CGFloat = 150

    /// The bar's scheme, and so the status bar's ink: light (a dark bar) over a painting, at every hour and in either
    /// appearance; the screen's own once the painting has gone. Beside the iPad's light sidebar, the screen's own.
    static func barScheme(over: Bool, wide: Bool, colorScheme: ColorScheme) -> ColorScheme {
        over && !(wide && colorScheme == .light) ? .dark : colorScheme
    }

    func body(content: Content) -> some View {
        let over = !(told ?? away) && !system && !covered
        // A screen that says its own point (Today) draws its own ground under the bars, a band it crossfades in:
        // the system's bar ground and soft edge, which appear at once, stay off there.
        let ownGround = told != nil && !system && !covered
        content
            .onAppear { covered = false }
            .onDisappear { covered = true }
            .scrollEdgeHiddenTop(over || ownGround)
            // Over the painting the bar reads as dark (with no ground of its own), so the status bar's clock and
            // icons are light in light and dark mode, and stay so under a sheet; once the painting has scrolled
            // away, the system's own again. The toolbar's own glyphs follow `PaintingBars`, so none is left light
            // on a light bar.
            // Named outright once away too (not left to the system), so a change of appearance while the screen is
            // showing redraws the bar and the clock.
            // Beside the iPad's light sidebar the clock sits over the sidebar's white, not the painting: there it
            // keeps the screen's own colours, so the time and date read (the sidebar is the larger part under it).
            // On the phone the status bar's ink is the app's own (`StatusBarInk`, from `PaintingBars`), and Today's
            // bar keeps one scheme (`ownInk`): changing it there laid the bar out again as the painting went, and the
            // list leapt (iphone-001).
            .toolbarColorScheme(ownInk ? colorScheme : Self.barScheme(over: over, wide: tier == .wide, colorScheme: colorScheme), for: .navigationBar)
            // Away from the painting the bar takes the screen's own ground (never the system's grey material), so the top
            // of the screen stays one surface with the rows passing under it.
            .toolbarBackground(over || ownGround ? AnyShapeStyle(Color.clear) : AnyShapeStyle(ground), for: .navigationBar)
            .toolbarBackground(over || ownGround ? .visible : .automatic, for: .navigationBar)
            // The bar's ground, the clock's ink and the buttons change at the one point, where the painting under the
            // bars is half dissolved into the sheet by the scroll (TodayAway.band, BoardSky.fade): never a strip of
            // it cut in one frame, never the light clock left on cream.
            .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > Self.awayAfter } action: { _, now in
                Task { @MainActor in
                    guard now != away else { return }
                    withAnimation(PaintingAway.fade) { away = now }
                }
            }
            .onPreferenceChange(PaintingAwayKey.self) { now in
                Task { @MainActor in
                    guard now != told else { return }
                    withAnimation(PaintingAway.fade) { told = now }
                }
            }
            .onChange(of: over, initial: true) { _, now in withAnimation(PaintingAway.fade) { PaintingBars.shared.set(tab, over: now) } }
    }
}

struct PaintingScreen: ViewModifier {
    let edgeToEdge: Bool

    func body(content: Content) -> some View {
        content
            .ignoresSafeArea(edges: edgeToEdge ? .top : [])
            .modifier(PaintingSoftening(system: !edgeToEdge, ground: Palette.paper))
    }
}

/// The chrome over a painting on the phone: a soft veil of the night behind the status bar, so its light clock reads
/// over every painting at every hour, as the toolbar's discs do (white on the 6 pm sky was 2.2:1; over the veil at
/// least 4.5:1). Deepest under the clock, gone by the foot of the toolbar's row, so the painting's sky below is
/// untouched; on the night paintings it is all but invisible.
struct ClockVeil: View {
    /// The status bar and the toolbar's row.
    var height: CGFloat = PaintingHeader<EmptyView>.clearance

    static let stops: [Gradient.Stop] = [
        .init(color: Palette.night.opacity(0.46), location: 0),
        .init(color: Palette.night.opacity(0.42), location: 0.4),
        .init(color: Palette.night.opacity(0), location: 1),
    ]

    var body: some View {
        LinearGradient(stops: Self.stops, startPoint: .top, endPoint: .bottom)
            .frame(height: height)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// Words on a painting's sky under the bars (Today's day, Home's name) rise with the list: they fade as they near the
/// status bar and are gone before their top reaches its foot, so they never lie over the clock at any scroll position,
/// at rest or moving (iphone-r7n001). Measured in the scroll view, whose top is the screen's under a painting.
enum SkyWordsClear {
    /// The toolbar's row under the status bar: the status bar's foot is this far above the painting's clearance.
    static let toolbarRow: CGFloat = 54
    /// The stretch they fade over, ending at the status bar's foot.
    static let ramp: CGFloat = 24
    /// Where the status bar ends, from the screen's top (the dynamic island's; lower than any other iPhone's).
    static var statusBarFoot: CGFloat { PaintingHeader<EmptyView>.clearance - toolbarRow }

    /// How much of words whose top is `top` below the screen's top shows: all until they are within the ramp of the
    /// status bar's foot, none from there up.
    static func opacity(top: CGFloat) -> Double {
        Double(min(1, max(0, (top - statusBarFoot) / ramp)))
    }
}

extension View {
    /// Words on a painting's sky that fade before they reach the clock (`SkyWordsClear`).
    func clearOfClock() -> some View {
        visualEffect { content, proxy in content.opacity(SkyWordsClear.opacity(top: proxy.frame(in: .scrollView).minY)) }
    }
}

/// Words on a painting's sky: cream with a soft dark halo, so they read over any part of it.
struct OnSky: ViewModifier {
    func body(content: Content) -> some View {
        content
            .foregroundStyle(Palette.cream)
            .shadow(color: Palette.night.opacity(0.55), radius: 8)
            .shadow(color: Palette.night.opacity(0.35), radius: 2)
    }
}

extension View {
    /// Cream words with a soft dark halo, on a painting.
    func onSky() -> some View { modifier(OnSky()) }

    /// A large screen's board title on its painting: a soft, wide shadow of the night behind the words (no edge
    /// of its own), so a tree's trunk or a swing's ropes under the letters fall back and the title reads clean.
    func skyScrim() -> some View {
        background {
            Ellipse().fill(Palette.night.opacity(0.32))
                .padding(.horizontal, -Space.l)
                .padding(.vertical, -Space.s)
                .blur(radius: 22)
                .allowsHitTesting(false)
                .accessibilityHidden(true)
        }
    }
}

/// The painting changing while the app is open: the new one dissolves over the whole old one (1.2 s); with
/// Reduce Motion it changes at once.
struct HourlyPainting: View {
    let painting: Painting
    /// It heads Today under the status bar and the toolbar: the roof starts below the toolbar's row.
    var clearOfBars: CGFloat = PaintingHeader<EmptyView>.clearance
    /// A large screen's board: framed on the house, its lit window's foot this far above the frame's foot.
    var windowAbove: CGFloat?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        PaintingView(painting: painting, clearOfBars: clearOfBars, windowAbove: windowAbove)
            .id(painting)
            .transition(.opacity)
            .animation(reduceMotion ? nil : Motion.hourTurns, value: painting)
    }
}

// MARK: The sky above a board's painting

/// How far a board's painting has dissolved into the sheet on a large screen as it scrolls away (`BoardFade`).
@MainActor
@Observable
final class BoardSky {
    static let shared = BoardSky()

    /// How far the board's painting has dissolved into the sheet as it scrolls away (0 to 1).
    var fade: [Place: Double] = [:]
}
