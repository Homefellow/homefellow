import SwiftUI

// A child's own chores on Today (docs/app.md section 24; ChoresToday.swift's child's rows on the iPhone): on a
// child's own Mac their chores come first on Today, under "Your chores" with their stars at the right (a click opens
// the chart), each of today's chores with its picture, title, stars and the check in their colour. A tick says "You
// got a star", with no Undo, and once ticked the check is off; a refused tick says nothing, as on the iPhone. Under
// them, what they're saving for, their own and the family's. Left out when they have no chores today and nobody is
// saving for anything. A reward reached by a tick plays its moment.

struct MacYourChores: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    /// Whose block it is: this Mac's person (a walk-through can name a child).
    var child: RowID? = nil

    @State private var chart: ChoresDay = .empty
    @State private var moments: [(Goal, String?)] = []

    private var me: RowID? { child ?? store.me }

    var body: some View {
        Group {
            if let mine = MacChoresRules.yourChores(chart, me: me) {
                block(mine)
            }
        }
        .task(id: "\(store.revision)-\(store.today)") { await load() }
        .macRewardMoment($moments, store: store)
    }

    private func block(_ mine: ChildChores) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Button { router.section = .chores } label: {
                HStack(spacing: MacSpace.xs) {
                    Text("Your chores").macText(.heading).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                    Spacer(minLength: MacSpace.xs)
                    HStack(spacing: MacSpace.xxs) {
                        MacStar()
                        Text("\(mine.stars)").macText(.small).foregroundStyle(MacPalette.ink).monospacedDigit()
                        Image(systemName: "chevron.right").font(.system(size: 10, weight: .semibold)).foregroundStyle(MacPalette.ink3)
                    }
                    .accessibilityElement(children: .combine)
                    .accessibilityLabel("\(mine.stars) stars")
                }
                .frame(minHeight: MacSpace.xl)
                .contentShape(Rectangle())
            }
            .buttonStyle(.macRowHover)
            .accessibilityHint("Opens the chores")
            .padding(.bottom, MacSpace.xs)
            MacHairline()
            ForEach(mine.chores) { c in
                MacChoreRow(store: store, chore: c, child: mine, canTakeBack: false, readOnly: store.cannotChange) { await tick(c, for: mine) }
                    .macRow(0)
            }
            if let g = mine.goal {
                Text(MacChoresRules.ownGoalLine(g)).macText(.body).foregroundStyle(MacPalette.ink2).padding(.top, MacSpace.xs)
            }
            if let f = chart.family {
                Text(MacChoresRules.familyGoalLine(f)).macText(.body).foregroundStyle(MacPalette.ink2).padding(.top, MacSpace.xxs)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func tick(_ c: ChoreToday, for child: ChildChores) async {
        guard !store.cannotChange, c.done == nil else { return }
        let before = chart
        do {
            // On a child's own Mac: "You got a star", with no Undo.
            let t = try await MacChoresActions.tick(c, for: child, store: store)
            guard t.saved else { await load(); return }
            router.show(t.note, undo: t.undo.map { e in { await store.undo(e) } })
            await load()
            moments += ChoresWords.newlyReached(before: before, after: chart, child: child.child)
        } catch {}
    }

    private func load() async {
        if let c = await MacChoresActions.chart(store) { chart = c }
    }
}
