import AppKit
import SwiftUI

// Where this Mac stands with its copy of the household (formats section 14; CopyStateViews.swift on the iPhone):
// waiting for another device's copy ("Waiting for another device in your home", with Carry on without it after a
// minute, another device held next to it, or a backup), carried on with a gap ("Some changes from before
// November 3 may be missing"), or filled (nothing said). An ordinary wait: ink 2, never red.

/// The whole wait, where "Which one are you?" would be empty, and in a sheet from Settings' "What this means".
struct MacWaitingForCopyView: View {
    let store: HomeStore
    @State private var near = MacNearReceiving()
    @State private var holding = false
    @State private var carrying = false
    @State private var failure: String?
    /// As a setup page's own words rather than a sheet's: there the moment stands where every page's head does.
    @Environment(\.macPanelOnSetupPage) private var onPage

    /// The household's people, each in their ring.
    private var people: [EntitySummary] { Array(store.lists.people.filter { $0.livesHere != false }.prefix(6)) }

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            if holding {
                MacNearReceivePanel(near: near, store: store, refill: true) { _ in holding = false; near.stop(); Task { await store.refresh() } }
                if !near.isBusy {
                    Button("Back") { near.stop(); holding = false }.buttonStyle(.macPush)
                }
            } else if case .waiting = CopyStateLine.of(store.status) {
                MacPanelTitle(NearWords.waiting)
                MacPanelLine(NearWords.waitingLine)
                if store.status?.copyTooLarge == true {
                    Text(NearWords.tooLarge).macText(.body).foregroundStyle(MacPalette.ink).fixedSize(horizontal: false, vertical: true)
                }
                if let n = store.status?.copiesRefused, n >= 3 {
                    Text(NearWords.copiesRefused(n)).macText(.small).foregroundStyle(MacPalette.ink2)
                }
                TimelineView(.periodic(from: .now, by: 5)) { t in
                    if case .waiting(let since) = CopyStateLine.of(store.status), CopyStateLine.offersCarryOn(since: since, now: t.date) {
                        VStack(alignment: .leading, spacing: MacSpace.xs) {
                            Button(NearWords.carryOn) { Task { await carryOn() } }.buttonStyle(.macPrimary).disabled(carrying)
                            Text(NearWords.carryOnLine).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                        }
                        .padding(.top, MacSpace.s)
                    }
                }
                if let failure { MacSetupLine(text: failure) }
                if !AppleChannel.current.isolated {
                    Button(NearWords.holdAnother) { holding = true; near.start(store: store) }
                        .buttonStyle(.macTextLink).macText(.item).foregroundStyle(MacPalette.ink).underline()
                        .padding(.top, MacSpace.s)
                }
                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    Text(NearWords.orABackup).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                    MacBringInBackup(store: store)
                }
                .padding(.top, MacSpace.s)
            } else if onPage {
                // The copy came, on a setup page: said where every page says its name, with the family's faces in
                // their rings under it as "Hi, Jo." stands them.
                MacPanelTitle(NearWords.upToDate)
                MacFlowLayout(spacing: 0) {
                    ForEach(people) { p in
                        MacSetupFace(name: p.name) {
                            MacAvatarView(store: store, id: p.id, name: p.name, picture: p.picture, ring: MacPalette.person(p.colour),
                                          size: MacMeetFamilyView.portrait, symbol: nil)
                        }
                    }
                }
                .padding(.leading, -MacSetupFaceLayout.overhang)
                .padding(.top, MacSpace.s)
                .accessibilityHidden(true)
                if case .gap(let before) = CopyStateLine.of(store.status) {
                    Text(CopyStateLine.gapWords(before)).macText(.small).foregroundStyle(MacPalette.ink2)
                }
            } else {
                // The copy came (from another device, or the one held next to this): said in the middle of the sheet,
                // a calm moment, with the family's faces in a row under it (each in their ring, with their name), not
                // a title alone at the top of a blank pane.
                VStack(spacing: MacSpace.l) {
                    MacPanelTitle(NearWords.upToDate)
                        .multilineTextAlignment(.center)
                    HStack(alignment: .top, spacing: MacSpace.l) {
                        ForEach(people) { p in
                            VStack(spacing: MacSpace.xs) {
                                MacAvatarView(store: store, id: p.id, name: p.name, picture: p.picture, ring: MacPalette.person(p.colour), size: 72)
                                Text(p.name).macText(.item).foregroundStyle(MacPalette.ink)
                            }
                        }
                    }
                    .accessibilityHidden(true)
                    if case .gap(let before) = CopyStateLine.of(store.status) {
                        Text(CopyStateLine.gapWords(before)).macText(.small).foregroundStyle(MacPalette.ink2)
                            .multilineTextAlignment(.center)
                    }
                }
                .frame(maxWidth: .infinity)
                // The page's scrolling middle gives no height of its own: the moment takes the height in sight (less
                // the page's own padding), so it sits in the pane's middle.
                .containerRelativeFrame(.vertical, alignment: .center) { length, _ in max(0, length - MacSpace.xl) }
            }
        }
        // Collect now and then while waiting: another device's copy comes in through keeping in step.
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
        } catch {
            failure = MacWords.failure(error)
        }
    }
}

/// The copy state, the two-Nells question and the recovery words' change, as one compact block: at the top of
/// Settings, and (`onToday`) once on Today.
struct MacCopyStateBanner: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    var onToday = false
    @State private var showing = false
    @State private var twinAnswered = false
    @State private var showsWordsChanged = false

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            switch CopyStateLine.of(store.status) {
            case .waiting:
                Text(NearWords.waiting).macText(.item).foregroundStyle(MacPalette.ink)
                Button("What this means") { showing = true }.buttonStyle(.macTextLink).macText(.small).foregroundStyle(MacPalette.ink).underline()
            case .gap(let before):
                Text(CopyStateLine.gapWords(before)).macText(.body).foregroundStyle(MacPalette.ink2)
            case .none:
                EmptyView()
            }
            if !twinAnswered, let twin = AddedBeforeCopy.twin(in: store.lists.people.map(\.name)) {
                Text(NearWords.twoOf(twin)).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                HStack(spacing: MacSpace.s) {
                    Button(NearWords.samePerson) { Task { await merge(twin) } }.buttonStyle(.macPush)
                    Button(NearWords.differentPeople) { AddedBeforeCopy.name = nil; twinAnswered = true }.buttonStyle(.macPush)
                }
            }
            if showsWordsChanged {
                Text(NearWords.wordsChanged(store.status?.recoveryWordsChange)).macText(.body).foregroundStyle(MacPalette.ink2)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .onAppear { noteWordsChanged() }
        .onChange(of: store.status?.recoveryWordsChanged) { _, _ in noteWordsChanged() }
        .sheet(isPresented: $showing) {
            // Something to read: its Done (Return) and its × (Escape) close it.
            VStack(alignment: .leading, spacing: 0) {
                MacSheetScroll {
                    MacWaitingForCopyView(store: store)
                        .padding(.horizontal, MacModal.margin)
                        .padding(.top, MacModal.closeInset + 2)
                        .padding(.bottom, MacModal.bottom)
                        // Its first words stand beside the close, never under it.
                        .padding(.trailing, MacModal.closeSide)
                }
                MacSheetFoot(done: "Done") { showing = false }
            }
            .overlay(alignment: .topTrailing) {
                MacModalClose(escapes: true) { showing = false }
                    .padding(.top, MacModal.closeInset)
                    .padding(.trailing, MacModal.closeInset)
            }
            .macModal(width: 520, height: 540)
        }
    }

    /// Whether there's anything to say at all.
    static func hasSomething(_ store: HomeStore, onToday: Bool) -> Bool {
        CopyStateLine.of(store.status) != .none || AddedBeforeCopy.twin(in: store.lists.people.map(\.name)) != nil
            || (onToday && store.status?.recoveryWordsChanged == true)
    }

    /// "They're the same person": the one this Mac added merges into the one that came with the household, with Undo.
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
            router.showToast(refusal.words(for: .saving) ?? "That didn't work. Try again.")
        } catch {
            router.showToast("That didn't work. Try again.")
        }
    }

    /// Once on Today (the day it first shows); Settings, Recovery code keeps saying it until Got it.
    private func noteWordsChanged() {
        guard onToday, store.status?.recoveryWordsChanged == true else { showsWordsChanged = false; return }
        let today = "\(store.today)"
        if RecoveryWordsChanged.shownOnTodayDay == nil { RecoveryWordsChanged.shownOnTodayDay = today }
        showsWordsChanged = RecoveryWordsChanged.shownOnTodayDay == today
    }
}

/// "Bring photos from another device": this Mac's code, so one of the family's devices held next to it sends the
/// photos it lacks (a refill side by side).
struct MacBringPhotosSheet: View {
    let store: HomeStore
    let done: () -> Void
    @State private var near = MacNearReceiving()

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            MacNearReceivePanel(near: near, store: store, refill: true) { _ in near.stop(); Task { await store.refresh() }; done() }
                .padding(.horizontal, MacModal.margin)
                .padding(.top, MacModal.closeInset + 2)
                .padding(.bottom, MacModal.bottom)
            MacSheetFoot(cancel: { near.stop(); done() }) { nil }
        }
        .overlay(alignment: .topTrailing) {
            MacModalClose { near.stop(); done() }
                .padding(.top, MacModal.closeInset)
                .padding(.trailing, MacModal.closeInset)
        }
        .macModal(width: 480)
        .onAppear { near.start(store: store) }
        .onDisappear { near.stop() }
    }
}
