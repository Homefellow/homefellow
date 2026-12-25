import Foundation
import SwiftUI
#if canImport(UIKit)
import UIKit
#endif
import UserNotifications

// docs/app.md section 13: a reminder is the iPhone's own notification, scheduled ahead of time so it comes with no
// signal. The core works out the plan (crates/core `notification_plan`); this replaces the scheduled set from it
// after every change, cancelling what the plan says to cancel. Permission is asked the first time a to-do gets a
// day, after it's added; never in setup.

@MainActor
final class Reminders: NSObject, UNUserNotificationCenterDelegate {
    weak var store: HomeStore?
    private let preview: Bool
    private var planning = false
    private var requested = false
    private let center = UNUserNotificationCenter.current()
    private static let category = AppleChannel.current.isolated ? AppStorage.namespace + ".todo" : "org.homefellow.todo"
    private static let repeatingCategory = category + ".repeating"

    /// Whether reminders are on (Settings, "Reminders").
    var isOn: Bool {
        get { UserDefaults.standard.object(forKey: "reminders.on") as? Bool ?? true }
        set { UserDefaults.standard.set(newValue, forKey: "reminders.on"); Task { await replan() } }
    }

    /// The morning hour and minute, 8:00 am unless changed in Settings ("Each morning at").
    var morning: (hour: Int, minute: Int) {
        get {
            let d = UserDefaults.standard
            return (d.object(forKey: "reminders.hour") as? Int ?? 8, d.object(forKey: "reminders.minute") as? Int ?? 0)
        }
        set {
            UserDefaults.standard.set(newValue.hour, forKey: "reminders.hour")
            UserDefaults.standard.set(newValue.minute, forKey: "reminders.minute")
            Task { await replan() }
        }
    }

    init(preview: Bool) {
        self.preview = preview
        super.init()
        guard !preview else { return }
        center.delegate = self
        let done = UNNotificationAction(identifier: "done", title: "Done")
        let skip = UNNotificationAction(identifier: "skip", title: "Skip this time")
        center.setNotificationCategories([
            UNNotificationCategory(identifier: Self.category, actions: [done], intentIdentifiers: []),
            UNNotificationCategory(identifier: Self.repeatingCategory, actions: [done, skip], intentIdentifiers: []),
        ])
    }

    /// What iOS says: nil when it hasn't been asked yet (Settings says so under its switch, which is
    /// Homefellow's own and on from the start).
    func allowed() async -> Bool? {
        guard !preview else { return true }
        switch await center.notificationSettings().authorizationStatus {
        case .notDetermined: return nil
        case .authorized, .provisional: return true
        #if os(iOS)
        case .ephemeral: return true
        #endif
        default: return false
        }
    }

    /// Asks the system for permission, once: call after the first to-do with a day has been added.
    func askIfNotAsked() async {
        guard !preview else { return }
        let settings = await center.notificationSettings()
        guard settings.authorizationStatus == .notDetermined else { return }
        #if canImport(UIKit)
        // A word from the app first, so the system's question doesn't come from nowhere. Not now asks again in a
        // week, at the next to-do with a day.
        if let until = UserDefaults.standard.object(forKey: "reminders.notNowUntil") as? Date, until > .now { return }
        switch await RemindersAsk.ask() {
        case true?: break
        case false?:
            UserDefaults.standard.set(Date.now.addingTimeInterval(7 * 86_400), forKey: "reminders.notNowUntil")
            return
        case nil: return  // Nowhere to show it just now: asked at the next to-do with a day.
        }
        #endif
        _ = try? await center.requestAuthorization(options: [.alert, .sound, .badge])
        await replan()
    }

    /// Replaces the scheduled reminders with the core's plan from now.
    func accessChanged() {
        guard !preview else { return }
        center.removeAllPendingNotificationRequests()
        center.removeAllDeliveredNotifications()
        store?.reminderWarning = nil
    }

    static func accepts(_ revision: String?, status: DeviceStatus?) -> Bool {
        guard let revision, !revision.isEmpty, let status, status.state == .member,
              status.person != nil, !status.onFamilyScreen else { return false }
        return revision == status.accessRevision
    }

    private func accepts(_ revision: String?) async -> Bool {
        guard let store else { return false }
        if store.phase == .opening { await store.refresh() }
        return Self.accepts(revision, status: store.status)
    }

    /// Avoid overlapping notification-center writes. A newer reading that
    /// arrives while adding requests gets a complete pass of its own.
    func replan() async {
        guard !preview else { return }
        if planning { requested = true; return }
        planning = true
        defer { planning = false }
        repeat {
            requested = false
            await installPlan()
        } while requested
    }

    private func installPlan() async {
        guard let store else { return }
        // A phone removed, or restored without its keys, keeps none of the household's reminders.
        if store.phase == .removed || store.phase == .needsInvite || store.status?.onFamilyScreen == true {
            accessChanged()
            return
        }
        guard store.phase == .member, store.me != nil else { return }
        let access = store.accessGeneration
        guard let revision = store.status?.accessRevision, !revision.isEmpty else { return }
        let granted = await allowed()
        guard access == store.accessGeneration else { return }
        guard granted == true, isOn else {
            center.removeAllPendingNotificationRequests()
            store.reminderWarning = nil
            return
        }
        let zone = store.zone
        let (hour, minute) = morning
        do {
            let plan = try await store.read { try await $0.notificationPlan(now: WallTime(.now, in: zone), hour: hour, minute: minute) }
            let pending = await center.pendingNotificationRequests()
            guard access == store.accessGeneration, !requested else { return }
            let wanted = try plan.schedule.map { try Self.request($0, access: revision) }
            let keep = Set(wanted.map(\.identifier))
            let retired = pending.filter { Self.isReminder($0) && !keep.contains($0.identifier) }
            center.removePendingNotificationRequests(withIdentifiers: plan.cancel + retired.map(\.identifier))
            for request in wanted where !pending.contains(where: { Self.matches(request, $0) }) {
                guard access == store.accessGeneration, !requested else { return }
                try await center.add(request)
                if access != store.accessGeneration {
                    center.removePendingNotificationRequests(withIdentifiers: [request.identifier])
                    return
                }
            }
            // An accepted add can evict another request at the platform limit.
            let installed = await center.pendingNotificationRequests()
            guard await allowed() == true, Self.installed(wanted, cancel: plan.cancel, pending: installed) else {
                throw InstallationError.unconfirmed
            }
            guard access == store.accessGeneration, !requested, isOn, morning == (hour, minute) else { return }
            try await store.read { try await $0.notificationsScheduled(plan) }
            if access == store.accessGeneration { store.reminderWarning = nil }
        } catch {
            guard access == store.accessGeneration, !requested, isOn else { return }
            store.reminderWarning = "Some reminders may be missing or out of date. Homefellow will check again when you open it."
        }
    }

    private enum InstallationError: Error { case unconfirmed }

    /// Resolve a skipped or repeated hour in the household calendar once.
    /// An absolute Gregorian trigger follows that instant even when travelling.
    static func request(_ n: PlannedNotification, access: String) throws -> UNNotificationRequest {
        guard let zone = TimeZone(identifier: n.timeZone) else { throw InstallationError.unconfirmed }
        let content = UNMutableNotificationContent()
        content.title = n.title
        content.body = body(n)
        content.categoryIdentifier = n.repeats ? repeatingCategory : category
        var fields = n.review.fields
        fields["todo"] = n.todo
        fields["access"] = access
        content.userInfo = fields
        content.threadIdentifier = AppleChannel.current.scheme
        let when = Day.utc.dateComponents([.calendar, .timeZone, .year, .month, .day, .hour, .minute], from: n.at.date(in: zone))
        let trigger = UNCalendarNotificationTrigger(dateMatching: when, repeats: false)
        return UNNotificationRequest(identifier: n.id, content: content, trigger: trigger)
    }

    private static func isReminder(_ request: UNNotificationRequest) -> Bool {
        [category, repeatingCategory].contains(request.content.categoryIdentifier)
    }

    private static func matches(_ wanted: UNNotificationRequest, _ actual: UNNotificationRequest) -> Bool {
        let a = wanted.content, b = actual.content
        guard wanted.identifier == actual.identifier, a.categoryIdentifier == b.categoryIdentifier,
              a.title == b.title, a.body == b.body, a.threadIdentifier == b.threadIdentifier,
              let fields = a.userInfo as? [String: String], fields == b.userInfo as? [String: String],
              let expected = wanted.trigger as? UNCalendarNotificationTrigger,
              let found = actual.trigger as? UNCalendarNotificationTrigger, !found.repeats else { return false }
        return expected.dateComponents == found.dateComponents
    }

    static func installed(_ wanted: [UNNotificationRequest], cancel: [String], pending: [UNNotificationRequest]) -> Bool {
        let actual = pending.filter { isReminder($0) }
        return actual.count == wanted.count && !pending.contains { cancel.contains($0.identifier) }
            && wanted.allSatisfy { request in actual.contains { matches(request, $0) } }
    }

    /// "Due today", "Due March 31", or for a repeating one "Due this week".
    static func body(_ n: PlannedNotification) -> String {
        if n.repeats { return "Due this week" }
        if n.due == n.at.day { return "Due today" }
        return "Due " + Wording.monthDay(n.due)
    }

    // MARK: Actions on a reminder

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        let action = response.actionIdentifier
        let info = response.notification.request.content.userInfo
        let revision = info["access"] as? String
        let opens = info["opens"] as? String
        let chores = info["chores"] as? Bool
        let todo = info["todo"] as? String
        let review = ReminderReview(fields: info)
        await handle(action, revision: revision, opens: opens, chores: chores, todo: todo, review: review)
    }

    private func handle(_ action: String, revision: String?, opens: String?, chores: Bool?,
                        todo: String?, review: ReminderReview?) async {
        guard await accepts(revision), let store else { return }
        if opens == "phones" {
            NotificationCenter.default.post(name: .openPhones, object: nil)
            return
        }
        // "Nora reached movie night": opens Chores at Saving for.
        if chores == true {
            if store.choresEnabled { NotificationCenter.default.post(name: .openChores, object: nil) }
            return
        }
        guard let todo, let review, isOn, await allowed() == true,
              Self.accepts(revision, status: store.status) else { return }
        let day = store.today
        do {
            switch action {
            case "done": try await store.change { try await $0.tick(todo, on: day, reminder: review) }
            case "skip": try await store.change { try await $0.skip(todo, on: day, reminder: review) }
            case UNNotificationDefaultActionIdentifier:
                _ = try await store.read { try await $0.todo(todo, today: day, reminder: review) }
                NotificationCenter.default.post(name: .openTodo, object: todo)
            default: break
            }
        } catch {
            await replan()
        }
    }

    private func canPresent(_ revision: String?, todo: RowID?, review: ReminderReview?) async -> Bool {
        guard await accepts(revision), let store else { return false }
        guard let todo else { return true }
        guard isOn, let review else { return false }
        let day = store.today
        return (try? await store.read { try await $0.todo(todo, today: day, reminder: review) }) != nil
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        let info = notification.request.content.userInfo
        let show = await canPresent(info["access"] as? String, todo: info["todo"] as? String, review: ReminderReview(fields: info))
        return show ? [.banner, .list] : []
    }
}

extension Notification.Name {
    /// A reminder was tapped: open its to-do (`object` is the to-do's id).
    static let openTodo = Notification.Name("org.homefellow.openTodo")
    /// A reward-reached notification was tapped: open Chores at Saving for.
    static let openChores = Notification.Name("org.homefellow.openChores")
}

#if canImport(UIKit)
/// "Homefellow can remind you the morning something is due.", in the app's own small sheet, before the system's
/// question: Turn on reminders goes on to it; Not now doesn't.
@MainActor
enum RemindersAsk {
    /// Yes, Not now, or nil when it couldn't be shown.
    static func ask() async -> Bool? {
        // It's asked as the sheet that added the to-do closes: a sheet on its way out can't show another, so this
        // waits for it to go.
        for _ in 0..<30 {
            guard let top = topController(), top.isBeingDismissed || top.transitionCoordinator != nil else { break }
            try? await Task.sleep(for: .milliseconds(100))
        }
        guard let top = topController(), !top.isBeingDismissed else { return nil }
        return await withCheckedContinuation { (done: CheckedContinuation<Bool?, Never>) in
            let once = Once()
            let host = UIHostingController(rootView: AnyView(EmptyView()))
            let answer: (Bool) -> Void = { yes in
                guard once.claim() else { return }
                host.dismiss(animated: true) { done.resume(returning: yes) }
            }
            host.rootView = AnyView(RemindersAskView(answer: answer))
            if let sheet = host.sheetPresentationController {
                sheet.detents = [.custom { _ in 230 }, .medium()]
                sheet.prefersGrabberVisible = true
            }
            host.presentationController?.delegate = DismissWatcher.shared
            DismissWatcher.shared.onDismiss = { answer(false) }
            top.present(host, animated: true)
            // Refused (something else came up first): nothing waits on an answer that can't come.
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(1))
                if host.presentingViewController == nil, once.claim() { done.resume(returning: nil) }
            }
        }
    }

    @MainActor private final class Once {
        private var done = false
        func claim() -> Bool { if done { return false }; done = true; return true }
    }

    private static func topController() -> UIViewController? {
        let window = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows).first { $0.isKeyWindow }
        var top = window?.rootViewController
        while let next = top?.presentedViewController { top = next }
        return top
    }
}

/// Swiping the sheet away counts as Not now.
private final class DismissWatcher: NSObject, UIAdaptivePresentationControllerDelegate {
    @MainActor static let shared = DismissWatcher()
    var onDismiss: (@MainActor () -> Void)?
    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
        MainActor.assumeIsolated { onDismiss?() }
    }
}

private struct RemindersAskView: View {
    let answer: (Bool) -> Void
    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            Text("Homefellow can remind you the morning something is due.").hfText(.lead).foregroundStyle(Palette.ink)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: Space.s)
            Button("Turn on reminders") { answer(true) }.buttonStyle(.main)
            Button("Not now") { answer(false) }.borderedCapsule().frame(maxWidth: .infinity)
        }
        .sideMargins()
        .padding(.top, Space.l)
        .padding(.bottom, Space.s)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Palette.sheet.ignoresSafeArea())
    }
}
#endif
