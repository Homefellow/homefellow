import SwiftUI

#if DEBUG
/// Lists' and chores' screens for the walk-through (`-HFMacSnapshotExtras 1`): another list open, New list and Edit
/// list, New chore and Edit chore, New reward and Edit reward, a child's "Your chores" on Today, and the
/// reward-reached moment, drawn from what the preview home holds.
@MainActor
enum MacListsSnapshots {
    static func capture(store: HomeStore, router: MacRouter, snapshot: (String, CGSize?, AnyView) async -> Void) async {
        let wide = CGSize(width: 990, height: 680)
        let lists = (try? await store.read { try await $0.familyLists() }) ?? []
        if let other = lists.first(where: { !$0.groceries }) {
            let r = MacRouter()
            r.selectedListID = other.id
            await snapshot("lists-other", wide, AnyView(MacListsView(store: store, router: r)))
            if let list = try? await store.read({ try await $0.familyList(other.id) }) {
                await snapshot("sheet-edit-list", nil, AnyView(MacEditListSheet(store: store, list: list) {}))
            }
        }
        // New list is a popover from the +: its own view, on the paper.
        await snapshot("popover-new-list", nil, AnyView(MacNewListPopover(store: store) { _ in }))

        let chart = (try? await store.read { try await $0.chores(on: store.today) }) ?? .empty
        await snapshot("sheet-chore-new", nil, AnyView(MacChoreSheet(store: store, children: chart.children) { _ in }))
        if let chore = chart.chores.first {
            await snapshot("sheet-chore", nil, AnyView(MacChoreSheet(store: store, children: chart.children, editing: chore) { _ in }))
        }
        await snapshot("sheet-reward-new", nil, AnyView(MacRewardSheet(store: store, children: chart.children, family: chart.family) { _ in }))
        if let family = chart.family {
            await snapshot("sheet-reward", nil, AnyView(MacRewardSheet(store: store, children: chart.children, family: chart.family, editing: family) { _ in }))
            await snapshot("chores-reward-moment", nil, AnyView(MacRewardMomentView(goal: family, name: nil, store: store) {}))
        }
        if let child = chart.children.first {
            if let goal = child.goal {
                await snapshot("chores-reward-moment-child", nil, AnyView(MacRewardMomentView(goal: goal, name: child.name, store: store) {}))
            }
            // A child's own Today block, as their Mac shows it above What needs you.
            await snapshot("today-your-chores", CGSize(width: 480, height: 360),
                           AnyView(MacYourChores(store: store, router: router, child: child.child).padding(MacSpace.l)
                                .frame(maxHeight: .infinity, alignment: .top)))
        }
    }
}
#endif
