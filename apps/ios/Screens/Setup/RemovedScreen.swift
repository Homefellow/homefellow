import SwiftUI

// docs/app.md section 21, "A phone that was removed": full screen, the night painting with its windows dark (settled:
// the night painting dimmed), "This iPhone was removed from the Riveras." in Gloock, "What's on it stays. Nothing new
// will arrive.", Join again with an invite (sun), and See what's here, which opens the household's pages to read.
//
// "Remove the Riveras from this iPhone" (plain red) asks first, then deletes this phone's copy of the household
// (`forgetHousehold`): the app is back to before there's a household.

struct RemovedScreen: View {
    @Environment(HomeStore.self) private var store
    @State private var looking = false
    @State private var joining = false
    @State private var askingToForget = false
    @State private var forgetFailure: String?

    private var household: String { store.household?.name ?? "the household" }

    var body: some View {
        if joining {
            JoinScreen(model: .shared, back: { joining = false })
        } else if looking {
            // Read only (`store.isReadOnly`): + and every changing control are hidden, as on a child's device; the
            // core refuses any save a screen still reaches.
            MainTabs(readOnlyBack: {
                store.isReadOnly = false
                looking = false
            })
            .onAppear { store.isReadOnly = true }
        } else {
            SetupPage(lights: -1) {
                Text("This \(PlatformDevice.word) was removed from \(SetupWords.midSentence(household)).")
                    .hfText(.display).accessibilityAddTraits(.isHeader)
                Text("What's on it stays. Nothing new will arrive.").hfText(.body).foregroundStyle(Palette.ink2)
                Button("Join again with an invite") { joining = true }.buttonStyle(.main)
                Button("See what's here") { looking = true }.borderedCapsule().frame(maxWidth: .infinity)
                if let forgetFailure { Text(forgetFailure).hfText(.body) }
                Button("Remove \(SetupWords.midSentence(household)) from this \(PlatformDevice.word)", role: .destructive) {
                    askingToForget = true
                }.hfText(.item).foregroundStyle(Palette.error).frame(maxWidth: .infinity, minHeight: Space.tapTarget)
            }
            .confirmationDialog("Remove everything about \(SetupWords.midSentence(household)) from this \(PlatformDevice.word)?", isPresented: $askingToForget, titleVisibility: .visible) {
                Button("Remove", role: .destructive) { Task { await forget() } }
                Button("Cancel", role: .cancel) {}
            }
            // An invite link opened (App/Incoming.swift hands it to setup), this launch's included: joining, which takes it.
            .onChange(of: SetupModel.shared.openedInvite, initial: true) { _, opened in if opened != nil { joining = true } }
        }
    }

    /// Deletes this phone's copy of the household; the app is at "before there's a household".
    private func forget() async {
        do {
            try await Joining.forget(store: store)
        } catch {
            forgetFailure = "That didn't work. Try again."
        }
    }
}
