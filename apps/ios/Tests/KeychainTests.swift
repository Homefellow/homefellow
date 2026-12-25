import XCTest
@testable import Homefellow

/// The Keychain wrapper the app really uses, in the simulator's own Keychain.
final class KeychainTests: XCTestCase {
    func testKeepsReadsReplacesAndForgets() throws {
        let kc = KeychainStore()
        let name = "test-\(UUID().uuidString)"
        XCTAssertNil(try kc.get(name: name))
        try kc.put(name: name, bytes: Data("one".utf8))
        XCTAssertEqual(try kc.get(name: name), Data("one".utf8))
        try kc.put(name: name, bytes: Data("two".utf8))
        XCTAssertEqual(try kc.get(name: name), Data("two".utf8), "put replaces")
        try kc.delete(name: name)
        XCTAssertNil(try kc.get(name: name))
        XCTAssertNoThrow(try kc.delete(name: name), "forgetting what isn't there is fine")
    }

    func testTheRecoveryKeyFollowsThePersonAndIsFoundWhereverItIsKept() throws {
        let kc = KeychainStore()
        let name = "recovery_key"
        // Whatever an app run on this simulator kept, kept apart for the test and put back after.
        let before = try kc.get(name: name, follows: true)
        try kc.delete(name: name)
        defer { try? kc.delete(name: name); if let before { try? kc.putFollowing(name: name, bytes: before) } }
        try kc.put(name: name, bytes: Data("here".utf8))
        XCTAssertFalse(try kc.follows(name: name), "kept on this device")
        try kc.putFollowing(name: name, bytes: Data("synced".utf8))
        XCTAssertEqual(try kc.get(name: name), Data("synced".utf8), "the core reads it wherever it's kept")
        XCTAssertTrue(try kc.follows(name: name), "stored marked to sync: whether it really syncs is iCloud Keychain's, and Settings never claims it does")
        XCTAssertNil(try kc.get(name: name, follows: false), "put_following replaces it wherever it was")
        try kc.delete(name: name)
        XCTAssertNil(try kc.get(name: name))
        XCTAssertFalse(try kc.follows(name: name))
    }

    func testOnlyTheRecoveryKeyMayFollow() throws {
        let kc = KeychainStore()
        let name = "test-\(UUID().uuidString)"
        defer { try? kc.delete(name: name) }
        try kc.putFollowing(name: name, bytes: Data([1]))
        XCTAssertFalse(try kc.follows(name: name), "anything else asked to follow stays on this device")
        XCTAssertEqual(try kc.get(name: name), Data([1]))
    }

    func testADevicesOwnKeysMayNeverFollow() {
        let kc = KeychainStore()
        XCTAssertThrowsError(try kc.put(name: "device_signing", bytes: Data([1]), follows: true))
        XCTAssertThrowsError(try kc.get(name: "identity", follows: true))
    }
}
