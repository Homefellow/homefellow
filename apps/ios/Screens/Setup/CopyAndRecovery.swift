import Foundation

extension NearJoinResult {
    var isRefill: Bool { if case .refilled = self { true } else { false } }
}

/// This device came back from the 24 words. Its person's other phones are likely the lost ones: setup takes over
/// the calendars they kept up to date, and Phones and iPads offers once to remove them.
enum Recovered {
    private static let key = "setup.recovered"
    static var isOn: Bool {
        get { UserDefaults.standard.bool(forKey: key) }
        set { UserDefaults.standard.set(newValue, forKey: key) }
    }
}

/// What to say about the copy, worked out from the status alone.
enum CopyStateLine: Equatable {
    case waiting(since: Date?)
    case gap(before: Date?)
    case none

    static func of(_ s: DeviceStatus?) -> CopyStateLine {
        switch s?.copyState {
        case "waiting": .waiting(since: s?.waitingSince?.date)
        case "gap": .gap(before: s?.gapBefore?.date)
        default: .none
        }
    }

    /// How long a phone waits before "Carry on without it" is offered.
    static let offerCarryOnAfter: TimeInterval = 60

    static func offersCarryOn(since: Date?, now: Date = .now) -> Bool {
        guard let since else { return true }
        return now.timeIntervalSince(since) >= offerCarryOnAfter
    }

    static func gapWords(_ before: Date?) -> String {
        NearWords.gap(before: (before ?? .now).formatted(.dateTime.month(.wide).day()))
    }
}

/// Someone who added themselves by name before the household's people had come (they carried on without the copy).
/// FOR THE CORE: there's no call to merge two people; until there is, a second person of the same name is said.
enum AddedBeforeCopy {
    static var name: String? {
        get { UserDefaults.standard.string(forKey: "join.addedBeforeCopy") }
        set { UserDefaults.standard.set(newValue, forKey: "join.addedBeforeCopy") }
    }

    /// The other person of that name: the one that came with the household's copy, not this phone's.
    static func other(in people: [(id: RowID, name: String)], me: RowID, name: String) -> RowID? {
        people.first { $0.id != me && $0.name.compare(name, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame }?.id
    }

    /// The name, when the household now has two people called it.
    static func twin(in names: [String], added: String? = name) -> String? {
        guard let added else { return nil }
        let same = names.filter { $0.compare(added, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame }
        return same.count > 1 ? added : nil
    }
}

/// Today never offers the recovery code; Settings keeps a quiet banner, and a line on its Recovery
/// code row, until the household has a code whose 24 words have been kept (none made yet, or words made on this
/// device still waiting to be written down).
enum RecoveryNudge {
    static let banner = "Keep your recovery code somewhere safe. If every phone is lost, its 24 words bring your home back."
    static let rowLine = "Not kept yet"

    static func shows(_ status: DeviceStatus?) -> Bool {
        guard let status else { return false }
        return status.hasRecoveryCode == false || status.recoveryWaiting == true
    }
}

/// The recovery words changed (the core's `recoveryWordsChanged`, until `recoveryChangeSeen()`; why, in
/// `recoveryWordsChange`): whether Today has shown its one line.
enum RecoveryWordsChanged {
    /// The day Today first showed the line: it shows that day, then not again (Settings keeps saying it).
    static var shownOnTodayDay: String? {
        get { UserDefaults.standard.string(forKey: "recovery.changeShownOnTodayDay") }
        set { UserDefaults.standard.set(newValue, forKey: "recovery.changeShownOnTodayDay") }
    }

    /// The person has seen it: the core forgets the change, and the notice goes everywhere.
    @MainActor
    static func seen(_ store: HomeStore) async {
        try? await store.read { try await $0.recoveryChangeSeen() }
        shownOnTodayDay = nil
        await store.refresh()
    }
}
