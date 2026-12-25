import SwiftUI

// docs/app.md section 21, "A phone restored from a backup": on first opening, "This iPhone was restored from a
// backup." Offers joining with an invite, recovering with the 24 words (or iCloud Keychain when present), or
// starting fresh (`forgetHousehold`) so a restored device can never get stranded.

struct RestoredScreen: View {
    private enum Mode { case restored, joining, recovering }

    @Environment(HomeStore.self) private var store
    @State private var mode: Mode = .restored
    @State private var askingToStartFresh = false
    @State private var failure: String?

    var body: some View {
        switch mode {
        case .joining:
            JoinScreen(model: .shared, back: { mode = .restored })
        case .recovering:
            RecoverScreen(model: .shared, back: { mode = .restored })
        case .restored:
            restored
        }
    }

    private var restored: some View {
        SetupPage {
            Text("This \(PlatformDevice.word) was restored from a backup.")
                .hfText(.display).accessibilityAddTraits(.isHeader)
            Text("What unlocks your home stays on each phone and isn't kept in backups. Join again with an invite, or use your recovery code.")
                .hfText(.body).foregroundStyle(Palette.ink2)
            if let failure { Text(failure).hfText(.body) }
            Button("I have an invite") { mode = .joining }.buttonStyle(.main)
            Button("Recover with 24 words") { mode = .recovering }.borderedCapsule().frame(maxWidth: .infinity)
            Button("Start fresh", role: .destructive) { askingToStartFresh = true }
                .hfText(.item).foregroundStyle(Palette.error).frame(maxWidth: .infinity, minHeight: Space.tapTarget)
        }
        .confirmationDialog(
            "Start fresh on this \(UIDevice.current.model)?",
            isPresented: $askingToStartFresh,
            titleVisibility: .visible
        ) {
            Button("Start fresh", role: .destructive) { Task { await startFresh() } }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("This removes the local copy on this \(UIDevice.current.model). Nothing on your family's other devices is affected.")
        }
        // An invite link opened (App/Incoming.swift hands it to setup), this launch's included: joining, which takes it.
        .onChange(of: SetupModel.shared.openedInvite, initial: true) { _, opened in if opened != nil { mode = .joining } }
    }

    private func startFresh() async {
        do {
            try await Joining.forget(store: store)
        } catch {
            failure = "That didn't work. Try again."
        }
    }
}
