import SwiftUI

// The app launches into the right place for its state (docs/app.md, "The screens, in the order a family meets
// them"): no household yet, setup's first screen with its two ways in; set up, Today. A phone restored from a
// backup, or removed, gets its own full screen (section 21).

struct RootView: View {
    /// A state to show in place of this phone's own: debug builds only (`router.lookAs`).
    private var lookAs: Phase? {
        #if DEBUG
        router.lookAs
        #else
        nil
        #endif
    }

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// "Make this a family screen" was tapped on setup's first screen (ScreenMode).
    @SwiftUI.AppStorage(ScreenMode.becomingKey) private var becomingScreen = false
    /// The launch still stays over the tabs until Today's first read has landed, so Today's first frame already
    /// holds everything it will show (no card popping in a frame late, no "Nothing needs you" flash): only on a
    /// launch, never after setup's own ending.
    #if DEBUG
    @State private var launchHeld = !LaunchOptions.current.preparePreview
    #else
    @State private var launchHeld = true
    #endif

    var body: some View {
        ZStack {
            // A place may show another state to look at it (debug builds only): `router.lookAs`.
            let phase = lookAs ?? store.phase
            // A family screen: its own first run, then the screen, never the tabs (Screens/Screen).
            if ScreenMode.isOn(store) || (becomingScreen && store.phase == .notSetUp) {
                if phase == .opening {
                    LaunchStill()
                        .zIndex(1)
                        .transition(launchTransition)
                } else if phase == .notSetUp || phase.isRecovering || ScreenJoin.shared.stage != .done {
                    ScreenFirstRun()
                        .transition(.opacity)
                } else {
                    ScreenRoot()
                        .id(store.accessGeneration)
                        .transition(.opacity)
                }
            } else
            // Setup stays up until it says it's finished, even once the household exists; one view, so setup's
            // own state carries through the household coming to be.
            if Self.showsSetup(phase: phase, setupUnderway: store.setupUnderway, personNeeded: store.status?.personNeeded == true, lookingAs: lookAs != nil) {
                SetupFlow()
                    .transition(.opacity)
            } else {
                switch phase {
                case .opening:
                    // The launch still (below), held until Today is ready.
                    Color.clear
                case .notSetUp, .recovering:
                    SetupFlow()
                        .transition(.opacity)
                case .needsInvite:
                    RestoredScreen()
                        .transition(.opacity)
                case .removed:
                    RemovedScreen()
                        .transition(.opacity)
                case .member:
                    MainTabs()
                        .id(store.accessGeneration)
                        .accessibilityHidden(launchHeld)
                        .transition(.opacity)
                case .failed(let why):
                    CantOpenScreen(why: why)
                        .transition(.opacity)
                }
                if phase == .opening || (phase == .member && launchHeld) {
                    // Exact match to UILaunchScreen (cream crane on night blue), then dissolves calmly into Today.
                    LaunchStill()
                        .zIndex(1)
                        .transition(launchTransition)
                }
            }
            #if DEBUG
            if LaunchOptions.current.place == "gallery" { Gallery() }
            #endif
        }
        // A change of state settles smoothly (0.52 s); Reduce Motion uses a 0.2 s cross-fade.
        .animation(Motion.or(Motion.settle(0.52), reduce: reduceMotion), value: store.phase)
        .animation(Motion.or(Motion.settle(0.52), reduce: reduceMotion), value: launchHeld)
        .task(id: store.phase) {
            switch store.phase {
            case .opening: return
            case .member:
                guard launchHeld else { return }
                // Today's first read (TodayModel), or at most a moment: never a launch held on a slow read.
                for _ in 0..<LaunchHold.polls {
                    guard LaunchHold.waits(for: router, todayLoaded: TodayModel.shared.loaded) else { break }
                    do { try await Task.sleep(for: .milliseconds(50)) } catch { return }
                }
                launchHeld = false
            default:
                launchHeld = false
            }
        }
        // The status bar's ink, light over the navy launch still and the paintings (App/StatusBarInk.swift).
        .background { StatusBarInkHost().frame(width: 0, height: 0).accessibilityHidden(true) }
        .onChange(of: launchShowing, initial: true) { _, showing in StatusBarInk.shared.launch = showing }
    }

    /// The launch still is on screen.
    private var launchShowing: Bool {
        let phase = lookAs ?? store.phase
        if ScreenMode.isOn(store) || (becomingScreen && store.phase == .notSetUp) { return phase == .opening }
        if Self.showsSetup(phase: phase, setupUnderway: store.setupUnderway, personNeeded: store.status?.personNeeded == true, lookingAs: lookAs != nil) { return false }
        return phase == .opening || (phase == .member && launchHeld)
    }

    private var launchTransition: AnyTransition {
        if reduceMotion {
            return .opacity
        }
        return .asymmetric(
            insertion: .identity,
            removal: .opacity.combined(with: .scale(scale: 1.04))
        )
    }

    /// Whether the phone is in setup: no household yet, a recovery under way, setup not yet finished, or joined (or
    /// recovered) with "Which one are you?" still to answer. The last holds even if setup was marked finished: the
    /// core refuses every save until it's answered, so the tabs would be a dead end.
    static func showsSetup(phase: Phase, setupUnderway: Bool, personNeeded: Bool, lookingAs: Bool) -> Bool {
        if phase == .notSetUp || phase.isRecovering { return true }
        guard phase == .member, !lookingAs else { return false }
        return setupUnderway || personNeeded
    }
}

/// The launch screen, held while the household opens: the cream origami crane centered at the exact
/// `120×68 pt` coordinate of `UILaunchScreen` (`LaunchCrane`) on night blue, with a soft warm glow blooming
/// quietly underneath.
struct LaunchStill: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var glowVisible = false

    var body: some View {
        ZStack {
            Palette.night.ignoresSafeArea()
            RadialGradient(
                colors: [
                    Color(red: 0.949, green: 0.651, blue: 0.353).opacity(glowVisible ? 0.22 : 0.0),
                    Color.clear,
                ],
                center: .center,
                startRadius: 8,
                endRadius: 200
            )
            .ignoresSafeArea()
            CraneMark(width: 120, color: Palette.cream)
        }
        .onAppear {
            guard !reduceMotion else { return }
            withAnimation(.easeOut(duration: 0.65)) {
                glowVisible = true
            }
        }
        .accessibilityHidden(true)
    }
}

/// Offer a reset only for local storage and Keychain failures.
struct CantOpenScreen: View {
    let why: OpeningFailure
    @Environment(HomeStore.self) private var store
    @State private var askingToReset = false

    var body: some View {
        let words = why.words(device: UIDevice.current.model)
        VStack(alignment: .leading, spacing: Space.m) {
            Text(words.heading).hfText(.title).foregroundStyle(Palette.ink)
            Text(words.line).hfText(.body).foregroundStyle(Palette.ink2)
            Spacer().frame(height: Space.s)
            Button("Try again") {
                Task { await store.reopenIfFailed() }
            }
            .buttonStyle(.main)
            .accessibilityHint("Checks whether this \(UIDevice.current.model) can open your home.")
            if why.offersReset {
                Button(why == .incomplete ? "Finish reset" : "Start fresh", role: .destructive) { askingToReset = true }
                    .plainWords()
                    .frame(maxWidth: .infinity)
            }
        }
        .sideMargins()
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .sheetBackground()
        .confirmationDialog(
            "Reset Homefellow on this \(UIDevice.current.model)?",
            isPresented: $askingToReset,
            titleVisibility: .visible
        ) {
            Button("Reset local copy", role: .destructive) {
                Task { await store.resetLocalHouseholdAfterFailure(why) }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("This removes the local copy, including unsent changes and this app’s photo frame copies. You can rejoin with an invite or use your 24 words. Nothing on your family’s other devices is deleted.")
        }
    }
}

/// How long the launch still waits for Today's first read at most: 40 looks, 50 ms apart (2 s).
enum LaunchHold {
    static let polls = 40

    /// A direct destination can arrive while the household is opening. An off-screen tab may never load.
    @MainActor static func waits(for router: Router, todayLoaded: Bool) -> Bool {
        !todayLoaded && router.place == .today && router.todayPath.isEmpty && router.sheet == nil
    }
}
