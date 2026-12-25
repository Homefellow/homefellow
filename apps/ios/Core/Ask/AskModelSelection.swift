import Foundation

/// Only explicit null represents a cleared selection. Missing data must
/// never start a download or cause an earlier file to be removed.
struct AskModelSelection: Decodable, Sendable {
    let model: AskModelChoice?

    private enum CodingKeys: String, CodingKey { case model }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        model = try c.decode(AskModelChoice?.self, forKey: .model)
    }

    func checked(_ expected: AskModelChoice?) throws -> AskModelChoice? {
        switch (expected, model) {
        case (nil, nil): return nil
        case (.onDevice?, .onDevice?) where expected == model: return model
        case (.address(let url, let name)?, .address(let kept, let saved)?):
            var address = url.trimmingCharacters(in: .whitespacesAndNewlines)
            while address.last == "/" { address.removeLast() }
            if (kept == address || kept == address + "/v1"),
               saved == name.trimmingCharacters(in: .whitespacesAndNewlines) { return model }
        default: break
        }
        throw CoreRefusal(code: .unreadable, message: "Unexpected Ask model", mailboxSaid: nil, looksLike: nil)
    }
}

struct AskModelTestResult: Decodable {
    let seconds: Double?
    private enum Keys: String, CodingKey { case state, seconds }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        switch try c.decode(String.self, forKey: .state) {
        case "working": seconds = nil
        case "done":
            let time = try c.decode(Double.self, forKey: .seconds)
            guard time.isFinite, time >= 0 else {
                throw DecodingError.dataCorruptedError(forKey: .seconds, in: c, debugDescription: "Invalid duration")
            }
            seconds = time
        default:
            throw DecodingError.dataCorruptedError(forKey: .state, in: c, debugDescription: "Unknown model test state")
        }
    }
}

/// The Models directory can also contain in-progress files and diagnostics.
/// Retire only old, completed models after checking the new file still exists.
enum AskModelFiles {
    static func forgetsOnRemove(current: AskModelChoice?, file: String) -> Bool {
        current?.onDeviceFile == file
    }

    static func superseded(in folder: URL, keeping active: String, bytes: Int64) throws -> [URL] {
        let keys: Set<URLResourceKey> = [.isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey]
        let entries = try FileManager.default.contentsOfDirectory(
            at: folder, includingPropertiesForKeys: Array(keys), options: .skipsHiddenFiles
        )
        let files = try entries.filter {
            guard $0.pathExtension.lowercased() == "gguf" else { return false }
            let values = try $0.resourceValues(forKeys: keys)
            return values.isRegularFile == true && values.isSymbolicLink != true
        }
        guard bytes > 0, let target = files.first(where: { $0.lastPathComponent == active }),
              try target.resourceValues(forKeys: keys).fileSize.map(Int64.init) == bytes else { return [] }
        return files.filter { $0.lastPathComponent != active }
    }
}
