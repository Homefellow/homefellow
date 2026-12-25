import SwiftUI

// docs/app.md section 24, the chart: each child in the same order (the eldest first), their face in their colour,
// what's left today and their stars, then their chores for today. A grown-up can tick for a child ("Ticked for
// Nora") or tap a tick to take the star back, asked first. Then Saving for: each child's own reward and the
// family's, with their stars as a track, Reached and Mark given. `+`: New chore, New reward. No ranking, no streaks.

struct ChoresScreen: View {
    var scrollToGoals = false
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @State private var width: CGFloat = 0
    @ScaledMetric private var minimumCard: CGFloat = 300
    @State private var loaded = false
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var chart: ChoresDay = .empty
    @State private var newChore = false
    @State private var editingChore: Chore?
    @State private var newReward = false
    @State private var editingReward: Goal?
    @State private var takingBack: (ChoreToday, ChildChores)?
    @State private var moment: (Goal, String?)?
    @State private var nextMoment: (Goal, String?)?
    @State private var flashed: RowID?
    @State private var failure: String?

    private var grownUp: Bool { !store.cannotChange && !store.isChildsDevice }

    /// "Monday": the household's today.
    private var weekday: String { Date.FormatStyle(timeZone: store.zone).weekday(.wide).format(store.today.start(in: store.zone)) }

    var body: some View {
        ScrollViewReader { proxy in
            List {
                if let failure {
                    FailedLine(text: failure).listRowBackground(Color.clear)
                }
                if !loaded && failure == nil {
                    ProgressView().frame(maxWidth: .infinity).listRowBackground(Color.clear)
                } else if loaded && chart.children.isEmpty {
                    PersonalCard {
                        EmptyPlace(symbol: "star", words: "Chores are for the children in your home. Add them on Home first.") {
                            Button("Go to Household") { router.tapTab(.home) }.borderedCapsule()
                        }
                    }
                    .listRowInsets(EdgeInsets())
                    .listRowBackground(Color.clear)
                } else if loaded {
                    Section {
                        cards(count: chart.children.count) {
                            ForEach(chart.children) { c in childColumn(c) }
                        }
                        .listRowInsets(EdgeInsets())
                        .listRowBackground(Color.clear)
                    }
                    goalsSection
                }
                if grownUp, !chart.chores.isEmpty { allChoresSection }
            }
            .scrollContentBackground(.hidden)
            .background(Palette.paper.ignoresSafeArea())
            .toolbarBackground(Palette.paper, for: .navigationBar)
            .contentMargins(.horizontal, max(14, (width - 1200) / 2), for: .scrollContent)
            .contentMargins(.top, Space.s, for: .scrollContent)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
            .listSectionSpacing(Space.m)
            .refreshable {
                await store.syncNow()
                await load()
            }
            .navigationTitle("Chores")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .principal) {
                    HStack(alignment: .firstTextBaseline, spacing: Space.xs) {
                        Text("Chores").font(.custom("Gloock-Regular", size: 25, relativeTo: .title2))
                        if !typeSize.isAccessibilitySize {
                            Text(weekday).hfText(.body).foregroundStyle(Palette.ink2)
                        }
                    }
                    .lineLimit(1).minimumScaleFactor(0.7)
                    .accessibilityElement(children: .combine).accessibilityAddTraits(.isHeader)
                }
                if grownUp, !chart.children.isEmpty {
                    ToolbarItem(placement: .topBarTrailing) {
                        Menu {
                            Button("New chore", systemImage: "star") { newChore = true }
                            Button("New reward", systemImage: "gift") { newReward = true }
                        } label: { Image(systemName: "plus") }
                        .accessibilityLabel("Add")
                    }
                }
            }
            .task(id: "\(store.revision)|\(store.today)") { await load() }
            .task {
                await ListsLook.seedIfAsked(store)
                if ListsLook.take(.newChore) { newChore = true }
                if ListsLook.take(.newReward) { newReward = true }
                if scrollToGoals {
                    try? await Task.sleep(for: .milliseconds(250))
                    withAnimation(Motion.moving()) { proxy.scrollTo(GoalsAnchor(), anchor: .top) }
                }
            }
        }
        .sheet(isPresented: $newChore) {
            NewChoreSheet(children: chart.children) { added in
                newChore = false
                if let added {
                    flashed = added.id
                    router.show(added.dueToday ? "Added. It's on today's chores." : "Added to chores.")
                }
            }
        }
        .sheet(item: $editingChore) { chore in
            NewChoreSheet(children: chart.children, editing: chore, done: { saved in
                editingChore = nil
                if let saved {
                    flashed = saved.id
                    router.show("Saved.")
                }
            }, onRemoved: { entry in
                router.show("Removed. The stars it earned stay.", undo: { await store.undo(entry) })
            })
        }
        .sheet(isPresented: $newReward) {
            NewRewardSheet(children: chart.children, family: chart.family) { added in
                newReward = false
                if added { router.show("Added.") }
            }
        }
        .sheet(item: $editingReward) { goal in
            NewRewardSheet(children: chart.children, family: chart.family, editing: goal, done: { saved in
                editingReward = nil
                if saved { router.show("Saved.") }
            }, onRemoved: { entry in
                router.show("Removed.", undo: { await store.undo(entry) })
            })
        }
        .confirmationDialog(takingBack.map { "Take back \(SetupWords.possessive($0.1.name)) \(ChoresWords.takeBackCount($0.0))?" } ?? "",
                            isPresented: Binding(get: { takingBack != nil }, set: { if !$0 { takingBack = nil } }), titleVisibility: .visible, presenting: takingBack) { pair in
            Button("Take back") { Task { await takeBack(pair.0, from: pair.1) } }
            Button("Cancel", role: .cancel) {}
        } message: { pair in
            Text(pair.0.done.map { ChoresWords.done($0, child: pair.1.child, byName: $0.by.flatMap { store.entity($0)?.name }, zone: store.zone) } ?? pair.0.title)
        }
        .rewardMoment($moment)
        .onChange(of: moment == nil) { _, dismissed in
            if dismissed, let queued = nextMoment {
                nextMoment = nil
                moment = queued
            }
        }
    }


    /// Choose columns from the measured content, including after the inspector opens.
    private func cards<Content: View>(count: Int, @ViewBuilder content: () -> Content) -> some View {
        let inner = min(1200, width - 28)
        let across = typeSize.isAccessibilitySize ? 1 : PersonalLayout.columns(width: inner, count: count, minimum: minimumCard)
        return LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: Space.m, alignment: .topLeading), count: across),
                         spacing: Space.m) { content() }
    }

    private func childColumn(_ c: ChildChores) -> some View {
        PersonalCard {
            childHeader(c)
            Hairline()
            if c.chores.isEmpty {
                Text("No chores today.").hfText(.body).foregroundStyle(Palette.ink2).padding(.vertical, Space.s)
            }
            ForEach(c.chores) { chore in
                if chore.id != c.chores.first?.id { Hairline().padding(.leading, ChoresLayout.ruleInset) }
                choreRow(chore, c)
            }
        }
    }

    private func choreRow(_ chore: ChoreToday, _ c: ChildChores) -> some View {
        ChoreRow(chore: chore, child: c, canTakeBack: grownUp, readOnly: store.cannotChange, tick: { await tick(chore, for: c) }, takeBack: { takingBack = (chore, c) })
            .addedFlash(trigger: flashed == chore.chore ? chore.chore : nil)
            .contextMenu {
                if grownUp {
                    if let full = chart.chores.first(where: { $0.id == chore.chore }) {
                        Button("Edit chore", systemImage: "pencil") { editingChore = full }
                    }
                    Button("Remove chore", systemImage: "trash", role: .destructive) { Task { await removeChore(chore.target) } }
                }
            }
    }

    private var allChoresSection: some View {
        Section {
            ForEach(chart.chores) { chore in
                Button { editingChore = chore } label: {
                    HStack(spacing: Space.s) {
                        Image(systemName: ChoresWords.symbol(chore.icon))
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(Palette.ink)
                            .frame(width: 32, height: 32)
                            .background(Palette.paper, in: RoundedRectangle(cornerRadius: 9))
                            .accessibilityHidden(true)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(chore.title).hfText(.item).foregroundStyle(Palette.ink)
                            let whoNames = chore.forWhom.compactMap { id in chart.children.first(where: { $0.child == id })?.name }.joined(separator: ", ")
                            let sub = [ChoresWords.often(chore.days), whoNames.isEmpty ? nil : whoNames].compactMap { $0 }.joined(separator: " · ")
                            Text(sub).hfText(.body).foregroundStyle(Palette.ink2)
                        }
                        Spacer(minLength: 0)
                        HStack(spacing: 1) { ForEach(0..<chore.stars, id: \.self) { _ in StarMark(size: 12) } }
                    }
                    .frame(minHeight: Space.tapTarget)
                    .contentShape(Rectangle())
                }
                .listRowBackground(Palette.row)
                .swipeActions(edge: .trailing) {
                    Button("Remove", role: .destructive) { Task { await removeChore(chore.target) } }
                }
            }
        } header: {
            FormHeading("All chores")
        }
    }

    @ViewBuilder private var goalsSection: some View {
        if grownUp || !goals.isEmpty {
            Section {
                PersonalCard(title: "Saving for") {
                    if goals.isEmpty {
                        Text("Choose a reward for one child or the whole family.")
                            .hfText(.body).foregroundStyle(Palette.ink2)
                    } else {
                        cards(count: goals.count) {
                            ForEach(goals, id: \.0.reward) { pair in goalRow(pair.0, name: pair.1) }
                        }
                    }
                    if grownUp {
                        Button { newReward = true } label: {
                            Label("New reward", systemImage: "plus").hfText(.item).frame(minHeight: Space.tapTarget)
                        }.plainWords()
                    }
                }
                .listRowInsets(EdgeInsets())
                .listRowBackground(Color.clear)
                .id(GoalsAnchor())
            }
        }
    }

    private var goals: [(Goal, String?)] {
        chart.children.compactMap { c in c.goal.map { ($0, Optional(c.name)) } } + (chart.family.map { [($0, nil)] } ?? [])
    }

    private func childHeader(_ c: ChildChores) -> some View {
        let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xs))
            : AnyLayout(HStackLayout(spacing: Space.s))
        return layout {
            HStack(spacing: Space.s) {
                PictureView(picture: c.picture, name: c.name, id: c.child, size: .picker)
                    .padding(2)
                    .overlay(Circle().strokeBorder(Palette.person(c.colour), lineWidth: 2.5))
                VStack(alignment: .leading, spacing: 0) {
                    Text(c.name).hfText(.lead).foregroundStyle(Palette.ink)
                    Text(ChoresWords.left(c.left)).hfText(.body).foregroundStyle(Palette.ink2)
                }
            }.frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: Space.xxs) {
                StarMark(size: 18).modifier(EarnedStar(count: c.stars))
                Text("\(c.stars)").hfText(.lead).foregroundStyle(Palette.ink).tabularFigures().fixedSize()
            }
                .padding(.horizontal, Space.s).padding(.vertical, Space.xxs)
                .background(Palette.person(c.colour).opacity(0.12), in: Capsule())
                .accessibilityElement(children: .combine).accessibilityLabel("\(c.stars) stars")
        }
        .textCase(nil)
        // An even rhythm: the sections' own 24 pt above the face, and 8 pt between '3 to do' and the rows.
        .padding(.bottom, Space.xs)
        .accessibilityAddTraits(.isHeader)
    }

    private func goalRow(_ g: Goal, name: String?) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xs))
                : AnyLayout(HStackLayout(spacing: Space.s))
            layout {
                if let child = chart.children.first(where: { $0.child == g.child }) {
                    PictureView(picture: child.picture, name: child.name, id: child.child, size: .row)
                } else {
                    Image(systemName: ChoresWords.rewardSymbol(g.icon)).foregroundStyle(Palette.ink).frame(width: 28, height: 28)
                        .background(Palette.paper, in: Circle()).accessibilityHidden(true)
                }
                VStack(alignment: .leading, spacing: 2) {
                    Text(g.title).hfText(.item).foregroundStyle(Palette.ink)
                    Text(name.map { "\($0). " + ChoresWords.goal(g) } ?? "Everyone's stars. " + ChoresWords.goal(g))
                        .hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 0)
                if g.reached, grownUp {
                    Button("Mark given") { Task { await give(g, name: name) } }
                        .borderedCapsule()
                } else if grownUp {
                    // A visible Edit on every screen: what's in the row's menu is also somewhere to be seen.
                    Button { editingReward = g } label: {
                        Image(systemName: "pencil").font(.subheadline.weight(.semibold)).foregroundStyle(Palette.ink)
                            .frame(width: Space.tapTarget, height: Space.tapTarget)
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Edit \(g.title)")
                }
            }
            // The goal line already reads out both numbers until the reward is reached.
            StarTrack(have: g.have, need: g.stars)
                .accessibilityHidden(!g.reached)
        }
        .padding(.vertical, Space.xxs)
        .contentShape(Rectangle())
        .contextMenu {
            if grownUp {
                Button("Edit reward", systemImage: "pencil") { editingReward = g }
                Button("Remove reward", systemImage: "trash", role: .destructive) { Task { await removeReward(g.target) } }
            }
        }
        .accessibilityElement(children: .contain)
    }

    // MARK: Changes

    private func load() async {
        do {
            let c = try await store.read { [today = store.today] in try await $0.chores(on: today) }
            guard !Task.isCancelled else { return }
            chart = c
            loaded = true
            failure = nil
        } catch {
            if !Task.isCancelled { failure = "Couldn't load chores. Pull down to try again." }
        }
    }

    private func tick(_ c: ChoreToday, for child: ChildChores) async {
        guard !store.cannotChange else { return }
        let before = chart
        do {
            let d = try await store.change { [today = store.today] in try await $0.tickChore(c.target, child: child.child, on: today) }
            guard d.entry != nil else { await load(); return }
            Haptics.success()
            let mine = store.me == child.child
            let text = mine ? "You got \(ChoresWords.stars(c.stars))" : "Ticked for \(child.name)"
            if store.isChildsDevice {
                router.show(text)
            } else {
                router.show(text, undo: { await store.undo(d.entry) })
            }
            await load()
            let reached = ChoresWords.newlyReached(before: before, after: chart, child: child.child)
            if let first = reached.first {
                moment = first
                nextMoment = reached.dropFirst().first
            }
            _ = RewardsTold.newlyReached(chart)
        } catch let r as CoreRefusal { failure = r.words(for: .saving) } catch {}
    }

    private func takeBack(_ c: ChoreToday, from child: ChildChores) async {
        guard grownUp, let t = c.done else { return }
        do {
            _ = try await store.change { try await $0.takeBackStar(t.id, entry: t.entry) }
            router.show("Took back \(SetupWords.possessive(child.name)) \(t.stars > 1 ? "stars" : "star")")
            await load()
        } catch let r as CoreRefusal { failure = r.words(for: .saving) } catch {}
    }

    private func give(_ g: Goal, name: String?) async {
        guard grownUp else { return }
        do {
            let d = try await store.change { [today = store.today] in try await $0.giveReward(g.target, on: today) }
            Haptics.success()
            router.show(ChoresWords.given(g, name: name), undo: { await store.undo(d.entry) })
            await load()
        } catch let r as CoreRefusal { failure = r.words(for: .saving) } catch {}
    }

    private func removeChore(_ id: ChartTarget) async {
        guard grownUp else { return }
        do {
            let d = try await store.change { try await $0.removeChore(id) }
            router.show("Removed. The stars it earned stay.", undo: { await store.undo(d.entry) })
            await load()
        } catch let r as CoreRefusal { failure = r.words(for: .saving) } catch {}
    }

    private func removeReward(_ id: ChartTarget) async {
        guard grownUp else { return }
        do {
            let d = try await store.change { try await $0.removeReward(id) }
            router.show("Removed.", undo: { await store.undo(d.entry) })
            await load()
        } catch let r as CoreRefusal { failure = r.words(for: .saving) } catch {}
    }
}

extension Goal: Identifiable {
    var id: RowID { reward }
}

/// Where Saving for starts, for the reward notification to scroll to.
struct GoalsAnchor: Hashable {}

/// A goal's stars as a track: filled up to what's counted, outlined after. Long goals become a bar of sun.
struct StarTrack: View {
    let have: Int
    let need: Int
    static let countedUpTo = 20
    var body: some View {
        Group {
            // Up to twenty stars are counted one by one (the guide, as on Android and the Mac); beyond that they
            // read as a bar of sun.
            if need <= StarTrack.countedUpTo {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 12, maximum: 12), spacing: 2)], alignment: .leading, spacing: 2) {
                    ForEach(0..<max(need, 0), id: \.self) { i in StarMark(filled: i < have, size: 12) }
                }
                .frame(maxWidth: CGFloat(max(1, need)) * 14, alignment: .leading)
            } else {
                GeometryReader { geo in
                    ZStack(alignment: .leading) {
                        Capsule().fill(Palette.hairline)
                        Capsule().fill(SunUse.stars.colour).frame(width: geo.size.width * min(1, CGFloat(have) / CGFloat(max(need, 1))))
                    }
                }
                .frame(height: 8)
            }
        }
        .accessibilityElement()
        .accessibilityLabel("\(min(have, need)) of \(need) stars")
    }
}

/// The reward-reached moment: the child's face (or the family's) with the ring of light, a few stars falling once,
/// and words saying what happens next. Reduce Motion: it's simply there.
struct ChoresRewardMoment: ViewModifier {
    @Binding var moment: (Goal, String?)?
    @Environment(HomeStore.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var ring = 0
    @State private var fallen = false

    func body(content: Content) -> some View {
        // Over everything, wherever it was set off from (Today's row, the chart).
        content.fullScreenCover(isPresented: Binding(get: { moment != nil }, set: { if !$0 { moment = nil } })) {
            if let m = moment {
                let g = m.0, name = m.1
                ZStack {
                    Palette.night.opacity(0.92).ignoresSafeArea()
                    if !reduceMotion {
                        ForEach(0..<14, id: \.self) { i in
                            StarMark(size: CGFloat(14 + (i % 3) * 6))
                                .offset(x: CGFloat((i * 53) % 300) - 150, y: fallen ? 420 : -420)
                                .animation(.easeIn(duration: 1.6).delay(Double(i % 6) * 0.15), value: fallen)
                        }
                    }
                    ScrollView {
                    VStack(spacing: Space.m) {
                        let child = g.child.flatMap { id in store.lists.people.first { $0.id == id } }
                        Group {
                            if let child { PictureView(picture: child.picture, name: child.name, id: child.id, size: .page) }
                            else { Image(systemName: ChoresWords.rewardSymbol(g.icon)).font(.system(size: 54)).foregroundStyle(Palette.cream).frame(width: 96, height: 96) }
                        }
                        .ringOfLight(trigger: ring)
                        Text(ChoresWords.reached(g, name: name)).hfText(.display).foregroundStyle(Palette.cream).multilineTextAlignment(.center)
                        Text("\(g.stars) stars. A grown-up marks it given.").hfText(.lead).foregroundStyle(Palette.cream.opacity(0.85)).multilineTextAlignment(.center)
                        Button("Back to chores") { moment = nil }.buttonStyle(.main).padding(.top, Space.m)
                    }
                    .padding(Space.xl)
                    }
                    .defaultScrollAnchor(.center, for: .alignment)
                }
                .onAppear { ring += 1; fallen = true; Haptics.success() }
                .onDisappear { fallen = false }
                .presentationBackground(.clear)
            }
        }
        .transaction { $0.disablesAnimations = reduceMotion }
    }
}

extension View {
    /// Plays the reward-reached moment when `moment` is set.
    func rewardMoment(_ moment: Binding<(Goal, String?)?>) -> some View { modifier(ChoresRewardMoment(moment: moment)) }
}

/// The chore chart's layout by width. Checked in Tests/PolishLayoutTests.swift.
enum ChoresLayout {
    /// The children side by side from medium up (two to four of them, short of the accessibility sizes).
    static func columns(tier: WidthTier, children: Int, typeSize: DynamicTypeSize) -> Bool {
        tier != .compact && (2...4).contains(children) && !typeSize.isAccessibilitySize
    }
    /// A column's card corners, as a grouped list's.
    static let cardRadius: CGFloat = 20
    /// Where a rule between chores starts: under the chore's words, past its symbol.
    static let ruleInset: CGFloat = 36 + Space.s
}
