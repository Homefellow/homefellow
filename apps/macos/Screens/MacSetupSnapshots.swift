import SwiftUI

#if DEBUG
/// Setup's window for the walk-through (`-HFMacSnapshotExtras 1`): the first screen, the family's page as it fills,
/// the week's steps and the invites, joining, "Which one are you?", recovering, and the removed, restored and
/// can't-open screens.
/// Each is drawn from a draft or a step of its own, kept nowhere.
@MainActor
enum MacSetupSnapshots {
    static func capture(store: HomeStore, snapshot draw: (String, CGSize?, AnyView) async -> Void) async {
        let router = MacRouter()
        // Setup's own window, whole, at each of the walk-through's sizes.
        func snapshot(_ name: String, _ view: AnyView) async {
            for (suffix, size) in MacSnapshotSizes.all { await draw(name + suffix, size, view) }
        }
        func setup(_ stage: SetupStage, _ draft: SetupDraft = SetupDraft(), resume: JoinStep? = nil) -> AnyView {
            AnyView(MacSetupView(store: store, router: router, model: MacSetupModel(stage: stage, draft: draft, joinResume: resume)))
        }
        await snapshot("setup-start", setup(.start))
        await snapshot("setup-start-named", setup(.start, drafts().last!.1))
        for (name, draft) in drafts() {
            await snapshot("setup-family-\(name)", setup(.meet, draft))
        }
        for (name, step) in [("connect", SetupWeekSteps.Step.connect), ("calendars", .calendars), ("invite", .invite)] {
            await snapshot("setup-week-\(name)", AnyView(
                MacSetupWeekView(store: store, router: router, model: MacSetupModel(stage: .week, draft: drafts().last!.1), joining: false, openOn: step)))
        }
        // The invites' line-up for other households: someone on their own (their phone's card), three grown-ups, and
        // Jo once her phone has joined.
        let grownUps = FamilyOrder.sorted(store.lists.people, recorded: [], me: store.me).filter { $0.kind != "child" }
        if let me = grownUps.first(where: { $0.id == store.me }) {
            let others = grownUps.filter { $0.id != me.id }
            func lineUp(_ name: String, _ others: [EntitySummary], joined: [RowID: String] = [:]) async {
                await draw("setup-invite-\(name)", CGSize(width: 624, height: others.count > 1 ? 720 : 440), AnyView(
                    VStack(alignment: .leading, spacing: MacSpace.l) {
                        MacSetupHeadline(InvitePageWords.heading, line: InvitePageWords.line)
                        MacInviteLineUp(store: store, router: router, me: me, others: others, joined: joined)
                    }
                    .padding(MacSpace.xl)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .background(MacPalette.sheet)))
            }
            await lineUp("solo", [])
            await lineUp("three", Array(others.prefix(2)))
            let phone = { (p: EntitySummary) in "\(SetupWords.possessive(p.name)) iPhone" }
            if let first = others.first {
                await lineUp("joined", [first], joined: [first.id: phone(first)])
                await lineUp("both-in", [first], joined: [me.id: phone(me), first.id: phone(first)])
            }
            await lineUp("solo-in", [], joined: [me.id: phone(me)])
        }
        // The calendars' first page as Today's sheet shows it: narrower, on the paper.
        await draw("setup-connect-narrow", CGSize(width: 440, height: 620), AnyView(
            MacConnectCalendarsPage(store: store, connected: {}, notNow: {}).environment(\.macSetupGround, MacPalette.paper)))
        // An invite's code, as the sheet a phone scans it from.
        await draw("sheet-setup-invite-code", nil, AnyView(
            MacInviteCodeSheet(title: InviteCodeWords.title(name: "Jo"), url: InviteLink(invite: "preview").url,
                               line: InviteCodeWords.line(name: "Jo", household: store.household?.name)) {}))
        await snapshot("setup-join", setup(.join))
        await snapshot("setup-which-one", setup(.join, resume: .which))
        await snapshot("setup-and-you", setup(.join, resume: .name))
        await snapshot("setup-hi", setup(.join, resume: .hi))
        await snapshot("setup-picture", setup(.join, resume: .picture))
        await snapshot("setup-recover", setup(.recover))
        await snapshot("setup-waiting", AnyView(
            MacSetupWindow {
                MacSetupPage(back: nil) { MacWaitingForCopyView(store: store) } strip: { EmptyView() }
            }))
        // Side by side, before the code is made: its place held by an empty frame.
        await snapshot("setup-near-waiting", AnyView(
            MacSetupWindow {
                MacSetupPage(back: nil) { MacNearReceivePanel(near: MacNearReceiving(), store: store) { _ in } } strip: { EmptyView() }
            }))
        await snapshot("setup-removed", AnyView(MacRemovedView(store: store, router: router)))
        await snapshot("setup-restored", AnyView(MacRestoredView(store: store, router: router)))
        await snapshot("setup-failed", AnyView(MacFailedView(reason: .storage, store: store)))
    }

    /// The Riveras' page as it fills: nobody yet (the house dark but for its porch lantern), this Mac's person, the
    /// family in their rows with "No pets" said, the dog as it's first added, and everyone with their pictures.
    static func drafts() -> [(String, SetupDraft)] {
        var d = SetupDraft()
        var out: [(String, SetupDraft)] = [("blank", d)]
        d.household = "The Riveras"
        let sam = d.add("Sam", to: .grownUps, id: "5a1e0000000000000000000000000001")!
        d.update(sam.id) { $0.picture = .face("person-04") }
        out.append(("you", d))
        // The family every other screen shows: Jo's portrait, Eli's, and Nora by her letter.
        let jo = d.add("Jo", to: .grownUps, id: "5a1e0000000000000000000000000002")!
        d.update(jo.id) { $0.picture = .face("person-07") }
        let eli = d.add("Eli", to: .children, id: "5a1e0000000000000000000000000003")!
        d.update(eli.id) { $0.picture = .face("person-01") }
        d.add("Nora", to: .children, id: "5a1e0000000000000000000000000004")
        var none = d
        none.sayNoPets()
        out.append(("no-pets", none))
        // A pet as it's first added: a paw in its colour, until its face is clicked.
        let biscuit = d.add("Biscuit", to: .pets, id: "b15c0000000000000000000000000001")!
        out.append(("paw", d))
        d.update(biscuit.id) { $0.picture = .face("animal-01"); $0.kindWord = "dog" }
        out.append(("everyone", d))
        return out
    }
}
#endif
