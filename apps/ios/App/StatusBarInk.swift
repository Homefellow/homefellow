import SwiftUI
import UIKit

// The status bar's ink, set by the app itself rather than through a navigation bar's colour scheme. SwiftUI takes
// the status bar's style from the bars' `toolbarColorScheme`, so changing the ink meant changing a bar's scheme: on
// Today that laid the bar out again as the painting scrolled away (the list leapt, iphone-001), tabs handing their
// bars over left the default dark ink on the night painting for a moment (iphone-r6n001), and the navy launch still,
// with no bar of its own, showed a dark clock between the launch screen and Today (iphone-mr001). The window's root
// controller is the app's own (`AppRootController`, made by the scene delegate in App/HomefellowApp.swift), and it
// asks `StatusBarInk` first; where it names no ink, the screen's own as before.

/// The ink the app asks for now: light over a painting and over the launch still, the screen's own elsewhere.
@MainActor
@Observable
final class StatusBarInk {
    static let shared = StatusBarInk()

    /// The launch still is on screen (navy): light.
    var launch = true
    /// What the phone's tabs ask for (`TabsInk`); nil leaves it to the screen.
    var tabs: UIStatusBarStyle?

    /// The style the root controller gives the status bar, or nil for the screen's own (SwiftUI's).
    static func style(launch: Bool, tabs: UIStatusBarStyle?) -> UIStatusBarStyle? {
        launch ? .lightContent : tabs
    }

    var style: UIStatusBarStyle? { Self.style(launch: launch, tabs: tabs) }

    /// What the root controller answers with now: set only by `apply`, so the status bar changes when it's told to.
    private(set) var current: UIStatusBarStyle? = .lightContent
    @ObservationIgnored private weak var host: UIViewController?

    /// The window's root controller, which reads `current` (the scene delegate hands it over as the window is made).
    func attach(_ root: UIViewController) {
        host = root
        current = style
        root.setNeedsStatusBarAppearanceUpdate()
    }

    /// Hands the style now asked for to the status bar, crossfading over the painting's 0.2 s unless `animated` is false.
    func apply(animated: Bool = true) {
        let now = style
        guard now != current else { return }
        current = now
        guard let host else { return }
        if animated {
            UIView.animate(withDuration: PaintingAway.duration) { host.setNeedsStatusBarAppearanceUpdate() }
        } else {
            host.setNeedsStatusBarAppearanceUpdate()
        }
    }
}

/// The window's root controller: SwiftUI's hosting controller for the app's root view, which names the status bar's
/// ink itself while the app asks for one (`StatusBarInk`), and fades between inks. Where the app names none, the
/// screen's own (SwiftUI's answer, from the bars' colour scheme) as before.
final class AppRootController: UIHostingController<AppRoot> {
    override var preferredStatusBarStyle: UIStatusBarStyle {
        StatusBarInk.shared.current ?? super.preferredStatusBarStyle
    }

    /// A child that would answer for the status bar (a tab's navigation controller) is passed over while the app
    /// names the ink, so the root's own answer is the one read.
    override var childForStatusBarStyle: UIViewController? {
        StatusBarInk.shared.current == nil ? super.childForStatusBarStyle : nil
    }

    override var preferredStatusBarUpdateAnimation: UIStatusBarAnimation { .fade }
}

/// Light over a painting or a dark surface, dark on light paper.
enum TabsInk {
    static func style(paintingUnder: Bool, colorScheme: ColorScheme) -> UIStatusBarStyle {
        paintingUnder || colorScheme == .dark ? .lightContent : .darkContent
    }
}

/// Hands each ink asked for to the status bar. Its own small view, so a change of ink redraws nothing else.
struct StatusBarInkHost: View {
    var body: some View {
        Color.clear
            .onChange(of: StatusBarInk.shared.style, initial: true) { _, _ in StatusBarInk.shared.apply() }
    }
}
