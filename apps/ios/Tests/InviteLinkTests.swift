import Foundation
import XCTest
@testable import Homefellow

// The same examples exercise Android's scanner and link intake.
final class InviteLinkTests: XCTestCase {
    private struct Examples: Decodable {
        let invite: String
        let accept: [String]
        let reject: [String]
    }

    func testIndependentBuildRequiresItsOwnLinksAndMailbox() {
        let mailbox = "https://mailbox.example.org"
        let build = AppleChannel.Independent(bundleID: "org.example.riveras", scheme: "riveras",
                                             host: "join.example.org", mailbox: mailbox, relay: "none")
        let channel = AppleChannel(bundleID: build.bundleID, mailbox: mailbox, independent: build)
        let invite = "hf1-0123456789abcdef0123456789abcdef-abcdefghijklmnopqrstuvwxyz234567-" + Data(mailbox.utf8).hex
        for text in [invite, "riveras://join?invite=\(invite)", "Join the Riveras https://join.example.org/join/#\(invite)",
                     "https://join.example.org/join?invite=\(invite)"] {
            XCTAssertEqual(InviteLink(text, channel: channel)?.invite, invite)
        }
        for text in ["homefellow://join?invite=\(invite)", "https://homefellow.org/join/#\(invite)",
                     "https://join.example.org.evil/join/#\(invite)", "https://join.example.org/joined#\(invite)",
                     "https://join.example.org/join?invite=\(invite)#\(invite)", invite + "01"] {
            XCTAssertNil(InviteLink(text, channel: channel))
        }
    }

    func testNearRequiresExplicitMatchingRoute() {
        func code(_ json: String) -> NearCode {
            NearCode(text: "hfnear2:" + Data(json.utf8).base64URL, secret: Data())
        }
        for expected in ["none", "https://relay.example.org"] {
            XCTAssertTrue(code("{\"r\":\"\(expected)\"}").matchesRelay(expected))
            XCTAssertFalse(code("{}").matchesRelay(expected))
            XCTAssertFalse(code("{\"r\":\"https://other.example.org\"}").matchesRelay(expected))
        }
    }

    func testOnlyAnUnambiguousInviteCanOpenJoin() throws {
        let bundle = Bundle(for: InviteLinkTests.self)
        let file = try XCTUnwrap(bundle.url(forResource: "invite-links", withExtension: "json"))
        let examples = try JSONDecoder().decode(Examples.self, from: Data(contentsOf: file))
        for (index, link) in examples.accept.enumerated() {
            XCTAssertEqual(InviteLink(link)?.invite, examples.invite, "Accepted example \(index)")
        }
        for (index, link) in examples.reject.enumerated() {
            XCTAssertNil(InviteLink(link), "Rejected example \(index)")
        }
        XCTAssertNil(InviteLink(String(repeating: "a", count: InviteLink.longest) + " " + examples.invite))
    }
}
