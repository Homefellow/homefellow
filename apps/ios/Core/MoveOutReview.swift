/// The person and device choices the adult reviewed before opening the system prompt.
/// A device can be reassigned without changing the access of the phone making the request.
struct MoveOutReview: Sendable {
    private struct Device: Hashable, Sendable {
        let id: String
        let adult: Bool
    }

    private let person: RowID
    private let offered: [Device]
    private let checked: Set<String>

    init(person: RowID, devices: [DeviceInfo], checked: Set<String>) {
        self.person = person
        offered = Self.options(person, devices)
        self.checked = checked
    }

    private static func options(_ person: RowID, _ devices: [DeviceInfo]) -> [Device] {
        devices.filter { $0.person == person && $0.removedAt == nil && !$0.thisDevice }
            .map { Device(id: $0.device, adult: $0.adult) }
    }

    private static let changed = CoreRefusal(code: .recordChanged, message: "Review this person's devices again.",
                                             mailboxSaid: nil, looksLike: nil)

    /// A regular adult removal rotates an existing code. If the first registration
    /// never finished, establish it before any removal. Only the final code works.
    @MainActor
    func finish(in store: HomeStore) async throws -> String {
        let all = try await store.read { try await $0.devices() }
        let current = Self.options(person, all)
        guard store.status?.person != person, offered.count == current.count,
              Set(current.map(\.id)).count == current.count, Set(offered) == Set(current),
              checked.isSubset(of: Set(current.map(\.id))) else { throw Self.changed }

        let selected = offered.filter { checked.contains($0.id) }
        let rotates: Bool
        if selected.contains(where: \.adult) {
            let status = try await store.read { try await $0.status() }
            guard let registered = status.hasRecoveryCode else { throw Self.changed }
            rotates = registered
        } else {
            rotates = false
        }
        if !rotates {
            _ = try await store.read { try await $0.setRecovery() }
        }
        for device in selected {
            try await store.change { try await $0.removeDevice(device.id) }
        }
        let words = try await store.read { try await $0.recoveryWords() }
        guard let words, words.split(whereSeparator: \.isWhitespace).count == 24 else {
            throw CoreRefusal(code: .noRecoveryCode, message: "Check the current recovery code.",
                              mailboxSaid: nil, looksLike: nil)
        }
        let change = EntityChange(fields: .person(PersonFields(livesHere: .set(false))))
        _ = try await store.change { try await $0.changeEntity(person, change) }
        return words
    }
}
