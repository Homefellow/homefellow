import SwiftUI

// docs/app.md, "The look", "Surfaces" and "What stays the iPhone's own": the cream sheet, groups of rows under a
// heading, the one space scale, and the one main button. No cards, no shadows under rows, no gradient washes.

/// The one scale of space: 4, 8, 12, 16, 24, 32, 48, 64 pt, nothing between. Side margins are 20 pt.
enum Space {
    static let xxs: CGFloat = 4
    static let xs: CGFloat = 8
    static let s: CGFloat = 12
    static let m: CGFloat = 16
    static let l: CGFloat = 24
    static let xl: CGFloat = 32
    static let xxl: CGFloat = 48
    static let xxxl: CGFloat = 64
    /// The side margin.
    static let margin: CGFloat = 20
    /// The sheet's top corners where it slides over a painting.
    static let sheetCorner: CGFloat = 26
    /// The smallest tap target, both ways.
    static let tapTarget: CGFloat = 44
}

/// The sheet sliding up over a painting on Today and Home: 26 pt top corners and the site's soft lift (four
/// layered shadows in ink). Elsewhere the sheet is simply the background (`.sheetBackground()`).
struct SheetOverPainting<Content: View>: View {
    @ViewBuilder var content: Content
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        content
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                UnevenRoundedRectangle(topLeadingRadius: Space.sheetCorner, topTrailingRadius: Space.sheetCorner, style: .continuous)
                    .fill(Palette.sheet)
                    .sheetTopEdge()
                    // The site's lift: four shadows in ink, each softer and wider than the last.
                    .shadow(color: Palette.fixedInk.opacity(scheme == .dark ? 0.30 : 0.04), radius: 1, y: -1)
                    .shadow(color: Palette.fixedInk.opacity(scheme == .dark ? 0.30 : 0.05), radius: 4, y: -2)
                    .shadow(color: Palette.fixedInk.opacity(scheme == .dark ? 0.25 : 0.06), radius: 12, y: -6)
                    .shadow(color: Palette.fixedInk.opacity(scheme == .dark ? 0.20 : 0.06), radius: 28, y: -12)
                    .ignoresSafeArea(edges: .bottom)
            )
    }
}

extension View {
    /// The sheet colour as the whole background: everywhere but over a painting.
    ///
    /// Its readable column is measured on its own width: a sheet presented from inside a tab otherwise inherits the
    /// tab's margins, measured on the whole window, and an iPad's form sheet was squeezed to a sliver (Ask uses).
    func sheetBackground() -> some View { background(Palette.sheet.ignoresSafeArea()).modifier(ReadableColumn()) }

    /// The iPhone's own inset grouped list on the paper (Home's lists, Settings): hides the list's own ground.
    /// Like `sheetBackground()`, its readable column is measured on the list's own width (a sheet, or one pane).
    func paperList() -> some View {
        scrollContentBackground(.hidden).background(Palette.paper.ignoresSafeArea()).modifier(GroupedColumn())
            // What scrolls under a floating bar (the tab bar, the home indicator) fades into the paper.
            .footFade(Palette.paper)
    }

    /// The design's side margins: 20 pt, and on a wide screen as much more as keeps the lines a readable width
    /// (Design/Readable.swift).
    func sideMargins() -> some View { modifier(SideMargins()) }
}

/// The sheet's top edge over a painting in dark mode: a cream hairline along its rounded top that fades out down its
/// sides, so the navy sheet's 26 pt corners stay visible against the night painting. Light mode needs none.
struct SheetTopEdge: ViewModifier {
    /// The trailing corner squared (beside the iPad's inspector), so the hairline follows the sheet's own shape.
    var squareTrailing = false
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        content.overlay(alignment: .top) {
            if scheme == .dark {
                UnevenRoundedRectangle(topLeadingRadius: Space.sheetCorner, topTrailingRadius: squareTrailing ? 0 : Space.sheetCorner, style: .continuous)
                    .strokeBorder(Palette.cream.opacity(0.14), lineWidth: 1)
                    .mask(alignment: .top) {
                        LinearGradient(colors: [.black, .black.opacity(0)], startPoint: .top, endPoint: .bottom)
                            .frame(height: Space.sheetCorner + Space.s)
                    }
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
        }
    }
}

extension View {
    /// The sheet's top edge over a painting: a fading cream hairline in dark mode.
    func sheetTopEdge(squareTrailing: Bool = false) -> some View { modifier(SheetTopEdge(squareTrailing: squareTrailing)) }
}

/// The foot of a screen that scrolls under a floating bar (the tab bar, a page's Ask bar, the iPad's home indicator).
/// On iOS 26 and later the system's own scroll-edge effect softens what passes under the bar, and this draws nothing.
/// Below 26, what passes under the bar fades into the screen's own ground over the 32 pt above it and is wholly the
/// ground from 8 pt above the bar's top to the screen's foot, and a screen keeps `FootFade.room` of scroll room at its
/// foot, so its last row can always rise clear of the fade.
struct FootFade: ViewModifier {
    let ground: Color
    @State private var foot: CGFloat = 0

    /// Below iOS 26: how far above the bar's top the fade begins, and where it is wholly the ground.
    static let fade: CGFloat = Space.xl
    static let solidAbove: CGFloat = Space.xs
    /// Below iOS 26: the scroll room a screen with a foot fade keeps under its last row.
    static let fallbackRoom: CGFloat = fade + solidAbove + Space.xs
    /// The scroll room under a screen's last row: none where the system draws the scroll edge.
    static var room: CGFloat { SystemCan.scrollEdgeEffect ? 0 : fallbackRoom }

    func body(content: Content) -> some View {
        if SystemCan.scrollEdgeEffect {
            content
        } else {
            content
                .onGeometryChange(for: CGFloat.self) { $0.safeAreaInsets.bottom } action: { foot = $0 }
                .overlay(alignment: .bottom) {
                    if foot > 0 {
                        let total = foot + Self.solidAbove + Self.fade
                        LinearGradient(stops: [.init(color: ground.opacity(0), location: 0),
                                               .init(color: ground.opacity(0.7), location: Self.fade * 0.6 / total),
                                               .init(color: ground, location: Self.fade / total),
                                               .init(color: ground, location: 1)],
                                       startPoint: .top, endPoint: .bottom)
                            .frame(height: total)
                            // From 40 pt above the bar down under it to the screen's foot.
                            .offset(y: foot)
                            .allowsHitTesting(false)
                            .accessibilityHidden(true)
                    }
                }
        }
    }
}

extension View {
    /// What scrolls fades into `ground` under the floating tab bar below iOS 26 (Today on the sheet, Home and Lists on
    /// paper); on 26 the system's scroll-edge effect does it.
    func footFade(_ ground: Color) -> some View { modifier(FootFade(ground: ground)) }
}

/// A hairline: between rows, under a group's heading.
struct Hairline: View {
    /// One device pixel: a third of a point on a 3x iPhone, half on a 2x iPad. (A fixed third of a point fell
    /// between pixels on a 2x screen, so some rules drew and some vanished.)
    @Environment(\.displayScale) private var scale
    var body: some View {
        Rectangle().fill(Palette.hairline).frame(height: 1 / max(scale, 1)).accessibilityHidden(true)
    }
}

/// A group: a heading over a hairline, with its rows beneath ("What needs you", "Getting around").
struct RowGroup<Content: View>: View {
    let heading: String
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(heading)
                .hfText(.heading)
                .foregroundStyle(Palette.ink)
                .accessibilityAddTraits(.isHeader)
                .padding(.bottom, Space.xs)
            Hairline()
            content
        }
    }
}

/// The one main button on a screen: a sun capsule with an ink label, at least 54 pt tall, the full width of the
/// margins. One per screen. Flat, with no shadow, the same in both looks; while it waits (disabled) the sun is at 40%
/// and its words at 70%, so it is still recognisably the main button it turns into. Docked at a form's foot
/// (`mainButtonBar`) the waiting sun is mixed into the form's ground rather than see-through, so nothing scrolling
/// under it reads through it.
struct MainButtonStyle: PrimitiveButtonStyle {
    func makeBody(configuration: Configuration) -> some View { MainButtonBody(configuration: configuration) }
}

private struct MainButtonBody: View {
    let configuration: PrimitiveButtonStyleConfiguration
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.mainButtonGround) private var ground

    var body: some View {
        Button(role: configuration.role, action: configuration.trigger) { configuration.label }
            .buttonStyle(MainButtonFace(enabled: isEnabled, ground: ground))
    }
}

/// The main button's face: the sun capsule, pressed a touch smaller.
struct MainButtonFace: ButtonStyle {
    let enabled: Bool
    /// The ground the button stands on, when it's known (a form's foot): the waiting sun is mixed into it, opaque.
    var ground: Color?
    /// The sun's strength and the words' while the button waits.
    static let waitingFill = 0.4
    static let waitingWords = 0.7

    /// The sun while the button waits: 40% of it over `ground`, opaque where the ground is known (the same look as
    /// 40% over a solid ground, but nothing behind it shows through); 40% see-through elsewhere.
    static func waitingSun(over ground: Color?) -> Color {
        guard let ground else { return SunUse.mainButton.colour.opacity(waitingFill) }
        return ground.mix(with: SunUse.mainButton.colour, by: waitingFill, in: .device)
    }

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.onest(17, .semibold, follows: .body))
            .foregroundStyle(Palette.fixedInk.opacity(enabled ? 1 : Self.waitingWords))
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, Space.m)
            .frame(maxWidth: .infinity, minHeight: 54 - 2 * Space.xs)
            .padding(.vertical, Space.xs)
            .background(Capsule().fill(enabled ? SunUse.mainButton.colour : Self.waitingSun(over: ground)))
            .contentShape(Capsule())
            .contentShape(.hoverEffect, Capsule())
            .padHover()
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
            .opacity(configuration.isPressed ? 0.85 : 1)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

/// Whether this is an iPad, whose add and edit sheets are form sheets with the verb in their bar.
enum Idiom {
    @MainActor static var pad: Bool { UIDevice.current.userInterfaceIdiom == .pad }
}

/// `formMainAction`'s two shapes.
struct FormMainAction: ViewModifier {
    let title: String
    let waiting: String?
    let enabled: Bool
    let shown: Bool
    let ground: Color
    let action: () -> Void

    func body(content: Content) -> some View {
        if Idiom.pad {
            content
                .toolbar {
                    if shown {
                        if #available(iOS 26, *) {
                            ToolbarItem(placement: .confirmationAction) { SunBarButton(title: title, enabled: enabled, action: action) }
                                .sharedBackgroundVisibility(.hidden)
                        } else {
                            ToolbarItem(placement: .confirmationAction) { SunBarButton(title: title, enabled: enabled, action: action) }
                        }
                    }
                }
                // What it still needs stands under the field it's about (FormWaitingLine), on the field's edge,
                // not as a caption jammed under the bar's Gloock title.
                .environment(\.formWaiting, shown ? waiting : nil)
                // The form scrolls to the sheet's foot into a soft 24 pt fade into its ground, never a row sliced by
                // the sheet's edge. On every version: the system's scroll-edge effect draws only under a bar, and the
                // form sheet has none at its foot.
                .overlay(alignment: .bottom) {
                    LinearGradient(colors: [ground.opacity(0), ground], startPoint: .top, endPoint: .bottom)
                        .frame(height: Space.l)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
        } else {
            content.mainButtonBar(ground: ground) {
                if shown {
                    Button(waiting ?? title, action: action)
                        .buttonStyle(.main)
                        .disabled(!enabled)
                }
            }
        }
    }
}

/// The sun verb in a sheet's bar (an iPad's Add): a sun capsule with ink words, the size of its words, in its own
/// colours rather than the bar's glass (which drew it cream like Cancel, and periwinkle in dark). While it waits it
/// is the adopted waiting look, the sun at 40% and its words at 70%, so it's still recognisably the verb it becomes;
/// a tap then does nothing.
struct SunBarButton: View {
    let title: String
    var enabled = true
    let action: () -> Void

    var body: some View {
        Button { if enabled { action() } } label: {
            Text(title).font(.onest(17, .semibold, follows: .body))
                .foregroundStyle(Palette.fixedInk.opacity(enabled ? 1 : MainButtonFace.waitingWords))
                .padding(.horizontal, Space.m)
                .frame(minHeight: 36)
                .background(SunUse.mainButton.colour.opacity(enabled ? 1 : MainButtonFace.waitingFill), in: Capsule())
                .contentShape(Capsule())
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(enabled ? [] : .isStaticText)
        .accessibilityHint(enabled ? "" : "Waiting")
    }
}

extension PrimitiveButtonStyle where Self == MainButtonStyle {
    /// The sun button: `Button("Start a household") {}.buttonStyle(.main)`.
    static var main: MainButtonStyle { MainButtonStyle() }
}

extension View {
    /// Every inline secondary action (Not now, Try again, Carry on, an offer's Connect): the system's bordered button,
    /// a capsule on a warm wash (`BorderedCapsuleStyle`), its words ink in Onest Medium. The system gives it its
    /// pressed, disabled, hover, focus and Increase Contrast looks.
    func borderedCapsule() -> some View {
        buttonStyle(BorderedCapsuleStyle()).font(.onest(17, .medium, follows: .body))
    }

    /// Plain words (Skip, Got it, a link in running text): the system's borderless button in the tint (ink; cream on
    /// the sky with `.tint(Palette.cream)`; Homefellow's error red for a `role: .destructive` button), its words in
    /// Onest Medium, 44 pt to tap.
    func plainWords() -> some View {
        buttonStyle(PlainWordsStyle()).font(.onest(17, .medium, follows: .body))
    }
}

/// The system's bordered capsule, tinted with the palette's warm wash (`Palette.capsule`) so its fill reads live on
/// tan, cream and white (the ink tint's low-opacity fill went a neutral grey on the warm grounds, and looked
/// disabled); its words ink, or the error red for a destructive one. Disabled, the system's own grey.
struct BorderedCapsuleStyle: PrimitiveButtonStyle {
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        Button(role: configuration.role, action: configuration.trigger) {
            configuration.label
                .modifier(CapsuleWords(colour: isEnabled ? (configuration.role == .destructive ? Palette.error : Palette.ink) : nil))
        }
        .buttonStyle(.bordered)
        .buttonBorderShape(.capsule)
        .tint(Palette.capsule)
    }
}

/// A bordered capsule's words in `colour`; the system's own (disabled) when nil.
private struct CapsuleWords: ViewModifier {
    let colour: Color?
    func body(content: Content) -> some View {
        if let colour { content.foregroundStyle(colour) } else { content }
    }
}

/// The system's borderless button with its words given the 44 pt a tap needs (the system's own is only as tall as
/// its words). A destructive one's words are the palette's error red, light and dark: the system draws its own red for
/// the role whatever the tint, so the words carry it (the role stays, for VoiceOver); disabled, the system's grey.
struct PlainWordsStyle: PrimitiveButtonStyle {
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        Button(role: configuration.role, action: configuration.trigger) {
            configuration.label
                .modifier(ErrorInk(on: Self.errorInk(role: configuration.role, enabled: isEnabled)))
                .multilineTextAlignment(.center)
                .frame(minHeight: Space.tapTarget)
                .contentShape(Rectangle())
        }
        .buttonStyle(.borderless)
    }

    /// Whether the words take the error red: an enabled destructive button's. Otherwise the system's ink.
    static func errorInk(role: ButtonRole?, enabled: Bool) -> Bool { role == .destructive && enabled }
}

/// The palette's error red on a destructive button's words; the system's own ink otherwise.
private struct ErrorInk: ViewModifier {
    let on: Bool
    func body(content: Content) -> some View {
        if on { content.foregroundStyle(Palette.error) } else { content }
    }
}

/// A sheet's heading, wherever the sheet is opened from (setup included): the title in Gloock, then its one line
/// 8 pt under it. Leave 24 pt to the main button and 12 pt between buttons (`SheetHeading.spacing`).
struct SheetHeading: View {
    let title: String
    var line: String?

    /// The space after the heading, and between the sheet's buttons.
    static let toMainButton: CGFloat = Space.l
    static let betweenButtons: CGFloat = Space.s

    var body: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            Text(title).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                .fixedSize(horizontal: false, vertical: true)
            if let line {
                Text(line).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A title field that grows to four lines rather than cutting what's typed (New to-do, New event, Add to Home).
struct GrowingTitleField: View {
    let placeholder: String
    @Binding var text: String

    var body: some View {
        TextField(placeholder, text: $text, prompt: FieldPrompt.of(placeholder), axis: .vertical)
            .lineLimit(1...4)
            .font(.onest(22, follows: .title2))
    }
}

extension View {
    /// A form's foot: its main button in the system's bottom bar, so with the keyboard up the button docks above it
    /// (the form scrolls clear of it). On iOS 26 the bar is the system's `safeAreaBar`, and what scrolls under it is
    /// cut by the system's hard scroll edge, so no row reads around or through the button; below 26 it stands on the
    /// form's own ground with a soft 16 pt fade above it. `ground` is the form's: paper under grouped rows, the sheet
    /// elsewhere; the waiting sun is mixed into it.
    func mainButtonBar<Bar: View>(ground: Color = Palette.paper, @ViewBuilder _ bar: () -> Bar) -> some View {
        scrollEdgeHardBottom()
        .bottomSafeAreaBar {
            VStack(spacing: Space.xxs) { bar() }
                .environment(\.mainButtonGround, ground)
                .sideMargins()
                .padding(.vertical, Space.xs)
                .background {
                    if !SystemCan.scrollEdgeEffect {
                        ground
                            .overlay(alignment: .top) {
                                LinearGradient(colors: [ground.opacity(0), ground], startPoint: .top, endPoint: .bottom)
                                    .frame(height: Space.m)
                                    .offset(y: -Space.m)
                            }
                            .ignoresSafeArea(edges: .bottom)
                            .allowsHitTesting(false)
                    }
                }
        }
    }

    /// An add or edit sheet's one action (New event, New to-do, New pet). On a phone: the full-width sun main button
    /// docked at the form's foot, and while it waits its words say what it still needs ("Give it a title"), so no
    /// hint floats over the form. On an iPad's form sheet: the sun verb in the sheet's bar (Cancel, the title, Add),
    /// with what it still needs under the title, and nothing drawn over the form.
    func formMainAction(_ title: String, waiting: String?, enabled: Bool, shown: Bool = true, ground: Color = Palette.paper,
                        action: @escaping () -> Void) -> some View {
        modifier(FormMainAction(title: title, waiting: waiting, enabled: enabled, shown: shown, ground: ground, action: action))
    }

    /// A list's rows that arrive or leave: the list makes room (0.5 s), then the row fades in after 0.1 s.
    func rowsMotion<V: Equatable>(_ value: V) -> some View { modifier(RowsMotion(value: value)) }
}

/// The room-then-fade for a list's rows, as `rowsMotion`.
struct RowsMotion<V: Equatable>: ViewModifier {
    let value: V
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    func body(content: Content) -> some View {
        content.animation(Motion.or(Motion.rowRoom, reduce: reduceMotion), value: value)
    }
}

/// Prompts can be the only visible instructions for a field. Ink 2 stays legible on paper and white rows,
/// while entered text uses the darker primary ink in light mode.
enum FieldPrompt {
    static func of(_ text: String) -> Text { Text(text).foregroundStyle(Palette.ink2) }
}

extension EnvironmentValues {
    /// On an iPad's form sheet, what the waiting verb in its bar still needs ("Give it a title"), for the line under
    /// the form's first field.
    @Entry var formWaiting: String? = nil
    /// The ground a docked main button stands on (`mainButtonBar`): its waiting sun is mixed into it.
    @Entry var mainButtonGround: Color? = nil
}

/// Under an iPad form's first field, what its waiting verb still needs: Small ink 2, on the field's text edge,
/// 8 pt under the field's card. Nothing on the phone (its main button says it) or once the verb is ready.
struct FormWaitingLine: View {
    @Environment(\.formWaiting) private var waiting

    var body: some View {
        if let waiting, !waiting.isEmpty {
            Text(waiting).hfText(.small).foregroundStyle(Palette.ink2)
                .textCase(nil)
                .padding(.top, Space.xxs)
                .transition(.opacity)
        }
    }
}

/// A sideways row of chips that fades at an edge only where more of it lies beyond that edge: whole chips that all
/// fit show at full strength, and a row scrolled to its end fades only at its start.
struct OverflowFade: ViewModifier {
    @State private var more: [Bool] = [false, false]

    func body(content: Content) -> some View {
        content
            .onScrollGeometryChange(for: [Bool].self) { g in
                let x = g.contentOffset.x
                return [x > -g.contentInsets.leading + 1,
                        x + g.containerSize.width < g.contentSize.width + g.contentInsets.trailing - 1]
            } action: { _, now in more = now }
            .mask {
                LinearGradient(stops: [.init(color: more[0] ? .clear : .black, location: 0),
                                       .init(color: .black, location: more[0] ? 0.06 : 0),
                                       .init(color: .black, location: more[1] ? 0.84 : 1),
                                       .init(color: more[1] ? .clear : .black, location: more[1] ? 0.96 : 1),
                                       .init(color: more[1] ? .clear : .black, location: 1)],
                               startPoint: .leading, endPoint: .trailing)
            }
    }
}

extension View {
    /// A sideways chip row's edge fade, only where it runs on past the edge (`OverflowFade`).
    func overflowFade() -> some View { modifier(OverflowFade()) }
}
