import Foundation
import Testing
@testable import HouseholdValues

@Suite("Apple preview isolation")
struct AppleChannelTests {
    private let mailbox = "https://riveras.example.org"
    private let other = "https://another.example.org"

    private func invite(_ origin: String) -> String {
        let address = origin.utf8.map { String(format: "%02x", $0) }.joined()
        return "hf1-0123456789abcdeffedcba9876543210-abcdefghijklmnopqrstuvwxyz234567-\(address)"
    }

    @Test(arguments: ["dev", "staging"])
    func testMailboxOnly(suffix: String) throws {
        let channel = AppleChannel(bundleID: "org.homefellow.app." + suffix, mailbox: mailbox)
        #expect(channel.isolated)
        #expect(channel.webHost == nil)
        #expect(channel.scheme == "homefellow-" + suffix)
        #expect(channel.allowsMailbox(mailbox))
        #expect(!channel.allowsMailbox(other))
        #expect(!channel.allowsMailbox(nil))
        #expect(channel.allowsInvite(invite(mailbox).uppercased()))
        #expect(!channel.allowsInvite(invite(other)))
        #expect(!channel.allowsInvite(invite(mailbox) + "01"))
        #expect(!channel.allowsInvite("hf1-abc-def-00"))
        #expect(!channel.allowsInvite(nil))
        #expect(channel.allowsRequest(try #require(URL(string: mailbox + "/v1/join"))))
        #expect(channel.allowsRequest(try #require(URL(string: "wss://riveras.example.org/v1/watch"))))
        for invalid in [other, mailbox + ":1234", mailbox + ".example.org", mailbox + "@another.example.org",
                        "https://jo@riveras.example.org", "http://riveras.example.org", "ws://riveras.example.org"] {
            let url = try #require(URL(string: invalid + "/v1/watch"))
            #expect(!channel.allowsRequest(url))
        }
        let event = "homefellow://event/abc"
        let preview = channel.eventURL(event)
        #expect(preview == "homefellow-\(suffix)://event/abc")
        #expect(channel.eventLink(preview, busyOnly: true) == event)
        #expect(channel.eventLink(event, busyOnly: false) == nil)
        #expect(channel.eventLink(other, busyOnly: true) == nil)
    }

    @Test func absentConfigurationCannotEnroll() {
        let empty = AppleChannel(bundleID: "org.homefellow.app.dev", mailbox: "")
        #expect(!empty.allowsMailbox(""))
        #expect(!empty.allowsInvite(invite(mailbox)))
        #expect(!empty.allowsRequest(URL(string: mailbox)!))
    }

    @Test func independentMailboxAndIdentity() throws {
        let build = AppleChannel.Independent(bundleID: "org.example.riveras", scheme: "riveras",
                                             host: "join.example.org", mailbox: mailbox, relay: "none")
        let channel = AppleChannel(bundleID: build.bundleID, mailbox: mailbox, independent: build)
        #expect(!channel.isolated)
        #expect(channel.restrictsMailbox)
        #expect(channel.webHost == "join.example.org")
        #expect(channel.scheme == "riveras")
        #expect(channel.allowsMailbox(mailbox))
        #expect(!channel.allowsMailbox(other))
        #expect(channel.allowsInvite(invite(mailbox)))
        #expect(!channel.allowsInvite(invite(other)))
        #expect(channel.allowsRequest(try #require(URL(string: mailbox + "/v1/join"))))
        #expect(!channel.allowsRequest(try #require(URL(string: other + "/v1/join"))))
        #expect(channel.eventURL("homefellow://event/a") == "riveras://event/a")
    }

    @Test func productionAcceptsSelfHostedMailboxes() {
        let stable = AppleChannel(bundleID: "org.homefellow.app", mailbox: mailbox)
        #expect(!stable.isolated)
        #expect(stable.webHost == "homefellow.org")
        #expect(stable.scheme == "homefellow")
        #expect(stable.allowsMailbox(other))
        #expect(stable.allowsInvite(invite(other)))
        #expect(stable.allowsRequest(URL(string: other)!))
        #expect(stable.eventURL("homefellow://event/a") == "homefellow://event/a")
    }
}
