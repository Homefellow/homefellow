import SwiftUI

// Compatibility wrappers that let the app target iOS / iPadOS 18.0+ while keeping iOS 26's Liquid Glass,
// scroll-edge effects, safe-area bars, and toolbar button roles intact on iOS 26+.

extension View {
    /// Applies Liquid Glass on iOS 26+, falling back to regular translucent material with a hairline border on iOS 18.
    @ViewBuilder
    func glassSurface<S: Shape>(interactive: Bool = false, in shape: S) -> some View {
        if #available(iOS 26, *) {
            glassEffect(interactive ? .regular.interactive() : .regular, in: shape)
        } else {
            background(.regularMaterial, in: shape)
                .overlay(shape.stroke(Palette.hairline.opacity(0.75), lineWidth: 0.75))
                .shadow(color: Color.black.opacity(0.10), radius: 10, y: 4)
        }
    }

    /// Bottom safe-area bar: `safeAreaBar` on iOS 26+, `safeAreaInset` with a material backing on iOS 18.
    @ViewBuilder
    func bottomSafeAreaBar<Bar: View>(@ViewBuilder _ bar: () -> Bar) -> some View {
        if #available(iOS 26, *) {
            safeAreaBar(edge: .bottom) { bar() }
        } else {
            safeAreaInset(edge: .bottom, spacing: 0) {
                bar()
                    .frame(maxWidth: .infinity)
                    .background(.bar)
            }
        }
    }

    /// Hard top scroll-edge effect on iOS 26+; no-op on iOS 18.
    @ViewBuilder
    func scrollEdgeHardTop() -> some View {
        if #available(iOS 26, *) {
            scrollEdgeEffectStyle(.hard, for: .top)
        } else {
            self
        }
    }

    /// Hard bottom scroll-edge effect on iOS 26+ (under a glass bar whose words must not read the rows through it);
    /// no-op on iOS 18.
    @ViewBuilder
    func scrollEdgeHardBottom() -> some View {
        if #available(iOS 26, *) {
            scrollEdgeEffectStyle(.hard, for: .bottom)
        } else {
            self
        }
    }

    /// Soft top scroll-edge effect on iOS 26+; no-op on iOS 18.
    @ViewBuilder
    func scrollEdgeSoftTop() -> some View {
        if #available(iOS 26, *) {
            scrollEdgeEffectStyle(.soft, for: .top)
        } else {
            self
        }
    }

    /// Hides the top scroll-edge effect when `hidden` on iOS 26+; no-op on iOS 18.
    @ViewBuilder
    func scrollEdgeHiddenTop(_ hidden: Bool) -> some View {
        if #available(iOS 26, *) {
            scrollEdgeEffectHidden(hidden, for: .top)
        } else {
            self
        }
    }

    /// Navigation subtitle on iOS 26+; no-op on iOS 18 where iOS navigation bars do not support it.
    @ViewBuilder
    func navigationSubtitleCompat(_ subtitle: String) -> some View {
        if #available(iOS 26, *) {
            navigationSubtitle(subtitle)
        } else {
            self
        }
    }

    /// Removes outer list section margins on iOS 26+; no-op on iOS 18.
    @ViewBuilder
    func listSectionMarginsZero() -> some View {
        if #available(iOS 26, *) {
            listSectionMargins(.all, 0)
        } else {
            self
        }
    }
}

/// Groups sibling glass elements on iOS 26+; transparent wrapper on iOS 18.
struct GlassContainer<Content: View>: View {
    let spacing: CGFloat
    @ViewBuilder let content: () -> Content

    init(spacing: CGFloat = 0, @ViewBuilder content: @escaping () -> Content) {
        self.spacing = spacing
        self.content = content
    }

    var body: some View {
        if #available(iOS 26, *) {
            GlassEffectContainer(spacing: spacing) { content() }
        } else {
            content()
        }
    }
}

/// Toolbar close button: system `.close` role on iOS 26+, clear text or `xmark` button on iOS 18.
struct ToolbarCloseButton: View {
    let fallbackTitle: String?
    let accessibilityLabel: String
    let action: () -> Void

    init(fallbackTitle: String? = nil, accessibilityLabel: String = "Close", action: @escaping () -> Void) {
        self.fallbackTitle = fallbackTitle
        self.accessibilityLabel = accessibilityLabel
        self.action = action
    }

    var body: some View {
        if #available(iOS 26, *) {
            Button(role: .close, action: action)
                .accessibilityLabel(accessibilityLabel)
        } else if let fallbackTitle {
            Button(fallbackTitle, action: action)
                .accessibilityLabel(accessibilityLabel)
        } else {
            Button(action: action) {
                Image(systemName: "xmark")
            }
            .accessibilityLabel(accessibilityLabel)
        }
    }
}

/// Toolbar cancel button: unlabeled `.cancel` role on iOS 26+, explicit "Cancel" button on iOS 18.
struct ToolbarCancelButton: View {
    let action: () -> Void

    var body: some View {
        if #available(iOS 26, *) {
            Button(role: .cancel, action: action)
                .accessibilityLabel("Cancel")
        } else {
            Button("Cancel", role: .cancel, action: action)
        }
    }
}

/// Toolbar confirmation button: system `.confirm` role on iOS 26+, explicit text button on iOS 18.
struct ToolbarConfirmButton: View {
    let fallbackTitle: String
    let accessibilityLabel: String
    let action: () -> Void

    init(fallbackTitle: String = "Save", accessibilityLabel: String = "Save", action: @escaping () -> Void) {
        self.fallbackTitle = fallbackTitle
        self.accessibilityLabel = accessibilityLabel
        self.action = action
    }

    var body: some View {
        if #available(iOS 26, *) {
            Button(role: .confirm, action: action)
                .accessibilityLabel(accessibilityLabel)
        } else {
            Button(fallbackTitle, action: action)
                .accessibilityLabel(accessibilityLabel)
        }
    }
}

/// What the system draws by itself on this version.
enum SystemCan {
    /// The scroll-edge effect under bars (iOS 26 and later): what scrolls under the tab bar, a bottom bar or the home
    /// indicator softens into the bar by itself, so the app draws no fade there and keeps no room for one.
    static var scrollEdgeEffect: Bool {
        if #available(iOS 26, *) { return true }
        return false
    }

    /// A title bar's subtitle (iOS 26 and later); below it a screen says the subtitle in a line of its own.
    static var navigationSubtitle: Bool {
        if #available(iOS 26, *) { return true }
        return false
    }
}
