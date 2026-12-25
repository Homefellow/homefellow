import XCTest
@testable import Homefellow

@MainActor
final class VoiceStageTests: XCTestCase {
    func testTheStageOnlyCoversTheChatDuringATurn() {
        XCTAssertNil(VoiceStage.phase(.idle))
        XCTAssertNil(VoiceStage.phase(.armedWakeWord))
        XCTAssertNil(VoiceStage.phase(.error("Unavailable")))
        XCTAssertEqual(VoiceStage.phase(.listening), .listening)
        XCTAssertEqual(VoiceStage.phase(.transcribing), .understanding)
        XCTAssertEqual(VoiceStage.phase(.thinking), .thinking)
        XCTAssertEqual(VoiceStage.phase(.speaking), .speaking)
    }

    func testGreetingAndCaption() {
        XCTAssertEqual(VoiceStage.greeting(nil), "Ask about your home")
        XCTAssertEqual(VoiceStage.greeting("  The Riveras  "), "Ask about the Riveras")
        XCTAssertEqual(VoiceCaption.words("## Groceries\n- **Milk**\n- Bread!"), "Groceries. Milk. Bread!")
        XCTAssertEqual(VoiceCaption.tail("An earlier sentence. Milk and bread.", most: 21), "Milk and bread.")
    }
}
