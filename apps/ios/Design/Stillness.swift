import SwiftUI
import UIKit

// Whether the screen is still: nothing touched, nothing scrolling (dragged, coasting after a flick, or the frame
// meter's own measuring scroll) for a while. Work that would cost a frame, such as drawing a page ahead
// (Screens/Home/PageWarming.swift), waits for it, so it never lands while someone is moving something.

@MainActor
enum Stillness {
    private static var lastMoved = CACurrentMediaTime()
    private static var touching = 0
    /// The scroll view the last touch was in, to know when it has stopped coasting.
    private static weak var scroller: UIScrollView?
    private static var installed = false

    /// Starts watching the key window's touches (once): a recognizer that never recognizes and never holds a touch.
    static func install() {
        guard !installed else { return }
        let window = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows).first(where: \.isKeyWindow)
        guard let window else { return }
        installed = true
        lastMoved = CACurrentMediaTime()
        window.addGestureRecognizer(TouchWatcher())
    }

    /// Nothing touched or scrolling for `seconds`.
    static func isStill(for seconds: Double) -> Bool {
        let now = CACurrentMediaTime()
        if touching > 0 || FrameMeter.shared.isDriving || scroller.map({ $0.isDragging || $0.isDecelerating }) == true {
            lastMoved = now
            return false
        }
        return now - lastMoved >= seconds
    }

    /// Waits until the screen has been still for `seconds`.
    static func untilStill(for seconds: Double = 1) async {
        while !Task.isCancelled && !isStill(for: seconds) {
            try? await Task.sleep(for: .milliseconds(200))
        }
    }

    fileprivate static func began(_ touches: Set<UITouch>) {
        touching += touches.count
        lastMoved = CACurrentMediaTime()
        var v = touches.first?.view
        while let view = v, !(view is UIScrollView) { v = view.superview }
        scroller = v as? UIScrollView
    }

    fileprivate static func moved() { lastMoved = CACurrentMediaTime() }

    fileprivate static func ended(_ touches: Set<UITouch>) {
        touching = max(0, touching - touches.count)
        lastMoved = CACurrentMediaTime()
    }

    /// Sees every touch, takes none: it never begins, never prevents another recognizer, never delays a touch.
    private final class TouchWatcher: UIGestureRecognizer {
        init() {
            super.init(target: nil, action: nil)
            cancelsTouchesInView = false
            delaysTouchesBegan = false
            delaysTouchesEnded = false
        }

        override func canPrevent(_ preventedGestureRecognizer: UIGestureRecognizer) -> Bool { false }
        override func canBePrevented(by preventingGestureRecognizer: UIGestureRecognizer) -> Bool { false }

        override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) { Stillness.began(touches) }
        override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) { Stillness.moved() }
        override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) { finish(touches, event) }
        override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) { finish(touches, event) }

        private func finish(_ touches: Set<UITouch>, _ event: UIEvent) {
            Stillness.ended(touches)
            // All fingers up: done with this sequence, so it's ready for the next.
            if event.allTouches?.allSatisfy({ $0.phase == .ended || $0.phase == .cancelled }) ?? true { state = .failed }
        }
    }
}
