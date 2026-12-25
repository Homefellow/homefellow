import SwiftUI

// docs/app.md, On a large screen: every platform has hover. On an iPad with a trackpad or a mouse, at medium and wide
// (never the phone's layout, which is touch alone), the app's own controls take the system's pointer effects, as its
// system controls already do: a row, a capsule, a symbol or a panel's link is highlighted (the pointer becomes a soft
// platter under it, in the control's shape); a card or a photo lifts. The family screen, a touch screen on a wall or
// a counter, takes none.

/// Which of the system's pointer effects a control takes.
enum PadHover {
    /// A row, a capsule, a symbol, a link: the pointer becomes a platter under it.
    case highlight
    /// A card, a tile or a photo: it lifts under the pointer.
    case lift
}

extension View {
    /// The system's pointer effect for an iPad's trackpad or mouse, at medium and wide only.
    func padHover(_ kind: PadHover = .highlight) -> some View {
        modifier(PadHoverEffect(kind: kind))
    }
}

private struct PadHoverEffect: ViewModifier {
    let kind: PadHover
    @Environment(\.widthTier) private var tier

    func body(content: Content) -> some View {
        content.hoverEffect(kind == .lift ? .lift : .highlight, isEnabled: tier != .compact)
    }
}

/// The app's own drawn buttons (a row, a capsule, a symbol, a link; a card or a photo): the plain button, as on the
/// phone, with the iPad's pointer effect at medium and wide. `.buttonStyle(.padRow)` and `.buttonStyle(.padCard)` in
/// place of `.plain`, so every custom button answers the pointer.
struct PadPointerButtonStyle: PrimitiveButtonStyle {
    var kind: PadHover = .highlight

    func makeBody(configuration: Configuration) -> some View {
        Button(role: configuration.role, action: configuration.trigger) { configuration.label }
            .buttonStyle(.plain)
            .padHover(kind)
    }
}

extension PrimitiveButtonStyle where Self == PadPointerButtonStyle {
    /// A row, a capsule, a symbol or a link: highlighted under an iPad's pointer.
    static var padRow: PadPointerButtonStyle { PadPointerButtonStyle() }
    /// A card, a tile or a photo: it lifts under an iPad's pointer.
    static var padCard: PadPointerButtonStyle { PadPointerButtonStyle(kind: .lift) }
}
