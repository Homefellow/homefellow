import SwiftUI

// docs/app.md section 23, "Lists": a tab, since a grocery list is opened every day, often in a shop with one hand.
// Groceries first (there before anything is on it), then the family's other lists by name, each with how much is
// still to get and the faces of who added it. New list is a grown-up's: a name and a picture, and that's all.

struct ListsScreen: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.horizontalSizeClass) private var sizeClass
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var lists: [ListSummary] = []
    @State private var loadedRevision: Int?

    /// The first few things still to get on each list, for the phone's rows (ListsPreview).
    @State private var previews: [RowID: [String]] = [:]
    private var selectedListID: RowID? {
        get { router.sidebarList }
        nonmutating set { router.sidebarList = newValue }
    }
    @State private var adding = false
    @State private var created: ListRoute?

    /// A grown-up's phone makes lists; a child's device and a screen add to them.
    private var canMakeLists: Bool { ListsRules.grownUp(childsDevice: store.isChildsDevice, cannotChange: store.cannotChange) }
    private var isTwoPane: Bool { sizeClass == .regular }

    var body: some View {
        Group {
            if isTwoPane {
                PersonalSplit(title: "Lists", selection: selectedListID) {
                    List(selection: Binding(get: { selectedListID ?? lists.first?.id }, set: { if let id = $0 { selectedListID = id } })) {
                        ForEach(lists) { l in
                            row(l).tag(l.id)
                                .indexRow(selected: (selectedListID ?? lists.first?.id) == l.id)
                        }
                    }
                    .paperIndex()
                } detail: {
                    if let activeID = selectedListID ?? lists.first?.id {
                        ListScreen(listID: activeID, embedded: true)
                            .id(activeID)
                    } else {
                        Text("Choose a list").hfText(.body).foregroundStyle(Palette.ink2)
                    }
                }
            } else {
                ScrollViewReader { proxy in
                    List {
                        ForEach(lists) { l in
                            NavigationLink(value: Pushed.list(ListRoute(id: l.id, name: l.name))) { row(l) }
                                .id(l.id)
                                .indexRow(selected: false, split: false)
                        }
                    }
                    .paperIndex()
                    .onChange(of: router.toTop[.lists]) {
                        if let first = lists.first { withAnimation(Motion.moving()) { proxy.scrollTo(first.id, anchor: .top) } }
                    }
                }
            }
        }
        .navigationTitle("Lists")
        .navigationBarTitleDisplayMode(isTwoPane ? .inline : .large)
        .toolbar {
            if canMakeLists {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { adding = true } label: { Image(systemName: "plus") }
                        .accessibilityLabel("New list")
                        .keyboardShortcut("n", modifiers: .command)
                }
            }
        }
        .task(id: store.revision) {
            if loadedRevision != store.revision { await load() }
        }
        .task { await ListsLook.seedIfAsked(store) }
        .refreshable {
            await store.syncNow()
            await load()
        }
        .sheet(isPresented: $adding, onDismiss: {
            // Let the sheet finish closing before pushing a page under the keyboard.
            guard let created else { return }
            self.created = nil
            if isTwoPane { selectedListID = created.id }
            else { router.push(.list(created)) }
        }) {
            NewListSheet { route in
                created = route
                adding = false
            }
        }
    }

    private func row(_ l: ListSummary) -> some View {
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xs))
            : AnyLayout(HStackLayout(spacing: Space.s))
        return layout {
            ListIcon(icon: l.icon ?? "list").dynamicTypeSize(...DynamicTypeSize.xxxLarge)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: Space.xxs) {
                    Text(l.name).hfText(.item).foregroundStyle(Palette.ink)
                        .lineLimit(nil).fixedSize(horizontal: false, vertical: true)
                    if l.isPrivateList {
                        Image(systemName: "lock.fill")
                            .font(.caption)
                            .foregroundStyle(Palette.ink2)
                            .accessibilityLabel("Private")
                    }
                }
                Text(ListsWords.toGet(l.toGet)).hfText(.body).foregroundStyle(Palette.ink2)
                if !isTwoPane, let preview = previews[l.id], !preview.isEmpty {
                    // One line ending at a whole thing (docs/app.md 23): as many of the first four as fit whole,
                    // never a name broken or cut; the count above says how many there are.
                    ViewThatFits(in: .horizontal) {
                        ForEach(ListsPreview.lines(preview), id: \.self) { line in
                            Text(line).hfText(.body).foregroundStyle(Palette.ink2).lineLimit(1).fixedSize()
                        }
                        // A first thing too long for the line on its own wraps rather than being cut.
                        Text(preview[0]).hfText(.body).foregroundStyle(Palette.ink2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
            if !typeSize.isAccessibilitySize { Spacer(minLength: Space.xs) }
            HStack(spacing: -6) {
                // Who else added to a list: your own face isn't shown.
                ForEach(ListAdders.others(l.addedBy, me: store.me), id: \.self) { p in
                    if let e = store.entity(p) {
                        PictureView(picture: e.picture, name: e.name, id: e.id, size: .event)
                            .overlay(Circle().strokeBorder(Palette.row, lineWidth: 1.5))
                    }
                }
            }
            .accessibilityHidden(true)
        }
        .frame(minHeight: 54)
        .padding(.vertical, Space.xxs)
        .accessibilityElement(children: .combine)
    }

    private func load() async {
        let revision = store.revision
        if let l = try? await store.read({ try await $0.familyLists() }), !Task.isCancelled {
            if lists != l { lists = l }
            // On the phone each row also says what's on it, so the tab holds the lists' own words rather than
            // three short rows over an empty screen.
            if !isTwoPane {
                var read: [RowID: [String]] = [:]
                for s in l where s.toGet > 0 {
                    guard !Task.isCancelled, revision == store.revision else { return }
                    if let full = try? await store.read({ try await $0.familyList(s.id) }) {
                        read[s.id] = ListsPreview.items(full.toGet.map(\.text))
                    }
                }
                guard !Task.isCancelled, revision == store.revision else { return }
                if previews != read { previews = read }
                guard read.count == l.filter({ $0.toGet > 0 }).count else { return }
            }
            loadedRevision = revision
            if isTwoPane, let sel = selectedListID, !l.contains(where: { $0.id == sel }) {
                selectedListID = nil
            }
        }
    }
}

/// A list's picture: an SF Symbol in a sun-free ink tile.
struct ListIcon: View {
    let icon: String
    var plain = false
    @ScaledMetric(relativeTo: .body) private var side: CGFloat = 32

    var body: some View {
        Image(systemName: plain ? icon : ListsWords.symbol(icon))
            .font(.system(size: side * 0.5, weight: .semibold))
            .foregroundStyle(Palette.ink)
            .frame(width: side, height: side)
            .background(plain ? Palette.paper : Palette.capsule.opacity(0.14), in: RoundedRectangle(cornerRadius: side * 0.28))
            .accessibilityHidden(true)
    }
}

/// A new list: a name and a picture (and optionally private).
struct NewListSheet: View {
    let done: (ListRoute?) -> Void
    @Environment(HomeStore.self) private var store
    @State private var name = ""
    @State private var icon = "list"
    @State private var isPrivate = false
    @State private var failure: String?
    @State private var saving = false
    @State private var delivery = ListDelivery()
    @FocusState private var focused: Bool

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.m) {
                    SheetHeading(title: "New list")
                    TextField("Costco", text: $name, prompt: FieldPrompt.of("Costco"))
                        .accessibilityLabel("List name")
                        .focused($focused)
                        .submitLabel(.done)
                        .personalField()
                    FormHeading("Picture")
                    ListIconGrid(selected: $icon)
                    Toggle(isOn: $isPrivate) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Private").hfText(.item).foregroundStyle(Palette.ink)
                            Text("Never shown on a family screen.").hfText(.small).foregroundStyle(Palette.ink2)
                        }
                    }
                    .tint(Palette.ink)
                    .padding(Space.s)
                    .background(Palette.row, in: RoundedRectangle(cornerRadius: 12))
                    if let failure { FailedLine(text: failure) }
                }
                .sideMargins()
                .padding(.top, Space.l)
            }
            .scrollDismissesKeyboard(.interactively)
            .disabled(saving)
            .personalSheet()
            .mainButtonBar {
                Button(name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "Give it a name" : "Add list") {
                    Task { await add() }
                }
                .buttonStyle(.main)
                .disabled(saving || name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { done(nil) }.disabled(saving) } }
            .onAppear { focused = true }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
        .interactiveDismissDisabled(saving)
    }

    private func add() async {
        guard !saving, ListsRules.grownUp(childsDevice: store.isChildsDevice, cannotChange: store.cannotChange) else { return }
        saving = true
        defer { saving = false }
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        do {
            let request = delivery.request(.create(name: trimmed, icon: icon, isPrivate: isPrivate))
            let result = try await store.saveList(request)
            Haptics.success()
            done(ListRoute(id: result.id, name: trimmed))
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving)
        } catch { failure = "That didn't work. Try again." }
    }
}

/// Editing a list's name, picture and privacy (non-Groceries).
struct EditListSheet: View {
    @State private var delivery = ListDelivery()
    let list: FamilyList
    let done: () -> Void
    @Environment(HomeStore.self) private var store
    @State private var name: String
    @State private var icon: String
    @State private var isPrivate: Bool
    @State private var failure: String?
    @State private var saving = false

    init(list: FamilyList, done: @escaping () -> Void) {
        self.list = list
        self.done = done
        _name = State(initialValue: list.name)
        _icon = State(initialValue: ListsRules.startingIcon(list.icon, groceries: list.groceries))
        _isPrivate = State(initialValue: list.isPrivateList)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.m) {
                    SheetHeading(title: "Edit list")
                    TextField("Name", text: $name, prompt: FieldPrompt.of("Name"))
                        .accessibilityLabel("List name")
                        .submitLabel(.done)
                        .personalField()
                    FormHeading("Picture")
                    ListIconGrid(selected: $icon)
                    if ListsRules.mayKeepOffOrDelete(list.groceries) {
                        Toggle(isOn: $isPrivate) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Private").hfText(.item).foregroundStyle(Palette.ink)
                                Text("Never shown on a family screen.").hfText(.small).foregroundStyle(Palette.ink2)
                            }
                        }
                        .tint(Palette.ink)
                        .padding(Space.s)
                        .background(Palette.row, in: RoundedRectangle(cornerRadius: 12))
                    }
                    if let failure { FailedLine(text: failure) }
                }
                .sideMargins()
                .padding(.top, Space.l)
            }
            .disabled(saving)
            .personalSheet()
            .mainButtonBar {
                Button("Save") { Task { await save() } }
                    .buttonStyle(.main)
                    .disabled(saving || name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { done() }.disabled(saving) } }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
        .interactiveDismissDisabled(saving)
    }

    private func save() async {
        guard !saving, ListsRules.grownUp(childsDevice: store.isChildsDevice, cannotChange: store.cannotChange) else { return }
        saving = true
        defer { saving = false }
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        do {
            let edit = ListsRules.ListEdit(name: trimmed, icon: icon, isPrivate: isPrivate, from: list)
            if let form = edit.form(for: list.id) {
                _ = try await store.saveList(delivery.request(form))
            }
            Haptics.success()
            done()
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving)
        } catch { failure = "That didn't work. Try again." }
    }
}

/// The picture picker shared by New list and Edit list.
private struct ListIconGrid: View {
    @Binding var selected: String

    var body: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 52), spacing: Space.s)], alignment: .leading, spacing: Space.s) {
            ForEach(ListsWords.icons, id: \.self) { i in
                Button { selected = i; Haptics.selection() } label: {
                    Image(systemName: ListsWords.symbol(i)).font(.system(size: 22, weight: .semibold))
                        .foregroundStyle(selected == i ? Palette.sheet : Palette.ink)
                        .frame(width: 52, height: 52)
                        .background(selected == i ? Palette.ink : Palette.row, in: RoundedRectangle(cornerRadius: 14))
                        .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Palette.hairline))
                }
                .buttonStyle(.padRow)
                .accessibilityLabel(ListsWords.iconName(i))
                .accessibilityAddTraits(selected == i ? .isSelected : [])
            }
        }
    }
}

/// A list's row on the phone shows the first of what's still to get, newest first, as its items say them:
/// "Dog food, Bananas, Whipped cream". Checked in Tests/PolishLayoutTests.swift.
enum ListsPreview {
    static let most = 4

    /// The first of what's to get that a row may show.
    static func items(_ items: [String]) -> [String] { Array(items.prefix(most)) }

    /// The lines a row tries, longest first: all of `items`, then one fewer, down to the first alone. The row shows
    /// the first that fits whole on its one line.
    static func lines(_ items: [String]) -> [String] {
        let shown = Self.items(items)
        return stride(from: shown.count, through: 1, by: -1).map { shown.prefix($0).joined(separator: ", ") }
    }
}
