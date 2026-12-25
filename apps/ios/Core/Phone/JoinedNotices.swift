import Foundation
import UserNotifications

// docs/app.md section 7: "On Sam's phone, a notification: 'Jo's iPhone joined the Riveras.' Tapping it opens
// Settings' Phones and iPads." A phone counts as joined once it has said whose it is (its name is then "Jo's
// iPhone"), so this works from the devices list after a round of keeping in step, not from the `joined` event,
// which comes before the new phone has a name. The first look on a phone only records what's there, so the phone
// that joined is never told about the ones before it. It never asks for permission itself: in front it's the
// frame's quiet note; in the background a notification, if reminders were already allowed.

@MainActor
final class JoinedNotices {
    private static let key = "joined.announced"
    private let preview: Bool

    init(preview: Bool) { self.preview = preview }

    /// Looks for phones that joined since the last look; says so for each.
    func check(_ store: HomeStore) async {
        guard !preview, store.phase == .member, store.status?.onFamilyScreen != true, let devices = try? await store.read({ try await $0.devices() }) else { return }
        let named = devices.filter { !$0.thisDevice && $0.removedAt == nil && $0.person != nil }
        let ids = named.map(\.device)
        guard let seen = UserDefaults.standard.stringArray(forKey: Self.key) else {
            UserDefaults.standard.set(ids, forKey: Self.key)
            return
        }
        let new = named.filter { !seen.contains($0.device) }
        guard !new.isEmpty else { return }
        UserDefaults.standard.set(Array(Set(seen).union(ids)), forKey: Self.key)
        let access = store.accessGeneration
        for d in new {
            guard access == store.accessGeneration else { return }
            let text = Self.words(device: d.name, household: store.household?.name)
            if PlatformApp.isActive {
                store.joinedNotice = text
            } else {
                await post(text, store: store, access: access)
            }
        }
    }

    /// "Jo's iPhone joined the Riveras."
    static func words(device: String?, household: String?) -> String {
        let phone = device?.isEmpty == false ? device! : "A new phone"
        guard var home = household?.trimmingCharacters(in: .whitespaces), !home.isEmpty else { return "\(phone) joined your home." }
        if home.hasPrefix("The ") { home = "the " + home.dropFirst(4) }
        return "\(phone) joined \(home)."
    }

    /// A phone the invite sheet already said joined: the note doesn't say it again.
    static func markAnnounced(_ device: String) {
        var seen = UserDefaults.standard.stringArray(forKey: key) ?? []
        if !seen.contains(device) { seen.append(device) }
        UserDefaults.standard.set(seen, forKey: key)
    }

    /// Forgets which phones were announced: a household forgotten, or a new one joined.
    static func reset() { UserDefaults.standard.removeObject(forKey: key) }

    private func post(_ text: String, store: HomeStore, access: Int) async {
        let center = UNUserNotificationCenter.current()
        let settings = await center.notificationSettings()
        guard settings.authorizationStatus == .authorized || settings.authorizationStatus == .provisional else { return }
        guard access == store.accessGeneration else { return }
        let content = UNMutableNotificationContent()
        content.body = text
        content.userInfo = ["opens": "phones"]
        if let revision = store.status?.accessRevision { content.userInfo["access"] = revision }
        content.threadIdentifier = AppleChannel.current.scheme
        try? await center.add(UNNotificationRequest(identifier: "joined-\(UUID().uuidString)", content: content, trigger: nil))
    }
}

extension Notification.Name {
    /// A "joined" notification was tapped: open Settings on Phones and iPads.
    static let openPhones = Notification.Name("org.homefellow.openPhones")
}
