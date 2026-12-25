import SwiftUI

// New chore and New reward on a Mac (ChoreSheets.swift on the iPhone), as sheets with the iPhone's choices and words.
// A chore: its name (the common chores fill in the name and its picture together), for whom (the chart's children,
// by face, nobody chosen to begin with), how often (Every day, Some days, Once a week, then the days), one to three
// stars, and the picture a child who can't read goes by. A reward: what, whose stars (one child's own, or everyone's
// together), how many reach it (10, 15, 20, 30, 40 or 60) and its picture. A refusal is said in the sheet.

/// The chart's children to choose from by face, each ringed in their own colour and ticked once chosen.
struct MacFacePick: View {
    let store: HomeStore
    let children: [ChildChores]
    let chosen: Set<RowID>
    let tap: (RowID) -> Void

    var body: some View {
        MacFlowLayout(spacing: MacSpace.s) {
            ForEach(children) { c in
                MacFaceChoice(store: store, id: c.child, name: c.name, picture: c.picture, colour: c.colour,
                              chosen: chosen.contains(c.child)) { tap(c.child) }
            }
        }
    }
}

// MARK: A chore

struct MacChoreSheet: View {
    let store: HomeStore
    let children: [ChildChores]
    var editing: Chore? = nil
    /// Called with what was saved and whether it falls today, or nil when cancelled or removed.
    let done: ((id: RowID, dueToday: Bool)?) -> Void
    var onRemoved: ((EntryID?) -> Void)? = nil

    @State private var title: String
    @State private var icon: String?
    @State private var who: Set<RowID>
    @State private var often: MacChoresRules.Often
    @State private var days: Set<Int>
    @State private var stars: Int
    @State private var confirmRemove = false
    @State private var failure: String?
    @State private var busy = false
    @Environment(\.colorScheme) private var scheme

    init(store: HomeStore, children: [ChildChores], editing: Chore? = nil, done: @escaping ((id: RowID, dueToday: Bool)?) -> Void,
         onRemoved: ((EntryID?) -> Void)? = nil) {
        self.store = store
        self.children = children
        self.editing = editing
        self.done = done
        self.onRemoved = onRemoved
        if let c = editing {
            let (o, d) = MacChoresRules.often(from: c.days)
            _title = State(initialValue: c.title)
            _icon = State(initialValue: c.icon)
            _who = State(initialValue: Set(c.forWhom))
            _often = State(initialValue: o)
            _days = State(initialValue: d)
            _stars = State(initialValue: MacChoresRules.choreStars(editing: c.stars))
        } else {
            _title = State(initialValue: "")
            _icon = State(initialValue: nil)
            _who = State(initialValue: [])
            _often = State(initialValue: .everyDay)
            _days = State(initialValue: MacChoresRules.startingDays)
            _stars = State(initialValue: 1)
        }
    }

    private var mask: Int { MacChoresRules.mask(often, days: days) }

    var body: some View {
        MacModalSheet(editing == nil ? "New chore" : "Edit chore", width: 520, spacing: MacSpace.l, close: { done(nil) }) {
            // The common chores are a menu at the field's end, so the form starts with For and How often.
            HStack(spacing: MacSpace.xs) {
                MacField("Chore", text: $title, prompt: "Feed the pet", style: .lead)
                if editing == nil {
                    Menu {
                        ForEach(ChoresWords.common, id: \.0) { name, pic in
                            Button { title = name; icon = pic } label: { Label(name, systemImage: ChoresWords.symbol(pic)) }
                        }
                    } label: {
                        Image(systemName: "lightbulb")
                    }
                    .menuStyle(.button)
                    .buttonStyle(MacHeaderSymbolStyle(side: 38))
                    .menuIndicator(.hidden)
                    .fixedSize()
                    .help("Common chores")
                    .accessibilityLabel("Common chores")
                }
            }
            // The Mac's columns form: ink 2 labels in their column, one family of controls each.
            Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: MacSpace.s, verticalSpacing: MacSpace.m) {
                GridRow(alignment: .top) {
                    MacFormLabel("For", beside: 44)
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        MacFacePick(store: store, children: children, chosen: who) { id in
                            if who.contains(id) { who.remove(id) } else { who.insert(id) }
                        }
                        // Nobody to give it to yet: say where children are added.
                        if children.isEmpty {
                            Text(ChoresWords.addChildrenFirst).macText(.body).foregroundStyle(MacPalette.ink2)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
                GridRow {
                    MacFormLabel("How often")
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        HStack(spacing: MacSpace.xs) {
                            ForEach(MacChoresRules.Often.allCases, id: \.self) { o in
                                MacTap(label: o.rawValue, chosen: often == o) { often = o; days = MacChoresRules.choose(o, days: days) }
                            }
                        }
                        if often != .everyDay {
                            HStack(spacing: 6) {
                                ForEach(0..<7, id: \.self) { d in
                                    let on = days.contains(d)
                                    Button { days = MacChoresRules.toggle(d, in: days, often: often) } label: {
                                        Text(String(MacChoresRules.dayNames[d].prefix(1))).macText(.item)
                                            .foregroundStyle(on ? MacPalette.sheet : MacPalette.ink)
                                            .frame(width: 32, height: 32)
                                            .background(on ? MacPalette.ink : MacPalette.row, in: Circle())
                                            .overlay(Circle().strokeBorder(on ? Color.clear : MacPalette.ink.opacity(MacFieldBox.edge)))
                                            .contentShape(Circle())
                                    }
                                    .buttonStyle(.macTileHover(.circle, active: !on))
                                    .help(MacChoresRules.dayLong[d])
                                    .accessibilityLabel(MacChoresRules.dayLong[d])
                                    .accessibilityAddTraits(on ? .isSelected : [])
                                }
                            }
                        }
                    }
                }
                GridRow {
                    MacFormLabel("Stars")
                    HStack(spacing: MacSpace.xs) {
                        ForEach(MacChoresRules.choreStars, id: \.self) { n in
                            Button { stars = n } label: {
                                // Chosen in the dark look the capsule is cream: its stars take the navy to read.
                                MacStarMarks(count: n, size: 13, colour: stars == n && scheme == .dark ? MacPalette.sheet : MacPalette.sun)
                            }
                            .buttonStyle(.macCapsule(chosen: stars == n))
                            .accessibilityLabel(ChoresWords.stars(n))
                        }
                    }
                }
                GridRow(alignment: .top) {
                    MacFormLabel("Picture", beside: MacIconTile.side)
                    MacFlowLayout(spacing: MacIconTile.gap) {
                        ForEach(ChoresWords.pictures, id: \.self) { p in
                            MacIconTile(symbol: ChoresWords.symbol(p), name: ChoresWords.pictureName(p), chosen: icon == p) { icon = p }
                        }
                    }
                }
            }
        } foot: {
            MacSheetFoot(failure: failure) {
                if editing != nil {
                    Button("Remove chore…", role: .destructive) { confirmRemove = true }.buttonStyle(.macDestructive).disabled(busy)
                }
            } cancel: { done(nil) } main: {
                (title: editing == nil ? "Add chore" : "Save",
                 enabled: !busy && MacChoresRules.choreReady(title: title, who: who, mask: mask),
                 action: { Task { await save() } })
            }
        }
        .confirmationDialog(MacAskFirst.removeChore(editing?.title ?? "this chore"), isPresented: $confirmRemove, titleVisibility: .visible) {
            Button("Remove chore", role: .destructive) { Task { await remove() } }
            Button("Cancel", role: .cancel) {}
        }
    }

    private func save() async {
        let trimmed = title.trimmed
        let forWhom = children.map(\.child).filter { who.contains($0) }
        let dueToday = MacChoresRules.dueToday(mask: mask, today: store.today)
        busy = true
        defer { busy = false }
        do {
            if let editing {
                let change = ChoreChange(title: trimmed, icon: icon ?? editing.icon, days: mask, stars: stars, forWhom: forWhom)
                _ = try await store.change { try await $0.changeChore(editing.target, change) }
                done((editing.id, dueToday))
            } else {
                let chore = NewChore(title: trimmed, icon: icon ?? "star", days: mask, stars: stars, forWhom: forWhom)
                let d = try await store.change { try await $0.addChore(chore) }
                done((d.id, dueToday))
            }
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func remove() async {
        guard let editing else { return }
        busy = true
        defer { busy = false }
        do {
            let d = try await store.change { try await $0.removeChore(editing.target) }
            onRemoved?(d.entry)
            done(nil)
        } catch {
            failure = MacWords.failure(error)
        }
    }
}

// MARK: A reward

struct MacRewardSheet: View {
    let store: HomeStore
    let children: [ChildChores]
    let family: Goal?
    var editing: Goal? = nil
    let done: (Bool) -> Void
    var onRemoved: ((EntryID?) -> Void)? = nil

    @State private var title: String
    @State private var together: Bool
    @State private var who: RowID?
    @State private var stars: Int
    /// The stars the core offers, read when the sheet opens.
    @State private var offered: [Int] = []
    @State private var icon: String
    @State private var confirmRemove = false
    @State private var failure: String?
    @State private var busy = false

    init(store: HomeStore, children: [ChildChores], family: Goal?, editing: Goal? = nil, done: @escaping (Bool) -> Void,
         onRemoved: ((EntryID?) -> Void)? = nil) {
        self.store = store
        self.children = children
        self.family = family
        self.editing = editing
        self.done = done
        self.onRemoved = onRemoved
        _title = State(initialValue: editing?.title ?? "")
        _together = State(initialValue: editing.map { $0.child == nil } ?? false)
        _who = State(initialValue: editing?.child)
        _stars = State(initialValue: editing?.stars ?? MacChoresRules.rewardStarsStart)
        _icon = State(initialValue: editing?.icon ?? "gift")
    }

    /// The labels' column: wide enough for "Stars to reach it" on one line.
    private static let labels: CGFloat = 112

    var body: some View {
        MacModalSheet(editing == nil ? "New reward" : "Edit reward", width: 520, spacing: MacSpace.l, close: { done(false) }) {
            MacField("Reward", text: $title, prompt: "Movie night", style: .lead)
            Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: MacSpace.s, verticalSpacing: MacSpace.m) {
                if editing == nil {
                    GridRow {
                        MacFormLabel("Whose stars", width: Self.labels)
                        HStack(spacing: MacSpace.xs) {
                            MacTap(label: "One child's own", chosen: !together) { together = false }
                            MacTap(label: "Everyone's together", chosen: together) { together = true }
                        }
                    }
                    if !together {
                        GridRow(alignment: .top) {
                            MacFormLabel("For", width: Self.labels, beside: 44)
                            VStack(alignment: .leading, spacing: MacSpace.xs) {
                                MacFacePick(store: store, children: children, chosen: who.map { [$0] } ?? []) { who = $0 }
                                if children.isEmpty {
                                    Text(ChoresWords.addChildrenFirst).macText(.body).foregroundStyle(MacPalette.ink2)
                                        .fixedSize(horizontal: false, vertical: true)
                                }
                            }
                        }
                    }
                }
                GridRow {
                    MacFormLabel("Stars to reach it", width: Self.labels)
                    HStack(spacing: MacSpace.xs) {
                        ForEach(MacChoresRules.rewardStarChoices(offered: offered, current: stars), id: \.self) { n in
                            MacTap(label: "\(n)", chosen: stars == n) { stars = n }
                        }
                    }
                }
                GridRow(alignment: .top) {
                    MacFormLabel("Picture", width: Self.labels, beside: MacIconTile.side)
                    VStack(alignment: .leading, spacing: MacSpace.s) {
                        MacFlowLayout(spacing: MacIconTile.gap) {
                            ForEach(ChoresWords.rewardPictures, id: \.self) { p in
                                MacIconTile(symbol: ChoresWords.rewardSymbol(p), name: ChoresWords.rewardPictureName(p), chosen: icon == p) { icon = p }
                            }
                        }
                        if editing == nil {
                            Text(ChoresWords.rewardLine(together: together, who: who, children: children, family: family))
                                .macText(.small).foregroundStyle(MacPalette.ink2)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
            }
        } foot: {
            MacSheetFoot(failure: failure) {
                if editing != nil {
                    Button("Remove reward…", role: .destructive) { confirmRemove = true }.buttonStyle(.macDestructive).disabled(busy)
                }
            } cancel: { done(false) } main: {
                (title: editing == nil ? "Add reward" : "Save",
                 enabled: !busy && ChoresWords.rewardReady(title: title, editing: editing != nil, together: together, who: who),
                 action: { Task { await save() } })
            }
        }
        .task { if let o = try? await store.read({ try await $0.rewardStarChoices() }) { offered = o } }
        .confirmationDialog(MacAskFirst.removeReward(editing?.title ?? "this reward"), isPresented: $confirmRemove, titleVisibility: .visible) {
            Button("Remove reward", role: .destructive) { Task { await remove() } }
            Button("Cancel", role: .cancel) {}
        }
    }

    private func save() async {
        let trimmed = title.trimmed
        busy = true
        defer { busy = false }
        do {
            if let editing {
                _ = try await store.change { [icon, stars] in try await $0.changeReward(editing.target, title: trimmed, icon: icon, stars: stars) }
            } else {
                let reward = NewReward(title: trimmed, icon: icon, stars: stars, child: together ? nil : who)
                let previous = ChoresWords.replacing(together: together, who: who, children: children, family: family)
                _ = try await store.change { try await $0.addReward(reward, replacing: previous) }
            }
            done(true)
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func remove() async {
        guard let editing else { return }
        busy = true
        defer { busy = false }
        do {
            let d = try await store.change { try await $0.removeReward(editing.target) }
            onRemoved?(d.entry)
            done(false)
        } catch {
            failure = MacWords.failure(error)
        }
    }
}
