import AppKit
import Observation
import SwiftUI

// Where setup is on a Mac, from the first screen to Today, and what's been said on the way (the iPhone's
// SetupModel.swift, with the Mac's own photos and device name). It keeps the draft at every answer, starts the
// household at the turn to the week (one connection, then everything said goes in), and keeps setup in the window
// until its last step, though the Mac already belongs by then (`store.setupUnderway`).

@MainActor
@Observable
final class MacSetupModel: SetupProgress {
    /// The one setup, shared by the setup window and the removed and restored Macs' way back in.
    static let shared = MacSetupModel()

    var stage: SetupStage
    /// What's been said, kept on this Mac at every change.
    var draft: SetupDraft {
        didSet { if draft != oldValue, persists { draft.save() } }
    }
    /// "Welcome back." above the question, once, when setup was opened again mid-way.
    var welcomeBack: Bool
    /// Starting the household at the turn to the week.
    var starting = false
    /// Why starting didn't work, in a line at the button.
    var startFailure: String?
    /// An invite opened from a link before joining's own screen asked for one.
    var openedInvite: String?
    /// Where joining picks up after the Mac was let in.
    var joinResume: JoinStep?
    /// Photos that couldn't be saved at the turn: whose, and the file, with Try again on the week.
    var photosWaiting: [(id: RowID, name: String, file: String)] = []
    /// Kept on disk (false for the debug walk-throughs' drafts).
    @ObservationIgnored let persists: Bool

    init() {
        persists = true
        if let saved = SetupDraft.load(), saved.hasProgress {
            draft = saved
            welcomeBack = true
            stage = .meet
        } else {
            draft = SetupDraft()
            welcomeBack = false
            stage = .start
        }
    }

    /// A model for a debug walk-through: a stage and a draft, kept nowhere.
    init(stage: SetupStage, draft: SetupDraft = SetupDraft(), joinResume: JoinStep? = nil) {
        persists = false
        self.stage = stage
        self.draft = draft
        self.welcomeBack = false
        self.joinResume = joinResume
    }

    /// Back from the family's page: the first screen again, with everything said kept (the household's name shows
    /// in its field there, and Start a household returns to the page with everyone still in their rows).
    func backToStart() {
        stage = .start
    }

    /// Back to the first screen, forgetting what was said: for a Mac that gave its household up (`forget`).
    func startOver() {
        if persists { SetupDraft.clear() }
        draft = SetupDraft()
        welcomeBack = false
        stage = .start
    }

    /// A Homefellow link opened: an invite goes to joining, wherever setup was, and joins by itself.
    func open(invite: InviteLink) {
        openedInvite = invite.url.absoluteString
        if stage != .join { stage = .join }
    }

    // MARK: The turn to the week

    /// Starts the household and puts in everyone and everything on the page, then turns to the week.
    func turnToWeek(store: HomeStore) async {
        guard !starting else { return }
        starting = true
        startFailure = nil
        defer { starting = false }
        do {
            photosWaiting = try await SetupApply.run(draft, store: store, mailbox: SetupApply.mailbox) { [weak self] applied in
                self?.draft.applied = applied
            }
            // The order everyone stood in on the page, for the faces on the pages that follow.
            if persists { FamilyOrder.recorded = FamilyOrder.order(of: draft) }
            // A photo that couldn't be saved keeps its file until Try again; the rest of the draft goes.
            keepWaitingPhotos()
            if persists { SetupDraft.clear() }
            stage = .week
            store.setupStep = "week:connect"
        } catch {
            await Self.leaveNothingBehind(store)
            startFailure = SetupApply.startFailure(error)
        }
    }

    /// Try again for a photo that wasn't saved.
    func retryPhoto(_ id: RowID, store: HomeStore) async {
        guard let w = photosWaiting.first(where: { $0.id == id }) else { return }
        let url = Self.waitingFolder.appendingPathComponent(w.file)
        guard let image = NSImage(contentsOf: url) else { photosWaiting.removeAll { $0.id == id }; return }
        if (try? await store.setPhoto(image, for: id)) != nil {
            try? FileManager.default.removeItem(at: url)
            photosWaiting.removeAll { $0.id == id }
        }
    }

    private static var waitingFolder: URL { AppStorage.setupPhotosWaiting }

    private func keepWaitingPhotos() {
        guard !photosWaiting.isEmpty else { return }
        try? FileManager.default.createDirectory(at: Self.waitingFolder, withIntermediateDirectories: true)
        for w in photosWaiting {
            try? FileManager.default.moveItem(at: SetupDraft.photoFolder.appendingPathComponent(w.file), to: Self.waitingFolder.appendingPathComponent(w.file))
        }
    }

    /// Setup's last step is done: the window turns to Today at once, in one quick fade, and its first-day card's
    /// week starts. Nothing is waited for (the launch window is never held over a place that follows setup).
    func finish(store: HomeStore, router: MacRouter) {
        if persists { FirstDay.begin(today: store.today) }
        router.section = .today
        joinResume = nil
        withAnimation(.easeOut(duration: MacSetupView.turn)) { store.finishSetup() }
        stage = .start
    }

    // MARK: After joining or recovering

    /// Joined with an invite: the household comes in, and the Mac waits on "Which one are you?".
    static func joined(store: HomeStore) {
        // A household begun on this Mac and left for an invite isn't kept.
        SetupDraft.clear()
        RecoveryMade.reset()
        Recovered.isOn = false
        store.beginSetup()
        store.setupStep = JoinStep.which.rawValue
    }

    /// Recovered (with the words or the kept key): setup carries on at "Which one are you?".
    static func recovered(store: HomeStore) {
        SetupDraft.clear()
        RecoveryMade.reset()
        Recovered.isOn = true
        store.beginSetup()
        store.setupStep = JoinStep.which.rawValue
    }

    /// Deletes this Mac's copy of the household (a removed or restored Mac): back to before there's a household.
    static func forget(store: HomeStore) async throws {
        await Waking.shared.unregister()
        _ = try await store.read { try await $0.forgetHousehold() }
        FirstDay.forget()
        FamilyOrder.forget()
        RecoveryMade.reset()
        store.finishSetup()
        shared.startOver()
        await store.refresh()
    }
}
