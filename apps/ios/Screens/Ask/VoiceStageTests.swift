import XCTest
@testable import Homefellow

@MainActor
final class VoiceStageTests: XCTestCase {

    func testCaptionStripsMarkupAndKeepsTheLastSentence() {
        XCTAssertEqual(VoiceCaption.words("## Groceries\n- **Milk**\n- Bread!"), "Groceries. Milk. Bread!")
        XCTAssertEqual(VoiceCaption.tail("An earlier sentence. Milk and bread.", most: 21), "Milk and bread.")
    }
}
