import CryptoKit
import XCTest
@testable import Homefellow

/// Carrying bytes between two devices side by side (Core/Phone/SideBySide.swift over crates/near), on loopback.
final class SideBySideTests: XCTestCase {
    func testTheCodeReadsBackFromItsText() async throws {
        let receiver = NearReceiver(endpoint: .loopback)
        let code = try await receiver.start()
        defer { receiver.stop() }
        XCTAssertTrue(code.text.hasPrefix("hfnear2:"))
        XCTAssertEqual(NearCode(code.text), code)
        XCTAssertEqual(NearCode("  \(code.text)\n"), code, "spaces and line breaks around a pasted code don't matter")
        XCTAssertNil(NearCode("hfnear1:hf-abcdefgh:AAAAAAAAAAAAAAAAAAAAAA"), "retired version")
        XCTAssertNil(NearCode("hfnear2:not-valid-base64!!!"))
        XCTAssertNil(NearCode("https://example.com/join"))
    }

    private func randomFile(_ bytes: Int) throws -> URL {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("near-test-\(UUID().uuidString)")
        var d = Data(count: bytes)
        d.withUnsafeMutableBytes { _ = SecRandomCopyBytes(kSecRandomDefault, bytes, $0.baseAddress!) }
        try d.write(to: url)
        return url
    }

    func testBytesArriveWholeAndChecked() async throws {
        let receiver = NearReceiver(endpoint: .loopback)
        let code = try await receiver.start()
        let source = try FileSource(url: try randomFile(3_000_000))
        async let got = receiver.receive(wait: .seconds(20))
        try await NearSender(code: code).send(source, label: "The Riveras")
        let received = try await got
        XCTAssertEqual(received.label, "The Riveras")
        XCTAssertEqual(try NearReceiver.hash(of: received.file), source.sha256)
        receiver.stop()
    }

    func testNobodyComingTimesOut() async throws {
        let receiver = NearReceiver(endpoint: .loopback)
        _ = try await receiver.start()
        do {
            _ = try await receiver.receive(wait: .seconds(1))
            XCTFail("no one came")
        } catch let f as NearFailure {
            XCTAssertEqual(f, .noOneCame)
        }
        receiver.stop()
    }
}

final class RecoverySettingsTests: XCTestCase {
    func testWhereTheKeyIsKeptIsSaidPlainly() {
        XCTAssertEqual(RecoveryCodePage.keptIn(follows: nil, signedIn: true), "Not on this \(PlatformDevice.word)")
        XCTAssertEqual(RecoveryCodePage.keptIn(follows: false, signedIn: true), "In this \(PlatformDevice.word)'s keychain")
        XCTAssertEqual(RecoveryCodePage.keptIn(follows: true, signedIn: false), "In this \(PlatformDevice.word)'s keychain",
                       "marked to sync, but no Apple account: it goes nowhere, and nothing more is claimed")
        XCTAssertEqual(RecoveryCodePage.keptIn(follows: true, signedIn: true), "In this \(PlatformDevice.word)'s keychain, and in iCloud Keychain if you use it",
                       "an app can't tell whether iCloud Keychain is on")
    }
}

final class WakingTests: XCTestCase {
    @MainActor
    func testTheRelaysRegisterRequestIsAsItsREADMESays() {
        let token = Data((0..<32).map { UInt8($0) })
        let body = Waking.registerBody(token: token, current: "https://wake.example/w/ab", sandbox: true, topic: "org.homefellow.app")
        let push = body["push"] as? [String: String]
        XCTAssertEqual(push?["platform"], "apns")
        XCTAssertEqual(push?["token"]?.count, 64, "the token as 64 hex")
        XCTAssertEqual(push?["environment"], "sandbox")
        XCTAssertEqual(push?["topic"], "org.homefellow.app")
        XCTAssertEqual(body["current"] as? String, "https://wake.example/w/ab", "renewing keeps the same address")
    }

    @MainActor
    func testNoRelayMeansNoWaking() {
        XCTAssertNil(Waking.shared.relay, "this build names no relay")
    }

    /// A device test build is Release but signed for development: its tokens are sandbox ones, and it says so.
    @MainActor
    func testTheTokenKindFollowsTheBuildsSigning() {
        XCTAssertTrue(Waking.sandbox(pushEnvironment: "development"))
        XCTAssertFalse(Waking.sandbox(pushEnvironment: "production"))
        // Unsaid: a build run from Xcode (as the tests are) is a development one.
        XCTAssertTrue(Waking.sandbox(pushEnvironment: nil))
        XCTAssertTrue(Waking.sandbox(pushEnvironment: ""))
    }
}

final class CopyStateTests: XCTestCase {
    func testTheCopyStateIsSaidFromTheStatus() throws {
        func status(_ json: String) throws -> DeviceStatus { try CoreJSON.decoder.decode(DeviceStatus.self, from: Data(json.utf8)) }
        let base = #""state":"member","device":"d","unsent":0"#
        XCTAssertEqual(CopyStateLine.of(try status("{\(base),\"copy_state\":\"filled\"}")), .none)
        guard case .waiting = CopyStateLine.of(try status("{\(base),\"copy_state\":\"waiting\"}")) else { return XCTFail("waiting") }
        guard case .gap = CopyStateLine.of(try status("{\(base),\"copy_state\":\"gap\"}")) else { return XCTFail("gap") }
        let since = Date(timeIntervalSince1970: 1_000_000)
        XCTAssertFalse(CopyStateLine.offersCarryOn(since: since, now: since.addingTimeInterval(30)), "not straight away")
        XCTAssertTrue(CopyStateLine.offersCarryOn(since: since, now: since.addingTimeInterval(61)), "after a while")
        XCTAssertTrue(CopyStateLine.gapWords(nil).hasPrefix("Some changes from before "))
    }

    func testRemovingAGrownUpsPhoneSaysTheWordsChange() {
        XCTAssertTrue(RemovalWords.question(name: "Jo's iPhone", household: "The Riveras", adult: true).hasSuffix(NearWords.wordsChangeOnRemoval))
        XCTAssertFalse(RemovalWords.question(name: "Eli's iPad", household: "The Riveras", adult: false).contains("recovery words"))
    }

    @MainActor
    func testABackupIsDueAboutDaily() {
        XCTAssertTrue(Backups.due(last: nil))
        XCTAssertFalse(Backups.due(last: .init(at: .now.addingTimeInterval(-3600), place: "x")))
        XCTAssertTrue(Backups.due(last: .init(at: .now.addingTimeInterval(-21 * 3600), place: "x")))
    }

    func testTheWordsReadAsTheAppSpeaks() {
        XCTAssertEqual(NearWords.digits("481205"), "481 205", "the six digits, in two threes")
        XCTAssertEqual(NearWords.checkShows("481 205"), "Check it shows 481 205.")
        XCTAssertEqual(NearWords.wordsChanged(WordsChange(removed: true, device: "d", name: "Sam's old iPhone")),
                       "The recovery words changed when Sam's old iPhone was removed. If you keep them on paper, write the new ones down.")
        XCTAssertEqual(NearWords.wordsChanged(WordsChange(removed: false, device: "d", name: "Jo's iPhone")),
                       "The recovery words changed: Jo's iPhone chose new ones. If you keep them on paper, write the new ones down.")
        XCTAssertEqual(NearWords.bringBack("The Riveras"), "Bring back the Riveras?")
        XCTAssertEqual(NearWords.addQuestion("A new iPhone", to: "The Riveras"), "Add a new iPhone to the Riveras?")
        XCTAssertEqual(NearWords.photosComing(2, of: 5), "Bringing photos across: 2 of 5…")
        XCTAssertEqual(NearWords.filesStillComing(1), "One photo is still to come from your other phone. Keep it until it's here.")
    }
}

final class LockedInt: @unchecked Sendable {
    private let lock = NSLock()
    private(set) var value: Int?
    func setOnce(_ v: Int) { lock.lock(); if value == nil { value = v }; lock.unlock() }
}

/// The core's side, as two phones in one process would see it.
@MainActor
final class FakeNearCore: NearCore {
    var householdName: String? = "The Riveras"
    var belongs = false
    var joinFails = false
    var owed: [RowID] = []
    var cancelResult = true
    private(set) var admitted = 0
    private(set) var cancelled = 0
    private(set) var joined = 0
    private(set) var taken = 0

    func nearCheck(hello: Data, secret: Data) async throws -> NearCheck {
        NearCheck(device: "d-new", name: "A new iPhone", confirmation: "481205", nonce: Data(repeating: 7, count: 16).base64EncodedString(), belongs: belongs)
    }

    func admitNear(hello: Data, secret: Data, adult: Bool, path: URL) async throws -> CopyFile {
        admitted += 1
        var d = Data(count: 200_000)
        d.withUnsafeMutableBytes { _ = SecRandomCopyBytes(kSecRandomDefault, 200_000, $0.baseAddress!) }
        try d.write(to: path)
        let src = try FileSource(url: path)
        return CopyFile(path: path.path, length: UInt64(src.total), sha256: src.sha256.hex, position: 1, records: 1,
                        inviteSealed: belongs ? nil : "c2VhbGVk")
    }

    func cancelNear() async throws { cancelled += 1 }
    func nearJoined(device: String) async throws -> Bool { !cancelResult }
    func nearAmIIn() async throws -> Bool { false }
    func nearConfirmation(hello: Data, secret: Data, nonce: Data) async throws -> String { "481205" }
    func missingFiles() async throws -> [RowID] { Array(owed.dropFirst(taken)) }
    func copyLimits() async throws -> CopyLimits { CopyLimits(copyBytes: 1 << 30, fileBytes: 10 << 20) }
    func joinNear(inviteSealed: String, path: URL, whose: NearWhose?) async throws {
        if joinFails { throw NearFailure.damaged }
        joined += 1
    }
    func loadNear(path: URL) async throws {}
    func filesOwed() async throws -> [RowID] { Array(owed.dropFirst(taken)) }
    func nearFiles(_ files: [RowID], dir: URL) async throws -> NearFiles {
        let list = try files.enumerated().map { i, id -> NearFiles.File in
            let u = dir.appendingPathComponent("f\(i)")
            try Data(repeating: UInt8(i), count: 5000).write(to: u)
            let src = try FileSource(url: u)
            return NearFiles.File(file: id, path: u.path, length: UInt64(src.total), sha256: src.sha256.hex)
        }
        return NearFiles(files: list, notHeld: [])
    }
    func takeNearFile(path: URL) async throws { taken += 1 }
    func nearFilesNotHeld(_ files: [RowID]) async throws {}
}

/// The conversation between two phones (Core/Phone/NearConversation.swift), with two ends on this machine.
@MainActor
final class NearConversationTests: XCTestCase {
    private func pair() async throws -> (NearReceiver, NearSender, NearCode) {
        let receiver = NearReceiver(endpoint: .loopback)
        let code = try await receiver.start()
        return (receiver, NearSender(code: code), code)
    }

    private func run(newCore: FakeNearCore, memberCore: FakeNearCore, answer: Bool) async throws
        -> (Result<NearJoinResult, Error>, Result<Void, Error>, Int) {
        let (receiver, sender, code) = try await pair()
        defer { receiver.stop() }
        var asked = 0
        var shown: String?
        async let newSide: Result<NearJoinResult, Error> = {
            do {
                let link = try await receiver.connect(wait: .seconds(20))
                defer { link.close() }
                return .success(try await NearConversation.join(link: link, hello: Data("hello".utf8), code: code, core: newCore) { s in
                    if case .askingOther(let d?) = s { shown = d }
                })
            } catch { return .failure(error) }
        }()
        let member: Result<Void, Error>
        do {
            let link = try await sender.connect()
            defer { link.close() }
            try await NearConversation.admit(link: link, code: code, adult: true, core: memberCore, ask: { _ in asked += 1; return answer }, stage: { _ in })
            member = .success(())
        } catch { member = .failure(error) }
        let result = await newSide
        if case .success = result { XCTAssertEqual(shown, "481 205", "the new phone shows the digits once the nonce came") }
        return (result, member, asked)
    }

    func testAPhoneIsAdmittedAndGetsTheCopyAndItsPhotos() async throws {
        let new = FakeNearCore(), member = FakeNearCore()
        new.owed = ["p1", "p2"]
        let (joined, admitted, asked) = try await run(newCore: new, memberCore: member, answer: true)
        XCTAssertEqual(try joined.get(), .joined(photosOwed: 0))
        XCTAssertNoThrow(try admitted.get())
        XCTAssertEqual(asked, 1, "the person is asked once")
        XCTAssertEqual(member.admitted, 1, "admitted once, after the yes")
        XCTAssertEqual(new.joined, 1)
        XCTAssertEqual(new.taken, 2, "both photos came across")
        XCTAssertEqual(member.cancelled, 0)
    }

    func testNoMeansNothingHappensOnEitherPhone() async throws {
        let new = FakeNearCore(), member = FakeNearCore()
        let (joined, admitted, _) = try await run(newCore: new, memberCore: member, answer: false)
        XCTAssertThrowsError(try joined.get()) { XCTAssertEqual($0 as? NearFailure, .declined) }
        XCTAssertThrowsError(try admitted.get()) { XCTAssertEqual($0 as? NearAdmitOutcome, .notAdded(.declined)) }
        XCTAssertEqual(member.admitted, 0, "nothing is admitted on a no")
        XCTAssertEqual(new.joined, 0)
    }

    func testAFailureAfterAdmittingCancelsTheInviteAndSaysSo() async throws {
        let new = FakeNearCore(), member = FakeNearCore()
        new.joinFails = true
        let (joined, admitted, _) = try await run(newCore: new, memberCore: member, answer: true)
        XCTAssertThrowsError(try joined.get())
        XCTAssertThrowsError(try admitted.get()) { XCTAssertEqual($0 as? NearAdmitOutcome, .cancelled) }
        XCTAssertEqual(member.cancelled, 1, "the invite made for it is cancelled")
    }

    func testAnInviteAlreadyUsedIsNotCancelledAndSaidAsJoined() async throws {
        let new = FakeNearCore(), member = FakeNearCore()
        new.joinFails = true
        member.cancelResult = false
        let (_, admitted, _) = try await run(newCore: new, memberCore: member, answer: true)
        XCTAssertThrowsError(try admitted.get()) { XCTAssertEqual($0 as? NearAdmitOutcome, .joinedWithoutAll) }
        XCTAssertEqual(member.cancelled, 0, "asked first: an invite already used isn't cancelled")
    }

    func testAnOfferPastWhatWasAskedForIsRefusedBeforeAByteIsWritten() async throws {
        let (receiver, sender, _) = try await pair()
        defer { receiver.stop() }
        let source = try FileSource(url: try randomFile(5_000))
        async let got: Error? = {
            do {
                let link = try await receiver.connect(wait: .seconds(10))
                defer { link.close() }
                _ = try await link.receiveFile(maxTotal: 1_000)
                return nil
            } catch { return error }
        }()
        do { try await sender.send(source, label: "x"); XCTFail("refused") } catch {}
        let refused = await got
        XCTAssertEqual(refused as? NearFailure, .refused("too_large"))
        XCTAssertFalse(FileManager.default.fileExists(atPath: NearReceiver.partial(source.sha256).path), "nothing written")
    }

    private func randomFile(_ bytes: Int) throws -> URL {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("near-test-\(UUID().uuidString)")
        var d = Data(count: bytes)
        d.withUnsafeMutableBytes { _ = SecRandomCopyBytes(kSecRandomDefault, bytes, $0.baseAddress!) }
        try d.write(to: url)
        return url
    }
}

final class BackupFlagTests: XCTestCase {
    @MainActor
    func testAHandSavedBackupIsOutOfDateOnlyWhenOneWasSavedBeforeTheKeyChanged() {
        let t0 = Date(timeIntervalSince1970: 1_000), t1 = t0.addingTimeInterval(60)
        XCTAssertFalse(Backups.outOfDate(savedAt: nil, keyChangedAt: t1), "never saved by hand: nothing to be out of date")
        XCTAssertTrue(Backups.outOfDate(savedAt: t0, keyChangedAt: t1))
        XCTAssertFalse(Backups.outOfDate(savedAt: t1, keyChangedAt: t0), "a new one saved after the change")
    }

    func testTwoOfTheSameNameIsSaid() {
        XCTAssertEqual(AddedBeforeCopy.twin(in: ["Nell", "Tom", "nell"], added: "Nell"), "Nell")
        XCTAssertNil(AddedBeforeCopy.twin(in: ["Nell", "Tom"], added: "Nell"))
        XCTAssertNil(AddedBeforeCopy.twin(in: ["Nell", "Nell"], added: nil))
        XCTAssertEqual(AddedBeforeCopy.other(in: [("a", "Nell"), ("b", "nell"), ("c", "Tom")], me: "a", name: "Nell"), "b",
                       "the one that came with the copy, not this phone's")
    }

    func testAKeptKeyIsToldApartOnlyWhenItNeedsToBe() {
        let day = Moment(Date(timeIntervalSince1970: 1_795_000_000))
        let a = KeptHousehold(household: "h1", name: "The Riveras", setAt: day, setBy: "Sam's iPhone")
        let b = KeptHousehold(household: "h2", name: "The Riveras", setAt: nil, setBy: nil)
        let c = KeptHousehold(household: "h3", name: "The Okafors", setAt: day, setBy: "Ada's iPhone")
        XCTAssertEqual(NearWords.keptLabel(c, among: [a, b, c]), "The Okafors", "nothing to tell apart")
        XCTAssertEqual(NearWords.keptLabel(a, among: [a, b, c]), "The Riveras, set up \(day.date.formatted(.dateTime.month(.wide).day())) on Sam's iPhone")
        XCTAssertEqual(NearWords.keptLabel(b, among: [a, b, c]), "The Riveras, an earlier one")
        let a2 = KeptHousehold(household: "h4", name: "The Riveras", setAt: Moment(day.date.addingTimeInterval(600)), setBy: "Sam's iPhone")
        XCTAssertNotEqual(NearWords.keptLabel(a, among: [a, a2]), NearWords.keptLabel(a2, among: [a, a2]), "two set up the same day are told apart by the time")
    }

    func testNearWhoseRoleAndChildFiltering() {
        let sam = EntitySummary(id: "p1", name: "Sam", picture: nil, kind: "adult", kindLabel: "Grown-up", livesHere: true)
        let gran = EntitySummary(id: "p2", name: "Gran", picture: nil, kind: nil, kindLabel: nil, livesHere: true)
        let eli = EntitySummary(id: "p3", name: "Eli", picture: nil, kind: "child", kindLabel: "Child", livesHere: true)
        let away = EntitySummary(id: "p4", name: "Uncle", picture: nil, kind: "adult", kindLabel: "Grown-up", livesHere: false)

        XCTAssertTrue(NearWhosePicker.isAdult(sam))
        XCTAssertTrue(NearWhosePicker.isAdult(gran), "unset kind must not silently downgrade a person to child")
        XCTAssertFalse(NearWhosePicker.isAdult(eli))

        XCTAssertEqual(NearWhosePicker.people(from: [sam, gran, eli, away], childrenOnly: false).map(\.id), ["p1", "p2", "p3"])
        XCTAssertEqual(NearWhosePicker.people(from: [sam, gran, eli, away], childrenOnly: true).map(\.id), ["p3"])

        let sent = NearWhose.person("p1", adult: true, name: "Sam").said
        XCTAssertEqual(NearWhose.heard(sent), .person("p1", adult: false, name: "Sam"))
        let sharedSent = NearWhose.shared(name: "The pantry screen").said
        XCTAssertEqual(NearWhose.heard(sharedSent), .shared(name: "The pantry screen"))
    }
}
