import SwiftUI

// For testing, hidden in Settings: seven taps on About's Version row show it (remembered on this phone only), with
// the frame meter's switch and its log to share, for a build installed from a link, which can't be given launch
// switches.

enum ForTesting {
    /// Where "shown" is remembered, on this phone only.
    static let unlockedKey = "testing.unlocked"
    /// Taps on the Version row that show the group.
    static let tapsToShow = 7
    /// Each tap must come this soon after the one before, so stray taps over a minute don't add up.
    static let tapsApart: TimeInterval = 1.5

    /// Whether a tap at `now`, after the run of taps in `earlier`, is the one that shows the group; and the run kept.
    static func tap(at now: Date, after earlier: [Date]) -> (shows: Bool, taps: [Date]) {
        let run = earlier.last.map { now.timeIntervalSince($0) <= tapsApart } == true ? earlier + [now] : [now]
        return run.count >= tapsToShow ? (true, []) : (false, run)
    }

    /// The frame meter's words for the screen showing: the tab, a page pushed on it, or a sheet over it.
    static func screenName(place: Place, pagesIn: Int, sheet: SheetRoute?) -> String {
        if let sheet {
            switch sheet {
            case .settings: return "Settings"
            case .event: return "An event"
            case .newEvent: return "New event"
            case .todo: return "A to-do"
            case .newTodo: return "New to-do"
            case .addToHome, .add, .catalog, .airFilter: return "Adding"
            case .calendars: return "Calendars"
            case .invite: return "Invite"
            case .waitingForCopy: return "Waiting for a copy"
            case .sharedCSV: return "Importing a shared file"
            case .sharedPhotos: return "Save to Photos"
            case .askAbout: return "Ask about"
            }
        }
        let tab = switch place {
        case .today: "Today"
        case .lists: "Lists"
        case .home: "Household"
        case .ask: "Ask"
        case .apps: "Apps"
        case .calendar: "Planner"
        case .chores: "Chores"
        case .contacts: "Address book"
        case .photos: "Photos"
        case .settings: "Settings"
        }
        switch pagesIn {
        case 0: return tab
        case 1: return "\(tab) › page"
        default: return "\(tab) › \(pagesIn) pages in"
        }
    }
}

/// Seven taps on the row it's put on (About's Version) show For testing.
struct ForTestingTaps: ViewModifier {
    @SwiftUI.AppStorage(ForTesting.unlockedKey) private var unlocked = false
    @State private var taps: [Date] = []

    func body(content: Content) -> some View {
        content
            .contentShape(Rectangle())
            .onTapGesture {
                let result = ForTesting.tap(at: .now, after: taps)
                taps = result.taps
                if result.shows, !unlocked {
                    withAnimation { unlocked = true }
                    Haptics.success()
                }
            }
    }
}

/// For testing: the frame meter's switch and its log. Shows nothing until unlocked.
struct ForTestingSection: View {
    @SwiftUI.AppStorage(ForTesting.unlockedKey) private var unlocked = false
    private var meter: FrameMeter { FrameMeter.shared }

    var body: some View {
        if unlocked {
            Section("For testing") {
                Toggle("Show the frame meter", isOn: Binding(get: { meter.isShown }, set: { meter.setShown($0) }))
                    .tint(Palette.ink)
                if let url = FrameMeter.logURL, FileManager.default.fileExists(atPath: url.path) {
                    ShareLink(item: url) {
                        Text("Share the frame log").foregroundStyle(Palette.ink)
                    }
                } else {
                    Text("Share the frame log").foregroundStyle(Palette.ink3)
                }
                AskTestingRows()
            }
            .listRowBackground(Palette.row)
        }
    }
}
