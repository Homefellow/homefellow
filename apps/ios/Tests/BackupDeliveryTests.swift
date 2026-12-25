import Foundation
import XCTest
@testable import Homefellow

/// A tiny local fixture. The actual file commands run in DevicePairTests.
private actor BackupWriter: CoreRunner {
    nonisolated let folder: URL? = nil
    private let preview = PreviewRunner()
    private var screen = false
    private var other = false
    private var short = false
    private var badDigest = false
    private var partial = false
    private var legacy = false
    private var position = 1
    private(set) var last: URL?

    func mode(screen: Bool = false, other: Bool = false, short: Bool = false,
              badDigest: Bool = false, partial: Bool = false, legacy: Bool = false, position: Int = 1) {
        self.badDigest = badDigest
        self.partial = partial
        self.legacy = legacy
        self.position = position
        self.screen = screen
        self.other = other
        self.short = short
    }

    func run(_ json: Data) async -> Data {
        guard let input = try? JSONSerialization.jsonObject(with: json) as? [String: Any] else { return Data() }
        if input["do"] as? String == "status" {
            let reply = await preview.run(json)
            guard var fields = try? JSONSerialization.jsonObject(with: reply) as? [String: Any] else { return Data() }
            fields["family_screen"] = screen
            if other { fields["person"] = "10000000000000000000000000000002" }
            return (try? JSONSerialization.data(withJSONObject: fields)) ?? Data()
        }
        if input["do"] as? String == "backup_info" {
            return (try? JSONSerialization.data(withJSONObject: [
                "ok": true, "made_by": "sam", "made_at": "2026-12-01T12:00:00.000Z",
                "position": position, "maker_belongs": true, "this_household": true, "current_key": true
            ] as [String: Any])) ?? Data()
        }
        guard input["do"] as? String == "write_backup",
              let path = input["path"] as? String else { return await preview.run(json) }
        let url = URL(fileURLWithPath: path)
        last = url
        let bytes = Data("Riveras".utf8)
        guard url.deletingLastPathComponent().lastPathComponent.hasPrefix("backup-"),
              (try? bytes.write(to: url)) != nil else { return Data() }
        let sha = "d21e455291aeda2349d50e49e3b2b63d9c054ee1f66b7ff1608794d5adf88a63"
        var reply: [String: Any] = ["ok": true, "path": path, "length": short ? bytes.count + 1 : bytes.count,
                                    "records": 1, "position": position, "sha256": badDigest ? String(repeating: "7", count: 64) : sha]
        if !legacy {
            reply["coverage"] = [
                "complete": !partial, "unconfirmed": partial ? 1 : 0, "omitted": partial ? 1 : 0,
                "gaps": [], "waiting_for_copy": false, "list_version": 2, "key_number": 1,
                "recovery_signed": true, "current_key": true, "maker_belongs": true, "refresh": partial,
                "photos": false, "device_data": false
            ] as [String: Any]
        }
        return (try? JSONSerialization.data(withJSONObject: reply)) ?? Data()
    }
}

@MainActor
final class BackupDeliveryTests: XCTestCase {
    private func household(_ writer: BackupWriter = BackupWriter()) async throws -> HomeStore {
        let suite = "backup-test-\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        addTeardownBlock { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let store = HomeStore(runner: writer, preview: true, setupDefaults: defaults)
        await store.refresh()
        return store
    }

    func testBackupReceiptMatchesTheV1FileAndRejectsBadRanges() async throws {
        typealias Object = [String: Any]
        func decode<T: Decodable>(_ value: Object, as: T.Type) throws -> T {
            try CoreJSON.decoder.decode(T.self, from: JSONSerialization.data(withJSONObject: value))
        }
        let bundle = Bundle(for: BackupDeliveryTests.self)
        let file = try XCTUnwrap(bundle.url(forResource: "backup", withExtension: "json"))
        let cases = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? Object)
        var sample = try XCTUnwrap(cases["native"] as? Object)
        let typed = try decode(sample, as: WireBackupReceipt.self)
        let previous = try decode(sample, as: CopyFile.self)
        XCTAssertEqual(try typed.file(at: previous.path), previous)
        XCTAssertEqual(typed.coverage?.ready, true)
        XCTAssertThrowsError(try typed.file(at: "Jo.hfbackup"))
        var coverage = try XCTUnwrap(sample.removeValue(forKey: "coverage") as? Object)
        let legacy = try decode(sample, as: WireBackupReceipt.self)
        XCTAssertNil(legacy.coverage)
        XCTAssertEqual(try legacy.file(at: previous.path), try decode(sample, as: CopyFile.self))
        sample["coverage"] = NSNull()
        XCTAssertThrowsError(try decode(sample, as: WireBackupReceipt.self))
        coverage.merge(try XCTUnwrap(cases["partial"] as? Object)) { _, new in new }
        sample["coverage"] = coverage
        XCTAssertEqual(try decode(sample, as: WireBackupReceipt.self).coverage?.ready, false)
        for bad in try XCTUnwrap(cases["bad_gaps"] as? [Any]) {
            coverage["gaps"] = bad
            sample["coverage"] = coverage
            XCTAssertThrowsError(try decode(sample, as: WireBackupReceipt.self))
        }
    }

    func testPreparingAFileIsNotACompletedShare() async throws {
        let store = try await household()
        let history = try XCTUnwrap(store.backupHistory)
        let previous = history.handSavedAt
        let file = try await Backups.prepare(store)
        XCTAssertEqual(try Data(contentsOf: file.url), Data("Riveras".utf8))
        XCTAssertEqual(history.handSavedAt, previous)
        file.finish(in: store, completed: false)
        XCTAssertEqual(history.handSavedAt, previous)
        XCTAssertFalse(FileManager.default.fileExists(atPath: file.url.path))

        let approved = try await Backups.prepare(store)
        approved.finish(in: store, completed: true)
        XCTAssertNotNil(history.handSavedAt)
        XCTAssertFalse(FileManager.default.fileExists(atPath: approved.url.path))
    }

    func testAnotherOwnerOrAFrameCannotFinishTheShareOrReuseTheHistory() async throws {
        let writer = BackupWriter()
        let store = try await household(writer)
        let first = try XCTUnwrap(store.backupHistory)
        let file = try await Backups.prepare(store)
        first.last = .init(at: .now, place: "Riveras")
        await writer.mode(screen: true)
        await store.refresh()
        XCTAssertNil(store.backupHistory)
        await writer.mode(screen: false)
        await store.refresh()
        XCTAssertEqual(store.backupHistory?.last, first.last)
        file.finish(in: store, completed: true)
        XCTAssertNil(first.handSavedAt)
        let next = try await Backups.prepare(store)
        await writer.mode(other: true)
        await store.refresh()
        let other = try XCTUnwrap(store.backupHistory)
        XCTAssertNotEqual(other.owner, first.owner)
        XCTAssertNil(other.last)
        next.finish(in: store, completed: true)
        XCTAssertNil(other.handSavedAt)
        XCTAssertNil(first.handSavedAt)
    }

    func testAVerifiedCopyReplacesTheOldFileOnlyOnSuccess() async throws {
        let writer = BackupWriter()
        let store = try await household(writer)
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let target = dir.appendingPathComponent("Family.hfbackup")
        let original = Data("Earlier Riveras".utf8)
        try original.write(to: target)

        let blank = dir.appendingPathComponent("Empty")
        try Data().write(to: blank)
        XCTAssertThrowsError(try Backups.install(blank, at: target))
        XCTAssertEqual(try Data(contentsOf: target), original)
        await writer.mode(short: true)
        do {
            let file = try await Backups.prepare(store)
            file.discard()
            XCTFail("A truncated file cannot go to the share sheet")
        } catch is CocoaError {}
        let path = await writer.last
        XCTAssertFalse(FileManager.default.fileExists(atPath: try XCTUnwrap(path).deletingLastPathComponent().path))
        XCTAssertNil(store.backupHistory?.handSavedAt)
        await writer.mode()
        let prepared = try await Backups.prepare(store)
        defer { prepared.discard() }
        do {
            try await prepared.save(to: dir.appendingPathComponent("Missing/new.hfbackup"), in: store)
            XCTFail("An unavailable provider must leave the last result alone")
        } catch {}
        XCTAssertNil(store.backupHistory?.handSavedAt)
        XCTAssertEqual(try Data(contentsOf: target), original)
        try await prepared.save(to: target, in: store)
        XCTAssertEqual(try Data(contentsOf: target), Data("Riveras".utf8))
        XCTAssertNotNil(store.backupHistory?.handSavedAt)
        XCTAssertFalse(FileManager.default.fileExists(atPath: prepared.url.path))
    }

    func testAProviderFailureDoesNotCancelAnOutstandingRenewal() async throws {
        let store = try await household()
        let history = try XCTUnwrap(store.backupHistory)
        let now = Date()
        history.last = .init(at: now, place: "Riveras")
        XCTAssertFalse(history.due(now: now))
        history.handSavedAt = now.addingTimeInterval(-5)
        history.noteChange(now: now)
        XCTAssertTrue(history.handSavedOutOfDate)
        XCTAssertTrue(history.due(now: now))
        XCTAssertEqual(history.last?.place, "Riveras")
        let fresh = try XCTUnwrap(store.backupHistory)
        XCTAssertTrue(fresh.needsDelivery)
        XCTAssertTrue(fresh.due(now: now))
        XCTAssertTrue(Backups.due(last: fresh.last, now: now.addingTimeInterval(-3600)))
    }

    func testMissingAndPartialCoverageCannotReplaceTheLastManualCopy() async throws {
        let writer = BackupWriter()
        let store = try await household(writer)
        let target = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: target) }
        let original = Data("Earlier copy".utf8)
        try original.write(to: target)
        for legacy in [true, false] {
            await writer.mode(partial: !legacy, legacy: legacy)
            let file = try await Backups.prepare(store)
            XCTAssertFalse(file.ready)
            XCTAssertNotNil(NearWords.coverageWarning(file.file.coverage))
            do {
                try await file.save(to: target, in: store)
                XCTFail("Partial export replaced the complete copy")
            } catch {}
            XCTAssertEqual(try Data(contentsOf: target), original)
            file.finish(in: store, completed: true)
            XCTAssertNil(store.backupHistory?.handSavedAt)
            XCTAssertTrue(store.backupHistory?.needsDelivery == true)
        }
        await writer.mode(badDigest: true)
        do {
            let file = try await Backups.prepare(store)
            file.discard()
            XCTFail("Mismatched bytes passed the file check")
        } catch is CocoaError {}
    }

    func testCoordinatedDeliveryRetainsTwoVerifiedGenerationsAndRefusesStaleOrPartialWriters() async throws {
        let writer = BackupWriter()
        let store = try await household(writer)
        let history = try XCTUnwrap(store.backupHistory)
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        func deliver(_ position: Int, partial: Bool = false) async throws {
            history.needsDelivery = true
            await writer.mode(partial: partial, position: position)
            let file = try await Backups.prepare(store)
            defer { file.discard() }
            try await file.deliver(in: folder, store: store, history: history)
        }
        try await deliver(2)
        let first = try XCTUnwrap(history.last?.generation)
        XCTAssertFalse(history.needsDelivery)
        try await deliver(1)
        XCTAssertTrue(history.needsDelivery)
        XCTAssertEqual(history.last?.generation, first)
        try await deliver(3, partial: true)
        XCTAssertEqual(history.last?.generation, first)
        XCTAssertTrue(history.needsDelivery)
        try await deliver(3)
        let second = try XCTUnwrap(history.last?.generation)
        XCTAssertEqual(history.last?.preceding, first)
        XCTAssertNotEqual(first.url(in: folder), second.url(in: folder))
        XCTAssertEqual(try Backups.digest(first.url(in: folder)), first.digest)
        try await deliver(4)
        XCTAssertFalse(FileManager.default.fileExists(atPath: first.url(in: folder).path))
        XCTAssertEqual(history.last?.preceding, second)
        XCTAssertEqual(try Backups.digest(second.url(in: folder)), second.digest)
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: folder.path).count, 2)
        let external = Data("Updated by the family".utf8)
        try external.write(to: second.url(in: folder))
        try await deliver(5)
        XCTAssertEqual(try Data(contentsOf: second.url(in: folder)), external)
    }
}
