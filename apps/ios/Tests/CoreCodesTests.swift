import XCTest
@testable import Homefellow

/// Every refusal code Rust can answer with has its own case in Swift.
final class CoreCodesTests: XCTestCase {
    func testEveryCodeIsKnown() {
        let codes = refusalCodes()
        XCTAssertGreaterThan(codes.count, 80)
        for word in codes {
            if case .unknown = RefusalCode(word: word) { XCTFail("\(word) has no case") }
        }
    }

    func testDesignWords() {
        let used = CoreRefusal(code: .refused, message: "", mailboxSaid: "ticket_used", looksLike: nil)
        XCTAssertEqual(used.words(for: .joining), "This invite has been used or has run out. Ask for a new one.")
        let offline = CoreRefusal(code: .noAnswer, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(offline.words(for: .joining), "Joining needs a connection. Try again when you're online.")
        XCTAssertNil(offline.words(for: .saving), "an ordinary wait says nothing")
    }
}
