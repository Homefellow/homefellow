import AppKit
import SwiftUI

// docs/app.md, On a Mac, "A pointer, not a finger": what a click lands on answers the pointer, the Mac's way. The
// arrow stays the arrow over buttons, rows and cards (only a text link takes the pointing hand); what changes is the
// control itself, quickly and quietly:
// - a row, a card or a face under the pointer takes a wash: the selection's ink wash at half strength, so it's always
//   lighter than a chosen row;
// - a capsule or a tile that has its own fill deepens by the same wash laid over it;
// - a symbol on its own takes a soft disc behind it;
// - a text link takes the pointing hand and is underlined (an ink 2 link deepens to ink);
// - pressed, each takes the selection's full wash (a link dims).
// The wash comes in over 0.1 s and goes over 0.15 s; with Reduce Motion it's simply there or gone. A control that
// can't be pressed takes none of it. The system's own controls (push buttons, checkboxes, radio buttons, toolbar
// items, segmented controls, menus) keep their own behaviour: a push button doesn't hover, as on every Mac.

enum MacHover {
    /// Under the pointer: the selection's ink wash at half strength.
    static let wash = MacPalette.selection.opacity(0.5)
    /// Pressed: the selection's full wash.
    static let pressed = MacPalette.selection

    /// The wash comes in quickly and goes a little slower, as the system's own hover does.
    static let inDuration = 0.1
    static let outDuration = 0.15

    /// How the wash comes and goes; with Reduce Motion it's there or gone at once.
    static func animation(entering: Bool, reduceMotion: Bool) -> Animation? {
        reduceMotion ? nil : .easeOut(duration: entering ? inDuration : outDuration)
    }

    /// The wash for a control in a state: pressed beats hovered; a chosen row keeps its own wash under the pointer.
    static func fill(hovering: Bool, pressed: Bool, chosen: Bool = false) -> Color {
        if pressed { return Self.pressed }
        if hovering && !chosen { return wash }
        return .clear
    }
}

/// The outline a wash is drawn in.
enum MacHoverShape: Equatable {
    case rounded(CGFloat)
    case capsule
    case circle

    /// A square-cornered cell (a month's day).
    static let rect = MacHoverShape.rounded(0)
}

struct MacHoverOutline: Shape {
    let shape: MacHoverShape

    func path(in rect: CGRect) -> Path {
        switch shape {
        case .rounded(let r): RoundedRectangle(cornerRadius: r, style: .continuous).path(in: rect)
        case .capsule: Capsule(style: .continuous).path(in: rect)
        case .circle: Circle().path(in: rect)
        }
    }
}

/// What a control is, for its hover.
enum MacHoverKind: Equatable {
    /// A row (a to-do, an agenda line, a list's or a panel's row, a chat, a face): the wash behind it, reaching
    /// `bleed` past its sides and `vertical` past its top and foot, in a rounded inset shape as the chosen row's.
    case row(bleed: CGFloat = MacSpace.xs, vertical: CGFloat = 2, radius: CGFloat = 7)
    /// A card, a tile, a chip or a capsule with its own fill and edge: the wash laid over it, in its own shape.
    case tile(MacHoverShape)
    /// A symbol on its own (a check, the mic, a clear button): a soft disc behind it.
    case glyph

    static let row = MacHoverKind.row()
    /// A face with its name under it (a chooser of people): the wash behind both, with room round the picture.
    static let face = MacHoverKind.row(bleed: 6, vertical: 6, radius: 12)
}

private struct MacHoverDrawn: ViewModifier {
    let kind: MacHoverKind
    let hovering: Bool
    let pressed: Bool
    let chosen: Bool

    func body(content: Content) -> some View {
        let fill = MacHover.fill(hovering: hovering, pressed: pressed, chosen: chosen)
        switch kind {
        case .row(let bleed, let vertical, let radius):
            content.background(
                RoundedRectangle(cornerRadius: radius, style: .continuous)
                    .fill(fill)
                    .padding(.horizontal, -bleed)
                    .padding(.vertical, -vertical)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            )
        case .tile(let shape):
            content.overlay(
                MacHoverOutline(shape: shape)
                    .fill(fill)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            )
        case .glyph:
            content.background(
                Circle()
                    .fill(fill)
                    .padding(-MacSpace.xxs)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            )
        }
    }
}

/// Follows the pointer in and out of a control, with the hover's timing; never over one that can't be pressed.
struct MacHoverTracking: ViewModifier {
    @Binding var hovering: Bool
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .onHover { inside in
                let on = inside && isEnabled
                guard on != hovering else { return }
                withAnimation(MacHover.animation(entering: on, reduceMotion: reduceMotion)) { hovering = on }
            }
            .onChange(of: isEnabled) { _, enabled in if !enabled { hovering = false } }
    }
}

/// A custom-drawn button's hover and press (`.buttonStyle(.macRowHover)`, `.macTileHover(…)`, `.macGlyphHover`):
/// its label as it draws itself, with the wash for its kind.
struct MacHoverButtonStyle: ButtonStyle {
    var kind: MacHoverKind
    /// A row already marked chosen keeps its own wash under the pointer (only a press shows).
    var chosen = false
    /// Whether a click does anything (a chip that opens nothing takes no wash, though it stays a button).
    var active = true

    func makeBody(configuration: Configuration) -> some View {
        MacHoverButtonBody(configuration: configuration, kind: kind, chosen: chosen, active: active)
    }
}

private struct MacHoverButtonBody: View {
    let configuration: ButtonStyleConfiguration
    let kind: MacHoverKind
    let chosen: Bool
    let active: Bool

    var body: some View {
        if active {
            configuration.label.macHoverLayer(kind, pressed: configuration.isPressed, chosen: chosen)
        } else {
            configuration.label
        }
    }
}

/// The wash for a kind, following the pointer, with the press a button style knows.
private struct MacHoverLayer: ViewModifier {
    let kind: MacHoverKind
    let pressed: Bool
    let chosen: Bool
    @State private var hovering = false

    func body(content: Content) -> some View {
        content
            .modifier(MacHoverDrawn(kind: kind, hovering: hovering, pressed: pressed, chosen: chosen))
            .modifier(MacHoverTracking(hovering: $hovering))
    }
}

extension View {
    /// Inside a button style of its own (the capsule, the sun): the hover and press wash for its kind.
    func macHoverLayer(_ kind: MacHoverKind, pressed: Bool, chosen: Bool = false) -> some View {
        modifier(MacHoverLayer(kind: kind, pressed: pressed, chosen: chosen))
    }
}

extension ButtonStyle where Self == MacHoverButtonStyle {
    /// A row: the wash behind it under the pointer, the selection's wash while pressed.
    static var macRowHover: MacHoverButtonStyle { MacHoverButtonStyle(kind: .row) }
    static func macRowHover(chosen: Bool = false, bleed: CGFloat = MacSpace.xs, vertical: CGFloat = 2, radius: CGFloat = 7) -> MacHoverButtonStyle {
        MacHoverButtonStyle(kind: .row(bleed: bleed, vertical: vertical, radius: radius), chosen: chosen)
    }
    /// A face with its name: the wash behind both.
    static var macFaceHover: MacHoverButtonStyle { MacHoverButtonStyle(kind: .face) }
    /// A card, tile, chip or capsule with its own fill: the wash laid over it, in its shape.
    static func macTileHover(_ shape: MacHoverShape, active: Bool = true) -> MacHoverButtonStyle {
        MacHoverButtonStyle(kind: .tile(shape), active: active)
    }
    /// A symbol on its own: a soft disc behind it.
    static var macGlyphHover: MacHoverButtonStyle { MacHoverButtonStyle(kind: .glyph) }
}

/// Words alone that act (a panel's "Calendar ›", "Not now", "Clear", a toast's Undo): the pointing hand over them,
/// underlined under the pointer, dimmed while pressed. Their type and colour stay the caller's, unless `deepens`: an
/// ink 2 link (a panel's) that deepens to ink under the pointer.
struct MacTextLinkStyle: ButtonStyle {
    var deepens = false

    func makeBody(configuration: Configuration) -> some View {
        MacTextLinkBody(configuration: configuration, deepens: deepens)
    }
}

private struct MacTextLinkBody: View {
    let configuration: ButtonStyleConfiguration
    let deepens: Bool
    @State private var hovering = false

    var body: some View {
        configuration.label
            .modifier(MacLinkInk(deepens: deepens, hovering: hovering))
            .underline(hovering)
            .opacity(configuration.isPressed ? 0.6 : 1)
            .contentShape(Rectangle())
            .macLinkPointer()
            .modifier(MacHoverTracking(hovering: $hovering))
    }
}

private struct MacLinkInk: ViewModifier {
    let deepens: Bool
    let hovering: Bool

    func body(content: Content) -> some View {
        if deepens {
            content.foregroundStyle(hovering ? MacPalette.ink : MacPalette.ink2)
        } else {
            content
        }
    }
}

extension ButtonStyle where Self == MacTextLinkStyle {
    static var macTextLink: MacTextLinkStyle { MacTextLinkStyle() }
    /// An ink 2 link that deepens to ink under the pointer.
    static var macPanelLink: MacTextLinkStyle { MacTextLinkStyle(deepens: true) }
}

extension View {
    /// The pointing hand, for a text link only (everything else keeps the arrow).
    func macLinkPointer() -> some View {
        pointerStyle(.link)
    }

    /// A control that isn't a `Button` (a row chosen by a click that keeps the clicks of the controls in it, a day of
    /// a month, a menu drawn as a face or a row): the same wash under the pointer. `pressable` shows the press too,
    /// for a click handled by a tap gesture.
    func macHover(_ kind: MacHoverKind, chosen: Bool = false, pressable: Bool = false) -> some View {
        modifier(MacHoverModifier(kind: kind, chosen: chosen, pressable: pressable))
    }
}

private struct MacHoverModifier: ViewModifier {
    let kind: MacHoverKind
    let chosen: Bool
    let pressable: Bool
    @State private var hovering = false
    @State private var pressed = false

    func body(content: Content) -> some View {
        content
            .modifier(MacHoverDrawn(kind: kind, hovering: hovering, pressed: pressed, chosen: chosen))
            .modifier(MacHoverTracking(hovering: $hovering))
            .simultaneousGesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { _ in if pressable, !pressed { pressed = true } }
                    .onEnded { _ in pressed = false },
                including: pressable ? .all : .subviews
            )
    }
}
