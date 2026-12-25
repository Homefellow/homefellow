import SwiftUI

/// Swap arrangements on the board's own paper. The new one covers the old
/// before it leaves. Neither a card refresh nor a resize within one arrangement
/// changes the identity of the controls.
enum BoardFade {
    /// On Mac the wide arrangement waits for the inspector column to recede.
    /// The tablet already receives its new bounds from the system.
    static func timing(reduceMotion: Bool, wider: Bool) -> (wait: Double, into: Double, hold: Double, out: Double) {
        if reduceMotion { return (0, 0.15, 0.13, 0.03) }
        return wider ? (0.24, 0.15, 0.1, 0.03) : (0, 0.12, 0.36, 0.03)
    }

    private struct Layer: ViewModifier {
        let front: Bool
        func body(content: Content) -> some View {
            content.zIndex(front ? 1 : 0)
                .accessibilityHidden(!front)
                .allowsHitTesting(front)
        }
    }

    static func transition(reduceMotion: Bool, wider: Bool) -> AnyTransition {
        let t = timing(reduceMotion: reduceMotion, wider: wider)
        let over = AnyTransition.opacity.animation(.easeOut(duration: t.into).delay(t.wait))
            .combined(with: .modifier(active: Layer(front: true), identity: Layer(front: true)))
        let under = AnyTransition.opacity.animation(.linear(duration: t.out).delay(t.hold))
            .combined(with: .modifier(active: Layer(front: false), identity: Layer(front: true)))
        return .asymmetric(insertion: over, removal: under)
    }
}

private struct BoardColumns<Layout: Hashable>: ViewModifier {
    let layout: Layout
    let wider: Bool
    let paper: Color
    @Environment(\.accessibilityReduceMotion) private var reduced

    func body(content: Content) -> some View {
        ZStack(alignment: .topLeading) {
            content
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .background(paper)
                .id(layout)
                .transition(BoardFade.transition(reduceMotion: reduced, wider: wider))
        }
        .clipped()
        .animation(.easeOut(duration: 0.15), value: layout)
    }
}

extension View {
    func boardColumns(_ layout: some Hashable, wider: Bool = false, paper: Color) -> some View {
        modifier(BoardColumns(layout: layout, wider: wider, paper: paper))
    }
}
