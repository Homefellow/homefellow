import SwiftUI
import UIKit

// Whether this device is a family screen, and the screen's places for the harness.

enum ScreenMode {
    /// Remembered on this iPad from "Make this a family screen" on setup's first screen until it has joined.
    static let becomingKey = "screen.becoming"

    /// Whether this device shows the family screen rather than the tabs: its own family-screen setting is on (a
    /// shared device's is, unless a grown-up turned it off; a person's iPad, if they turned it on), or it's on its
    /// way to being one (its first run). Debug builds also become one with `-HFScreen YES`.
    ///
    /// Only an iPad shows it (tablets and frames only); an iPhone whose setting was turned on, or that
    /// a grown-up made the household's, keeps the app.
    @MainActor static func isOn(_ store: HomeStore) -> Bool {
        if store.phase == .removed || store.phase == .needsInvite { return false }
        if shows(role: store.status?.role, familyScreen: store.status?.familyScreen, idiom: UIDevice.current.userInterfaceIdiom) { return true }
        if store.phase == .notSetUp, UserDefaults.standard.bool(forKey: becomingKey) { return true }
        #if DEBUG
        if debugSwitch { return true }
        #endif
        return false
    }

    /// Whether someone's own device of this kind may be a family screen: an iPad, never a phone.
    static func canBeOne(idiom: UIUserInterfaceIdiom) -> Bool { idiom == .pad }

    /// Whether a device with this role and family-screen setting shows the family screen: a shared one, or one whose
    /// setting is on, and only on an iPad. A shared iPhone never does.
    static func shows(role: String?, familyScreen: Bool?, idiom: UIUserInterfaceIdiom) -> Bool {
        guard canBeOne(idiom: idiom) else { return false }
        return role == "shared" || familyScreen == true
    }

    /// Whether another device, by the kind the core says it is (`device_type` in `devices`), can never be a family
    /// screen, so its page offers neither the Family screen switch nor "Shared by the household" (
    /// tablets and frames only). A `phone` or `computer` can't; a `tablet`, a `frame`, and one that never said
    /// (`unknown`, or nil from an older core) may, as the core allows.
    static func neverAScreen(deviceType: String?) -> Bool {
        deviceType == "phone" || deviceType == "computer"
    }

    /// Debug builds: a phone's household looked at as its screen (`-HFScreen YES`, or `-HFPlace screen` /
    /// `screen-*` for the demo videos), for the harness.
    static var debugSwitch: Bool {
        #if DEBUG
        let d = UserDefaults.standard
        if d.bool(forKey: "HFScreen") { return true }
        guard let place = d.string(forKey: "HFPlace") else { return false }
        return place == "screen" || place.hasPrefix("screen-")
        #else
        false
        #endif
    }
}

/// The family screen's scenes, by name (`-HFPlace screen-chores`; `-HFPlace screen` is the screen as it opens), for
/// the harness's shots. Each opens once the household has been read.
enum ScreenPlaces: PlaceArea {
    static let names = ["screen", "screen-today", "screen-filter", "screen-week", "screen-month", "screen-add-event", "screen-day", "screen-chores", "screen-ticked", "screen-reward",
                        "screen-lists", "screen-listen", "screen-type", "screen-who", "screen-code", "screen-give",
                        "screen-rest", "screen-night", "screen-dimmed", "screen-first", "screen-joining", "screen-help"]

    static func open(_ name: String, router: Router) -> Bool {
        guard names.contains(name) else { return false }
        #if DEBUG
        PlaceMark.opening += 1
        Task { @MainActor in
            defer { PlaceMark.opening -= 1 }
            let model = ScreenModel.shared
            for _ in 0..<200 where !model.loaded { try? await Task.sleep(for: .milliseconds(100)) }
            let s = model.snapshot
            switch name {
            case "screen-filter":
                if let kid = s.children.first { model.tapFace(kid.id); model.toast = nil }
            case "screen-week": model.go(.week)
            case "screen-month": model.go(.month)
            case "screen-add-event": model.go(.month); try? await Task.sleep(for: .milliseconds(300)); model.sheet = .addEvent(model.today)
            case "screen-day": model.go(.week); try? await Task.sleep(for: .milliseconds(300)); model.sheet = .day(model.today)
            case "screen-chores": model.go(.chores)
            case "screen-ticked":
                model.go(.chores)
                if let c = s.chores.first(where: { !$0.done }) { model.tapChore(c) }
            case "screen-reward":
                model.go(.chores)
                // The first child's chores, ticked until their goal is reached.
                if let kid = s.children.first {
                    for c in s.chores(of: kid.id) where !c.done {
                        model.tapChore(c)
                        try? await Task.sleep(for: .milliseconds(400))
                        if model.reward != nil { break }
                    }
                }
                try? await Task.sleep(for: .milliseconds(2600))
            case "screen-lists": model.go(.lists)
            case "screen-listen":
                model.go(.lists)
                if let l = model.list { model.sheet = .listen(l) }
                try? await Task.sleep(for: .seconds(4))
            case "screen-type":
                model.go(.lists)
                if let l = model.list { model.sheet = .type(l) }
            case "screen-who":
                if let t = s.todos.first { model.sheet = .who(t.id) }
            case "screen-code":
                model.go(.chores)
                if let c = s.chores.first { model.sheet = .code(.untick(chore: c.chore, child: c.child, entry: c.entry)) }
            case "screen-give":
                model.go(.chores)
                if let g = s.goals.first(where: { $0.child != nil }) { model.sheet = .code(.give(goal: g.id, revision: g.editRevision)) }
            case "screen-rest": model.restNow()
            case "screen-night": model.restNow(night: true)
            case "screen-dimmed":
                model.times.nightFrom = DayMinute(0); model.times.nightTo = DayMinute(23, 59); model.touched()
            case "screen-first": ScreenJoin.shared.lookAt(.waiting)
            case "screen-joining": ScreenJoin.shared.lookAt(.joining)
            case "screen-help": ScreenJoin.shared.lookAt(.help)
            default: break
            }
            // Settled before the shot: the toast's and the tiles' moments over.
            try? await Task.sleep(for: .milliseconds(900))
        }
        #endif
        return true
    }
}
