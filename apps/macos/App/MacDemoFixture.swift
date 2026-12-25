#if DEBUG
import Foundation

/// Only a household created by the Mac seed command can be replaced unattended.
/// Keep the receipt inside the local copy so normal removal also removes it.
struct MacDemoFixture: Codable, Equatable {
    private let household: String
    private let device: String
    private static let filename = "debug-riveras.json"

    init?(_ status: DeviceStatus?) {
        guard let status, status.state == .member, status.adult == true,
              !status.onFamilyScreen, let household = status.household else { return nil }
        self.household = household
        device = status.device
    }

    func record(in folder: URL) throws {
        try JSONEncoder().encode(self).write(to: folder.appendingPathComponent(Self.filename), options: .atomic)
    }

    func matches(in folder: URL) -> Bool {
        guard let bytes = try? Data(contentsOf: folder.appendingPathComponent(Self.filename)) else { return false }
        return (try? JSONDecoder().decode(Self.self, from: bytes)) == self
    }

    @MainActor
    static func prepareForSeed(_ store: HomeStore) async -> Bool {
        guard !store.isPreview, !store.setupUnderway else { return false }
        if store.phase == .notSetUp { return true }
        guard store.phase == .member, let fixture = Self(store.status),
              let folder = store.core.runner.folder, fixture.matches(in: folder) else { return false }
        return await store.resetOpenCopy(access: store.accessGeneration)
    }
}
#endif
