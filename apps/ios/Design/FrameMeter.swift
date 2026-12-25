import SwiftUI
import QuartzCore

// A frame meter for every screen, in any build: turned on by a launch switch (`-HFFrameMeter YES`, a harness's way,
// which starts `frames.log` afresh) or by Settings' hidden For testing group (remembered on this phone; the log is
// added to). A small line at the top says which screen it's measuring, frames dropped and the main thread's average
// and busiest frame over the last second, and each second is written to `frames.log` in Application Support (time,
// frames, dropped, main-thread milliseconds per frame on average, at the 95th percentile and at most, and the
// screen), so a run can be measured without Instruments and the log shared.
//
// Main-thread time per frame is how long the main run loop was awake between two display refreshes, from a
// run-loop observer: the work SwiftUI, UIKit and the app's own code did for that frame. A frame is dropped when the
// refresh came more than half a frame late.

@MainActor
@Observable
final class FrameMeter {
    static let shared = FrameMeter()
    /// Turned on by the launch switch, for this launch.
    static let launchedOn = UserDefaults.standard.bool(forKey: "HFFrameMeter")
    /// Where the For testing switch is remembered, on this phone only.
    static let shownKey = "testing.frameMeter"

    /// Measuring and showing its line now.
    private(set) var isShown = FrameMeter.launchedOn || UserDefaults.standard.bool(forKey: FrameMeter.shownKey)
    /// The last whole second, for the line on screen.
    private(set) var line = ""
    /// The screen being measured, in a word or two ("Home", "Home › page", "Settings"); the frame sets it.
    var screen = ""

    /// Where the log is kept, for sharing.
    static var logURL: URL? {
        try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
            .appendingPathComponent("frames.log")
    }

    /// The For testing switch: on measures and shows the line at once, off stops both; remembered on this phone.
    func setShown(_ on: Bool) {
        UserDefaults.standard.set(on, forKey: Self.shownKey)
        isShown = on
        if on { start(fresh: false) } else { stop() }
    }

    // Not observed: written on every wake of the run loop, they'd otherwise cost what they measure.
    @ObservationIgnored private var link: CADisplayLink?
    @ObservationIgnored private var observer: CFRunLoopObserver?
    @ObservationIgnored private var awakeSince: CFTimeInterval = 0
    @ObservationIgnored private var busy: CFTimeInterval = 0
    @ObservationIgnored private var lastFrame: CFTimeInterval = 0
    @ObservationIgnored private var secondStarted: CFTimeInterval = 0
    @ObservationIgnored private var frames = 0
    @ObservationIgnored private var dropped = 0
    @ObservationIgnored private var perFrame: [Double] = []
    @ObservationIgnored private var log: FileHandle?
    @ObservationIgnored private var support: URL?
    /// A scroll the meter is driving itself: the scroll view, where it's going, and how fast.
    @ObservationIgnored private var driving: (view: UIScrollView, legs: [CGFloat], speed: CGFloat)?
    /// Frames the driven scroll hasn't moved (a screen that holds its own scroll position), and frames driven.
    @ObservationIgnored private var stuck = 0
    @ObservationIgnored private var drivenFrames = 0
    /// Each driven frame's main-thread milliseconds, and the frames dropped while driving.
    @ObservationIgnored private var drivenWork: [Double] = []
    @ObservationIgnored private var drivenDropped = 0

    /// Starts measuring: the log begun afresh (`fresh`, the launch switch's runs) or added to.
    func start(fresh: Bool) {
        guard link == nil else { return }
        let observer = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.afterWaiting.rawValue | CFRunLoopActivity.beforeWaiting.rawValue, true, 0) { _, activity in
            let now = CACurrentMediaTime()
            MainActor.assumeIsolated {
                let meter = FrameMeter.shared
                if activity == .afterWaiting {
                    meter.awakeSince = now
                } else if meter.awakeSince > 0 {
                    meter.busy += now - meter.awakeSince
                    meter.awakeSince = 0
                }
            }
        }
        CFRunLoopAddObserver(CFRunLoopGetMain(), observer, .commonModes)
        self.observer = observer
        let link = CADisplayLink(target: Ticker.shared, selector: #selector(Ticker.tick(_:)))
        link.add(to: .main, forMode: .common)
        self.link = link
        if let support = try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true) {
            self.support = support
            let url = support.appendingPathComponent("frames.log")
            if fresh || !FileManager.default.fileExists(atPath: url.path) { FileManager.default.createFile(atPath: url.path, contents: nil) }
            log = try? FileHandle(forWritingTo: url)
            _ = try? log?.seekToEnd()
        }
    }

    /// Stops measuring: no display link, no observer, the log closed, the line gone.
    func stop() {
        link?.invalidate()
        link = nil
        if let observer { CFRunLoopRemoveObserver(CFRunLoopGetMain(), observer, .commonModes) }
        observer = nil
        try? log?.close()
        log = nil
        driving = nil
        awakeSince = 0
        busy = 0
        lastFrame = 0
        secondStarted = 0
        frames = 0
        dropped = 0
        perFrame.removeAll()
        line = ""
    }

    fileprivate func tick(_ link: CADisplayLink) {
        let now = link.timestamp
        // The work up to this refresh, the part still running included.
        let awake = awakeSince > 0 ? CACurrentMediaTime() - awakeSince : 0
        if awakeSince > 0 { awakeSince = CACurrentMediaTime() }
        let work = busy + awake
        busy = 0
        if lastFrame > 0 {
            let expected = link.targetTimestamp - link.timestamp
            let gap = now - lastFrame
            let late = expected > 0 && gap > expected * 1.5 ? Int((gap / expected).rounded()) - 1 : 0
            dropped += late
            frames += 1
            perFrame.append(work * 1000)
            if driving != nil {
                drivenWork.append(work * 1000)
                drivenDropped += late
            }
        }
        lastFrame = now
        drive(link)
        if secondStarted == 0 { secondStarted = now }
        if now - secondStarted >= 1 { closeSecond(at: now) }
    }

    private func closeSecond(at now: CFTimeInterval) {
        let sorted = perFrame.sorted()
        let mean = sorted.isEmpty ? 0 : sorted.reduce(0, +) / Double(sorted.count)
        let p95 = sorted.isEmpty ? 0 : sorted[min(sorted.count - 1, Int(Double(sorted.count) * 0.95))]
        let worst = sorted.last ?? 0
        let on = screen.isEmpty ? "" : "\(screen) · "
        line = on + String(format: "%d dropped · main %.1f ms avg, %.1f worst", dropped, mean, worst)
        // The screen as one word in the log, so each record stays `key=value` pairs.
        let word = screen.isEmpty ? "-" : screen.replacingOccurrences(of: " › ", with: "/").replacingOccurrences(of: " ", with: "_")
        let record = String(format: "%.3f frames=%d dropped=%d mean=%.2f p95=%.2f max=%.2f screen=%@\n",
                            Date().timeIntervalSince1970, frames, dropped, mean, p95, worst, word)
        log?.write(Data(record.utf8))
        frames = 0
        dropped = 0
        perFrame.removeAll(keepingCapacity: true)
        secondStarted = now
        checkForScroll()
    }

    /// Its own measuring scroll is running.
    var isDriving: Bool { driving != nil }

    /// A moment in `frames.log`, so a run can find what it measured (`page-open`).
    func mark(_ what: String) {
        log?.write(Data(String(format: "%.3f mark=%@\n", Date().timeIntervalSince1970, what).utf8))
    }

    // MARK: Scrolling by itself, for measuring with nothing else touching the app

    /// A file `scroll-now` in Application Support (put there by a harness) starts a scroll of the screen showing:
    /// its main scroll view runs to the foot and back to the top three times at 3000 points a second, about a
    /// flick's speed, marked in `frames.log` as `scroll-start` and `scroll-end`. No accessibility queries, no touches.
    private func checkForScroll() {
        guard driving == nil, let support else { return }
        let flag = support.appendingPathComponent("scroll-now")
        guard FileManager.default.fileExists(atPath: flag.path) else { return }
        try? FileManager.default.removeItem(at: flag)
        guard let view = Self.mainScrollView() else {
            // Nothing here scrolls: said so, so a harness waiting for the end isn't left waiting.
            log?.write(Data(String(format: "%.3f mark=scroll-start\n%.3f mark=scroll-end\n", Date().timeIntervalSince1970, Date().timeIntervalSince1970).utf8))
            return
        }
        let bottom = max(0, view.contentSize.height + view.adjustedContentInset.bottom - view.bounds.height)
        let top = -view.adjustedContentInset.top
        view.setContentOffset(CGPoint(x: view.contentOffset.x, y: top), animated: false)
        driving = (view, Array(repeating: [bottom, top], count: 5).flatMap { $0 }, 3000)
        drivenWork = []
        drivenDropped = 0
        log?.write(Data(String(format: "%.3f mark=scroll-start\n", Date().timeIntervalSince1970).utf8))
    }

    private func drive(_ link: CADisplayLink) {
        guard var d = driving, let target = d.legs.first else { return }
        let step = d.speed * CGFloat(link.targetTimestamp - link.timestamp)
        let y = d.view.contentOffset.y
        let next = abs(target - y) <= step ? target : y + (target > y ? step : -step)
        d.view.contentOffset.y = next
        drivenFrames += 1
        stuck = abs(d.view.contentOffset.y - y) < 1 ? stuck + 1 : 0
        // A leg ends at its end, or when the screen won't let it go further for half a second.
        if next == target || stuck > 30 {
            stuck = 0
            d.legs.removeFirst()
            // The foot may have moved as rows were made: aim again for the new one.
            if let leg = d.legs.first, leg > 0 {
                d.legs[0] = max(0, d.view.contentSize.height + d.view.adjustedContentInset.bottom - d.view.bounds.height)
            }
        }
        if d.legs.isEmpty || drivenFrames > 60 * 30 {
            driving = nil
            drivenFrames = 0
            let sorted = drivenWork.sorted()
            let mean = sorted.isEmpty ? 0 : sorted.reduce(0, +) / Double(sorted.count)
            let p95 = sorted.isEmpty ? 0 : sorted[min(sorted.count - 1, Int(Double(sorted.count) * 0.95))]
            let over4 = sorted.filter { $0 > 4 }.count
            log?.write(Data(String(format: "%.3f mark=scroll-end frames=%d dropped=%d mean=%.2f p95=%.2f max=%.2f over4=%d\n",
                                   Date().timeIntervalSince1970, sorted.count, drivenDropped, mean, p95, sorted.last ?? 0, over4).utf8))
        } else {
            driving = d
        }
    }

    /// The tallest vertical scroll view on screen: the screen's own list.
    private static func mainScrollView() -> UIScrollView? {
        let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows).filter(\.isKeyWindow)
        var best: UIScrollView?
        func visit(_ v: UIView) {
            if let s = v as? UIScrollView, !s.isHidden, s.window != nil, s.contentSize.height > s.bounds.height,
               s.bounds.height > (best?.bounds.height ?? 200) { best = s }
            v.subviews.forEach(visit)
        }
        windows.forEach(visit)
        return best
    }

    /// The display link's target, kept apart so the link doesn't hold the meter.
    private final class Ticker: NSObject {
        static let shared = Ticker()
        @MainActor @objc func tick(_ link: CADisplayLink) { FrameMeter.shared.tick(link) }
    }
}

/// The meter's line at the top of every screen, over everything and never in the way of a tap.
struct FrameMeterOverlay: ViewModifier {
    func body(content: Content) -> some View {
        content.overlay(alignment: .top) { FrameMeterLine() }
            .onAppear { if FrameMeter.shared.isShown { FrameMeter.shared.start(fresh: FrameMeter.launchedOn) } }
    }
}

/// The line itself, alone in reading the meter, so its once-a-second change redraws only it.
private struct FrameMeterLine: View {
    var body: some View {
        if FrameMeter.shared.isShown { line }
    }

    private var line: some View {
        Text(FrameMeter.shared.line)
            .font(.system(size: 11, weight: .semibold, design: .monospaced))
            .foregroundStyle(.white)
            .padding(.horizontal, 8).padding(.vertical, 3)
            .background(.black.opacity(0.6), in: Capsule())
            .padding(.top, 2)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

extension View {
    /// The frame meter over this screen, while it's on (the launch switch or For testing).
    func frameMeter() -> some View { modifier(FrameMeterOverlay()) }
}
