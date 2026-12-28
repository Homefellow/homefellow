import SwiftUI

// Chores on a Mac (docs/app.md section 24; shown only when Chores and stars is turned on in Household apps): the
// iPhone's chart in the Mac's shape. The bar: "Chores" with the weekday under it, and for a grown-up `+` (New chore,
// New reward). The chart is today's: there is no other day. Each child, eldest first, under their face in their
// colour with what's left today and their stars (side by side as the window allows), then their chores: picture,
// title, how often and stars (or "Done at 7:38 am, ticked by Sam"), and the check in their colour. A grown-up ticks
// for a child ("Ticked for Nora", with Undo) or clicks a tick to take the star back, asked first; a child's own Mac
// says "You got a star", with no Undo, and can't take one back. Then Saving for: each child's own reward and the
// family's, their stars as a track, "Reached. A grown-up marks it given." and Mark given; New reward. Then All
// chores for a grown-up. Right-click a chore or a reward for Edit and Remove. No ranking, no streaks.

struct MacChoresView: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    @State private var chart: ChoresDay = .empty
    /// Whether the chart has been read: until then an empty one says nothing about the children.
    @State private var loaded = false
    /// The reward row the pointer is over: its Edit shows there.
    @State private var hoveredGoal: RowID?
    /// The tick a grown-up is asked about before its star is taken back.
    @State private var takingBack: (chore: ChoreToday, child: ChildChores)?
    @State private var failure: String?
    @State private var newChore = false
    @State private var editingChore: Chore?
    @State private var newReward = false
    @State private var editingReward: GoalBox?
    @State private var flashed: RowID?
    @State private var moments: [(Goal, String?)] = []

    private var grownUp: Bool { MacChoresRules.grownUp(childsDevice: store.isChildsDevice, cannotChange: store.cannotChange) }
    private var day: Day { store.today }
    /// "Monday": the household's today.
    private var weekday: String { Date.FormatStyle(timeZone: store.zone).weekday(.wide).format(day.start(in: store.zone)) }

    var body: some View {
        VStack(spacing: 0) {
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: MacPage.gutter) {
                        // The place's name with today under it; New reward quiet beside the one sun, New chore.
                        MacPageHeader("Chores", subtitle: weekday) {
                            if grownUp {
                                Button("New reward") { newReward = true }
                                    .buttonStyle(.macHeaderQuiet)
                                Button { newChore = true } label: { MacHeaderLabel("New chore") }
                                    .buttonStyle(.macHeaderSun)
                            }
                        }
                        if let failure {
                            Text(failure).macText(.body).foregroundStyle(MacPalette.error)
                        }
                        if !loaded {
                            EmptyView()
                        } else if chart.children.isEmpty {
                            // No children yet: what Chores is for, and the way to where children are added.
                            MacEmptyState(symbol: "star", title: "Chores are for the children in your home.",
                                          line: "Add children on Home first, then build their daily chart here.", sunny: true) {
                                Button { router.section = .home } label: { MacHeaderLabel("Go to Home", symbol: "house") }
                                    .buttonStyle(.macHeaderQuiet)
                            }
                            .padding(MacCard.roomy)
                            .macCard()
                        } else {
                            // Each child's card, side by side and one height (three across at most).
                            MacEqualGrid(minimum: 260, maxColumns: 3, fillsLastRow: true) {
                                ForEach(chart.children) { child in childColumn(child) }
                            }
                            savingFor.id("goals")
                        }
                        if grownUp, !chart.chores.isEmpty { allChores }
                    }
                    .macPage(sidebarShown: router.sidebarShown, foot: MacSpace.xl)
                    .id("chores.top")
                }
                .ignoresSafeArea(.container, edges: .top)
                .onAppear {
                    guard MacChoresNav.toGoals else { return }
                    MacChoresNav.toGoals = false
                    Task {
                        try? await Task.sleep(for: .milliseconds(300))
                        withAnimation { proxy.scrollTo("goals", anchor: .top) }
                    }
                }
                // A reward notice clicked while Chores is already open: onAppear doesn't run again, so scroll here.
                .onReceive(NotificationCenter.default.publisher(for: .openChores)) { _ in
                    Task {
                        try? await Task.sleep(for: .milliseconds(300))
                        MacChoresNav.toGoals = false
                        withAnimation { proxy.scrollTo("goals", anchor: .top) }
                    }
                }
                // Chores clicked again in the sidebar: back to its top.
                .onChange(of: router.toTop[.chores]) { _, _ in
                    withAnimation { proxy.scrollTo("chores.top", anchor: .top) }
                }
            }
        }
        .background(MacPalette.paper)
        .modifier(MacHidesToolbarTitle(hidden: true))
        .task(id: "\(store.revision)-\(day)") { await load() }
        .sheet(isPresented: $newChore) {
            MacChoreSheet(store: store, children: chart.children) { saved in
                newChore = false
                if let saved {
                    flashed = saved.id
                    router.show(MacChoresRules.addedNote(dueToday: saved.dueToday))
                }
            }
        }
        .sheet(item: $editingChore) { chore in
            MacChoreSheet(store: store, children: chart.children, editing: chore, done: { saved in
                editingChore = nil
                if let saved {
                    flashed = saved.id
                    router.show(MacChoresRules.saved)
                }
            }, onRemoved: { entry in
                router.show(MacChoresRules.removedChore, undo: { await store.undo(entry) })
            })
        }
        .sheet(isPresented: $newReward) {
            MacRewardSheet(store: store, children: chart.children, family: chart.family) { added in
                newReward = false
                if added { router.show(MacChoresRules.addedReward) }
            }
        }
        .sheet(item: $editingReward) { box in
            MacRewardSheet(store: store, children: chart.children, family: chart.family, editing: box.goal, done: { saved in
                editingReward = nil
                if saved { router.show(MacChoresRules.saved) }
            }, onRemoved: { entry in
                router.show(MacChoresRules.removedReward, undo: { await store.undo(entry) })
            })
        }
        .confirmationDialog(takingBack.map { MacAskFirst.takeBackStar(child: $0.child.name, stars: $0.chore.done?.stars ?? $0.chore.stars) } ?? "",
                            isPresented: Binding(get: { takingBack != nil }, set: { if !$0 { takingBack = nil } }),
                            titleVisibility: .visible, presenting: takingBack) { pair in
            Button("Take back") { Task { await takeBack(pair.chore, from: pair.child) } }
            Button("Cancel", role: .cancel) {}
        } message: { pair in
            Text(pair.chore.done.map { ChoresWords.done($0, child: pair.child.child, byName: $0.by.flatMap { store.entity($0)?.name }, zone: store.zone) } ?? pair.chore.title)
        }
        .macRewardMoment($moments, store: store)
    }

    private func newRow(_ title: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Label(title, systemImage: "plus").macText(.item).foregroundStyle(MacPalette.ink)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover)
        .macRow(MacSpace.s)
    }

    // MARK: A child

    private func childColumn(_ child: ChildChores) -> some View {
        let accent = MacPalette.person(child.colour)
        return VStack(alignment: .leading, spacing: 0) {
            // Their name tab: their face in their ring, what's left today and their stars, on a wash of their colour.
            HStack(spacing: MacSpace.s) {
                MacAvatarView(store: store, id: child.id, name: child.name, picture: child.picture, ring: accent, size: 44)
                VStack(alignment: .leading, spacing: 1) {
                    Text(child.name).macText(.lead).foregroundStyle(MacPalette.ink)
                    Text(ChoresWords.left(child.left)).macText(.small).foregroundStyle(MacPalette.ink2)
                }
                Spacer(minLength: MacSpace.xs)
                MacStarCount(stars: child.stars, large: true)
            }
            .padding(.horizontal, MacCard.padding)
            .padding(.vertical, MacSpace.s)
            .background(accent.opacity(0.1))
            .overlay(alignment: .bottom) { Rectangle().fill(accent.opacity(0.3)).frame(height: 1).accessibilityHidden(true) }
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isHeader)

            if child.chores.isEmpty {
                // Nothing for them today; while the household has no chores at all, the way to the first one.
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    Text(chart.chores.isEmpty ? "No chores yet." : "No chores today.").macText(.body).foregroundStyle(MacPalette.ink2)
                    if grownUp, chart.chores.isEmpty {
                        Text(MacChoresRules.firstChoreLine(child.name)).macText(.body).foregroundStyle(MacPalette.ink2)
                            .fixedSize(horizontal: false, vertical: true)
                        Button { newChore = true } label: { MacHeaderLabel("Add first chore") }
                            .buttonStyle(.macCapsule)
                            .padding(.top, MacSpace.xxs)
                    }
                }
                .padding(.horizontal, MacCard.padding)
                .padding(.vertical, MacSpace.m)
            } else {
                VStack(spacing: 2) {
                    ForEach(child.chores) { chore in
                        MacChoreRow(store: store, chore: chore, child: child, canTakeBack: grownUp, readOnly: store.cannotChange,
                                    tick: { await tick(chore, for: child) }, takeBack: { takingBack = (chore, child) })
                            .macAddedFlash(flashed == chore.chore ? chore.chore : nil)
                            .contextMenu {
                                if grownUp {
                                    if let full = chart.chores.first(where: { $0.id == chore.chore }) {
                                        Button("Edit chore…") { editingChore = full }
                                    }
                                    Button("Remove chore", role: .destructive) { Task { await removeChore(chore.target) } }
                                }
                            }
                    }
                }
                .padding(MacSpace.xs)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .macCard(clips: true)
    }

    // MARK: Saving for

    private var savingFor: some View {
        let goals = MacChoresRules.goals(chart)
        return VStack(alignment: .leading, spacing: MacSpace.s) {
            MacCardHeading("Saving for") {
                if grownUp, !goals.isEmpty {
                    Button { newReward = true } label: {
                        HStack(spacing: MacSpace.xxs) {
                            Image(systemName: "plus").font(.system(size: 10, weight: .semibold)).accessibilityHidden(true)
                            Text("New reward").macText(.small)
                        }
                    }
                    .buttonStyle(.macPanelLink)
                }
            }
            if goals.isEmpty {
                // Nothing to save for yet: what stars are for, by example, and the way to the first reward.
                MacEmptyState(symbol: "star.fill", title: "Nothing to save for yet", line: MacChoresRules.noRewardsLine(grownUp: grownUp),
                              sunny: true) {
                    if grownUp {
                        Button { newReward = true } label: { MacHeaderLabel("New reward") }
                            .buttonStyle(.macHeaderQuiet)
                    }
                }
                .padding(.vertical, MacSpace.xxs)
            } else {
                MacEqualGrid(minimum: MacChoresRules.rewardMinWidth, spacing: MacSpace.s, fillsLastRow: true) {
                    ForEach(goals, id: \.0.reward) { pair in
                        goalRow(pair.0, name: pair.1)
                    }
                }
            }
        }
        .padding(.horizontal, MacCard.padding)
        .padding(.top, MacSpace.s)
        .padding(.bottom, MacCard.padding)
        .frame(maxWidth: .infinity, alignment: .leading)
        .macCard()
    }

    /// A reward: whose it is (their face, or the family's picture), what it is and how far along, then its stars
    /// along the tile's foot. A child's own is washed in their colour; reached, in the sun's pale.
    private func goalRow(_ g: Goal, name: String?) -> some View {
        let child = chart.children.first(where: { $0.child == g.child })
        let accent = child.map { MacPalette.person($0.colour) } ?? MacPalette.gold
        return VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: MacSpace.s) {
                if let child {
                    MacAvatarView(store: store, id: child.id, name: child.name, picture: child.picture, ring: accent, size: 32)
                } else {
                    Image(systemName: ChoresWords.rewardSymbol(g.icon))
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(MacPalette.ink).frame(width: 32, height: 32)
                        .background(MacPalette.row, in: Circle())
                        .overlay(Circle().strokeBorder(accent.opacity(0.6), lineWidth: 2))
                        .accessibilityHidden(true)
                }
                VStack(alignment: .leading, spacing: 1) {
                    Text(g.title).macText(.heading).foregroundStyle(MacPalette.ink)
                    goalWords(MacChoresRules.goalLine(g, name: name))
                }
                Spacer(minLength: 0)
                if g.reached, grownUp {
                    Button("Mark given") { Task { await give(g, name: name) } }.buttonStyle(.macPush)
                }
            }
            Spacer(minLength: MacSpace.s)
            // The stars along the tile's foot, on its leading edge.
            MacStarTrack(have: g.have, need: g.stars)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(MacSpace.s)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .macInset(radius: MacCard.inner + 2, tint: g.reached ? MacPalette.sunPale : accent.opacity(0.08))
        // Edit shows over the corner of the tile the pointer is on (as Reminders' info button), so a column of Edits
        // doesn't stand far from what each changes and the words keep the tile's width; a right-click and VoiceOver
        // have it always.
        .overlay(alignment: .topTrailing) {
            if grownUp, !g.reached {
                Button("Edit") { editingReward = GoalBox(goal: g) }
                    .buttonStyle(.macCapsule)
                    .background(MacPalette.row, in: Capsule(style: .continuous))
                    .padding(MacSpace.xs)
                    .help("Edit reward")
                    .accessibilityLabel("Edit \(g.title)")
                    .opacity(hoveredGoal == g.reward ? 1 : 0)
                    .allowsHitTesting(hoveredGoal == g.reward)
            }
        }
        .contentShape(Rectangle())
        .onHover { inside in hoveredGoal = inside ? g.reward : (hoveredGoal == g.reward ? nil : hoveredGoal) }
        .contextMenu {
            if grownUp {
                Button("Edit reward…") { editingReward = GoalBox(goal: g) }
                Button("Remove reward", role: .destructive) { Task { await removeReward(g.target) } }
            }
        }
    }

    /// A reward's line ("Eli. 12 of 15 stars. 3 more to go."): whole on one line where it fits; else broken before
    /// its last sentence, so what's left to go has a line of its own rather than two words left hanging.
    @ViewBuilder
    private func goalWords(_ line: String) -> some View {
        if let cut = line.range(of: ". ", options: .backwards) {
            ViewThatFits(in: .horizontal) {
                Text(line).fixedSize()
                VStack(alignment: .leading, spacing: 0) {
                    Text(String(line[..<cut.lowerBound]) + ".").fixedSize(horizontal: false, vertical: true)
                    Text(String(line[cut.upperBound...])).fixedSize(horizontal: false, vertical: true)
                }
            }
            .macText(.body)
            .foregroundStyle(MacPalette.ink2)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(line)
        } else {
            Text(line).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
        }
    }

    // MARK: All chores

    private var allChores: some View {
        VStack(alignment: .leading, spacing: MacSpace.xxs) {
            MacCardHeading("All chores", count: chart.chores.count)
            VStack(spacing: 2) {
                ForEach(chart.chores) { chore in
                    Button { editingChore = chore } label: {
                        HStack(spacing: MacSpace.s) {
                            MacChoreTile(icon: chore.icon, side: 34)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(chore.title)
                                    .font(.macRowTitle)
                                    .foregroundStyle(MacPalette.ink)
                                Text(MacChoresRules.allChoresLine(chore, children: chart.children))
                                    .macText(.small)
                                    .foregroundStyle(MacPalette.ink2)
                            }
                            Spacer(minLength: 0)
                            MacStarMarks(count: chore.stars, size: 12)
                            Image(systemName: "chevron.right").font(.system(size: 10, weight: .semibold)).foregroundStyle(MacPalette.ink3)
                        }
                        .padding(.horizontal, MacSpace.xs)
                        .frame(maxWidth: .infinity, minHeight: 50, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover(bleed: 0, vertical: 0, radius: MacCard.inner))
                    .contextMenu {
                        Button("Edit chore…") { editingChore = chore }
                        Button("Remove chore", role: .destructive) { Task { await removeChore(chore.target) } }
                    }
                }
            }
            // The pictures stand on the heading's edge: each row's hover wash reaches into the card's margin.
            .padding(.horizontal, -MacSpace.xs)
        }
        .padding(.horizontal, MacCard.padding)
        .padding(.top, MacSpace.s)
        .padding(.bottom, MacSpace.xs)
        .frame(maxWidth: .infinity, alignment: .leading)
        .macCard()
    }

    // MARK: Changes

    private func load() async {
        // A failed read keeps the chart last shown.
        if let c = await MacChoresActions.chart(store) {
            chart = c
            loaded = true
        }
    }

    private func tick(_ c: ChoreToday, for child: ChildChores) async {
        guard !store.cannotChange, c.done == nil else { return }
        let before = chart
        do {
            let t = try await MacChoresActions.tick(c, for: child, store: store)
            guard t.saved else { await load(); return }
            failure = nil
            router.show(t.note, undo: t.undo.map { e in { await store.undo(e) } })
            await load()
            moments += ChoresWords.newlyReached(before: before, after: chart, child: child.child)
            _ = RewardsTold.newlyReached(chart)
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func takeBack(_ c: ChoreToday, from child: ChildChores) async {
        guard grownUp, let t = c.done else { return }
        do {
            _ = try await store.change { try await $0.takeBackStar(t.id, entry: t.entry) }
            failure = nil
            router.show(MacChoresRules.tookBack(child.name, stars: t.stars))
            await load()
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func give(_ g: Goal, name: String?) async {
        guard grownUp else { return }
        do {
            let d = try await store.change { [day] in try await $0.giveReward(g.target, on: day) }
            failure = nil
            router.show(ChoresWords.given(g, name: name), undo: { await store.undo(d.entry) })
            await load()
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func removeChore(_ id: ChartTarget) async {
        guard grownUp else { return }
        do {
            let d = try await store.change { try await $0.removeChore(id) }
            failure = nil
            router.show(MacChoresRules.removedChore, undo: { await store.undo(d.entry) })
            await load()
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func removeReward(_ id: ChartTarget) async {
        guard grownUp else { return }
        do {
            let d = try await store.change { try await $0.removeReward(id) }
            failure = nil
            router.show(MacChoresRules.removedReward, undo: { await store.undo(d.entry) })
            await load()
        } catch {
            failure = MacWords.failure(error)
        }
    }
}

struct GoalBox: Identifiable {
    let goal: Goal
    var id: RowID { goal.reward }
}
