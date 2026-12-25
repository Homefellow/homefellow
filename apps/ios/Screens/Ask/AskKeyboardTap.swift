import SwiftUI
import UIKit

// A tap anywhere in Ask's chat lowers the keyboard: on an answer, on empty space, between rows, in a short chat. A
// SwiftUI tap gesture on the scroll view didn't get the taps on a phone (the scroll view's own recognisers took
// them), so this is a UIKit tap recogniser on the chat's scroll view itself. It never cancels or delays touches and
// recognises alongside every other gesture, so chips still open, long-presses still work and the chat still scrolls.
// AskKeyboardTapTests.swift checks it.

struct AskKeyboardTap: UIViewRepresentable {
    /// What a tap does: lowers the keyboard, wherever the focus is.
    var onTap: @MainActor () -> Void = { AskKeyboardTap.lowerKeyboard() }

    func makeUIView(context: Context) -> Finder { Finder(onTap: onTap) }
    func updateUIView(_ view: Finder, context: Context) { view.onTap = onTap }

    @MainActor static func lowerKeyboard() {
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
    }

    /// An empty view inside the chat's content that, once in a window, puts the tap recogniser on the scroll view
    /// it's in.
    final class Finder: UIView, UIGestureRecognizerDelegate {
        var onTap: @MainActor () -> Void
        let tap = UITapGestureRecognizer()
        private(set) weak var scrollView: UIScrollView?

        init(onTap: @escaping @MainActor () -> Void) {
            self.onTap = onTap
            super.init(frame: .zero)
            isUserInteractionEnabled = false
            tap.cancelsTouchesInView = false
            tap.delaysTouchesBegan = false
            tap.delaysTouchesEnded = false
            tap.delegate = self
            tap.addTarget(self, action: #selector(tapped))
        }

        required init?(coder: NSCoder) { nil }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            attach()
        }

        /// Puts the recogniser on the nearest scroll view above this view, once.
        func attach() {
            guard scrollView == nil, window != nil else { return }
            var view = superview
            while let v = view {
                if let s = v as? UIScrollView {
                    s.addGestureRecognizer(tap)
                    scrollView = s
                    return
                }
                view = v.superview
            }
        }

        @objc func tapped() { onTap() }

        func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { true }
    }
}
