import XCTest
@testable import Homefellow

/// A burst of pokes makes one run, after things settle.
@MainActor
final class DebouncerTests: XCTestCase {
    func testABurstMakesOneRun() async throws {
        let d = Debouncer(settle: .milliseconds(200))
        var runs = 0
        for _ in 0..<10 {
            d.poke { runs += 1 }
            try await Task.sleep(for: .milliseconds(20))
        }
        XCTAssertEqual(runs, 0, "not before it settles")
        try await Task.sleep(for: .milliseconds(500))
        XCTAssertEqual(runs, 1)
    }
}
