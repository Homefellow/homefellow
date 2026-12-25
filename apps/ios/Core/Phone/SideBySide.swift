import CryptoKit
import Foundation
import os
#if canImport(UIKit)
import UIKit
#endif

// Two devices side by side (docs/formats.md section 16; crates/near carries the bytes over iroh, direct on the local
// network when possible and through Homefellow's relay when not; NearConversation.swift says what goes across).
//
// The code (`hfnear2:<base64url>`): carries the listener's ephemeral iroh public key, a 16-byte one-time secret,
// direct LAN hints and an optional relay URL (defaulting to https://relay.homefellow.org). Before `hello` is sent,
// the dialer proves it holds the secret via an HMAC-SHA256 knock bound to both iroh endpoint ids.

/// What the code carries (`hfnear2:…`), parsed and validated by `crates/near`.
struct NearCode: Equatable, Sendable {
    let text: String
    let secret: Data

    /// Parses a scanned, typed or pasted code (spaces and line breaks around or inside it don't matter).
    init?(_ raw: String) {
        guard let parsed = try? nearParseCode(text: raw) else { return nil }
        text = parsed.text
        secret = parsed.secret
    }

    /// Inspect the canonical code from nearParseCode. A missing r selects the public relay.
    func matchesRelay(_ expected: String) -> Bool {
        struct Route: Decodable { let r: String }
        let prefix = "hfnear2:"
        guard text.hasPrefix(prefix), let data = Data(base64URL: String(text.dropFirst(prefix.count))),
              let route = try? JSONDecoder().decode(Route.self, from: data) else { return false }
        return route.r == expected
    }

    init(text: String, secret: Data) {
        self.text = text
        self.secret = secret
    }
}

/// Why carrying didn't work, each with what to say.
enum NearFailure: Error, Equatable {
    /// The other device never appeared.
    case notFound
    /// Nobody connected to this device's code in time.
    case noOneCame
    /// The connection was cut part way; what arrived is kept for the next try.
    case cut(have: Int)
    /// The other side couldn't agree on the code (a wrong or old code, or someone else).
    case wrongCode
    /// The bytes that arrived don't match what was sent: they're thrown away.
    case damaged
    case refused(String)
    /// The person on the other phone said no.
    case declined
    /// The other device couldn't go on (its words, from the core).
    case otherSide(String)

    var words: String {
        switch self {
        case .notFound: "The other device didn't show up. Check both are online and try again, or send a link instead."
        case .noOneCame: "No phone has connected yet. Try again, or open a link you were sent."
        case .cut: "The connection dropped. Try again — what already came across is kept."
        case .wrongCode: "That code didn't match. Scan the code on the other device again."
        case .damaged: "Something arrived damaged. Try again."
        case .refused: "The other device couldn't go on. Try again."
        case .declined: "The other phone said no."
        case .otherSide(let why): why.isEmpty ? "The other device couldn't go on. Try again." : why
        }
    }

    static func from(_ error: Error) -> NearFailure {
        if let f = error as? NearFailure { return f }
        guard let e = error as? NearError else { return .cut(have: 0) }
        switch e {
        case .InvalidCode, .WrongCode: return .wrongCode
        case .NotFound: return .notFound
        case .NoOneCame: return .noOneCame
        case .Cut(let have): return .cut(have: Int(have))
        case .Damaged: return .damaged
        case .Refused(let why): return .refused(why)
        case .Declined: return .declined
        case .OtherSide(let why): return .otherSide(why)
        case .Failed(let reason): return .otherSide(reason)
        }
    }
}

/// Where to listen: iroh with Homefellow's relay fallback (normal use), or loopback-only direct (unit tests).
enum NearEndpoint: Sendable {
    case iroh(relay: String? = nil, relayOnly: Bool = false)
    case loopback
}

/// A file on disk with known length and SHA-256.
struct FileSource: Sendable {
    let url: URL
    let total: Int
    let sha256: Data

    /// A file whose length and SHA-256 are already known (the core gives both): nothing is read to work them out.
    init(url: URL, total: Int, sha256: Data) {
        self.url = url
        self.total = total
        self.sha256 = sha256
    }

    init(url: URL) throws {
        self.url = url
        let h = try FileHandle(forReadingFrom: url)
        defer { try? h.close() }
        var hasher = SHA256()
        var n = 0
        while let chunk = try h.read(upToCount: 1 << 20), !chunk.isEmpty {
            hasher.update(data: chunk)
            n += chunk.count
        }
        total = n
        sha256 = Data(hasher.finalize())
    }
}

/// What arrived, whole and checked.
struct NearReceived: Sendable {
    let file: URL
    let label: String
    let sha256: Data
}

private final class ProgressBridge: NearProgress, @unchecked Sendable {
    let onUpdate: @Sendable (Int, Int, String) -> Void
    init(_ onUpdate: @escaping @Sendable (Int, Int, String) -> Void) { self.onUpdate = onUpdate }
    func onProgress(have: UInt64, total: UInt64, label: String) {
        onUpdate(Int(have), Int(total), label)
    }
}

private func runBlocking<T: Sendable>(_ work: @escaping @Sendable () throws -> T) async throws -> T {
    try await withCheckedThrowingContinuation { done in
        DispatchQueue.global(qos: .userInitiated).async {
            do { done.resume(returning: try work()) }
            catch { done.resume(throwing: NearFailure.from(error)) }
        }
    }
}

// MARK: Async helpers on UniFFI's NearLink

extension NearLink {
    /// Says something to the other device (JSON with a `"kind"`).
    func say(_ kind: String, _ fields: [String: Any] = [:]) async throws {
        var j = fields
        j["kind"] = kind
        let data = try JSONSerialization.data(withJSONObject: j, options: [.sortedKeys])
        let text = String(decoding: data, as: UTF8.self)
        try await runBlocking { [self] in try self.sendSay(json: text) }
    }

    /// Waits for the other device to say something of `kind`; `"no"` or `"failed"` is thrown as `NearFailure`.
    func heard(_ kind: String) async throws -> [String: Any] {
        let text = try await runBlocking { [self] in try self.recvSay(expectedKind: kind) }
        guard let j = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: Any] else {
            throw NearFailure.refused("framing")
        }
        return j
    }

    /// Receives one file (offer, ready, data, end, done), resuming what a cut try left.
    func receiveFile(maxTotal: Int = NearLimits.copy,
                     progress: @escaping @Sendable (Int, Int, String) -> Void = { _, _, _ in }) async throws -> NearReceived {
        let dir = NearFolder.url.path
        let bridge = ProgressBridge(progress)
        let rec = try await runBlocking { [self] in
            try self.receiveFile(tempDir: dir, maxTotal: UInt64(maxTotal), progress: bridge)
        }
        return NearReceived(file: URL(fileURLWithPath: rec.path), label: rec.label, sha256: Data(hex: rec.sha256) ?? Data())
    }

    /// Sends one file, from where the other side says it already holds.
    func sendFile(_ source: FileSource, label: String,
                  progress: @escaping @Sendable (Int, Int) -> Void = { _, _ in }) async throws {
        let bridge = ProgressBridge { have, total, _ in progress(have, total) }
        try await runBlocking { [self] in
            try self.sendFile(path: source.url.path, total: UInt64(source.total), sha256Hex: source.sha256.hex, label: label, progress: bridge)
        }
    }

    func close() { finish() }
}

// MARK: Receiving (the device showing the code)

/// Listens over iroh, exposes its `hfnear2:` code, and accepts the member device that proves the secret.
final class NearReceiver: @unchecked Sendable {
    let endpoint: NearEndpoint
    private let lock = NSLock()
    private var listener: NearListener?
    private(set) var code: NearCode?

    init(endpoint: NearEndpoint = .iroh()) {
        self.endpoint = endpoint
    }

    static func partial(_ sha: Data) -> URL {
        NearFolder.url.appendingPathComponent("near-\(sha.hex).part")
    }

    static func hash(of url: URL) throws -> Data {
        let h = try FileHandle(forReadingFrom: url)
        defer { try? h.close() }
        var hasher = SHA256()
        while let chunk = try h.read(upToCount: 1 << 20), !chunk.isEmpty { hasher.update(data: chunk) }
        return Data(hasher.finalize())
    }

    /// Starts the ephemeral iroh listener and returns its `hfnear2:` code.
    @discardableResult
    func start() async throws -> NearCode {
        guard !AppleChannel.current.isolated else { throw NearFailure.otherSide("Use an invite link in this test build.") }
        if let existing = withLock({ code }) { return existing }
        let ep = endpoint
        let created: (NearListener, NearCode) = try await runBlocking {
            let l: NearListener
            switch ep {
            case .iroh(let relay, let relayOnly):
                let selected = AppleChannel.current.independent?.relay ?? relay
                l = try nearStartListener(relayUrl: selected, loopbackOnly: false, relayOnly: relayOnly)
            case .loopback:
                l = try nearStartListener(relayUrl: "none", loopbackOnly: true, relayOnly: false)
            }
            return (l, NearCode(text: l.code(), secret: l.secret()))
        }
        withLock {
            listener = created.0
            code = created.1
        }
        return created.1
    }

    /// Waits for the member device to connect and prove possession of the code's secret.
    func connect(wait: Duration = .seconds(180)) async throws -> NearLink {
        _ = try await start()
        guard let l = withLock({ listener }) else { throw NearFailure.noOneCame }
        let secs = UInt32(max(1, wait.components.seconds))
        return try await runBlocking { try l.accept(timeoutSecs: secs) }
    }

    /// Listens until a device connects and sends one file.
    func receive(wait: Duration = .seconds(180),
                 progress: @escaping @Sendable (Int, Int, String) -> Void = { _, _, _ in }) async throws -> NearReceived {
        let link = try await connect(wait: wait)
        defer { link.close() }
        return try await link.receiveFile(progress: progress)
    }

    func stop() {
        let l = withLock { () -> NearListener? in
            let current = listener
            listener = nil
            return current
        }
        l?.stop()
    }

    private func withLock<T>(_ body: () -> T) -> T {
        lock.lock()
        defer { lock.unlock() }
        return body()
    }
}

// MARK: Sending (the device that scanned the code)

/// Connects to a device showing an `hfnear2:` code over iroh (direct LAN first, relay fallback).
final class NearSender: @unchecked Sendable {
    let code: NearCode
    let relayOnly: Bool

    init(code: NearCode, relayOnly: Bool = false) {
        self.code = code
        self.relayOnly = relayOnly
    }

    func connect(find: Duration = .seconds(30)) async throws -> NearLink {
        guard !AppleChannel.current.isolated else { throw NearFailure.otherSide("Use an invite link in this test build.") }
        let text = code.text
        if let expected = AppleChannel.current.independent?.relay, !code.matchesRelay(expected) {
            throw NearFailure.wrongCode
        }
        let secs = UInt32(max(1, find.components.seconds))
        let ro = relayOnly
        return try await runBlocking { try nearConnect(code: text, timeoutSecs: secs, relayOnly: ro) }
    }

    func send(_ source: FileSource, label: String, find: Duration = .seconds(30),
              progress: @escaping @Sendable (Int, Int) -> Void = { _, _ in }) async throws {
        let link = try await connect(find: find)
        defer { link.close() }
        try await link.sendFile(source, label: label, progress: progress)
    }
}

// MARK: Bytes as text

extension Data {
    var base64URL: String {
        base64EncodedString().replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }

    init?(base64URL s: String) {
        var b = s.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/")
        while b.count % 4 != 0 { b += "=" }
        self.init(base64Encoded: b)
    }

    var hex: String { map { String(format: "%02x", $0) }.joined() }

    init?(hex: String) {
        guard hex.count % 2 == 0 else { return nil }
        var out = Data(capacity: hex.count / 2)
        var i = hex.startIndex
        while i < hex.endIndex {
            let j = hex.index(i, offsetBy: 2)
            guard let b = UInt8(hex[i..<j], radix: 16) else { return nil }
            out.append(b)
            i = j
        }
        self = out
    }
}

#if DEBUG
enum NearProof {
    #if canImport(UIKit)
    @MainActor
    static func photoIfAsked(_ store: HomeStore) {
        guard UserDefaults.standard.bool(forKey: "HFDebugPhoto") else { return }
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(8))
            guard let me = store.me else { return }
            let image = UIGraphicsImageRenderer(size: CGSize(width: 600, height: 600)).image { ctx in
                UIColor(red: 0.95, green: 0.7, blue: 0.3, alpha: 1).setFill()
                ctx.fill(CGRect(x: 0, y: 0, width: 600, height: 600))
                UIColor(red: 0.1, green: 0.13, blue: 0.3, alpha: 1).setFill()
                ctx.cgContext.fillEllipse(in: CGRect(x: 150, y: 150, width: 300, height: 300))
            }
            _ = try? await store.setPhoto(image, for: me)
            NSLog("Homefellow walk: photo set")
        }
    }
    #endif

    @MainActor
    static func backupIfAsked(_ store: HomeStore) {
        guard UserDefaults.standard.bool(forKey: "HFDebugBackup") else { return }
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(10))
            var lines: [String] = []
            do {
                let url = try await Backups.write(store)
                let size = (try? FileManager.default.attributesOfItem(atPath: url.path)[.size] as? Int) ?? 0
                lines.append("written \(url.lastPathComponent) \(size) bytes")
                let info = try await store.read { try await $0.backupInfo(path: url) }
                lines.append("info this_household=\(info.thisHousehold) maker_belongs=\(info.makerBelongs) position=\(info.position)")
                let loaded = try await store.read { try await $0.loadBackup(path: url, words: nil) }
                lines.append("loaded added=\(loaded.added) position=\(loaded.position)")
            } catch {
                lines.append("failed \(error)")
            }
            let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            try? Data(lines.joined(separator: "\n").utf8).write(to: dir.appendingPathComponent("backup-proof.txt"))
        }
    }

    #if canImport(UIKit)
    @MainActor
    static func twinIfAsked(_ store: HomeStore) {
        guard UserDefaults.standard.bool(forKey: "HFDebugTwin") else { return }
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(8))
            guard let me = store.me, let name = store.entity(me)?.name else { return }
            _ = try? await store.change { try await $0.addEntity(NewEntity(name: name, picture: nil, fields: .person(PersonFields(role: .set("adult"), livesHere: .set(true))))) }
            AddedBeforeCopy.name = name
        }
    }
    #endif

    static func runIfAsked() {
        let d = UserDefaults.standard
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        func note(_ file: String, _ line: String) { try? Data(line.utf8).write(to: dir.appendingPathComponent(file)) }
        let relayOnly = d.bool(forKey: "HFNearRelayOnly")
        if d.bool(forKey: "HFNearReceive") {
            let receiver = NearReceiver(endpoint: .iroh(relayOnly: relayOnly))
            Task.detached {
                let started = OSAllocatedUnfairLock<Date?>(initialState: nil)
                do {
                    let code = try await receiver.start()
                    note("near-code.txt", code.text)
                    let got = try await receiver.receive(wait: .seconds(300)) { have, _, _ in
                        if have > 0 { started.withLock { if $0 == nil { $0 = .now } } }
                    }
                    let n = (try? FileManager.default.attributesOfItem(atPath: got.file.path)[.size] as? Int) ?? 0
                    let secs = Date.now.timeIntervalSince(started.withLock { $0 } ?? .now)
                    note("near-result.txt", "\(got.sha256.hex) \(n) \(String(format: "%.2f", secs)) \(String(format: "%.1f", Double(n) / 1e6 / max(secs, 0.001)))")
                } catch {
                    note("near-result.txt", "failed \(error)")
                }
                receiver.stop()
            }
        }
        if let text = d.string(forKey: "HFNearSend"), let code = NearCode(text) {
            let n = max(1, d.integer(forKey: "HFNearBytes"))
            Task.detached {
                let url = FileManager.default.temporaryDirectory.appendingPathComponent("near-proof.bin")
                var data = Data(count: n)
                data.withUnsafeMutableBytes { _ = SecRandomCopyBytes(kSecRandomDefault, n, $0.baseAddress!) }
                try? data.write(to: url)
                do {
                    let source = try FileSource(url: url)
                    let start = Date.now
                    try await NearSender(code: code, relayOnly: relayOnly).send(source, label: "Proof")
                    let secs = Date.now.timeIntervalSince(start)
                    note("near-sent.txt", "\(source.sha256.hex) \(n) \(String(format: "%.2f", secs)) \(String(format: "%.1f", Double(n) / 1e6 / secs))")
                } catch {
                    note("near-sent.txt", "failed \(error)")
                }
            }
        }
    }
}
#endif

/// The receiver's limits, against the core's caps (`copyLimits()`; these are the fallbacks).
enum NearLimits {
    static func sealed(_ bytes: Int) -> Int { bytes + bytes / 64 + (1 << 20) }
    static let copy = (1 << 30) + (8 << 20)
    static let photo = 11 << 20
    static let label = 64
}

/// Where carried files are written: a folder of the app's own temporary folder.
enum NearFolder {
    static var url: URL {
        let u = AppStorage.cacheRoot(FileManager.default.temporaryDirectory).appendingPathComponent("near", isDirectory: true)
        try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
        return u
    }

    static func clean(olderThan age: TimeInterval? = nil) {
        nearCleanTemp(tempDir: url.path, olderThanSecs: UInt64(max(0, age ?? 0)))
    }
}
