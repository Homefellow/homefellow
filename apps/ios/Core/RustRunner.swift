import Foundation

/// The open device in Rust: keys in the Keychain, `https://` through URLSession.
final class RustRunner: CoreRunner, @unchecked Sendable {
    let folder: URL?
    private let queues: CoreQueues<Handle>

    /// Opens the household in the app's namespaced, backup-excluded Application Support folder.
    init() throws {
        if try AppStorage.localCopy().waitingForReset() { throw OpeningFailure.incomplete }
        let folder = AppStorage.household
        self.folder = folder
        #if DEBUG
        let httpsOnly = AppleChannel.current.independent != nil
        #else
        // Nothing in the clear past the phone's transport: a release build takes https mailboxes only.
        let httpsOnly = true
        #endif
        queues = try CoreQueues(openWithKeychain(folder: folder.path, keychain: KeychainStore(), transport: URLSessionTransport(), httpsOnly: httpsOnly))
    }

    func run(_ json: Data) async -> Data { await queues.runCommand(json) }

    func close() async { await queues.close() }
}

extension CoreQueues where Resource == Handle {
    func runCommand(_ json: Data) async -> Data {
        let text = String(decoding: json, as: UTF8.self)
        let name = (try? JSONSerialization.jsonObject(with: json) as? [String: Any])?["do"] as? String ?? ""
        return await run(read: isRead(name: name), transfer: isTransfer(name: name)) { handle in
            Data(command(handle: handle, json: text).utf8)
        }
    }
}
