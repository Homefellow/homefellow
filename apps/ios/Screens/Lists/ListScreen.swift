import SwiftUI

// docs/app.md section 23, a list's page: its name, how much is to get, the field (type, or the mic: each pause is
// one thing), the list's own regulars as one-tap chips, then what's to get, newest first, each with a check and the
// small face of who added it. A tick strikes the row, holds, and folds it into "3 ticked off", where a tap brings
// it back. Holding a row shows who added it and when. Adults can swipe to edit or remove. The ••• menu: Clear
// ticked off, Rename, Delete list (a grown-up's). Nothing reads the words for meaning.

struct ListScreen: View {
    let listID: RowID
    /// True when rendered inside the right pane of iPad 2-pane `ListsScreen` (uses inline header instead of nav bar title).
    var embedded: Bool = false
    /// Its name as the pusher knew it, for the title until the list is read.
    var name: String? = nil
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.dismiss) private var dismiss
    @State private var list: FamilyList?
    private var draft: ListEntryDraft { store.listDraft(listID) }
    @State private var showTicked = false
    /// Items ticked a moment ago: struck, held, then folded away.
    @State private var checks = ListChecks()
    @SwiftUI.AppStorage("list.usedSwipeActions") private var usedSwipeActions = false
    @Environment(\.personalDetailVisible) private var detailVisible
    @State private var listener = ListListener()
    @State private var editing: ListItem?
    @State private var editText = ""
    @State private var editingList = false
    @State private var deleting = false
    @State private var gone = false
    @State private var failure: String?
    @FocusState private var fieldFocused: Bool
    @FocusState private var editFocused: Bool
    @State private var savingEdit = false
    @Environment(\.dynamicTypeSize) private var typeSize

    private var wrapsTitle: Bool { !embedded && typeSize.isAccessibilitySize }
    private var grownUp: Bool { ListsRules.grownUp(childsDevice: store.isChildsDevice, cannotChange: store.cannotChange) }

    @ViewBuilder
    private var listActionsMenu: some View {
        if ListsRules.mayEdit(grownUp: grownUp, made: list?.made == true), !gone {
            Menu {
                Button("Clear ticked off", systemImage: "checkmark.circle") { Task { await clearTicked() } }
                    .disabled(list?.ticked.isEmpty ?? true)
                Button("Edit list", systemImage: "pencil") { editingList = true }
                if let list, ListsRules.mayKeepOffOrDelete(list.groceries) {
                    let isPriv = list.isPrivateList
                    Button(ListsRules.privacyItem(isPrivate: isPriv),
                           systemImage: isPriv ? "lock.open" : "lock") {
                        Task { await setPrivate(!isPriv) }
                    }
                    Button("Delete list", systemImage: "trash", role: .destructive) { deleting = true }
                }
            } label: { Image(systemName: "ellipsis") }
            .accessibilityLabel("More")
        }
    }

    var body: some View {
        GeometryReader { area in
            VStack(spacing: 0) {
                List {
                    if gone {
                        EmptyLine(text: "This list was deleted.").plainRow(separator: false)
                    } else if let list {
                        content(list)
                    } else if let failure {
                        FailedLine(text: failure).plainRow(separator: false)
                    } else {
                        ProgressView().frame(maxWidth: .infinity).plainRow(separator: false)
                    }
                }
                .listStyle(.plain)
                .scrollContentBackground(.hidden)
                .scrollDismissesKeyboard(.interactively)
                .pane()
                if let list, !gone, !list.ticked.isEmpty {
                    tickedDrawer(list, height: area.size.height)
                }
            }
            .background(Palette.row.ignoresSafeArea())
        }
        .navigationTitle(embedded ? "Lists" : (wrapsTitle ? "List" : list?.name ?? name ?? ""))
        .navigationBarTitleDisplayMode(embedded || wrapsTitle ? .inline : .large)
        .toolbar {
            if !embedded && (fieldFocused || editFocused) {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Hide keyboard", systemImage: "keyboard.chevron.compact.down") {
                        fieldFocused = false
                        editFocused = false
                    }
                }
            } else if detailVisible, let l = list, !l.isPrivateList, !gone {
                ToolbarItem(placement: .topBarTrailing) {
                    ShareLink(item: ListWide.shareText(l)) { Image(systemName: "square.and.arrow.up") }
                        .accessibilityLabel("Share")
                }
            }
            if detailVisible && ListsRules.mayEdit(grownUp: grownUp, made: list?.made == true) && !gone {
                ToolbarItem(placement: .topBarTrailing) { listActionsMenu }
            }
        }
        .task(id: store.revision) { await load() }
        .refreshable {
            await store.syncNow()
            await load()
        }
        .onChange(of: detailVisible) { _, visible in
            if !visible {
                fieldFocused = false
                editFocused = false
                Task { await listener.stop() }
            }
        }
        .modifier(SpeechLifecycle(access: store.accessGeneration, check: listener.check, close: listener.stop))
        .sheet(isPresented: $editingList) {
            if let list {
                EditListSheet(list: list) {
                    editingList = false
                    Task { await load() }
                }
            }
        }
        .confirmationDialog("Delete \(list?.name ?? "this list")? Everything on it goes too.", isPresented: $deleting, titleVisibility: .visible) {
            Button("Delete \(list?.name ?? "list")", role: .destructive) { Task { await deleteList() } }
            Button("Cancel", role: .cancel) {}
        }
    }

    @ViewBuilder
    private func content(_ l: FamilyList) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            if embedded || wrapsTitle { PersonalHeading(title: l.name, small: true) }
            HomeFlowLayout {
                Text(ListWide.subtitle(l)).hfText(.body).foregroundStyle(Palette.ink2)
                if l.isPrivateList {
                    Label("Private", systemImage: "lock.fill").hfText(.small).foregroundStyle(Palette.ink2)
                }
            }
            if !store.cannotChange {
                addBar(l)
                    .padding(.horizontal, Space.s)
                    .background(Palette.paper, in: RoundedRectangle(cornerRadius: 14))
                ForEach(draft.unsent) { item in
                    HStack {
                        Button("Retry “\(item.text)”") {
                            let entry = draft
                            guard let pending = entry.take(retry: item) else { return }
                            Task { await add(pending, from: entry) }
                        }
                        Spacer()
                        Button("Discard", role: .destructive) { draft.remove(item) }
                    }.buttonStyle(.borderless)
                }
                if listener.isListening {
                    HStack(spacing: Space.xs) {
                        Image(systemName: "waveform").symbolEffect(.variableColor, isActive: !reduceMotion)
                        Text(listener.line).hfText(.body).foregroundStyle(Palette.ink2)
                    }.accessibilityElement(children: .combine)
                }
                if let speechError = listener.error { FailedLine(text: speechError) }
                let chips = l.suggestions
                if !chips.isEmpty {
                    SuggestionStrip(chips: chips) { chip in
                        let entry = draft
                        Task { await add(entry.pending(chip), from: entry, tapped: true) }
                    }
                }
            }
            if let failure { FailedLine(text: failure) }
        }
        .padding(.vertical, Space.s)
        .plainRow(separator: false)
        ForEach(l.toGet) { item in
            editableRow(item, ticked: checks.desired(item.id) ?? false)
        }
        if !l.toGet.isEmpty, grownUp, !usedSwipeActions {
            Text("Tap to check off. Swipe left to edit or remove.")
                .hfText(.small).foregroundStyle(Palette.ink2)
                .padding(.vertical, Space.s)
                .plainRow(separator: false)
        }
    }

    /// Ticked items stay reachable below a long list. The drawer scrolls independently
    /// and gives the room back to the entry field while the keyboard is up.
    private func tickedDrawer(_ l: FamilyList, height: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Hairline()
            HStack {
                Button {
                    withAnimation(Motion.or(Motion.rowRoom, reduce: reduceMotion)) {
                        if !showTicked { fieldFocused = false }
                        showTicked.toggle()
                    }
                } label: {
                    HStack {
                        Image(systemName: "chevron.up").rotationEffect(.degrees(showTicked ? 180 : 0))
                        Text(ListsWords.tickedOff(l.ticked.count)).hfText(.heading)
                        Spacer(minLength: 0)
                    }.frame(minHeight: Space.tapTarget).contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
                .accessibilityIdentifier("list.ticked")
                .accessibilityValue(showTicked ? "Shown" : "Folded away")
                if showTicked, grownUp {
                    Button("Clear") { Task { await clearTicked() } }.plainWords()
                }
            }
            .foregroundStyle(Palette.ink)
            .sideMargins()
            if showTicked {
                List {
                    ForEach(l.ticked) { item in
                        editableRow(item, ticked: checks.desired(item.id) ?? true)
                    }
                }
                .listStyle(.plain)
                .scrollContentBackground(.hidden)
                .contentMargins(.bottom, 0, for: .scrollContent)
                .pane()
                .frame(height: max(56, min(height * 0.38, CGFloat(l.ticked.count) * (typeSize.isAccessibilitySize ? 144 : 68))))
            }
        }
        .background(Palette.paper.ignoresSafeArea(edges: .bottom))
        .background {
            // Undo must clear the open drawer too, including the other checked items.
            if !embedded && router.phoneTab == .apps {
                GeometryReader { drawer in
                    Color.clear.preference(key: NoteFooterHeight.self, value: drawer.size.height + Space.s)
                }
            }
        }
        .onChange(of: fieldFocused) { _, focused in if focused { showTicked = false } }
    }

    @ViewBuilder private func editableRow(_ item: ListItem, ticked: Bool) -> some View {
        Group {
            if grownUp && editing?.id == item.id {
                let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading)) : AnyLayout(HStackLayout())
                layout {
                    TextField("Name", text: $editText)
                        .accessibilityIdentifier("list.editItem")
                        .font(.hf(.item))
                        .focused($editFocused)
                        .onAppear { editFocused = true }
                        .submitLabel(.done)
                        .onSubmit { Task { await saveEdit() } }
                    HStack(spacing: 0) {
                        Button { editing = nil } label: { Image(systemName: "xmark").frame(width: 44, height: 44) }
                            .accessibilityLabel("Cancel").keyboardShortcut(.cancelAction)
                        Button { Task { await saveEdit() } } label: { Image(systemName: "checkmark").frame(width: 44, height: 44) }
                            .accessibilityLabel("Save")
                            .disabled(editText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }.buttonStyle(.borderless)
                }
                .disabled(savingEdit)
                .padding(.vertical, Space.xxs)
            } else {
                itemRow(item, ticked: ticked)
            }
        }
        .ruledRow()
        .plainRow(separator: false)
        .swipeActions(edge: .trailing, allowsFullSwipe: false) {
            if grownUp && editing?.id != item.id {
                Button("Remove", systemImage: "trash", role: .destructive) {
                    usedSwipeActions = true
                    Task { await remove(item) }
                }.tint(.red)
                Button("Edit", systemImage: "pencil") { beginEditing(item) }.tint(.blue)
            }
        }
    }

    private func beginEditing(_ item: ListItem) {
        usedSwipeActions = true
        fieldFocused = false
        editText = item.text
        editing = item
    }

    private func addBar(_ l: FamilyList) -> some View {
        @Bindable var entry = draft
        return HStack(spacing: Space.xs) {
            if !typeSize.isAccessibilitySize {
                Image(systemName: "plus").font(.body.weight(.semibold)).foregroundStyle(Palette.ink2).accessibilityHidden(true)
            }
            // Return adds and the keyboard stays put, so a run of things is typed without the screen moving
            // (iphone-014): a one-line field that grows no taller, whose Return is read as it's typed rather than
            // ending the editing (which dropped the keyboard and brought it straight back).
            let prompt = typeSize.isAccessibilitySize || l.name.count > 16 ? "Add" : "Add to \(l.name)"
            TextField("Add to \(l.name)", text: $entry.text, prompt: FieldPrompt.of(prompt), axis: .vertical)
                .accessibilityLabel("Add to \(l.name)")
                .lineLimit(1)
                .focused($fieldFocused)
                .submitLabel(.done)
                .onSubmit { addTyped() }
                .onChange(of: entry.text) { _, now in
                    guard now.contains("\n") else { return }
                    entry.text = ListTyping.withoutReturns(now)
                    addTyped()
                }
                .hfText(.item)
                .frame(minHeight: Space.tapTarget)
            if !entry.text.trimmed.isEmpty {
                Button { addTyped() } label: {
                    Text("Add").frame(minWidth: Space.tapTarget).contentShape(Rectangle())
                }
                .plainWords()
            }
            if listener.isListening || (listener.offered && entry.text.trimmed.isEmpty) {
                Button { toggleListening() } label: {
                    Image(systemName: listener.isListening ? "stop.circle.fill" : "mic.fill")
                        .font(.title3)
                        .foregroundStyle(Palette.ink)
                        .frame(width: Space.tapTarget, height: Space.tapTarget)
                }
                .buttonStyle(.borderless)
                .accessibilityLabel(listener.isListening ? "Stop listening" : "Say it")
            }
        }
        .frame(minHeight: Space.tapTarget)
    }

    private func itemRow(_ item: ListItem, ticked: Bool) -> some View {
        let adder = item.added?.person.flatMap { store.entity($0) }
        let origin = ListsWords.addedBy(item.added, name: adder?.name, today: store.today, zone: store.zone)
        let label = HStack(spacing: Space.s) {
            if !store.cannotChange {
                Image(systemName: ticked ? "checkmark.circle.fill" : "circle")
                    .font(.title2).foregroundStyle(Palette.ink)
                    .accessibilityHidden(true)
            }
            Text(item.text).hfText(.item).foregroundStyle(ticked ? Palette.ink2 : Palette.ink)
                .doneStrike(ticked && !item.ticked)
                .strikethrough(ticked && item.ticked, color: Palette.ink2)
                .frame(maxWidth: .infinity, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
            if let a = item.added {
                if a.screen != nil {
                    Image(systemName: "rectangle.on.rectangle")
                        .font(.caption).foregroundStyle(Palette.ink2)
                        .frame(width: 20, height: 20)
                        .background(Palette.paper, in: Circle())
                        .accessibilityLabel("Added on a family screen")
                } else if let adder, ListAdders.shown(adder.id, me: store.me) {
                    PictureView(picture: adder.picture, name: adder.name, id: adder.id, size: .event)
                        .accessibilityLabel("Added by \(adder.name)")
                }
            }
        }
        .frame(maxWidth: .infinity, minHeight: Space.tapTarget)
        .padding(.vertical, Space.xxs)
        .contentShape(Rectangle())

        return Group {
            if store.cannotChange {
                label.accessibilityElement(children: .combine)
            } else {
                Button { Task { await tick(item) } } label: { label }
                    .buttonStyle(.plain)
                    .accessibilityLabel(item.text)
                    .accessibilityHint(ticked ? "Puts this item back" : "Checks this item off")
            }
        }
        .accessibilityValue([ticked ? "Ticked off" : "To get", origin].compactMap { $0 }.joined(separator: ". "))
        .contextMenu {
            if let origin { Text(origin) }
            if grownUp {
                Button("Edit", systemImage: "pencil") { beginEditing(item) }
                Button("Remove", systemImage: "trash", role: .destructive) { Task { await remove(item) } }
            }
        }
    }

    // MARK: Changes

    private func load() async {
        do {
            let page = try await store.read { [listID] in try await $0.familyList(listID) }
            guard !Task.isCancelled else { return }
            list = page
            if page.ticked.isEmpty { showTicked = false }
            gone = false
        } catch let r as CoreRefusal where r.code == .notThere || r.code == .rowNotThere || r.code == .unknownList {
            if list != nil && !embedded { dismiss() } else { gone = true; list = nil }
        } catch {
            if !Task.isCancelled { failure = "Couldn't read this list. Pull down to try again." }
        }
    }

    private func addTyped() {
        guard !store.cannotChange else { return }
        let entry = draft
        guard let t = entry.take() else { return }
        Task { await add(t, from: entry) }
        fieldFocused = true
    }

    /// Only typing and dictation need a draft restored on failure.
    private func add(_ item: ListEntryDraft.Unsent, from source: ListEntryDraft, tapped: Bool = false) async {
        do {
            let saved = try await store.saveItem(item, from: source, restore: !tapped)
            failure = nil
            if saved.entry != nil { Haptics.success() }
            await load()
        } catch is CancellationError {
            return
        } catch {
            failure = (error as? CoreRefusal)?.words(for: .saving) ?? "Couldn’t add to this list."
        }
    }

    /// Ticks an item off (it strikes, holds, then folds away), or puts a ticked one back.
    private func tick(_ item: ListItem) async {
        guard !store.cannotChange else { return }
        fieldFocused = false
        guard checks.tap(item.id, wasTicked: item.ticked) else { return }
        defer { checks.finish(item.id) }
        do {
            // Keep the release's immediate write. While it finishes, the check follows the latest tap.
            while let ticking = checks.desired(item.id), !store.cannotChange {
                let until = ContinuousClock.now.advanced(by: .milliseconds(reduceMotion ? 100 : 320))
                _ = try await store.change(afterSave: {
                    if ticking { Haptics.success() } else { Haptics.selection() }
                    if ticking { try? await Task.sleep(until: until, clock: .continuous) }
                }) { try await $0.tickListItem(item.id, ticked: ticking) }
                failure = nil
                await load()
                if checks.desired(item.id) == ticking { return }
            }
        } catch {
            failure = (error as? CoreRefusal)?.words(for: .saving) ?? "Couldn’t update that item. Try again."
        }
    }

    private func remove(_ item: ListItem) async {
        guard grownUp else { return }
        do {
            let d = try await store.change { try await $0.removeListItem(item.id) }
            failure = nil
            await load()
            router.show(ListsWords.note("Removed", item.text), undo: { await store.undo(d.entry) })
        } catch {
            failure = (error as? CoreRefusal)?.words(for: .saving) ?? "Couldn’t remove that item. Try again."
        }
    }

    private func saveEdit() async {
        guard grownUp, !savingEdit, let item = editing else { return }
        let text = editText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        guard text != item.text else { editing = nil; return }
        savingEdit = true
        defer { savingEdit = false }
        do {
            _ = try await store.change { try await $0.editListItem(item.id, text: text) }
            editing = nil
            failure = nil
            await load()
            Haptics.success()
        } catch {
            failure = (error as? CoreRefusal)?.words(for: .saving) ?? "Couldn't save the change."
        }
    }

    private func clearTicked() async {
        guard grownUp else { return }
        do {
            let d = try await store.change { [listID] in try await $0.clearTicked(listID) }
            failure = nil
            await load()
            router.show("Cleared ticked items", undo: { await store.undo(d.entry) })
        } catch {
            failure = (error as? CoreRefusal)?.words(for: .saving) ?? "Couldn’t clear the ticked items. Try again."
        }
    }

    private func setPrivate(_ isPrivate: Bool) async {
        guard grownUp else { return }
        do {
            _ = try await store.change { [listID] in try await $0.setPrivate(table: "list", listID, isPrivate) }
            failure = nil
            await load()
        } catch {
            failure = (error as? CoreRefusal)?.words(for: .saving) ?? "Couldn’t change this list’s privacy. Try again."
        }
    }

    private func deleteList() async {
        guard grownUp else { return }
        do {
            let d = try await store.change { [listID] in try await $0.removeList(listID) }
            let name = list?.name ?? "the list"
            if embedded { router.sidebarList = nil } else { dismiss() }
            router.show("Deleted \(name).", undo: { await store.undo(d.entry) })
        } catch {
            failure = (error as? CoreRefusal)?.words(for: .saving) ?? "Couldn’t delete this list. Try again."
        }
    }

    // MARK: Saying it

    private func toggleListening() {
        if listener.isListening {
            Task { await listener.stop() }
            return
        }
        fieldFocused = false
        let access = store.accessGeneration
        listener.begin(names: store.everyone.map(\.name)) { said in
            guard access == store.accessGeneration, !Task.isCancelled else { return }
            let entry = draft
            await add(entry.pending(said), from: entry)
        }
    }
}

/// Only the first tap starts a writer for this item. Later taps update its destination while the save runs.
struct ListChecks {
    private var requests: [RowID: Bool] = [:]

    func desired(_ id: RowID) -> Bool? { requests[id] }

    mutating func tap(_ id: RowID, wasTicked: Bool) -> Bool {
        let pending = requests[id]
        requests[id] = !(pending ?? wasTicked)
        return pending == nil
    }

    mutating func finish(_ id: RowID) { requests.removeValue(forKey: id) }
}


enum ListWide {
    /// What Share sends: the list's name, then each thing to get on its own line.
    static func shareText(_ list: FamilyList) -> String {
        ([list.name] + list.toGet.map { "\u{2022} \($0.text)" }).joined(separator: "\n")
    }

    /// "7 to get · 3 ticked off", under the list's name. Checked in Tests/WidthTierTests.swift.
    static func subtitle(toGet: Int, ticked: Int) -> String {
        ticked == 0 ? ListsWords.toGet(toGet) : "\(ListsWords.toGet(toGet)) · \(ListsWords.tickedOff(ticked))"
    }

    static func subtitle(_ list: FamilyList?) -> String {
        guard let list else { return "" }
        return subtitle(toGet: list.toGet.count, ticked: list.ticked.count)
    }
}

/// A single row keeps suggestions from pushing the list off screen at large text sizes.
private struct SuggestionStrip: View {
    let chips: [String]
    let tap: (String) -> Void

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: Space.xs) {
                ForEach(chips, id: \.self) { chip in
                    Button { tap(chip) } label: {
                        HStack(spacing: Space.xxs) {
                            Image(systemName: "plus").font(.caption.weight(.semibold))
                            Text(chip).hfText(.body).lineLimit(1)
                        }
                        .foregroundStyle(Palette.ink)
                        .padding(.horizontal, Space.s).padding(.vertical, Space.xs)
                        .background(Palette.paper, in: Capsule())
                        .frame(minHeight: Space.tapTarget)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Add \(chip)")
                }
            }
        }
        .scrollBounceBehavior(.basedOnSize)
    }
}

/// Wraps rows at the leading edge. A single last chip gets a companion from the row above when both fit.
struct FlowLayout: Layout {
    var spacing: CGFloat

    /// Where each row starts, for these widths in a line `width` wide. Checked in Tests/PolishLayoutTests.swift.
    static func rows(_ widths: [CGFloat], width: CGFloat, spacing: CGFloat) -> [Range<Int>] {
        var starts: [Int] = []
        var x: CGFloat = 0
        for (i, w) in widths.enumerated() {
            if i == 0 || x + w > width { starts.append(i); x = 0 }
            x += w + spacing
        }
        var rows = starts.enumerated().map { n, s in s..<(n + 1 < starts.count ? starts[n + 1] : widths.count) }
        if rows.count > 1, let last = rows.last, last.count == 1, rows[rows.count - 2].count >= 3 {
            let prev = rows[rows.count - 2]
            let companion = prev.upperBound - 1
            if widths[companion] + spacing + widths[last.lowerBound] <= width {
                rows[rows.count - 2] = prev.lowerBound..<companion
                rows[rows.count - 1] = companion..<last.upperBound
            }
        }
        return rows
    }

    private func sizes(_ subviews: Subviews, width: CGFloat) -> [CGSize] {
        subviews.map { $0.sizeThatFits(ProposedViewSize(width: width, height: nil)) }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? .infinity
        let sizes = sizes(subviews, width: width)
        let rows = Self.rows(sizes.map(\.width), width: width, spacing: spacing)
        var y: CGFloat = 0, widest: CGFloat = 0
        for (n, r) in rows.enumerated() {
            let w = r.map { sizes[$0].width }.reduce(0, +) + spacing * CGFloat(max(0, r.count - 1))
            widest = max(widest, w)
            y += (r.map { sizes[$0].height }.max() ?? 0) + (n + 1 < rows.count ? spacing : 0)
        }
        return CGSize(width: min(widest, width), height: y)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let sizes = sizes(subviews, width: bounds.width)
        var y = bounds.minY
        for r in Self.rows(sizes.map(\.width), width: bounds.width, spacing: spacing) {
            var x = bounds.minX
            var tall: CGFloat = 0
            for i in r {
                subviews[i].place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(width: min(sizes[i].width, bounds.width), height: sizes[i].height))
                x += sizes[i].width + spacing
                tall = max(tall, sizes[i].height)
            }
            y += tall + spacing
        }
    }
}

/// What's typed into a list's field: a Return adds what's there (and a pasted run of lines is one thing, as before).
enum ListTyping {
    static func withoutReturns(_ typed: String) -> String {
        typed.split(whereSeparator: \.isNewline).joined(separator: " ")
    }
}
