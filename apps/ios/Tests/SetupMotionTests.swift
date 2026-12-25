import SwiftUI
import UIKit
import XCTest
@testable import Homefellow

@MainActor
private final class Pages: ObservableObject {
    @Published var stage = SetupStage.start
    let painting = UIView()
    let people = UIView()
    let week = UIView()

    func position(in window: UIWindow) -> CGPoint? {
        guard people.window === window, people.bounds.width > 0,
              let layer = people.layer.presentation(), let root = window.layer.presentation() else { return nil }
        return layer.convert(CGPoint.zero, to: root)
    }
}

private struct PageMarker: UIViewRepresentable {
    let marker: UIView
    func makeUIView(context: Context) -> UIView { marker }
    func updateUIView(_ view: UIView, context: Context) {}
}

private struct EnteringSetup: View {
    @ObservedObject var pages: Pages
    var body: some View {
        FirstSetupPages(stage: pages.stage) {
            PageMarker(marker: pages.painting)
        } meet: {
            PageMarker(marker: pages.people)
        } week: {
            PageMarker(marker: pages.week)
        }
        .frame(width: 260, height: 360)
    }
}

@MainActor
final class SetupMotionTests: XCTestCase {
    func testThePeoplePageArrivesOverThePaintingAndLeavesOverTheWeek() async throws {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let pages = Pages()
        let window = UIWindow(windowScene: scene)
        window.rootViewController = UIHostingController(rootView: EnteringSetup(pages: pages))
        window.isHidden = false
        defer { window.isHidden = true }
        let start = ContinuousClock.now + .seconds(4)
        while pages.painting.window == nil && .now < start { try await Task.sleep(for: .milliseconds(10)) }
        XCTAssertNotNil(pages.painting.window)

        var arrival = [CGPoint]()
        pages.stage = .meet
        let entering = ContinuousClock.now + .seconds(4)
        while .now < entering {
            try await Task.sleep(for: .milliseconds(8))
            if let point = pages.position(in: window) {
                arrival.append(point)
                if pages.painting.window == nil { break }
            }
        }
        XCTAssertNil(pages.painting.window)
        let atRest = try XCTUnwrap(arrival.last)

        var departure = [CGPoint]()
        pages.stage = .week
        let leaving = ContinuousClock.now + .seconds(4)
        while pages.people.window != nil && .now < leaving {
            try await Task.sleep(for: .milliseconds(8))
            if pages.week.window != nil, let point = pages.position(in: window) { departure.append(point) }
        }
        XCTAssertNotNil(pages.week.window)
        XCTAssertNil(pages.people.window)
        let up = try XCTUnwrap(arrival.map(\.y).max()) - atRest.y
        let across = atRest.x - (try XCTUnwrap(departure.map(\.x).min()))
        let reduced = UIAccessibility.isReduceMotionEnabled
        print("Setup presentation in points, up \(up), leading \(across), reduced \(reduced)")
        if reduced {
            XCTAssertEqual(up, 0, accuracy: 1)
            XCTAssertEqual(across, 0, accuracy: 1)
        } else {
            XCTAssertGreaterThan(up, 20)
            XCTAssertGreaterThan(across, 20)
        }
    }
}
