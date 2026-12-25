import SwiftUI

// docs/app.md section 24, a new chore and a new reward. Everything is picked: what (the common chores fill in the
// name and a picture together), for whom (the children's faces), how often (every day, some days, once a week, then
// the days), how many stars, and the picture a child who can't read goes by. A reward: what, whose stars (one
// child's own, or everyone's together), and how many reach it.

struct NewChoreSheet: View {
    let children: [ChildChores]
    var editing: Chore? = nil
    /// Called with `(id, dueToday)` when saved, or `nil` when cancelled/removed.
    let done: ((id: RowID, dueToday: Bool)?) -> Void
    var onRemoved: ((EntryID?) -> Void)? = nil
    @Environment(HomeStore.self) private var store
    @State private var title: String
    @State private var icon: String?
    @State private var who: Set<RowID>
    @State private var often: Often
    @State private var days: Set<Int>
    @State private var stars: Int
    @State private var confirmRemove = false
    @State private var failure: String?
    @State private var saving = false

    init(children: [ChildChores], editing: Chore? = nil, done: @escaping ((id: RowID, dueToday: Bool)?) -> Void, onRemoved: ((EntryID?) -> Void)? = nil) {
        self.children = children
        self.editing = editing
        self.done = done
        self.onRemoved = onRemoved
        if let c = editing {
            _title = State(initialValue: c.title)
            _icon = State(initialValue: c.icon)
            _who = State(initialValue: Set(c.forWhom))
            let pickedDays = Set((0..<7).filter { c.days & (1 << $0) != 0 })
            if c.days == 127 {
                _often = State(initialValue: .everyDay)
                _days = State(initialValue: [0, 2, 4])
            } else if pickedDays.count == 1 {
                _often = State(initialValue: .onceAWeek)
                _days = State(initialValue: pickedDays)
            } else {
                _often = State(initialValue: .someDays)
                _days = State(initialValue: pickedDays.isEmpty ? [0, 2, 4] : pickedDays)
            }
            _stars = State(initialValue: max(1, min(3, c.stars)))
        } else {
            _title = State(initialValue: "")
            _icon = State(initialValue: nil)
            _who = State(initialValue: [])
            _often = State(initialValue: .everyDay)
            _days = State(initialValue: [0, 2, 4])
            _stars = State(initialValue: 1)
        }
    }

    enum Often: String, CaseIterable { case everyDay = "Every day", someDays = "Some days", onceAWeek = "Once a week" }
    private let dayNames = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
    private let dayLong = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]

    private var mask: Int {
        switch often {
        case .everyDay: 127
        case .someDays, .onceAWeek: days.reduce(0) { $0 | (1 << $1) }
        }
    }
    private var ready: Bool { !title.trimmingCharacters(in: .whitespaces).isEmpty && !who.isEmpty && mask != 0 }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.s) {
                    SheetHeading(title: editing == nil ? "New chore" : "Edit chore")
                    TextField("Feed the pet", text: $title, prompt: FieldPrompt.of("Feed the pet"))
                        .personalField()
                    if editing == nil {
                        FlowLayout(spacing: Space.xs) {
                            ForEach(ChoresWords.common, id: \.0) { name, pic in
                                Chip(label: name, symbol: ChoresWords.symbol(pic), on: title == name) { title = name; icon = pic }
                            }
                        }
                    }
                    FormHeading("For").padding(.top, Space.m)
                    FacePick(children: children, chosen: who) { id in
                        if who.contains(id) { who.remove(id) } else { who.insert(id) }
                    }
                    // Nobody to give it to yet: say where children are added.
                    if children.isEmpty {
                        Text(ChoresWords.addChildrenFirst).hfText(.body).foregroundStyle(Palette.ink2)
                    }
                    FormHeading("How often").padding(.top, Space.m)
                    FlowLayout(spacing: Space.xs) {
                        ForEach(Often.allCases, id: \.self) { o in
                            Chip(label: o.rawValue, on: often == o) {
                                often = o
                                if o == .onceAWeek { days = [days.min() ?? 5] } else if o == .someDays, days.isEmpty { days = [0, 2, 4] }
                            }
                        }
                    }
                    if often != .everyDay {
                        HomeFlowLayout(spacing: Space.xxs) {
                            ForEach(0..<7, id: \.self) { d in
                                Button {
                                    if often == .onceAWeek { days = [d] } else if days.contains(d) { days.remove(d) } else { days.insert(d) }
                                    Haptics.selection()
                                } label: {
                                    Text(String(dayNames[d].prefix(1))).hfText(.item)
                                        .foregroundStyle(days.contains(d) ? Palette.sheet : Palette.ink)
                                        .frame(minWidth: 40, minHeight: 40)
                                        .background(days.contains(d) ? Palette.ink : Palette.row, in: Circle())
                                        .overlay(Circle().strokeBorder(Palette.hairline))
                                        .frame(minWidth: Space.tapTarget, minHeight: Space.tapTarget)
                                }
                                .buttonStyle(.padRow)
                                .accessibilityLabel(dayLong[d])
                                .accessibilityAddTraits(days.contains(d) ? .isSelected : [])
                            }
                        }
                    }
                    FormHeading("Stars").padding(.top, Space.m)
                    HStack(spacing: Space.s) {
                        ForEach(1...3, id: \.self) { n in
                            Button { stars = n; Haptics.selection() } label: {
                                HStack(spacing: 2) { ForEach(0..<n, id: \.self) { _ in StarMark(size: 16) } }
                                    .padding(.horizontal, Space.s)
                                    .frame(minHeight: Space.tapTarget)
                                    .background(stars == n ? Palette.ink.opacity(0.08) : Palette.row, in: Capsule())
                                    .overlay(Capsule().strokeBorder(stars == n ? Palette.ink : Palette.hairline, lineWidth: stars == n ? 1.5 : 1))
                            }
                            .buttonStyle(.padRow)
                            .accessibilityLabel(ChoresWords.stars(n))
                            .accessibilityAddTraits(stars == n ? .isSelected : [])
                        }
                    }
                    FormHeading("Picture").padding(.top, Space.m)
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 52), spacing: Space.s)], alignment: .leading, spacing: Space.s) {
                        ForEach(ChoresWords.pictures, id: \.self) { p in
                            Button { icon = p; Haptics.selection() } label: {
                                Image(systemName: ChoresWords.symbol(p)).font(.system(size: 22, weight: .semibold))
                                    .foregroundStyle(icon == p ? Palette.sheet : Palette.ink)
                                    .frame(width: 52, height: 52)
                                    .background(icon == p ? Palette.ink : Palette.row, in: RoundedRectangle(cornerRadius: 14))
                                    .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Palette.hairline))
                            }
                            .buttonStyle(.padRow)
                            .accessibilityLabel(ChoresWords.pictureName(p))
                            .accessibilityAddTraits(icon == p ? .isSelected : [])
                        }
                    }
                    if editing != nil {
                        Button("Remove chore", role: .destructive) { confirmRemove = true }
                            .plainWords()
                            .frame(maxWidth: .infinity)
                            .padding(.top, Space.l)
                    }
                    if let failure { FailedLine(text: failure) }
                }
                .sideMargins()
                .padding(.top, Space.l)
                .padding(.bottom, Space.xl)
            }
            .personalSheet()
            .mainButtonBar {
                Button(editing == nil ? "Add chore" : "Save") { Task { await save() } }.buttonStyle(.main).disabled(!ready || saving)
            }
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { done(nil) } } }
            .confirmationDialog("Remove \(editing?.title ?? "this chore")? The stars it earned stay.", isPresented: $confirmRemove, titleVisibility: .visible) {
                Button("Remove chore", role: .destructive) { Task { await remove() } }
                Button("Cancel", role: .cancel) {}
            }
        }
    }

    private func save() async {
        guard !saving, !store.cannotChange, !store.isChildsDevice else { return }
        saving = true
        defer { saving = false }
        let trimmed = title.trimmingCharacters(in: .whitespaces)
        let forWhom = children.map(\.child).filter { who.contains($0) }
        let dueToday = (mask & ChoresWords.bit(weekday: store.today.weekday)) != 0
        do {
            if let editing {
                let change = ChoreChange(title: trimmed, icon: icon ?? editing.icon, days: mask, stars: stars, forWhom: forWhom)
                _ = try await store.change { try await $0.changeChore(editing.target, change) }
                Haptics.success()
                done((editing.id, dueToday))
            } else {
                let chore = NewChore(title: trimmed, icon: icon ?? "star", days: mask, stars: stars, forWhom: forWhom)
                let d = try await store.change { try await $0.addChore(chore) }
                Haptics.success()
                done((d.id, dueToday))
            }
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving)
        } catch {}
    }

    private func remove() async {
        guard let editing else { return }
        do {
            let d = try await store.change { try await $0.removeChore(editing.target) }
            Haptics.success()
            onRemoved?(d.entry)
            done(nil)
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving)
        } catch {}
    }
}

struct NewRewardSheet: View {
    let children: [ChildChores]
    let family: Goal?
    var editing: Goal? = nil
    let done: (Bool) -> Void
    var onRemoved: ((EntryID?) -> Void)? = nil
    @Environment(HomeStore.self) private var store
    @State private var title: String
    @State private var together: Bool
    @State private var who: RowID?
    @State private var stars: Int
    /// The stars the core offers, read when the sheet opens.
    @State private var offered: [Int] = []
    @State private var icon: String
    @State private var confirmRemove = false
    @State private var failure: String?
    @State private var saving = false

    init(children: [ChildChores], family: Goal?, editing: Goal? = nil, done: @escaping (Bool) -> Void, onRemoved: ((EntryID?) -> Void)? = nil) {
        self.children = children
        self.family = family
        self.editing = editing
        self.done = done
        self.onRemoved = onRemoved
        if let g = editing {
            _title = State(initialValue: g.title)
            _together = State(initialValue: g.child == nil)
            _who = State(initialValue: g.child)
            _stars = State(initialValue: g.stars)
            _icon = State(initialValue: g.icon ?? "gift")
        } else {
            _title = State(initialValue: "")
            _together = State(initialValue: false)
            _who = State(initialValue: nil)
            _stars = State(initialValue: ChoresWords.rewardStarsStart)
            _icon = State(initialValue: "gift")
        }
    }

    private var ready: Bool {
        ChoresWords.rewardReady(title: title, editing: editing != nil, together: together, who: who)
    }
    private var starChoices: [Int] { ChoresWords.rewardStarChoices(offered: offered, current: stars) }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.s) {
                    SheetHeading(title: editing == nil ? "New reward" : "Edit reward")
                    TextField("Movie night", text: $title, prompt: FieldPrompt.of("Movie night"))
                        .personalField()
                    if editing == nil {
                        FormHeading("Whose stars").padding(.top, Space.m)
                        FlowLayout(spacing: Space.xs) {
                            Chip(label: "One child's own", on: !together) { together = false }
                            Chip(label: "Everyone's together", on: together) { together = true }
                        }
                        if !together {
                            FormHeading("For").padding(.top, Space.m)
                            FacePick(children: children, chosen: who.map { [$0] } ?? []) { who = $0 }
                            if children.isEmpty {
                                Text(ChoresWords.addChildrenFirst).hfText(.body).foregroundStyle(Palette.ink2)
                            }
                        }
                    }
                    FormHeading("Stars to reach it").padding(.top, Space.m)
                    FlowLayout(spacing: Space.xs) {
                        ForEach(starChoices, id: \.self) { n in Chip(label: "\(n)", on: stars == n) { stars = n } }
                    }
                    FormHeading("Picture").padding(.top, Space.m)
                    FlowLayout(spacing: Space.xs) {
                        ForEach(ChoresWords.rewardPictures, id: \.self) { p in
                            Button { icon = p; Haptics.selection() } label: {
                                Image(systemName: ChoresWords.rewardSymbol(p)).font(.system(size: 22, weight: .semibold))
                                    .foregroundStyle(icon == p ? Palette.sheet : Palette.ink)
                                    .frame(width: 52, height: 52)
                                    .background(icon == p ? Palette.ink : Palette.row, in: RoundedRectangle(cornerRadius: 14))
                                    .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Palette.hairline))
                            }
                            .buttonStyle(.padRow)
                            .accessibilityLabel(ChoresWords.rewardPictureName(p))
                            .accessibilityAddTraits(icon == p ? .isSelected : [])
                        }
                    }
                    if editing == nil {
                        Text(ChoresWords.rewardLine(together: together, who: who, children: children, family: family))
                            .hfText(.small).foregroundStyle(Palette.ink2).padding(.top, Space.s)
                    } else {
                        Button("Remove reward", role: .destructive) { confirmRemove = true }
                            .plainWords()
                            .frame(maxWidth: .infinity)
                            .padding(.top, Space.l)
                    }
                    if let failure { FailedLine(text: failure) }
                }
                .sideMargins()
                .padding(.top, Space.l)
                .padding(.bottom, Space.xl)
            }
            .personalSheet()
            .mainButtonBar {
                Button(editing == nil ? "Add reward" : "Save") { Task { await save() } }.buttonStyle(.main).disabled(!ready || saving)
            }
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { done(false) } } }
            .task { if let o = try? await store.read({ try await $0.rewardStarChoices() }) { offered = o } }
            .confirmationDialog("Stop saving for \(editing?.title ?? "this reward")?", isPresented: $confirmRemove, titleVisibility: .visible) {
                Button("Remove reward", role: .destructive) { Task { await remove() } }
                Button("Cancel", role: .cancel) {}
            }
        }
    }

    private func save() async {
        guard !saving, !store.cannotChange, !store.isChildsDevice else { return }
        saving = true
        defer { saving = false }
        let trimmed = title.trimmingCharacters(in: .whitespaces)
        do {
            if let editing {
                _ = try await store.change { try await $0.changeReward(editing.target, title: trimmed, icon: icon, stars: stars) }
            } else {
                let reward = NewReward(title: trimmed, icon: icon, stars: stars, child: together ? nil : who)
                let previous = ChoresWords.replacing(together: together, who: who, children: children, family: family)
                _ = try await store.change { try await $0.addReward(reward, replacing: previous) }
            }
            Haptics.success()
            done(true)
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving)
        } catch {}
    }

    private func remove() async {
        guard let editing else { return }
        do {
            let d = try await store.change { try await $0.removeReward(editing.target) }
            Haptics.success()
            onRemoved?(d.entry)
            done(false)
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving)
        } catch {}
    }
}

/// A choice as a tap: an ink hairline capsule, filled ink when chosen.
struct Chip: View {
    let label: String
    var symbol: String?
    let on: Bool
    let tap: () -> Void
    var body: some View {
        Button { tap(); Haptics.selection() } label: {
            HStack(spacing: Space.xxs) {
                if let symbol { Image(systemName: symbol).font(.footnote.weight(.semibold)) }
                Text(label).hfText(.body)
            }
            .foregroundStyle(on ? Palette.sheet : Palette.ink)
            .padding(.horizontal, Space.s)
            .frame(minHeight: 36)
            .background(on ? Palette.ink : Palette.row, in: Capsule())
            .overlay(Capsule().strokeBorder(on ? Palette.ink : Palette.hairline))
            .frame(minHeight: Space.tapTarget)
            .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// The children's faces to choose from, each in their colour; chosen ones wear the ring of light.
struct FacePick: View {
    let children: [ChildChores]
    let chosen: Set<RowID>
    let tap: (RowID) -> Void
    var body: some View {
        FlowLayout(spacing: Space.m) {
            ForEach(children) { c in
                Button { tap(c.child); Haptics.selection() } label: {
                    VStack(spacing: Space.xxs) {
                        PictureView(picture: c.picture, name: c.name, id: c.child, size: .portrait)
                            .personChoice(c.colour, selected: chosen.contains(c.child))
                            .ringOfLight(trigger: chosen.contains(c.child))
                        Text(c.name).hfText(.small).foregroundStyle(Palette.ink)
                    }
                }
                .buttonStyle(.padRow)
                .accessibilityLabel(c.name)
                .accessibilityAddTraits(chosen.contains(c.child) ? .isSelected : [])
            }
        }
    }
}
