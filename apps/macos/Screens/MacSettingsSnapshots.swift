import AppKit
import SwiftUI

#if DEBUG
/// Settings' sheets for the walk-through (`-HFMacSnapshotExtras 1`): a shared device's page and a tablet's, This Mac,
/// the grown-ups' code, the time zones, How Ask works, and For testing.
@MainActor
enum MacSettingsSnapshots {
    static func capture(store: HomeStore, router: MacRouter, devices: [DeviceInfo], snapshot: (String, AnyView) async -> Void) async {
        if let dir = UserDefaults.standard.string(forKey: "HFMacSnapshotDir"), UserDefaults.standard.bool(forKey: "HFMacCaptureShieldCheck") {
            await shieldCheck(dir: URL(fileURLWithPath: dir, isDirectory: true))
        }
        for d in devices where d.removedAt == nil && !d.thisDevice {
            let kind = d.isHub ? "hub" : d.shared == true ? "shared" : d.adult ? "grown-up" : "child"
            await snapshot("sheet-device-\(kind)", AnyView(MacDeviceSettingsSheet(device: d, store: store, router: router)))
        }
        // The preview home lists no devices: a shared kitchen screen and a child's iPad, drawn from settings given here.
        let cals = [ScreenCalendar(calendar: "c1", name: "Family", colour: "#4A7BD0", sharedAs: "everything", chosen: nil, shownAs: "everything"),
                    ScreenCalendar(calendar: "c2", name: "Jo's work", colour: "#C0504D", sharedAs: "busy_only", chosen: nil, shownAs: "busy_only")]
        // Each was here today, as a family's devices are (their pages say when they were last here).
        var kitchen = DeviceInfo(device: "dk", thisDevice: false, name: "The kitchen screen", person: nil, adult: false, joinedAt: nil, removedAt: nil, lastEntryAt: Moment(.now).description)
        kitchen.shared = true
        kitchen.deviceType = "tablet"
        await snapshot("sheet-device-shared", AnyView(MacDeviceSettingsSheet(device: kitchen, store: store, router: router, given:
            DeviceSettings(device: "dk", shared: true, name: "The kitchen screen", familyScreen: true, chores: true, lists: true, todos: true,
                           restsAfter: 5, nightFrom: 21 * 60, nightTo: 6 * 60 + 30, codeSet: true, calendars: cals))))
        var ipad = DeviceInfo(device: "di", thisDevice: false, name: "Eli's iPad", person: store.lists.people.first { $0.kind == "child" }?.id,
                              adult: false, joinedAt: nil, removedAt: nil, lastEntryAt: Moment(.now).description)
        ipad.deviceType = "tablet"
        await snapshot("sheet-device-child-ipad", AnyView(MacDeviceSettingsSheet(device: ipad, store: store, router: router, given:
            DeviceSettings(device: "di", shared: false, name: "Eli's iPad", familyScreen: false, chores: true, lists: true, todos: true,
                           restsAfter: 5, nightFrom: 21 * 60, nightTo: 6 * 60 + 30, codeSet: false, calendars: cals))))
        var phone = DeviceInfo(device: "dp", thisDevice: false, name: "Jo's iPhone", person: nil, adult: true, joinedAt: nil, removedAt: nil, lastEntryAt: Moment(.now).description)
        phone.deviceType = "phone"
        await snapshot("sheet-device-phone", AnyView(MacDeviceSettingsSheet(device: phone, store: store, router: router, given:
            DeviceSettings(device: "dp", shared: false, name: "Jo's iPhone", familyScreen: false, chores: true, lists: true, todos: true,
                           restsAfter: 5, nightFrom: 21 * 60, nightTo: 6 * 60 + 30, codeSet: false, calendars: []))))
        await snapshot("sheet-this-mac", AnyView(MacThisMacSheet(store: store)))
        await snapshot("sheet-screen-code", AnyView(MacScreenCodeSheet { _ in }))
        await snapshot("sheet-time-zone", AnyView(MacTimeZoneSheet(store: store)))
        await snapshot("sheet-how-ask-works", AnyView(MacHowAskWorksSheet()))
        await snapshot("settings-for-testing", AnyView(
            Form { MacForTestingSection(store: store) }.formStyle(.grouped).frame(width: 620, height: 560)
        ))
    }

    /// Whether the recovery words' window really stays out of a screenshot on this Mac's macOS: a plain window and
    /// one with the words (shielded as the Recovery code page's), side by side, for `screencapture` to try while
    /// `shield-ready.txt` is in the folder.
    private static func shieldCheck(dir: URL) async {
        func open<V: View>(_ view: V, at x: CGFloat) -> NSWindow {
            let w = NSWindow(contentRect: NSRect(x: x, y: 200, width: 420, height: 360), styleMask: [.titled], backing: .buffered, defer: false)
            w.isReleasedWhenClosed = false
            w.contentView = NSHostingView(rootView: view.frame(width: 420, height: 360).background(MacPalette.sheet))
            w.orderFrontRegardless()
            return w
        }
        let words = ["apple", "brave", "cedar", "delta", "ember", "fable", "grove", "harbor", "ivory", "jolly", "kayak", "lemon",
                     "maple", "noble", "ocean", "pearl", "quilt", "raven", "sable", "tulip", "umber", "velvet", "willow", "yonder"]
        let plain = open(Text("Plain window: should show").macText(.title).foregroundStyle(MacPalette.ink), at: 60)
        let shielded = open(VStack { Text("Shielded window").macText(.title); MacRecoveryWordsGrid(words: words) }.macHiddenFromCapture(), at: 520)
        try? await Task.sleep(for: .seconds(1))
        try? "ready".write(to: dir.appendingPathComponent("shield-ready.txt"), atomically: true, encoding: .utf8)
        try? await Task.sleep(for: .seconds(15))
        plain.close()
        shielded.close()
    }
}
#endif
