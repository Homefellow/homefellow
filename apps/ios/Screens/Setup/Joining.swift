import UIKit

// What joining, recovering, answering "Which one are you?" and forgetting a household do with the core and with
// setup's own state, apart from their screens so they can be checked. In each, setup begins only once a household
// exists, and the phone keeps "Which one are you?" as its step until it's answered.

enum Joining {
    /// Joins with the invite alone; the household comes in, and the phone waits on "Which one are you?".
    @MainActor
    static func join(store: HomeStore, invite: String) async throws {
        // The device's own word ("iPhone"): the core renames it "Jo's iPhone" once it's said whose it is.
        _ = try await store.read { try await $0.join(invite: invite, deviceName: UIDevice.current.model, deviceType: PlatformDevice.coreDeviceType) }
        SetupLocal.reset(store)
        SetupDraft.clear()
        JoinedNotices.reset()
        RecoveryMade.reset()
        Recovered.isOn = false
        store.beginSetup()
        store.setupStep = JoinStep.which.rawValue
    }

    /// Recovers with the 24 words alone; then the same question as joining.
    @MainActor
    static func recover(store: HomeStore, mailbox: String, words: String) async throws {
        _ = try await store.read { try await $0.recover(mailbox: mailbox, words: words, deviceName: UIDevice.current.model, deviceType: PlatformDevice.coreDeviceType) }
        recovered(store: store)
    }

    /// After recovering (with the words or the kept key): setup carries on at "Which one are you?".
    @MainActor
    static func recovered(store: HomeStore) {
        SetupLocal.reset(store)
        SetupDraft.clear()
        JoinedNotices.reset()
        RecoveryMade.reset()
        Recovered.isOn = true
        store.beginSetup()
        store.setupStep = JoinStep.which.rawValue
    }

    /// "Which one are you?": someone already here, or someone new by name (a name already here is that person).
    /// Returns the person.
    @MainActor
    static func answer(store: HomeStore, person: RowID?, name: String?, change: Bool = false) async throws -> RowID {
        let kind = UIDevice.current.model
        let done = try await store.read { try await $0.setDevicePerson(person, newName: name, change: change, deviceKind: kind) }
        return done.id
    }

    /// Deletes this phone's copy of the household (a removed or restored phone): back to before there's a household.
    @MainActor
    static func forget(store: HomeStore) async throws {
        await Waking.shared.unregister()
        _ = try await store.read { try await $0.forgetHousehold() }
        SetupLocal.reset(store)
        SetupDraft.clear()
        JoinedNotices.reset()
        RecoveryMade.reset()
        store.finishSetup()
        SetupModel.shared.startOver()
        await store.refresh()
    }
}
