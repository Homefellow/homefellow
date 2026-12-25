import Foundation
import Observation
import SwiftUI

// Home's second lines and its other lists, from the core's Home lists in one read: a row's second line ("2019
// Honda CR-V", "Carrier, in the basement", "Biscuit's vet and groomer"), who lives elsewhere, and No longer here
// (the same on every phone). Home, search and the provider picker all read them here. Plain functions over
// `HomeLists`, checked in HomeLogicTests.swift.

enum HomeLines {
    /// A row's second line, from its own fields, else its kind.
    static func line(_ e: EntitySummary) -> String? { HomeWords.recordLine(e) }

    /// Someone in the lists by id, anywhere (gone ones too).
    static func find(_ id: RowID, in lists: HomeLists) -> EntitySummary? {
        (lists.people + lists.animals + lists.vehicles + lists.appliances + lists.providers + (lists.gone ?? [])).first { $0.id == id }
    }

    /// The family who don't live here: people the core says don't.
    static func away(_ lists: HomeLists) -> [EntitySummary] { lists.people.filter { $0.livesHere == false } }

    /// The people who live here (or nobody has said otherwise), then the animals: Home's portraits.
    static func family(_ lists: HomeLists) -> [EntitySummary] { lists.people.filter { $0.livesHere != false } + lists.animals }

    /// No longer here: "Sold, October 3, 2026", the reason in the core's words or as typed.
    static func goneLine(_ e: EntitySummary) -> String? {
        guard let left = e.left else { return nil }
        let when = left.on.flatMap(PartialDate.init).map(HomeWords.partialDate)
        return HomeWords.joinedSentence([HomeWords.reason(left), when])
    }
}

/// Where Home is asked to go from elsewhere (a note's "See it under No longer here").
@MainActor
@Observable
final class HomeNav {
    static let shared = HomeNav()
    /// The row just added, to flash and come into view; `addedCount` moves on each time.
    private(set) var added: RowID?
    private(set) var addedCount = 0
    /// The kind a result of the one search chose, for the form it opens (a pet's, a car's).
    var formKind: String?

    /// A general save can be reopened on the board. An area save leaves the board in place.
    private(set) var recent: RowID?
    /// Kept for the area to scroll to after the flash.
    private(set) var lastAdded: RowID?

    func clearAdditions() {
        added = nil
        lastAdded = nil
        recent = nil
    }

    private func justAdded(_ id: RowID) {
        added = id
        lastAdded = id
        addedCount += 1
    }

    /// Area entry is a batch workflow. General Add opens the record on the current
    /// stack so a single Back returns to the board, search or page underneath it.
    func finishSave(_ id: RowID, note: String, entry: EntryID?, store: HomeStore, router: Router) {
        let undo = entry.map { AddModel.undoing($0, store: store, router: router) }
        guard router.place == .home, case .householdArea(let area) = router.homePath.last else {
            recent = id
            router.open(id)
            if let undo { router.show(note, undo: undo) }
            return
        }
        let destination = store.lists.area(containing: id, preferring: area)
        if destination == area {
            justAdded(id)
            router.show(note, undo: undo, open: { [weak router] in router?.open(id) })
        } else {
            let message = "\(note) in \(destination?.title ?? "Household")"
            router.show(message, undo: undo, go: ("Open", { [weak router] in router?.open(id) }))
        }
    }

    /// Its flash has played.
    func flashed() { added = nil }

    /// Moves on each time No longer here should open and come into view.
    private(set) var revealGone = 0
    static let goneID = "home.gone"
    static let topID = "home.top"

    /// The day a to-do is asked for from a note ("Add a to-do for this"); the page showing opens New to-do.
    var todoDay: Day?

    func todoForDay(_ day: Day) { todoDay = day }

    /// Back to Home's list at its top: the page of something just moved is no longer where the person was.
    func backToHome(_ router: Router) {
        router.place = .home
        router.homePath = []
    }

    /// Goes to Home's No longer here: the Home tab at its top, the group open and scrolled to.
    func showGone(_ router: Router) {
        router.place = .home
        router.homePath = []
        revealGone += 1
    }
}

/// A Home row's ground: the row's own, flashing sun pale when it's the one just added (docs/app.md, "Motion":
/// 1.7 s, held for the first quarter).
struct HomeJustAddedGround: View {
    let id: RowID
    /// The row's own ground: a grouped list's white row, or nothing on a board's paper panel.
    var ground: Color = Palette.row
    @State private var lit = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack {
            ground
            SunUse.justAdded.colour.opacity(lit ? 1 : 0)
        }
        .onAppear(perform: play)
        .onChange(of: HomeNav.shared.addedCount) { _, _ in play() }
    }

    private func play() {
        guard HomeNav.shared.added == id else { return }
        HomeNav.shared.flashed()
        let hold = reduceMotion ? 0.2 : Motion.addedFlashDuration / 4
        let fade = reduceMotion ? Motion.reduced : .easeOut(duration: Motion.addedFlashDuration * 3 / 4)
        // Once the sheet has gone and the row has come into view.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
            lit = true
            DispatchQueue.main.asyncAfter(deadline: .now() + hold) { withAnimation(fade) { lit = false } }
        }
    }
}
