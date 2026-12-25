import Security
import XCTest
@testable import Homefellow

#if DEBUG
final class MacDemoResetTests: XCTestCase {
    func testDeleteMatchesEveryAccountInOnlyTheLocalService() {
        // Inspect the actual query without deleting anything from the test host.
        let query = KeychainStore().deviceOnlyDeletionQuery
        XCTAssertEqual(query[kSecClass as String] as? String, kSecClassGenericPassword as String)
        XCTAssertEqual(query[kSecAttrService as String] as? String, AppStorage.namespace + ".keys")
        XCTAssertEqual(query[kSecAttrSynchronizable as String] as? Bool, false)
        XCTAssertEqual(query[kSecMatchLimit as String] as? String, kSecMatchLimitAll as String)
        XCTAssertNil(query[kSecAttrAccount as String])
    }

    func testResetRequiresTheSeededDeviceAndHousehold() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let folder = root.appendingPathComponent("household")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        func fixture(_ home: String, _ device: String, adult: Bool = true, shared: Bool = false) -> MacDemoFixture? {
            MacDemoFixture(DeviceStatus(state: .member, household: home, adult: adult, device: device,
                                        person: "sam", unsent: 0, mailbox: nil, familyScreen: shared))
        }
        let seed = try XCTUnwrap(fixture("riveras", "mac"))
        XCTAssertFalse(seed.matches(in: folder))
        try seed.record(in: folder)
        XCTAssertTrue(seed.matches(in: folder))
        XCTAssertFalse(try XCTUnwrap(fixture("other", "mac")).matches(in: folder))
        XCTAssertFalse(try XCTUnwrap(fixture("riveras", "other")).matches(in: folder))
        XCTAssertNil(fixture("riveras", "mac", adult: false))
        XCTAssertNil(fixture("riveras", "mac", shared: true))
        XCTAssertNil(MacDemoFixture(nil))
        try HouseholdFiles(root: root).reset(deleteDeviceKeys: {}, clearPreferences: {})
        XCTAssertFalse(seed.matches(in: folder))
    }
}
#endif
