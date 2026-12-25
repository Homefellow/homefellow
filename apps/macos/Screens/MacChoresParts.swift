import SwiftUI

// The pieces the chart and a child's "Your chores" on Today share on a Mac (ChoresToday.swift and ChoresScreen.swift
// on the iPhone): one chore for one child, its picture tile in the child's colour, a row of star marks, a goal's
// track, and the reward-reached moment.

/// A chore's picture in a tile: the child's colour on paper, filled in their colour once ticked.
struct MacChoreTile: View {
    let icon: String
    var colour: Color = MacPalette.ink
    var done = false
    var side: CGFloat = 30
    /// On a tile already washed in the child's colour, the picture stands on the card's white.
    var onTint = false

    var body: some View {
        Image(systemName: ChoresWords.symbol(icon))
            .font(.system(size: side * 0.5, weight: .semibold))
            .foregroundStyle(done ? MacPalette.sheet : colour)
            .frame(width: side, height: side)
            .background(done ? colour : onTint ? MacPalette.row : MacPalette.paper, in: RoundedRectangle(cornerRadius: side * 0.3, style: .continuous))
            .accessibilityHidden(true)
    }
}

/// One to three stars, side by side.
struct MacStarMarks: View {
    let count: Int
    var size: CGFloat = 11
    var colour: Color = MacPalette.sun

    var body: some View {
        HStack(spacing: 1) { ForEach(0..<max(count, 0), id: \.self) { _ in MacStar(size: size, colour: colour) } }
            .accessibilityElement()
            .accessibilityLabel(ChoresWords.stars(count))
    }
}

/// A goal's stars as a track: marks filled up to what's counted, outlined after; past 20, a bar of sun.
struct MacStarTrack: View {
    let have: Int
    let need: Int

    var body: some View {
        // The stars as marks, as the children see them on their phones (docs/app.md section 24); past 20, a bar of
        // sun in a hairline capsule.
        Group {
            if MacChoresRules.trackIsMarks(need) {
                HStack(spacing: 3) {
                    ForEach(0..<max(need, 0), id: \.self) { i in
                        Image(systemName: i < have ? "star.fill" : "star")
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(i < have ? MacPalette.sun : MacPalette.ink3.opacity(0.7))
                    }
                }
                .fixedSize()
            } else {
                GeometryReader { geo in
                    ZStack(alignment: .leading) {
                        Capsule().fill(MacPalette.hairline)
                        Capsule().fill(MacPalette.sun).frame(width: max(8, geo.size.width * min(1, CGFloat(have) / CGFloat(max(need, 1)))))
                    }
                }
                .frame(height: 8)
            }
        }
        .accessibilityElement()
        .accessibilityLabel("\(min(have, need)) of \(need) stars")
    }
}

/// The round check: outlined in the child's colour, filled with a tick once done.
struct MacChoreCheck: View {
    let done: Bool
    let colour: Color

    var body: some View {
        ZStack {
            Circle().strokeBorder(colour, lineWidth: 2)
            if done {
                Circle().fill(colour)
                Image(systemName: "checkmark").font(.system(size: 10, weight: .bold)).foregroundStyle(MacPalette.sheet)
            }
        }
        .frame(width: 22, height: 22)
        .frame(width: MacSpace.xl, height: MacSpace.xl)
        .contentShape(Rectangle())
    }
}

/// One chore for one child: its picture, title, how often and its stars (or when it was done, where and by whom),
/// and the check that fills in the child's colour.
struct MacChoreRow: View {
    let store: HomeStore
    let chore: ChoreToday
    let child: ChildChores
    /// A grown-up can take a ticked one back (asked first); a child can't.
    let canTakeBack: Bool
    var readOnly = false
    let tick: () async -> Void
    var takeBack: (() -> Void)? = nil

    var body: some View {
        let colour = MacPalette.person(child.colour)
        let enabled = MacChoresRules.checkEnabled(done: chore.done != nil, canTakeBack: canTakeBack, readOnly: readOnly)
        return Button {
            guard enabled else { return }
            if chore.done == nil { Task { await tick() } } else { takeBack?() }
        } label: {
            HStack(spacing: MacSpace.s) {
                MacChoreTile(icon: chore.icon, colour: colour, done: chore.done != nil, side: 38)
                VStack(alignment: .leading, spacing: 2) {
                    Text(chore.title)
                        .font(.macRowTitle)
                        .foregroundStyle(chore.done != nil ? MacPalette.ink2 : MacPalette.ink)
                        .strikethrough(chore.done != nil, color: MacPalette.ink2)
                        .fixedSize(horizontal: false, vertical: true)
                    if let t = chore.done {
                        Text(ChoresWords.done(t, child: child.child, byName: t.by.flatMap { store.entity($0)?.name }, zone: store.zone))
                            .macText(.small).foregroundStyle(MacPalette.ink2)
                    } else {
                        HStack(spacing: MacSpace.xxs) {
                            Text(ChoresWords.often(chore.days)).macText(.small).foregroundStyle(MacPalette.ink2)
                            MacStarMarks(count: chore.stars)
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                MacChoreCheck(done: chore.done != nil, colour: colour)
            }
            .padding(.horizontal, MacSpace.xs)
            .padding(.vertical, MacSpace.xs)
            .frame(maxWidth: .infinity, minHeight: 54, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover(bleed: 0, vertical: 0, radius: MacCard.inner))
        .disabled(!enabled)
        .accessibilityLabel(chore.done == nil ? "Tick \(chore.title) for \(child.name)"
                            : (canTakeBack ? "Take back \(chore.title) for \(child.name)" : "\(chore.title), done"))
    }
}

// MARK: The reward moment

/// The reward-reached moment, over the window: the child's face (or the reward's picture, for the family's) in a
/// ring of light, a few stars falling once, "Nora reached movie night", "20 stars. A grown-up marks it given." and
/// one button, Back to chores. Reduce Motion: no stars fall. When one tick reaches two, the family's plays after.
struct MacRewardMoment: ViewModifier {
    @Binding var queue: [(Goal, String?)]
    let store: HomeStore

    func body(content: Content) -> some View {
        content.sheet(isPresented: Binding(get: { !queue.isEmpty }, set: { if !$0, !queue.isEmpty { queue.removeFirst() } })) {
            if let m = queue.first {
                MacRewardMomentView(goal: m.0, name: m.1, store: store) { queue.removeFirst() }
                    .id(m.0.reward)
            }
        }
    }
}

struct MacRewardMomentView: View {
    /// Where a falling star runs: in the two bands outside the middle 320 pt that the face and the words use.
    static func starX(_ i: Int) -> CGFloat {
        let side: CGFloat = i % 2 == 0 ? -1 : 1
        return side * CGFloat(172 + (i * 37) % 80)
    }

    let goal: Goal
    let name: String?
    let store: HomeStore
    let close: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var fallen = false
    @State private var lit = false

    var body: some View {
        ZStack {
            MacPalette.night
            if !reduceMotion {
                // The stars fall down the sky either side of the face and the words, never across a letter.
                ForEach(0..<14, id: \.self) { i in
                    MacStar(size: CGFloat(12 + (i % 3) * 5))
                        .offset(x: MacRewardMomentView.starX(i), y: fallen ? 260 : -260)
                        .animation(.easeIn(duration: 1.6).delay(Double(i % 6) * 0.15), value: fallen)
                }
            }
            VStack(spacing: MacSpace.m) {
                Group {
                    if let child = goal.child.flatMap({ id in store.lists.people.first { $0.id == id } }) {
                        MacAvatarView(store: store, id: child.id, name: child.name, picture: child.picture, size: 88)
                    } else {
                        Image(systemName: ChoresWords.rewardSymbol(goal.icon)).font(.system(size: 44)).foregroundStyle(MacPalette.cream)
                            .frame(width: 88, height: 88)
                    }
                }
                .overlay(Circle().strokeBorder(MacPalette.sun, lineWidth: 3).padding(-6).opacity(lit ? 1 : 0.4))
                .shadow(color: MacPalette.sun.opacity(lit ? 0.8 : 0), radius: lit ? 18 : 0)
                Text(ChoresWords.reached(goal, name: name)).macText(.display).foregroundStyle(MacPalette.cream).multilineTextAlignment(.center)
                Text("\(goal.stars) stars. A grown-up marks it given.").macText(.lead).foregroundStyle(MacPalette.cream.opacity(0.85))
                    .multilineTextAlignment(.center)
                Button("Back to chores", action: close).buttonStyle(.macPrimary).keyboardShortcut(.defaultAction).padding(.top, MacSpace.s)
            }
            .padding(MacSpace.xl)
        }
        .frame(width: 520, height: 440)
        .clipped()
        // Every modal's close, at its top trailing corner (Escape too); Back to chores takes Return.
        .overlay(alignment: .topTrailing) {
            MacModalClose(escapes: true, action: close)
                .padding(.top, MacModal.closeInset)
                .padding(.trailing, MacModal.closeInset)
        }
        .onAppear {
            fallen = true
            withAnimation(reduceMotion ? nil : .easeOut(duration: 0.9)) { lit = true }
        }
    }
}

extension View {
    /// Plays the reward-reached moment for each goal in `queue`, one after another.
    func macRewardMoment(_ queue: Binding<[(Goal, String?)]>, store: HomeStore) -> some View {
        modifier(MacRewardMoment(queue: queue, store: store))
    }
}
