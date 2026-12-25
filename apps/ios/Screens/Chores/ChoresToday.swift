import SwiftUI

// docs/app.md section 24, chores on Today. On a grown-up's phone: one row of the children's faces, each in their
// colour with their stars and what's left today, opening the chart. On a child's own device: their chores lead
// Today, each ticked for its stars, with what they're saving for under them. Chores never crowd What needs you.

/// Today's chores, as rows of Today's list: the faces row on a grown-up's phone, a child's own chores on theirs.
struct ChoresOnToday: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var chart: ChoresDay = .empty
    @State private var moment: (Goal, String?)?
    @State private var nextMoment: (Goal, String?)?
    /// On a child's device, Today shows their chores first; elsewhere, the faces row.
    let childsOwn: Bool
    /// In a board's panel, which has its own heading: the children only.
    var inPanel = false

    var body: some View {
        // One row, always there (a list skips a row of nothing), holding whatever the chart has today.
        VStack(alignment: .leading, spacing: 0) {
            if childsOwn { childRows } else { facesRow }
        }
        .frame(minHeight: 1)
        .plainRow(separator: false)
        .task(id: store.revision) { await load() }
        .rewardMoment($moment)
        .onChange(of: moment == nil) { _, dismissed in
            if dismissed, let queued = nextMoment {
                nextMoment = nil
                moment = queued
            }
        }
    }

    // MARK: A grown-up's phone

    @ViewBuilder
    private var facesRow: some View {
        if !chart.children.isEmpty, inPanel {
            ChoresWayIn {
                HStack(alignment: .top, spacing: Space.m) {
                    ForEach(chart.children) { c in ChildBeside(child: c, chores: !chart.chores.isEmpty) }
                }
                .padding(.top, Space.xs)
                .padding(.bottom, Space.xs)
                .contentShape(Rectangle())
            }
            .accessibilityHint("Opens the chores")
        } else if !chart.children.isEmpty {
            ChoresWayIn {
                VStack(alignment: .leading, spacing: 0) {
                    // The heading over a hairline, as What needs you's; its trailing "Stars ›" reads as the way in.
                    HStack(alignment: .firstTextBaseline) {
                        Text("Chores").hfText(.heading).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                        Spacer()
                        // In ink, as a way in: ink 2 read as disabled.
                        HStack(spacing: Space.xxs) {
                            Text("Stars").hfText(.body)
                            Image(systemName: "chevron.right").font(.caption.weight(.semibold))
                        }
                        .foregroundStyle(Palette.ink)
                    }
                    .padding(.bottom, Space.xs)
                    Hairline()
                    if typeSize.isAccessibilitySize {
                        VStack(alignment: .leading, spacing: Space.m) {
                            ForEach(chart.children) { c in ChildBeside(child: c, chores: !chart.chores.isEmpty) }
                        }
                        .padding(.top, Space.s)
                    } else if chart.children.count <= ChoresTodayLayout.besideUpTo {
                        // A few children: each one's face with their name, stars, what's left and what they're saving
                        // for, side by side across the width, faces on the margin.
                        HStack(alignment: .top, spacing: Space.m) {
                            ForEach(chart.children) { c in ChildBeside(child: c, chores: !chart.chores.isEmpty) }
                        }
                        .padding(.top, Space.s)
                    } else {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(alignment: .top, spacing: Space.m) {
                                ForEach(chart.children) { c in ChildFace(child: c, chores: !chart.chores.isEmpty) }
                            }
                            .padding(.vertical, Space.xxs)
                        }
                        .contentMargins(.horizontal, 0, for: .scrollContent)
                        .padding(.top, Space.s)
                    }
                }
                .contentShape(Rectangle())
            }
            .accessibilityHint("Opens the chores")
            .padding(.top, Space.l)
            .padding(.bottom, Space.s)
        }
    }

    // MARK: A child's own device

    @ViewBuilder
    private var childRows: some View {
        if let me = store.me, let mine = chart.children.first(where: { $0.child == me }),
           (!mine.chores.isEmpty || mine.goal != nil || chart.family != nil) {
            VStack(alignment: .leading, spacing: 0) {
                Button { router.openApp(.chores(ChoresRoute())) } label: {
                    HStack {
                        Text("Your chores").hfText(.heading).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                        Spacer()
                        HStack(spacing: Space.xxs) {
                            StarMark()
                            Text("\(mine.stars)").hfText(.small).foregroundStyle(Palette.ink)
                            Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(Palette.ink3)
                        }
                        .accessibilityElement(children: .combine).accessibilityLabel("\(mine.stars) stars")
                    }
                    .padding(.bottom, Space.xs)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
                .accessibilityHint("Opens the chores")
                ForEach(mine.chores) { c in
                    Hairline()
                    ChoreRow(chore: c, child: mine, canTakeBack: false, readOnly: store.cannotChange) { await tick(c, for: mine) }
                }
                if let g = mine.goal {
                    Text("\(g.title): \(ChoresWords.goal(g))")
                        .hfText(.body).foregroundStyle(Palette.ink2)
                        .padding(.top, Space.xs)
                }
                if let f = chart.family {
                    Text("\(f.title), together: \(ChoresWords.goal(f))")
                        .hfText(.body).foregroundStyle(Palette.ink2)
                        .padding(.top, Space.xxs)
                }
            }
            .padding(.bottom, Space.m)
        }
    }

    private func tick(_ c: ChoreToday, for child: ChildChores) async {
        guard !store.cannotChange, c.done == nil else { return }
        let before = chart
        do {
            let d = try await store.change { [today = store.today] in try await $0.tickChore(c.target, child: child.child, on: today) }
            guard d.entry != nil else { await load(); return }
            Haptics.success()
            router.show("You got \(ChoresWords.stars(c.stars))")
            await load()
            let reached = ChoresWords.newlyReached(before: before, after: chart, child: child.child)
            if let first = reached.first {
                moment = first
                nextMoment = reached.dropFirst().first
            }
        } catch {}
    }

    private func load() async {
        await ListsLook.seedIfAsked(store)
        guard let c = try? await store.read({ [today = store.today] in try await $0.chores(on: today) }) else { return }
        chart = c
        // The grown-ups hear when a goal is reached, wherever it was ticked.
        if RewardsTold.tells(store) {
            for (g, name) in RewardsTold.newlyReached(c) { RewardsTold.notify(g, name: name, revision: store.status?.accessRevision) }
        }
    }
}

/// The way into the chart from Today: pushed on the phone; at wide, Chores' own place in the sidebar, so the
/// sidebar's highlight follows where you are.
private struct ChoresWayIn<Label: View>: View {
    @ViewBuilder let label: () -> Label
    @Environment(\.widthTier) private var tier
    @Environment(Router.self) private var router

    var body: some View {
        if tier == .wide {
            Button { router.choose(.place(.chores)) } label: { label() }.buttonStyle(.padRow)
        } else {
            // A button, not a list's link: the heading's "Stars ›" is the row's one chevron.
            Button { router.openApp(.chores(ChoresRoute())) } label: { label() }.buttonStyle(.padRow)
        }
    }
}

/// How Today shows the children's chores.
enum ChoresTodayLayout {
    /// Up to this many children stand side by side with their lines; more scroll as faces.
    static let besideUpTo = 3
}

/// One child beside the others on Today: their face ringed in their colour, then their name, stars and what's left,
/// and what they're saving for.
struct ChildBeside: View {
    @Environment(\.dynamicTypeSize) private var typeSize
    let child: ChildChores
    let chores: Bool

    var body: some View {
        HStack(alignment: .top, spacing: Space.s) {
            PictureView(picture: child.picture, name: child.name, id: child.child, size: .picker)
                .padding(2)
                .overlay(Circle().strokeBorder(Palette.person(child.colour), lineWidth: 2))
            VStack(alignment: .leading, spacing: 2) {
                Text(child.name).hfText(.item).foregroundStyle(Palette.ink).lineLimit(typeSize.isAccessibilitySize ? nil : 1)
                HStack(spacing: Space.xxs) {
                    StarMark(size: 12)
                    Text("\(child.stars)")
                    if chores { Text("· \(ChoresWords.left(child.left))") }
                }
                .hfText(.body).foregroundStyle(Palette.ink2)
                if let g = child.goal {
                    // The track first, so the children's tracks sit on one line however their goals wrap.
                    GoalTrack(goal: g, colour: Palette.person(child.colour))
                        .padding(.vertical, Space.xxs)
                    // Its own size, wrapping to a second line in a narrow cell rather than shrinking (docs/app.md, Type).
                    Text(g.title).hfText(.small).foregroundStyle(Palette.ink2).lineLimit(typeSize.isAccessibilitySize ? nil : 2).fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}

/// A goal's progress: a thin track in the child's colour, so how close they are reads at a glance.
struct GoalTrack: View {
    let goal: Goal
    let colour: Color

    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                Capsule().fill(Palette.hairline)
                Capsule().fill(SunUse.stars.colour)
                    .frame(width: g.size.width * CGFloat(min(1, Double(goal.have) / Double(max(1, goal.stars)))))
            }
        }
        .frame(height: 4)
        .frame(maxWidth: 120)
        .accessibilityLabel(ChoresWords.goal(goal))
    }
}

/// One child in Today's row: their face ringed in their colour, name, stars and what's left.
struct ChildFace: View {
    let child: ChildChores
    let chores: Bool
    var body: some View {
        VStack(spacing: 2) {
            PictureView(picture: child.picture, name: child.name, id: child.child, size: .picker)
                .padding(3)
                .overlay(Circle().strokeBorder(Palette.person(child.colour), lineWidth: 2.5))
            Text(child.name).hfText(.small).foregroundStyle(Palette.ink)
            HStack(spacing: 2) { StarMark(size: 12); Text("\(child.stars)").hfText(.small).foregroundStyle(Palette.ink) }
            if chores {
                Text(ChoresWords.left(child.left)).hfText(.small).foregroundStyle(Palette.ink2).multilineTextAlignment(.center)
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("\(child.name), \(child.stars) stars\(chores ? ", " + ChoresWords.left(child.left) : "")")
    }
}

/// One chore for one child: its picture, title, how often (or when it was done), its stars, and the check that
/// fills in the child's colour.
struct ChoreRow: View {
    let chore: ChoreToday
    let child: ChildChores
    /// A grown-up can take a ticked one back (asked first); a child can't.
    let canTakeBack: Bool
    var readOnly = false
    var tickedBy: String? = nil
    let tick: () async -> Void
    var takeBack: (() -> Void)? = nil
    @Environment(HomeStore.self) private var store
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .body) private var side: CGFloat = 36
    @State private var ticking = false

    var body: some View {
        let colour = Palette.person(child.colour)
        HStack(spacing: Space.s) {
            if !typeSize.isAccessibilitySize {
                Image(systemName: ChoresWords.symbol(chore.icon))
                    .font(.system(size: side * 0.5, weight: .semibold))
                    .foregroundStyle(chore.done != nil ? Palette.sheet : colour)
                    .frame(width: side, height: side)
                    .background(chore.done != nil ? colour : Palette.paper, in: RoundedRectangle(cornerRadius: side * 0.3))
                    .accessibilityHidden(true)
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(chore.title).hfText(.item).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                if let t = chore.done {
                    Text(ChoresWords.done(t, child: child.child, byName: t.by.flatMap { store.entity($0)?.name }, zone: store.zone))
                        .hfText(.body).foregroundStyle(Palette.ink2)
                } else {
                    let layout = typeSize.isAccessibilitySize
                        ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xxs))
                        : AnyLayout(HStackLayout(spacing: Space.xxs))
                    layout {
                        Text(ChoresWords.often(chore.days)).hfText(.body).foregroundStyle(Palette.ink2)
                        HStack(spacing: 1) { ForEach(0..<chore.stars, id: \.self) { _ in StarMark(size: 12) } }
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Button {
                if chore.done == nil {
                    guard !ticking else { return }
                    ticking = true
                    Task { await tick(); ticking = false }
                } else { takeBack?() }
            } label: {
                ZStack {
                    Circle().strokeBorder(colour, lineWidth: 2)
                    if chore.done != nil {
                        Circle().fill(colour)
                        Image(systemName: "checkmark").font(.system(size: 12, weight: .bold)).foregroundStyle(Palette.sheet)
                    }
                }
                .frame(width: 28, height: 28)
                .frame(width: Space.tapTarget, height: Space.tapTarget)
                .contentShape(Rectangle())
            }
            .buttonStyle(.padRow)
            .disabled(readOnly || ticking || (chore.done != nil && !canTakeBack))
            .accessibilityLabel(chore.done == nil ? "Tick \(chore.title) for \(child.name)" : (canTakeBack ? "Take back \(chore.title) for \(child.name)" : "\(chore.title), done"))
        }
        .frame(minHeight: Space.tapTarget)
        .padding(.vertical, Space.xxs)
    }
}
