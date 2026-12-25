import AppKit
import SwiftUI

// docs/app.md section 21 on a Mac, in setup's window (the painting in its column, the page beside it): a Mac that
// was removed (the night painting with its windows dark; Join again with an invite, See what's here with a way back,
// and Remove the Riveras from this Mac in plain red, asked first); a Mac restored from a backup (I have an invite,
// Recover with 24 words, Start fresh, asked first); and a household that can't be opened (Try again; Start fresh,
// asked first), in the iPhone's words.

struct MacRemovedView: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    @State private var mode: Mode = .removed
    @State private var askingToForget = false
    @State private var failure: String?

    private enum Mode { case removed, joining }
    private var household: String { store.household?.name ?? "the household" }

    var body: some View {
        if store.isReadOnly {
            // See what's here: the household's pages to read, with the way back above them.
            VStack(spacing: 0) {
                HStack(spacing: MacSpace.s) {
                    // The iPhone's line above its tab bar: "This iPhone was removed." with Back.
                    Text(MacRemovedWords.lookingThrough)
                        .macText(.body).foregroundStyle(MacPalette.ink2)
                    Spacer()
                    Button("Back") { store.isReadOnly = false }.buttonStyle(.macPush)
                }
                .padding(.horizontal, MacSpace.l)
                .padding(.vertical, MacSpace.xs)
                .background(MacPalette.sheet)
                .overlay(alignment: .bottom) { MacHairline() }
                MacShellView(store: store, router: router)
            }
        } else if mode == .joining {
            MacJoinView(store: store, router: router, model: .shared, back: { mode = .removed })
        } else {
            MacSetupWindow(dark: true) {
                MacSetupPage(back: nil, title: "This Mac was removed from \(SetupWords.midSentence(household)).",
                             line: "What's on it stays. Nothing new will arrive.") {
                    // The quiet way on, on a card as every setup page's choices are.
                    MacRowsCard {
                        MacOptionRow("See what's here", symbol: "eye") { store.isReadOnly = true }
                    }
                } strip: {
                    if let failure { MacSetupLine(text: failure) }
                    // The way back in is the sun; the way out for good is red and set apart at the far end of the
                    // same row, whole on one line.
                    MacSetupStripRow {
                        Button("Join again with an invite") { mode = .joining }.buttonStyle(.macPrimary).keyboardShortcut(.defaultAction)
                    } apart: {
                        forgetButton
                    }
                }
            }
            .confirmationDialog("Remove everything about \(SetupWords.midSentence(household)) from this Mac?", isPresented: $askingToForget, titleVisibility: .visible) {
                Button("Remove", role: .destructive) { Task { await forget() } }
                Button("Cancel", role: .cancel) {}
            }
            .onChange(of: router.pendingInviteURL) { _, url in
                // An invite link opened here goes straight to joining.
                guard let url, let link = InviteLink(url) else { return }
                router.pendingInviteURL = nil
                MacSetupModel.shared.open(invite: link)
                mode = .joining
            }
        }
    }

    private var forgetButton: some View {
        Button("Remove \(SetupWords.midSentence(household)) from this Mac…", role: .destructive) { askingToForget = true }
            .buttonStyle(.macDestructive)
            .lineLimit(1)
            .fixedSize()
    }

    private func forget() async {
        do { try await MacSetupModel.forget(store: store) } catch { failure = "That didn't work. Try again." }
    }
}

/// The removed Mac's words, as the iPhone's with the Mac named.
enum MacRemovedWords {
    /// Above the household's pages while a removed Mac's household is looked through.
    static let lookingThrough = "This Mac was removed."
}

struct MacRestoredView: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    @State private var mode: Mode = .restored
    @State private var askingToStartFresh = false
    @State private var failure: String?

    private enum Mode { case restored, joining, recovering }

    var body: some View {
        switch mode {
        case .joining:
            MacJoinView(store: store, router: router, model: .shared, back: { mode = .restored })
        case .recovering:
            MacRecoverView(store: store, model: .shared, back: { mode = .restored })
        case .restored:
            MacSetupWindow {
                MacSetupPage(back: nil, title: "This Mac was restored from a backup.",
                             line: "What unlocks your home stays on each phone and isn't kept in backups. Join again with an invite, or use your recovery code.") {
                    MacRowsCard {
                        MacOptionRow("Recover with 24 words", symbol: "key") { mode = .recovering }
                    }
                } strip: {
                    if let failure { MacSetupLine(text: failure) }
                    MacSetupStripRow {
                        Button("I have an invite") { mode = .joining }.buttonStyle(.macPrimary).keyboardShortcut(.defaultAction)
                    } apart: {
                        Button("Start fresh…", role: .destructive) { askingToStartFresh = true }
                            .buttonStyle(.macDestructive)
                            .lineLimit(1)
                            .fixedSize()
                    }
                }
            }
            .confirmationDialog(MacAskFirst.startFresh, isPresented: $askingToStartFresh, titleVisibility: .visible) {
                Button("Start fresh", role: .destructive) { Task { await startFresh() } }
                Button("Cancel", role: .cancel) {}
            } message: {
                Text(MacAskFirst.startFreshWhy)
            }
            .onChange(of: router.pendingInviteURL) { _, url in
                guard let url, let link = InviteLink(url) else { return }
                router.pendingInviteURL = nil
                MacSetupModel.shared.open(invite: link)
                mode = .joining
            }
        }
    }

    private func startFresh() async {
        do { try await MacSetupModel.forget(store: store) } catch { failure = "That didn't work. Try again." }
    }
}

struct MacFailedView: View {
    let reason: OpeningFailure
    let store: HomeStore
    @State private var askingToReset = false

    var body: some View {
        let words = reason.words(device: "Mac")
        MacSetupWindow {
            MacSetupPage(back: nil, title: words.heading, line: words.line) {
                EmptyView()
            } strip: {
                MacSetupStripRow {
                    Button("Try again") { Task { await store.reopenIfFailed() } }.buttonStyle(.macPrimary).keyboardShortcut(.defaultAction)
                } apart: {
                    if reason.offersReset {
                        Button(reason == .incomplete ? "Finish reset…" : "Start fresh…", role: .destructive) { askingToReset = true }
                            .buttonStyle(.macDestructive)
                            .lineLimit(1)
                            .fixedSize()
                    }
                }
            }
        }
        .confirmationDialog("Reset Homefellow on this Mac?", isPresented: $askingToReset, titleVisibility: .visible) {
            Button("Reset local copy", role: .destructive) { Task { await store.resetLocalHouseholdAfterFailure(reason) } }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("This removes the local copy, including unsent changes and this app’s photo frame copies. You can rejoin with an invite or use your 24 words. Nothing on your family’s other devices is deleted.")
        }
    }
}
