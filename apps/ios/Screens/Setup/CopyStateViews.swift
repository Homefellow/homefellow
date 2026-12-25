import SwiftUI

// Where this phone stands with its copy of the household (formats section 14): waiting for another device's copy
// ("Waiting for another device in your home", with "Carry on without it" after a while, or another phone held next
// to it), carried on with a gap ("Some changes from before November 3 may be missing"), or filled (nothing said).

/// The whole-screen wait, on a phone that joined by a link whose copy had gone, or that fell too far behind.
struct WaitingForCopyView: View {
    #if DEBUG
    static var offersHoldForWalks = false
    #endif
    @Environment(HomeStore.self) private var store
    @State private var near = NearReceiving()
    @State private var holding = false
    @State private var carrying = false
    @State private var failure: String?

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            if holding {
                NearReceivePanel(near: near, refill: true) { _ in holding = false; Task { await store.refresh() } }
                if case .working = near.state {} else if case .arrived = near.state {} else {
                    SkipButton("Back") { near.stop(); holding = false }
                }
            } else if case .waiting = CopyStateLine.of(store.status) {} else {
                // The copy came (from another phone, or the one held next to this): said, and done.
                Text(NearWords.upToDate).hfText(.display).foregroundStyle(Palette.ink)
                    .fixedSize(horizontal: false, vertical: true).accessibilityAddTraits(.isHeader)
                CopyGapLine()
                #if DEBUG
                // A place to walk a refill side by side on a phone that isn't behind (a copy is a union).
                if WaitingForCopyView.offersHoldForWalks, !AppleChannel.current.isolated {
                    Button(NearWords.holdAnother) { holding = true; near.start(store: store) }.plainWords().padding(.top, Space.s)
                }
                #endif
            }
            if !holding, case .waiting = CopyStateLine.of(store.status) {
                Text(NearWords.waiting).hfText(.display).foregroundStyle(Palette.ink)
                    .fixedSize(horizontal: false, vertical: true).accessibilityAddTraits(.isHeader)
                Text(NearWords.waitingLine).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                ProgressView().tint(Palette.ink).padding(.vertical, Space.s)
                if store.status?.copyTooLarge == true {
                    Text(NearWords.tooLarge).hfText(.body).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                }
                if let n = store.status?.copiesRefused, n >= 3 {
                    Text(NearWords.copiesRefused(n)).hfText(.small).foregroundStyle(Palette.ink2)
                }
                TimelineView(.periodic(from: .now, by: 5)) { t in
                    if case .waiting(let since) = CopyStateLine.of(store.status), CopyStateLine.offersCarryOn(since: since, now: t.date) {
                        VStack(alignment: .leading, spacing: Space.xs) {
                            Button(NearWords.carryOn) { Task { await carryOn() } }.buttonStyle(.main).disabled(carrying)
                            Text(NearWords.carryOnLine).hfText(.small).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                        }
                        .padding(.top, Space.s)
                    }
                }
                if let failure { FailedLine(text: failure) }
                if !AppleChannel.current.isolated {
                    Button(NearWords.holdAnother) { holding = true; near.start(store: store) }.plainWords().padding(.top, Space.s)
                }
                // A household whose only phone this is has nobody to wait for: a backup brings in what's missing.
                VStack(alignment: .leading, spacing: Space.xxs) {
                    Text(NearWords.orABackup).hfText(.small).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                    BringInBackup()
                }
                .padding(.top, Space.s)
            }
        }
        // Collect now and then while waiting: another phone's copy comes in through keeping in step.
        .task {
            while !Task.isCancelled {
                await store.syncNow()
                try? await Task.sleep(for: .seconds(10))
            }
        }
        .onDisappear { near.stop() }
    }

    private func carryOn() async {
        carrying = true
        defer { carrying = false }
        do {
            _ = try await store.read { try await $0.carryOnWithoutCopy() }
            await store.noteChanged()
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving) ?? "That didn't work. Try again."
        } catch {
            failure = "That didn't work. Try again."
        }
    }
}

/// The one line for a phone that carried on with a gap (Settings, and Today's to place).
struct CopyGapLine: View {
    @Environment(HomeStore.self) private var store

    var body: some View {
        if case .gap(let before) = CopyStateLine.of(store.status) {
            Text(CopyStateLine.gapWords(before)).hfText(.small).foregroundStyle(Palette.ink2)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// A phone that belongs and is waiting for a copy, or carried on with a gap, as one compact block: for Settings'
/// top, and for Today's What needs you (FOR TODAY: put `CopyStateBanner()` at the top of What needs you).
struct CopyStateBanner: View {
    @Environment(HomeStore.self) private var store
    @State private var showing = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            copyState
            if !twinAnswered, let twin = AddedBeforeCopy.twin(in: store.lists.people.map(\.name)) {
                Text(NearWords.twoOf(twin)).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                HStack(spacing: Space.s) {
                    Button(NearWords.samePerson) { Task { await merge(twin) } }.borderedCapsule()
                    Button(NearWords.differentPeople) { AddedBeforeCopy.name = nil; twinAnswered = true }.borderedCapsule()
                }
            }
            if showsWordsChanged {
                // Once on Today; Settings, Recovery keeps saying it until it's seen there.
                Text(NearWords.wordsChanged(store.status?.recoveryWordsChange)).hfText(.body).foregroundStyle(Palette.ink2)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .onAppear { noteWordsChanged() }
        .onChange(of: store.status?.recoveryWordsChanged) { _, _ in noteWordsChanged() }
    }

    @Environment(Router.self) private var router
    @State private var twinAnswered = false

    /// "They're the same person": the one this phone added merges into the one that came with the household, with
    /// Undo.
    private func merge(_ name: String) async {
        guard let mine = store.me,
              let theirs = AddedBeforeCopy.other(in: store.lists.people.map { ($0.id, $0.name) }, me: mine, name: name) else { return }
        do {
            try await store.mergePeople(mine, into: theirs, message: NearWords.merged(name)) {
                AddedBeforeCopy.name = name
            }
            AddedBeforeCopy.name = nil
        } catch is CancellationError {
            return
        } catch let refusal as CoreRefusal {
            router.show(refusal.words(for: .saving) ?? "That didn't work. Try again.")
        } catch {
            router.show("That didn't work. Try again.")
        }
    }

    /// On Today: the copy state, and once, the line that the recovery words changed.
    var onToday = false
    @State private var showsWordsChanged = false

    private func noteWordsChanged() {
        guard onToday, store.status?.recoveryWordsChanged == true else { showsWordsChanged = false; return }
        let today = "\(store.today)"
        if RecoveryWordsChanged.shownOnTodayDay == nil { RecoveryWordsChanged.shownOnTodayDay = today }
        showsWordsChanged = RecoveryWordsChanged.shownOnTodayDay == today
    }

    @ViewBuilder
    private var copyState: some View {
        switch CopyStateLine.of(store.status) {
        case .waiting:
            VStack(alignment: .leading, spacing: Space.xxs) {
                Text(NearWords.waiting).hfText(.item).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                Button("What this means") { showing = true }.plainWords()
            }
            .sheet(isPresented: $showing) { WaitingForCopySheet() }
        case .gap(let before):
            Text(CopyStateLine.gapWords(before)).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
        case .none:
            EmptyView()
        }
    }
}

/// The wait as a sheet (from Settings' "What this means", or a place).
struct WaitingForCopySheet: View {
    var body: some View {
        SetupPage { WaitingForCopyView().setupCard() }
            .presentationDragIndicator(.visible)
    }
}
