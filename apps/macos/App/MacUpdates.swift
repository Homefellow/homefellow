import AppKit
import Combine
import SwiftUI
#if canImport(Sparkle)
import Sparkle

// The Mac updating itself (Sparkle 2; docs/releases.md, "macOS Direct Distribution & Sparkle"). The app reads the
// appcast named by `SUFeedURL` and accepts only updates signed with the EdDSA key in `SUPublicEDKey` (both from
// Config/Homefellow.xcconfig through project.yml). A build with either empty (a local build, before the key is made)
// never starts the updater, so it never shows Sparkle's "updater failed to start" alert; "Check for Updates…" is
// then not offered.

@MainActor
final class MacUpdates: ObservableObject {
    static let shared = MacUpdates()

    /// The updater, or nil in a build with no feed or no public key.
    let controller: SPUStandardUpdaterController?
    @Published private(set) var canCheck = false

    private init() {
        guard Self.configured(Bundle.main.infoDictionary ?? [:]) else {
            controller = nil
            return
        }
        let controller = SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)
        self.controller = controller
        controller.updater.publisher(for: \.canCheckForUpdates).receive(on: DispatchQueue.main).assign(to: &$canCheck)
    }

    /// Whether this build names an https feed and a 32-byte EdDSA public key.
    nonisolated static func configured(_ info: [String: Any]) -> Bool {
        guard let feed = info["SUFeedURL"] as? String, feed.hasPrefix("https://"),
              let key = info["SUPublicEDKey"] as? String, let bytes = Data(base64Encoded: key), bytes.count == 32
        else { return false }
        return true
    }

    func checkForUpdates() {
        controller?.checkForUpdates(nil)
    }
}

/// "Check for Updates…" in the app menu, after "About Homefellow". Making it starts the updater.
struct MacUpdateCommands: Commands {
    var body: some Commands {
        CommandGroup(after: .appInfo) {
            MacCheckForUpdates(updates: MacUpdates.shared)
        }
    }
}

/// The menu item itself: a view, so it follows whether Sparkle can check right now.
private struct MacCheckForUpdates: View {
    @ObservedObject var updates: MacUpdates

    var body: some View {
        if updates.controller != nil {
            Button("Check for Updates…") { updates.checkForUpdates() }
                .disabled(!updates.canCheck)
        }
    }
}
#else
// Preview targets have no update feed or updater framework.
typealias MacUpdateCommands = EmptyCommands
#endif
