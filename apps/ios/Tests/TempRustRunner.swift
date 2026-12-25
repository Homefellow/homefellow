import Foundation
@testable import Homefellow

final class InMemoryKeychain: Keychain, @unchecked Sendable {
    private let lock = NSLock()
    private var store: [String: Data] = [:]
    private var following: Set<String> = []

    func get(name: String) throws -> Data? {
        lock.withLock { store[name] }
    }

    func put(name: String, bytes: Data) throws {
        lock.withLock {
            store[name] = bytes
            following.remove(name)
        }
    }

    func delete(name: String) throws {
        lock.withLock {
            store.removeValue(forKey: name)
            following.remove(name)
        }
    }

    func putFollowing(name: String, bytes: Data) throws {
        lock.withLock {
            store[name] = bytes
            following.insert(name)
        }
    }

    func follows(name: String) throws -> Bool {
        lock.withLock { following.contains(name) }
    }
}

/// A real core on a throwaway folder and an in-memory Keychain (also used by MacListsChoresTests).
final class TempRustRunner: CoreRunner, @unchecked Sendable {
    let folder: URL?
    private let queues: CoreQueues<Handle>

    init(folder: URL) throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        self.folder = folder
        self.queues = try CoreQueues(openWithKeychain(
            folder: folder.path,
            keychain: InMemoryKeychain(),
            transport: URLSessionTransport(),
            httpsOnly: false
        ))
    }

    func run(_ json: Data) async -> Data { await queues.runCommand(json) }
}
