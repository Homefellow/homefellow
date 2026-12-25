import SwiftUI

// Setup, from the first screen to Today (docs/app.md sections 1 to 7, and "Recovering" in 21). Setup is the
// family's page being written, never a numbered installer: no step list, no "3 of 8", no progress dots. A link
// opened from Messages (homefellow://join?invite=…) goes straight to joining.

struct SetupFlow: View {
    @Environment(HomeStore.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var model = SetupModel.shared

    var body: some View {
        ZStack {
            if case .recovering = store.phase {
                RecoverScreen(model: model)
            } else {
                let stage = SetupModel.stage(for: store.setupStep, phase: store.phase, underway: store.setupUnderway,
                                             personNeeded: store.status?.personNeeded == true)
                    .flatMap { model.stage == .start ? $0 : nil } ?? model.stage
                switch stage {
                case .start, .meet, .week:
                    FirstSetupPages(stage: stage) {
                        SetupStart(model: model) { way in
                            switch way {
                            case .start: model.stage = .meet
                            case .invite: model.stage = .join
                            case .recover: model.stage = .recover
                            }
                        }
                    } meet: {
                        MeetFamilyScreen(model: model)
                    } week: {
                        WeekScreen(model: model)
                    }
                case .join:
                    JoinScreen(model: model, back: { model.stage = .start })
                case .recover:
                    RecoverScreen(model: model, back: { model.stage = .start })
                }
            }
        }
        .animation(reduceMotion ? Motion.reduced : Motion.pageTurns, value: model.stage)
        .onAppear {
            // The app was closed after the household came to be: back to the step setup was on.
            let personNeeded = store.status?.personNeeded == true
            if store.phase == .member, personNeeded || (store.setupUnderway && model.stage == .start) {
                model.restore(store.setupStep, personNeeded: personNeeded)
            }
        }
    }
}

/// The painting stays behind the arriving page. The week is ready beneath
/// it when the page leaves. Only the current page can accept input.
struct FirstSetupPages<Start: View, Meet: View, Week: View>: View {
    let stage: SetupStage
    @ViewBuilder var start: () -> Start
    @ViewBuilder var meet: () -> Meet
    @ViewBuilder var week: () -> Week
    @Environment(\.accessibilityReduceMotion) private var reduced

    var body: some View {
        ZStack {
            if stage == .start {
                start().transition(.asymmetric(insertion: .identity, removal: retire(
                    reduced ? .opacity : .opacity.animation(.linear(duration: 0.04).delay(0.78))
                )))
            }
            if stage == .week { week().transition(reduced ? .opacity : .identity) }
            if stage == .meet {
                meet()
                    .transition(.asymmetric(insertion: reduced ? .opacity : .move(edge: .bottom),
                                            removal: retire(reduced ? .opacity : .move(edge: .leading))))
                    .zIndex(1)
            }
        }
        .clipped()
        .animation(reduced ? Motion.reduced : Motion.pageTurns, value: stage)
    }

    private func retire(_ motion: AnyTransition) -> AnyTransition {
        motion.combined(with: .modifier(active: LeavingPage(leaving: true), identity: LeavingPage(leaving: false)))
    }

    private struct LeavingPage: ViewModifier {
        let leaving: Bool
        func body(content: Content) -> some View {
            content.allowsHitTesting(!leaving).accessibilityHidden(leaving)
        }
    }
}

extension SetupModel {
    /// A Homefellow link opened: an invite goes to joining, wherever setup was.
    func open(_ url: URL) {
        guard let link = InviteLink(url.absoluteString) else { return }
        openedInvite = link.url.absoluteString
        if stage != .join { stage = .join }
    }
}
