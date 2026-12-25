import Observation
import SwiftUI
import UIKit

// Where setup is, from the first screen to Today, and what's been said on the way. It keeps the draft on the phone
// at every answer, starts the household at the turn to the week (one connection, then everything said goes in),
// and keeps setup on screen until its last step, though the phone already belongs by then.

@MainActor
@Observable
final class SetupModel: SetupProgress {
    /// The one setup: shared by setup's screens and the removed and restored phones' way back in.
    static let shared = SetupModel()

    var stage: SetupStage
    /// What's been said, kept on the phone at every change.
    var draft: SetupDraft {
        didSet { if draft != oldValue { draft.save() } }
    }
    /// "Welcome back." above the question, once, when setup was opened again mid-way.
    var welcomeBack: Bool
    /// Starting the household at the turn to the week.
    var starting = false
    /// Why starting didn't work, in a line at the button.
    var startFailure: String?
    /// An invite opened from a link before setup's own screen asked for one.
    var openedInvite: String?

    init() {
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

    /// Back to the first screen, forgetting what was said (Back on the household's beat).
    func startOver() {
        SetupDraft.clear()
        draft = SetupDraft()
        welcomeBack = false
        stage = .start
    }

    // MARK: The turn to the week

    /// Starts the household and puts in everyone and everything on the page, then turns to the week. Setup stays
    /// on screen (`store.beginSetup()`) though the phone belongs from the first step.
    func turnToWeek(store: HomeStore, router: Router) async {
        guard !starting else { return }
        starting = true
        startFailure = nil
        defer {
            starting = false
            if startFailure != nil && !store.setupUnderway { draft.beat = .whoElse }
        }
        do {
            try await SetupApply.run(draft, store: store, mailbox: LaunchOptions.current.mailbox) { [weak self] applied in
                self?.draft.applied = applied
            }
            SetupLocal.order = draft.appliedOrder
            SetupDraft.clear()
            Haptics.success()
            stage = .week
            store.setupStep = "week:calendars"
        } catch let refusal as CoreRefusal {
            await Self.leaveNothingBehind(store)
            startFailure = SetupApply.startFailure(refusal)
        } catch {
            await Self.leaveNothingBehind(store)
            startFailure = SetupApply.needsConnection
        }
    }

    /// Setup's last step is done and Today is there: a 0.6 s cross-fade, or after the week's own ending (the sky
    /// turned to the household's hour, the day's words in, as Today has them) a short one, Today taking over what's
    /// already on screen.
    func finish(store: HomeStore, router: Router, reduceMotion: Bool, afterEnding: Bool = false) {
        SetupLocal.begin(store)
        router.place = .today
        joinResume = nil
        withAnimation(reduceMotion ? Motion.reduced : .easeInOut(duration: afterEnding ? 0.3 : 0.6)) {
            router.lookAs = nil  // a debug place's state, if one was showing
            store.finishSetup()
        }
        stage = .start
    }

    /// Where joining picks up after the phone was let in (it may have been let in from a restored or removed
    /// phone's screen, or before the app was closed).
    var joinResume: JoinStep?

    /// The stage to show for a phone that belongs while setup is unfinished (the app was closed part-way), worked
    /// out before the first frame so the first screen never flashes. Only a phone with a household has a step.
    static func stage(for step: String?, phase: Phase, underway: Bool, personNeeded: Bool = false) -> SetupStage? {
        guard phase == .member else { return nil }
        guard underway || personNeeded else { return nil }
        return stage(for: step, personNeeded: personNeeded)
    }
}
