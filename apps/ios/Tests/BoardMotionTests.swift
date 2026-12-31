import SwiftUI
import XCTest
@testable import Homefellow

#if os(macOS)
private typealias TileView = NSView
#else
private typealias TileView = UIView
#endif

/// Count attached native views in the schedule tile during a live change of columns.
/// A timing function alone cannot tell us whether either board uses the transition.
@MainActor
private final class BoardSamples: ObservableObject {
    @Published var width: CGFloat = 960
    var tiles = [TileView]()
    var attached: [TileView] { tiles.filter { $0.window != nil && $0.bounds.width > 0 } }

    func make() -> TileView {
        let tile = TileView()
        tiles.append(tile)
        return tile
    }
}

#if os(macOS)
private struct Schedule: NSViewRepresentable {
    let samples: BoardSamples
    func makeNSView(context: Context) -> NSView { samples.make() }
    func updateNSView(_ view: NSView, context: Context) {}
}
#else
private struct Schedule: UIViewRepresentable {
    let samples: BoardSamples
    func makeUIView(context: Context) -> UIView { samples.make() }
    func updateUIView(_ view: UIView, context: Context) {}
}
#endif

private struct ResizingBoard: View {
    @ObservedObject var samples: BoardSamples
    private let cards = [
        WidgetPlacement(id: "schedule", on: true, variant: "day", size: .leftHalf),
        WidgetPlacement(id: "todos", on: true, variant: "list", size: .medium),
    ]

    var body: some View {
        Group {
            #if os(macOS)
            MacBentoGrid(placements: cards) { tile($0) }
            #else
            TodayGrid(cards: cards, wall: false, enteringGroceries: false,
                      groceryCount: 0, banner: { EmptyView() }) { item, _ in tile(item) }
                .environment(Router())
            #endif
        }
        .frame(width: samples.width, height: 560)
    }

    @ViewBuilder private func tile(_ item: WidgetPlacement) -> some View {
        if item.id == "schedule" {
            Schedule(samples: samples).frame(minHeight: 120).background(.blue)
        } else {
            Color.green.frame(minHeight: 120)
        }
    }
}

@MainActor
final class BoardMotionTests: XCTestCase {
    func testNarrowAndWideBoardsOverlapDuringAColumnChange() async throws {
        let samples = BoardSamples()
        let root = ResizingBoard(samples: samples)
        #if os(macOS)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1000, height: 630),
                              styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: root)
        host.frame = NSRect(x: 0, y: 0, width: 1000, height: 560)
        let field = NSSearchField(frame: NSRect(x: 15, y: 580, width: 250, height: 28))
        window.contentView?.addSubview(host)
        window.contentView?.addSubview(field)
        window.makeKeyAndOrderFront(nil)
        defer { window.close() }
        XCTAssertTrue(window.makeFirstResponder(field))
        let focus = try XCTUnwrap(field.currentEditor())
        #else
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let window = UIWindow(windowScene: scene)
        window.rootViewController = UIHostingController(rootView: root)
        window.isHidden = false
        defer { window.isHidden = true }
        #endif
        #if os(iOS)
        if let expected = ProcessInfo.processInfo.environment["HF_EXPECT_REDUCED_MOTION"] {
            XCTAssertEqual(UIAccessibility.isReduceMotionEnabled, expected == "1")
        }
        #endif
        for width: CGFloat in [570, 960] {
            let deadline = ContinuousClock.now + .seconds(4)
            while samples.attached.isEmpty && .now < deadline { try await Task.sleep(for: .milliseconds(10)) }
            let original = try XCTUnwrap(samples.attached.first)
            samples.width = width
            var overlap = false
            while .now < deadline {
                try await Task.sleep(for: .milliseconds(8))
                let live = samples.attached
                XCTAssertFalse(live.isEmpty, "Missing schedule at width \(width)")
                if live.count > 1 { overlap = true }
                if live.count == 1, live.first !== original { break }
            }
            XCTAssertTrue(overlap, "No transition at width \(width)")
            XCTAssertEqual(samples.attached.count, 1)
            XCTAssertFalse(samples.attached.first === original)
            #if os(macOS)
            XCTAssertTrue(window.firstResponder === focus)
            #else
            // Check the rendered card in this same window. A crossfade can succeed
            // while the schedule keeps its old column width after a resize.
            let schedule = try XCTUnwrap(samples.attached.first)
            if width == 570 {
                XCTAssertEqual(schedule.bounds.width, width, accuracy: 1, "The stacked schedule should fill its row")
            } else {
                XCTAssertLessThan(schedule.bounds.width, width / 2, "The schedule should leave room for the to-dos")
            }
            #endif
        }
    }
}
