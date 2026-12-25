import SwiftUI

// Chores: each child in their own column, always in the same order, with their stars, their goal filling, and
// today's chores as big tiles with pictures (a child who can't read yet knows them). The family's goal, when
// there is one, runs across the top. No ranking and no streaks: a missed day costs nothing.

struct ScreenChoresView: View {
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        let s = model.snapshot
        ScreenFrame(title: "Chores") {
            VStack(spacing: m.p(m.short ? 20 : 28)) {
                if let family = s.familyGoal { FamilyJar(goal: family) }
                if s.children.isEmpty {
                    Text("No chores yet. A grown-up sets them on a phone.")
                        .font(.screen(26, .medium, m)).foregroundStyle(Palette.ink2)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else if s.children.count > (m.portrait ? 2 : 3) {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(alignment: .top, spacing: m.p(m.portrait ? 26 : 36)) {
                            ForEach(s.children) { k in
                                ChildColumn(child: k, snapshot: s)
                                    .frame(width: m.p(m.portrait ? 400 : 380))
                            }
                        }
                    }
                } else {
                    HStack(alignment: .top, spacing: m.p(m.portrait ? 26 : 44)) {
                        ForEach(s.children) { k in ChildColumn(child: k, snapshot: s) }
                    }
                }
            }
        }
    }
}

private struct FamilyJar: View {
    let goal: ScreenGoal
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        HStack(spacing: m.p(22)) {
            Image(systemName: goal.symbol).font(.system(size: m.f(28))).foregroundStyle(Palette.ink)
                .frame(width: m.p(60), height: m.p(60)).background(Circle().fill(Palette.sunPale))
            VStack(alignment: .leading, spacing: 2) {
                Text(goal.title).font(.screen(28, .semibold, m)).foregroundStyle(Palette.ink)
                Text("Everyone's stars: \(min(goal.have, goal.stars)) of \(goal.stars)").font(.screen(20, .regular, m)).foregroundStyle(Palette.ink2)
            }
            Spacer(minLength: m.p(12))
            if goal.reached {
                Button("Mark given") { model.askToGive(goal) }.buttonStyle(.screen)
            } else {
                ProgressStars(have: goal.have, need: goal.stars, side: 20, maxWidth: m.p(460))
            }
        }
        .padding(.horizontal, m.p(28))
        .frame(minHeight: m.p(m.short ? 84 : 92))
        .background(RoundedRectangle(cornerRadius: m.p(28), style: .continuous).fill(Palette.paper))
        .accessibilityElement(children: .contain)
    }
}

private struct ChildColumn: View {
    let child: ScreenPerson
    let snapshot: ScreenSnapshot
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        let chores = snapshot.chores(of: child.id)
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: m.p(18)) {
                ScreenFace(person: child, side: m.p(m.short ? 80 : 100), ringed: true)
                Text(child.name).font(.screen(36, .semibold, m)).foregroundStyle(Palette.ink).lineLimit(1).minimumScaleFactor(0.7)
                Spacer(minLength: 0)
                StarCount(count: snapshot.stars[child.id] ?? 0, size: 40)
            }
            .padding(.bottom, m.p(m.short ? 12 : 18))
            if let g = snapshot.goal(for: child.id) { GoalStrip(goal: g) }
            ScrollView {
                VStack(spacing: m.p(12)) {
                    ForEach(chores) { c in
                        Button { model.tapChore(c) } label: { ChoreTile(chore: c, colour: child.colour.colour) }
                            .buttonStyle(TilePress())
                            .accessibilityLabel("\(c.title), \(ScreenWords.stars(c.stars))")
                            .accessibilityValue(c.done ? "Done" : "Not done")
                    }
                    if chores.isEmpty {
                        Text("No chores today.").font(.screen(22, .regular, m)).foregroundStyle(Palette.ink2).padding(.vertical, m.p(18))
                    }
                }
                .padding(.vertical, 4).padding(.horizontal, 2)
            }
            .scrollIndicators(.hidden)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }
}

private struct TilePress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.scaleEffect(configuration.isPressed ? 0.985 : 1)
    }
}

/// A child's goal: its name, how many more, and the stars filling; once reached, Mark given.
private struct GoalStrip: View {
    let goal: ScreenGoal
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        VStack(alignment: .leading, spacing: m.p(10)) {
            HStack(alignment: .firstTextBaseline) {
                Text(goal.title).font(.screen(22, .semibold, m)).foregroundStyle(Palette.ink)
                Spacer()
                Text(goal.reached ? "Reached" : "\(goal.stars - goal.have) more").font(.screen(19, .medium, m)).foregroundStyle(Palette.ink2)
            }
            ProgressStars(have: goal.have, need: goal.stars, side: 24)
            if goal.reached {
                HStack(spacing: m.p(14)) {
                    Text("A grown-up marks it given.").font(.screen(19, .regular, m)).foregroundStyle(Palette.ink2)
                    Spacer(minLength: 0)
                    Button("Mark given") { model.askToGive(goal) }.buttonStyle(.screen)
                }
            }
        }
        .padding(.vertical, m.p(14))
        .padding(.horizontal, goal.reached ? m.p(16) : 0)
        .background {
            if goal.reached { RoundedRectangle(cornerRadius: m.p(18)).fill(SunUse.justAdded.colour) }
        }
        .overlay(alignment: .top) { if !goal.reached { Rectangle().fill(Palette.hairline).frame(height: 2) } }
        .overlay(alignment: .bottom) { if !goal.reached { Rectangle().fill(Palette.hairline).frame(height: 2) } }
        .padding(.bottom, m.p(10))
        .accessibilityElement(children: .contain)
        .accessibilityLabel("\(goal.title), \(min(goal.have, goal.stars)) of \(goal.stars) stars")
    }
}

/// Stars in a row, gold as far as they've come; switches to a progress bar when the goal exceeds 20 stars.
struct ProgressStars: View {
    let have: Int
    let need: Int
    var side: CGFloat = 24
    var maxWidth: CGFloat?
    @Environment(\.screenMetrics) private var m

    var body: some View {
        Group {
            if need <= 20 {
                ScreenFlow(spacing: 3) {
                    ForEach(0..<max(0, need), id: \.self) { i in
                        Image(systemName: "star.fill").font(.system(size: m.f(side) * 0.85))
                            .frame(width: m.f(side), height: m.f(side))
                            .foregroundStyle(i < have ? ScreenInk.star : ScreenInk.starToEarn)
                    }
                }
            } else {
                GeometryReader { geo in
                    ZStack(alignment: .leading) {
                        Capsule().fill(ScreenInk.starToEarn)
                        Capsule().fill(ScreenInk.star)
                            .frame(width: geo.size.width * min(1, CGFloat(have) / CGFloat(max(need, 1))))
                    }
                }
                .frame(height: m.p(14))
            }
        }
        .frame(maxWidth: maxWidth, alignment: .leading)
        .animation(.spring(duration: 0.5), value: have)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(min(have, need)) of \(need) stars")
    }
}

private struct ChoreTile: View {
    let chore: ScreenChore
    let colour: Color
    @Environment(\.screenMetrics) private var m

    var body: some View {
        let icon = m.p(m.short ? 60 : 72)
        HStack(spacing: m.p(16)) {
            Image(systemName: chore.symbol).font(.system(size: icon * 0.5, weight: .medium))
                .foregroundStyle(chore.done ? Palette.sheet : colour)
                .frame(width: icon, height: icon)
                .background(Circle().fill(chore.done ? colour : colour.opacity(0.15)))
            VStack(alignment: .leading, spacing: m.p(6)) {
                Text(chore.title).font(.screen(25, .semibold, m)).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                HStack(spacing: 2) {
                    ForEach(0..<chore.stars, id: \.self) { _ in Image(systemName: "star.fill").font(.system(size: m.f(19))).foregroundStyle(ScreenInk.star) }
                    if let at = chore.doneAt {
                        Text("Done at \(ScreenWords.clock(at, zone: ScreenModel.shared.zone))").font(.screen(19, .medium, m)).foregroundStyle(Palette.ink).padding(.leading, 6)
                    }
                }
            }
            Spacer(minLength: 0)
            ZStack {
                Circle().strokeBorder(colour.opacity(0.45), lineWidth: 3).opacity(chore.done ? 0 : 1)
                Circle().fill(colour).opacity(chore.done ? 1 : 0)
                Image(systemName: "checkmark").font(.system(size: m.f(28), weight: .bold)).foregroundStyle(Palette.sheet)
                    .scaleEffect(chore.done ? 1 : 0.5).opacity(chore.done ? 1 : 0)
            }
            .frame(width: m.p(m.short ? 52 : 60), height: m.p(m.short ? 52 : 60))
            .overlay { StarBurst(trigger: chore.done) }
        }
        .padding(.vertical, m.p(m.short ? 8 : 12)).padding(.leading, m.p(14)).padding(.trailing, m.p(16))
        .frame(minHeight: m.p(m.short ? 84 : 100))
        .background(RoundedRectangle(cornerRadius: m.p(26), style: .continuous).fill(colour.opacity(chore.done ? 0.16 : 0.08)))
        .overlay { if !chore.done { RoundedRectangle(cornerRadius: m.p(26), style: .continuous).strokeBorder(colour.opacity(0.22), lineWidth: 2) } }
        .animation(.spring(duration: 0.35, bounce: 0.3), value: chore.done)
        .contentShape(Rectangle())
    }
}

/// A small burst of stars from a check as it's ticked: once, eight stars outward and gone in 0.8 s. Nothing with
/// Reduce Motion.
struct StarBurst: View {
    let trigger: Bool
    @State private var go = false
    @State private var shown = false

    var body: some View {
        ZStack {
            if shown {
                ForEach(0..<8, id: \.self) { i in
                    let a = Double(i) / 8 * 2 * .pi + 0.3
                    let r: CGFloat = i % 2 == 0 ? 54 : 76
                    Image(systemName: "star.fill").font(.system(size: 16)).foregroundStyle(ScreenInk.star)
                        .offset(x: go ? cos(a) * r : 0, y: go ? sin(a) * r : 0)
                        .scaleEffect(go ? 1 : 0.4)
                        .opacity(go ? 0 : 1)
                }
            }
        }
        .allowsHitTesting(false)
        .onChange(of: trigger) { old, new in
            guard new, !old, !UIAccessibility.isReduceMotionEnabled else { return }
            go = false
            shown = true
            withAnimation(.easeOut(duration: 0.8)) { go = true }
            Task { try? await Task.sleep(for: .milliseconds(850)); shown = false; go = false }
        }
    }
}
