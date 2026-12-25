import AppKit
import UserNotifications

// Reminders on a Mac (docs/app.md section 13): the first time a to-do gets a day, wherever that happens
// (New to-do, a repeating one, Edit, a page's To-do about Biscuit, an event's Add a to-do before this), after it's
// added, the app's own word first, "Homefellow can remind you the morning something is due." with Turn on reminders
// and Not now; Turn on reminders brings macOS's own permission alert; Not now asks again a week later, at the next
// to-do with a day. The iPhone's word is a small sheet (Reminders.swift's RemindersAsk, UIKit only); on a Mac it's
// the Mac's own alert, over the window.

@MainActor
enum MacRemindersAsk {
    static let words = "Homefellow can remind you the morning something is due."
    static let notNowKey = "reminders.notNowUntil"

    /// Whether to ask now: macOS hasn't been asked, and Not now wasn't said in the last week.
    static func shouldAsk(status: UNAuthorizationStatus, notNowUntil: Date?, now: Date = .now) -> Bool {
        guard status == .notDetermined else { return false }
        if let notNowUntil, notNowUntil > now { return false }
        return true
    }

    /// When Not now stops holding the question back: a week on.
    static func notNowUntil(from now: Date = .now) -> Date { now.addingTimeInterval(7 * 86_400) }

    static func askIfNotAsked(_ store: HomeStore) async {
        guard NSClassFromString("XCTestCase") == nil else { return }
        let status = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
        guard shouldAsk(status: status, notNowUntil: UserDefaults.standard.object(forKey: notNowKey) as? Date) else { return }
        // Asked as the sheet that added the to-do closes: a moment for it to go.
        try? await Task.sleep(for: .milliseconds(450))
        let alert = NSAlert()
        alert.messageText = words
        alert.addButton(withTitle: "Turn on reminders")
        alert.addButton(withTitle: "Not now")
        let answer: NSApplication.ModalResponse
        if let window = NSApp.keyWindow ?? NSApp.mainWindow {
            answer = await alert.beginSheetModal(for: window)
        } else {
            answer = alert.runModal()
        }
        if answer == .alertFirstButtonReturn {
            await store.reminders.askIfNotAsked()
        } else {
            UserDefaults.standard.set(notNowUntil(), forKey: notNowKey)
        }
    }
}

/// Keeping reminders right while the app is open but not in front (docs/app.md section 13; the iPhone's background
/// refresh): every quarter of an hour or so, as macOS allows, the Mac catches up with the other devices, replans the
/// reminders and tells of a reward reached. A Mac app that has been quit runs nothing: what was scheduled still comes,
/// but isn't replanned until it's opened again.
@MainActor
enum MacBackgroundReplan {
    private static var scheduler: NSBackgroundActivityScheduler?

    static func start(_ store: HomeStore) {
        guard scheduler == nil, NSClassFromString("XCTestCase") == nil else { return }
        let s = NSBackgroundActivityScheduler(identifier: AppStorage.namespace + ".replan")
        s.repeats = true
        s.interval = 15 * 60
        s.tolerance = 5 * 60
        s.qualityOfService = .utility
        s.schedule { [weak store] done in
            Task { @MainActor in
                if let store, store.phase == .member {
                    await store.syncNow()
                    await store.reminders.replan()
                    await RewardsTold.look(store)
                }
                done(.finished)
            }
        }
        scheduler = s
    }
}
