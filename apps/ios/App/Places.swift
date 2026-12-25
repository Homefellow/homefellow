import SwiftUI

// Places to look at: names the harness and screen-builders open a screen by (`-HFPlace today`, or a comma-separated
// list's one at a time in harness/app-shots.sh). Each area owns its places in its own Screens folder
// (Screens/<Area>/<Area>Places.swift, a `PlaceArea`); the router asks each area in turn. Adding a place never
// edits a file outside the area's folder.

/// One area's places.
@MainActor
protocol PlaceArea {
    /// The names this area opens: lower case, letters, digits and hyphens.
    static var names: [String] { get }
    /// Opens a place: picks the tab, pushes pages, presents a sheet, or (setup) sets `router.lookAs`. Returns
    /// false for a name that isn't this area's.
    static func open(_ name: String, router: Router) -> Bool
}

/// Every area's places, asked in this order. One per Screens folder.
@MainActor
let placeAreas: [PlaceArea.Type] = [SetupPlaces.self, TodayPlaces.self, HomePlaces.self, AskPlaces.self, SettingsPlaces.self, ScreenPlaces.self, ListsPlaces.self,
                                    ContactsPlaces.self, PhotosPlaces.self]

extension Router {
    /// Opens a place by its name; an unknown name opens Today. `gallery` is the design layer's (RootView).
    func go(to name: String) {
        for area in placeAreas where area.open(name, router: self) { return }
        place = .today
    }

    /// Every place's name, for the README and anyone listing them.
    static var placeNames: [String] { placeAreas.flatMap { area in area.names } + ["gallery"] }
}

#if DEBUG
/// Debug builds: tells the harness the asked-for place is on screen, by writing `place-shown` (holding the place's
/// name) in Application Support once the household is open, no area is still opening its place, and where the app
/// is (tab, pages, sheet) has held still for a second. A place that opens after a read counts itself in `opening`.
@MainActor
enum PlaceMark {
    /// Places still opening (an area adds one while it waits for a read, and takes it off once it has opened).
    static var opening = 0

    static func markShown(_ name: String, store: HomeStore, router: Router) async {
        func whereAt() -> String {
            "\(router.place)|\(router.sheet.map { String(describing: $0) } ?? "")|\(router.todayPath.count)|\(router.homePath.count)|\(String(describing: router.lookAs))"
        }
        var last = whereAt()
        var stillSince = Date.now
        for _ in 0..<300 {
            try? await Task.sleep(for: .milliseconds(100))
            let now = whereAt()
            if now != last || store.phase == .opening || opening > 0 { last = now; stillSince = .now; continue }
            guard Date.now.timeIntervalSince(stillSince) >= 1 else { continue }
            if let support = try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true) {
                try? Data(name.utf8).write(to: support.appendingPathComponent("place-shown"))
            }
            return
        }
    }
}
#endif
