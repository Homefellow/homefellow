import AppKit
import SwiftUI

// A page on a Mac (docs/app.md section 15, site/page-mock.html), in the split view's right-hand pane: read first
// and changed by clicking, as on the iPhone. The top is the page's own: its picture spread behind as a wash, the
// picture (a click opens the face tray), the name in Gloock, one plain summary line, its other names, and the next
// thing with a repeating to-do's rhythm. Beside the name, the page's buttons where the iPhone's glass bar is: Call,
// Message and Directions when there's contact information, Ask about it, + (a to-do, a note, a detail), Edit…, and
// ••• (Put two people together). Then Coming up (a person's What's on), who looks after it, a provider's Contact,
// the details in quiet groups (a click changes one in place; a right-click says who set it), notes with their
// writers' faces, and Bring back for a gone page. A thin page has no empty sections, only a few taps for what
// most people add next. The words and the rules are the iPhone's (PageLogic, HomeDetails, HomeWords).

struct MacEntityPage: View {
    let page: EntityPage
    let store: HomeStore
    @Bindable var router: MacRouter
    let reload: () async -> Void
    /// Opens a sheet of adding (Add a new provider, from Who looks after).
    let add: (MacHomeAdding) -> Void

    @State private var edit: HomeDetailEdit?
    @State private var serviceEdit: ServiceEdit?
    @State private var picture = false
    @State private var looksAfter = false
    @State private var note: MacNoteEdit?
    @State private var editing = false
    @State private var changingGone = false
    @State private var asking = false
    @State private var merging = false
    @State private var seeAll = false
    @State private var event: EventView?
    /// The next thing just ticked: it stays as the next thing, its rhythm emptied, saying when the next is due.
    @State private var justDone: (id: RowID, line: String)?
    /// One-off to-dos ticked here, struck until the page reloads without them.
    @State private var struck: Set<RowID> = []
    /// The account number, shown after Touch ID until it's clicked again or the app is left.
    @State private var revealedNumber: String?
    /// "Who set this?", answered under the detail asked about.
    @State private var whoSet: (id: String, line: String)?
    @State private var hasPhone: Bool?
    /// A contact detail this Mac couldn't open: the small menu of Copy and Change, as the iPhone's.
    @State private var cantOpen: MacCantOpen?

    private var canChange: Bool { !store.cannotChange }
    private var items: [HomeComingItem] { PageComing.items(page) }
    private var thin: Bool { PageThin.isThin(page, items: items) }
    private var kindWord: String? { page.columns.first { $0.id == HomeWords.kindColumn(page.entityType) }?.value.text }

    /// The page's width: from 760 pt it's two columns.
    @State private var width: CGFloat = 0
    /// The header's height (face and name, then its to-do under it): the wash behind it ends under them.
    @State private var heroHeight: CGFloat = 0
    @State private var nextHeight: CGFloat = 0
    /// The width the pane gives the page, when the pane says it: measured outside the page, so two columns (which
    /// need more room than one) can never hold the pane open wider than the window and push the sidebar aside.
    @Environment(\.macPageWidth) private var paneWidth

    private var featured: [HouseholdSupply] {
        PageFacts.supplies(on: page, editable: canChange && !store.isChildsDevice)
    }

    var body: some View {
        let split = split(items)
        let lookup = PageFacts.lookupFirst(page)
        let vehicle = PageFacts.motorVehicle(page)
        let showLinks = PageFacts.showLinks(page, thin: thin)
        // Two columns only when the side one has something to hold.
        let sideHolds = (showLinks && (!HomeWords.jobRows(page.entityType == .provider ? page.looksAfter : page.providers).isEmpty || canChange))
            || (page.entityType == .provider && !HomeDetails.known(page).isEmpty) || !PageFacts.groups(page, featuring: featured).isEmpty
        let twoColumns = sideHolds && MacPageLayout.twoColumns(width: paneWidth.map { min($0, MacPageLayout.maxWidth) } ?? width)
        VStack(alignment: .leading, spacing: MacSpace.xl) {
            hero(next: split.next)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { heroHeight = $0 }
            if twoColumns {
                // Main: what's next, coming up and the notes; beside it (300 pt) who looks after it, contact, details.
                HStack(alignment: .top, spacing: MacSpace.xl) {
                    VStack(alignment: .leading, spacing: MacSpace.xl) {
                        if PageFacts.isInsurer(page) { contact(only: .policy) }
                        if !vehicle { supplies }
                        history
                        if vehicle { supplies }
                        if let next = split.next, page.left == nil {
                            nextRow(next).onGeometryChange(for: CGFloat.self) { $0.size.height } action: { nextHeight = $0 }
                        }
                        coming(split.rest)
                        notes
                        foot
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    VStack(alignment: .leading, spacing: MacSpace.xl) {
                        contact(only: .contact)
                        if showLinks { links }
                        details
                    }
                    .frame(width: MacPageLayout.side)
                }
            } else {
                if !vehicle { supplies }
                contact()
                if showLinks { links }
                history
                if vehicle { supplies }
                if let next = split.next, page.left == nil {
                    nextRow(next).onGeometryChange(for: CGFloat.self) { $0.size.height } action: { nextHeight = $0 }
                }
                coming(split.rest)
                details
                notes
                foot
            }
        }
        .frame(maxWidth: MacPageLayout.maxWidth, alignment: .leading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGFloat.self) { min($0.size.width, MacPageLayout.maxWidth) } action: { width = $0 }
        // The page's picture as a soft wash across the pane's top, fading into the sheet: no card, no edge.
        .background(alignment: .top) {
            // Over the header alone: faded out before the first section's heading, so sections sit on clean paper.
            MacPageWash(store: store, picture: page.picture, id: page.id, gone: page.left != nil,
                        height: MacPageWash.height(hero: heroHeight, next: !lookup && split.next != nil && page.left == nil ? nextHeight : 0))
                .opacity(vehicle ? 0.4 : 1)
                .padding(.horizontal, -MacSpace.xl)
                .padding(.top, -MacSpace.l)
                .allowsHitTesting(false)
        }
        .toolbar { pageToolbar }
        .modifier(MacPageSheets(page: page, store: store, router: router, reload: reload, add: add, edit: $edit, picture: $picture,
                                looksAfter: $looksAfter, note: $note, editing: $editing, changingGone: $changingGone, asking: $asking,
                                merging: $merging, seeAll: $seeAll, event: $event, hasPhone: hasPhone, rest: split.rest))
        .confirmationDialog(cantOpen?.raw ?? "", isPresented: Binding(get: { cantOpen != nil }, set: { if !$0 { cantOpen = nil } }),
                            titleVisibility: .visible, presenting: cantOpen) { c in
            Button("Copy") { MacContactActions.copy(c.raw) }
            if canChange, let d = (page.columns + page.typed).first(where: { $0.id == c.id }) { Button("Change") { open(d) } }
            Button("Cancel", role: .cancel) {}
        } message: { c in
            Text(MacContactActions.cantOpen(c.id))
        }
        .onDisappear { revealedNumber = nil }
        .onChange(of: page.id) { _, _ in revealedNumber = nil }
        .onChange(of: HomeWords.text(page, "account")) { _, _ in revealedNumber = nil }
        // Leaving the app hides the account number again.
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didResignActiveNotification)) { _ in revealedNumber = nil }
        .task(id: "\(page.id)-\(store.revision)") {
            struck = struck.filter { id in page.todos.contains { $0.id == id && !$0.done } }
            guard page.entityType == .person else { hasPhone = false; return }
            hasPhone = (try? await store.read { try await $0.devices() }).map { MacMovingOut.needsSteps(person: page.id, devices: $0) }
        }
    }

    /// The next thing and the rest; a repeating to-do just ticked here stays the next thing.
    private func split(_ items: [HomeComingItem]) -> (next: HomeComingItem?, rest: [HomeComingItem]) {
        if let done = justDone, let t = page.todos.first(where: { $0.id == done.id }) {
            return (.todo(t), items.filter { $0.id != "t:" + t.id })
        }
        return PageComing.split(items)
    }

    // MARK: The top

    private func hero(next: HomeComingItem?) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.l) {
            HStack(alignment: .center, spacing: MacSpace.l) {
                Button { picture = true } label: {
                    MacAvatarView(store: store, id: page.id, name: page.name, picture: page.picture, size: 96,
                                  symbol: page.entityType == .appliance && page.picture == nil ? MacAvatarView.applianceSymbol(kindWord) : nil)
                        .saturation(page.left == nil ? 1 : 0.25)
                        .overlay(Circle().strokeBorder(MacPalette.row, lineWidth: 4))
                        .shadow(color: MacPalette.fixedInk.opacity(0.16), radius: 12, y: 6)
                }
                .buttonStyle(.macTileHover(.circle))
                .disabled(!canChange)
                .help(canChange ? "Change the picture" : "")
                .accessibilityLabel("\(page.name)'s picture")
                .accessibilityHint(canChange ? "Changes the picture" : "")

                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    Text(page.name)
                        .macText(.display)
                        .foregroundStyle(MacPalette.ink)
                        .textSelection(.enabled)
                        .accessibilityAddTraits(.isHeader)
                    if let summary = PageSummary.line(page, today: store.today) {
                        Text(summary).macText(.item).fontWeight(.regular).foregroundStyle(MacPalette.ink2)
                    }
                    if !page.otherNames.isEmpty {
                        Text("Also called " + HomeWords.list(page.otherNames.map(\.name))).macText(.body).foregroundStyle(MacPalette.ink2)
                    }
                    if let left = page.left {
                        Text(HomeWords.goneLine(left)).macText(.body).foregroundStyle(MacPalette.ink2).padding(.top, MacSpace.xxs)
                        if canChange {
                            Button("Change when and why") { changingGone = true }.buttonStyle(.macLink)
                        }
                    }
                }
                Spacer(minLength: 0)
            }
            if canChange, let prompt = PageFacts.policyPrompt(page) {
                Button(prompt.label) { open(prompt.detail) }.buttonStyle(.macCapsule)
            } else if canChange, let phone = PageFacts.missingPhone(page) {
                Button("Add phone") { open(phone) }.buttonStyle(.macCapsule)
            } else if page.entityType == .provider, !PageFacts.isInsurer(page), canChange, page.left == nil,
               let field = ProviderCatalog.field(HomeWords.text(page, "does")),
               let detail = page.typedUnfilled.first(where: { $0.id == field }) {
                Button("Choose specialty") { open(detail) }
                    .buttonStyle(.macCapsule)
            }
            if canChange, let field = PageFacts.nextCarField(page) {
                Button(PageFacts.carPrompt(field)) { open(field) }.buttonStyle(.macCapsule)
            }
            if canChange, let prompt = PageFacts.appliancePrompt(page, featuring: featured) {
                Button(prompt.label) { open(prompt.detail) }.buttonStyle(.macCapsule)
            }
            if thin, canChange, !PageFacts.lookupFirst(page) { invites }
        }
    }

    /// The page's actions, in the window's toolbar (as Contacts and Mail have them): Call, Message and Directions
    /// where there's contact information, Ask about it, + (a to-do, a note, a detail, or something new at home),
    /// Edit, and More.
    @ToolbarContentBuilder
    private var pageToolbar: some ToolbarContent {
        let contact = PageAction.of(page)
        ToolbarItemGroup(placement: .automatic) {
            ForEach(contact, id: \.self) { a in
                Button { act(a) } label: { Image(systemName: a.symbol) }
                    .help(a.label)
                    .accessibilityLabel(a.label)
            }
            // Ask about it: beside the page in the inspector at Large, a sheet over it in a smaller window.
            Button {
                if router.tier.inspects { router.inspect(.ask(store.lists.askSubject(id: page.id, fallback: HomeWords.inSentence(page)))) } else { asking = true }
            } label: { Image(systemName: "text.bubble") }
                .help(PageAction.askLabel(page, actions: contact))
                .accessibilityLabel(PageAction.askLabel(page, actions: contact))
            if canChange, !store.isChildsDevice, page.left == nil {
                Menu {
                    Button("To-do about \(HomeWords.inSentence(page))") { router.activeSheet = .newTodo(page.id) }
                    Button("Note") { note = MacNoteEdit(note: nil) }
                    addDetailMenu("Detail")
                    Divider()
                    Button("Add to home…") { add(.steps(.search)) }
                        .keyboardShortcut("n", modifiers: .command)
                } label: {
                    Image(systemName: "plus")
                }
                .menuIndicator(.hidden).tint(.primary)
                .help("Add a to-do, a note or a detail")
                .accessibilityLabel("Add a to-do, note or detail")
            }
            if canChange {
                Button { editing = true } label: { Image(systemName: "pencil") }
                    .keyboardShortcut("e", modifiers: .command)
                    .help("Edit \(page.name) (⌘E)")
                    .accessibilityLabel("Edit")
            }
            if canChange, page.entityType == .person, page.left == nil, store.lists.people.count > 1, !store.isChildsDevice {
                Menu {
                    Button("Put two people together…") { merging = true }
                } label: {
                    Image(systemName: "ellipsis")
                }
                .menuIndicator(.hidden).tint(.primary)
                .help("More")
                .accessibilityLabel("More")
            }
        }
    }

    private func act(_ a: PageAction) {
        switch a {
        case .call: if let p = PageAction.phone(page), !MacContactActions.open("phone", p) { cantOpen = MacCantOpen(id: "phone", raw: p) }
        case .message: if let p = PageAction.phone(page), !MacContactActions.message(p) { cantOpen = MacCantOpen(id: "phone", raw: p) }
        case .directions: if let a = HomeWords.text(page, "address"), !MacContactActions.open("address", a) { cantOpen = MacCantOpen(id: "address", raw: a) }
        }
    }

    /// "Add a detail": what its kind could have that isn't said yet, then Something else.
    private func addDetailMenu(_ title: String) -> some View {
        Menu(title) {
            ForEach(HomeDetails.sections(HomeDetails.unsaid(page), on: page)) { section in
                Section(section.heading) {
                    ForEach(section.fields) { d in
                        Button(HomeDetails.label(d, on: page)) { open(d) }
                    }
                }
            }
            if !HomeDetails.unsaid(page).isEmpty { Divider() }
            Button("Something else…") {
                edit = HomeDetailEdit(target: .free(nil), label: "Something else", control: .text(.plain), current: .clear)
            }
        }
    }

    /// "+ Add a detail" at a group's foot, the same as every other add row, opening the details' menu.
    private var addDetailRow: some View {
        addDetailMenu("Add a detail")
            .menuStyle(.button)
            .buttonStyle(MacAddMenuStyle())
            .menuIndicator(.hidden).tint(.primary)
            .containerValue(\.macRow, true)
    }

    /// A thin page's taps: Birthday, Phone, Picture, Who looks after Gran.
    private var invites: some View {
        HStack(spacing: MacSpace.xs) {
            ForEach(PageThin.invites(page.entityType), id: \.self) { i in
                Button { invite(i) } label: {
                    Label(PageThin.label(i, page), systemImage: PageThin.symbol(i))
                }
                .buttonStyle(.macCapsule)
            }
        }
    }

    private func invite(_ i: PageThin.Invite) {
        switch i {
        case .picture: picture = true
        case .helper, .looksAfter: looksAfter = true
        default:
            guard let id = PageThin.detail(i), let d = (page.columns + page.typed + page.typedUnfilled).first(where: { $0.id == id }) else { return }
            open(d)
        }
    }

    // MARK: The next thing

    /// The next thing, first on the page under its top: a row on the sheet (never a card inside the top).
    private func nextRow(_ item: HomeComingItem) -> some View {
        let todo: DueTodo? = if case .todo(let t) = item { t } else { nil }
        let done = todo.map { justDone?.id == $0.id || struck.contains($0.id) } ?? false
        let rhythm = todo.flatMap { PageRhythm.of($0, today: store.today) }.map { done && justDone != nil ? $0.emptied() : $0 }
        return VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .center, spacing: MacSpace.s) {
                if let todo {
                    Button { Task { await tick(todo, next: true) } } label: { MacCheck(done: done) }
                        .buttonStyle(.macGlyphHover)
                        .disabled(!canChange || done)
                        .accessibilityLabel(done ? "Done: \(todo.title)" : "Mark done: \(todo.title)")
                } else {
                    MacPageLeaf(item: item, today: store.today)
                }
                Button { openItem(item) } label: {
                    HStack(spacing: 10) {
                        if case .event = item { MacPageRule(item: item) }
                        VStack(alignment: .leading, spacing: 2) {
                            Text(PageRows.title(item)).macText(.lead).foregroundStyle(MacPalette.ink)
                                .strikethrough(done && rhythm == nil)
                            if let sub = (done ? justDone?.line : nil) ?? PageRows.sub(item, today: store.today, name: { store.entity($0)?.name }) {
                                Text(sub).macText(.body).foregroundStyle(MacPalette.ink2).monospacedDigit()
                            }
                        }
                        .opacity(done && rhythm == nil ? 0.5 : 1)
                        Spacer(minLength: 0)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(MacPressDim())
            }
            // The whole row, its check too, takes the hover wash (MacHover).
            .macHover(.row(vertical: 4))
            if let rhythm { rhythmBars(rhythm).padding(.leading, MacSpace.l + MacSpace.s) }
        }
        .frame(maxWidth: 560, alignment: .leading)
    }

    private func rhythmBars(_ rhythm: PageRhythm) -> some View {
        VStack(spacing: 7) {
            HStack(spacing: 3) {
                ForEach(0..<rhythm.segments, id: \.self) { i in
                    Capsule().fill(MacPalette.hairline)
                        .overlay(alignment: .leading) {
                            GeometryReader { g in Capsule().fill(MacPalette.ink).frame(width: g.size.width * rhythm.fill(i)) }
                        }
                        .frame(height: 6)
                }
            }
            HStack {
                Text(rhythm.from)
                Spacer()
                Text(rhythm.every)
            }
            .macText(.small)
            .foregroundStyle(MacPalette.ink2)
        }
        .padding(.top, 12)
        .overlay(alignment: .top) { MacHairline() }
        .padding(.top, 14)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(rhythm.from). \(rhythm.every).")
        .animation(.smooth(duration: 0.6), value: rhythm.filled)
    }

    // MARK: Coming up

    @ViewBuilder private func coming(_ rest: [HomeComingItem]) -> some View {
        if !rest.isEmpty, page.left == nil {
            MacGroup(PageComing.heading(page)) {
                ForEach(rest.prefix(3)) { item in comingRow(item) }
                if rest.count > 3 {
                    Button { seeAll = true } label: {
                        Text("See all \(rest.count)").macText(.item).foregroundStyle(MacPalette.ink)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover)
                    .macRow()
                }
            }
        }
    }

    private func comingRow(_ item: HomeComingItem) -> some View {
        let todo: DueTodo? = if case .todo(let t) = item { t } else { nil }
        let done = todo.map { struck.contains($0.id) } ?? false
        // The check leads, as on every to-do row.
        return HStack(spacing: MacSpace.s) {
            if let todo, canChange {
                Button { Task { await tick(todo, next: false) } } label: { MacCheck(done: done) }
                    .buttonStyle(.macGlyphHover)
                    .disabled(done)
                    .accessibilityLabel(done ? "Done: \(todo.title)" : "Mark done: \(todo.title)")
            }
            Button { openItem(item) } label: {
                MacComingLabel(item: item, today: store.today, done: done) { store.entity($0)?.name }
            }
            .buttonStyle(MacPressDim())
        }
        // The whole row, its check too, takes the hover wash (MacHover).
        .macHover(.row)
        .macRow()
    }

    // MARK: Who looks after it

    @ViewBuilder private var links: some View {
        let isProvider = page.entityType == .provider
        let links = isProvider ? page.looksAfter : page.providers
        let rows = HomeWords.jobRows(links)
        if !rows.isEmpty || canChange {
            MacGroup(PageLinks.heading(page)) {
                ForEach(rows, id: \.uses) { r in linkRow(r, isProvider: isProvider, jobs: links.filter { r.uses.contains($0.id) }) }
                if canChange {
                    MacAddRow(PageLinks.addLabel(page)) { looksAfter = true }
                }
            }
        }
    }

    private func linkRow(_ r: (id: RowID?, name: String, line: String, uses: [RowID]), isProvider: Bool, jobs: [Job]) -> some View {
        let other = store.entity(r.id)
        let sub = isProvider && jobs.allSatisfy({ $0.job == "insurer" })
            ? (other.flatMap(MacHomeLines.line) ?? "")
            : HomeWords.linkLine(r.line, other: other, fromProvider: isProvider)
        let label = r.id == nil ? "The whole household" : r.name
        return HStack(spacing: 0) {
            Button {
                if let id = r.id { router.openRelatedEntity(id) }
            } label: {
                HStack(spacing: MacSpace.s) {
                    if let other {
                        MacAvatarView(store: store, id: other.id, name: other.name, picture: other.picture, size: 32,
                                      symbol: MacHomeLines.symbol(other, in: store.lists))
                            .accessibilityHidden(true)
                    } else if r.id == nil {
                        MacHouseholdPicture(size: 32).accessibilityHidden(true)
                    }
                    VStack(alignment: .leading, spacing: 1) {
                        Text(label).macText(.item).foregroundStyle(MacPalette.ink)
                        if !sub.isEmpty { Text(sub).macText(.body).foregroundStyle(MacPalette.ink2) }
                        if let phone = jobs.compactMap(\.phone).first {
                            Text(phone).macText(.body).foregroundStyle(MacPalette.ink)
                        }
                    }
                    Spacer(minLength: 0)
                    if r.id != nil { Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3) }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.macRowHover)
            .disabled(r.id == nil)
            .contextMenu { if canChange { unlinkActions(jobs) } }
            .accessibilityElement(children: .combine)
            if canChange {
                Menu {
                    unlinkActions(jobs)
                } label: {
                    Image(systemName: "ellipsis.circle")
                }
                .menuStyle(.borderlessButton)
                .menuIndicator(.hidden)
                .fixedSize()
                .accessibilityLabel("Manage links with \(label)")
            }
        }
        .macRow()
    }

    @ViewBuilder private func unlinkActions(_ jobs: [Job]) -> some View {
        ForEach(jobs) { job in
            Button(HomeWords.unlinkLabel(job), role: .destructive) { Task { await removeUse(job.id) } }
        }
    }

    // MARK: Contact

    @ViewBuilder private func contact(only: PageFacts.ProviderSection? = nil) -> some View {
        let sections = PageFacts.providerSections(page)
        ForEach(sections.filter { only == nil || $0.kind == only }, id: \.kind) { section in
            MacGroup(section.kind.rawValue) {
                ForEach(section.rows) { d in
                    contactRow(d)
                    if let whoSet, whoSet.id == "d:" + d.id {
                        Text(whoSet.line).macText(.small).foregroundStyle(MacPalette.ink2)
                    }
                }
                if canChange && page.free.isEmpty && section.kind == sections.last?.kind { addDetailRow }
            }
        }
    }

    private func contactRow(_ d: ShownDetail) -> some View {
        let label = HomeDetails.label(d, on: page)
        let raw = d.value.text ?? ""
        let actionable = canChange || d.id == "account" || HomeContact.url(d.id, raw) != nil
        let accountShown = d.id == "account" && revealedNumber == raw
        let shown = accountShown ? raw : (HomeWords.value(d) ?? "")
        return HStack(spacing: MacSpace.s) {
            Button {
                if d.id == "account" {
                    Task { await showAccount() }
                } else if HomeContact.url(d.id, raw) != nil {
                    if !MacContactActions.open(d.id, raw) { cantOpen = MacCantOpen(id: d.id, raw: raw) }
                } else {
                    open(d)
                }
            } label: {
                HStack(spacing: MacSpace.s) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(label).macText(.small).foregroundStyle(MacPalette.ink2)
                        Text(shown).macText(.item).foregroundStyle(MacPalette.ink).monospacedDigit()
                    }
                    Spacer(minLength: 0)
                    if actionable && d.id != "address" {
                        Image(systemName: d.id == "account" ? (accountShown ? "lock.open" : "lock") : HomeContact.symbol(d.id) ?? "pencil")
                            .font(.mac(.small))
                            .foregroundStyle(MacPalette.ink)
                            .frame(width: 28, height: 28)
                            .background(MacPalette.hairline.opacity(0.5), in: Circle())
                    }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.macRowHover)
            .disabled(!actionable)
            .help(d.id == "account" ? (accountShown ? "Hide it" : "Show it after Touch ID") : "")
            .accessibilityHint(d.id == "account" && !accountShown ? "Shows it after Touch ID" : "")
            if d.id == "account", accountShown, canChange {
                Button("Change") {
                    revealedNumber = nil
                    open(d)
                }.buttonStyle(.macLink)
            }
            if d.id == "address" {
                Button { if !MacContactActions.open("address", raw) { cantOpen = MacCantOpen(id: "address", raw: raw) } } label: { MacMapThumb() }
                    .buttonStyle(.macTileHover(.rounded(8)))
                    .help("Show in Maps")
                    .accessibilityLabel("Map of \(raw)")
            }
        }
        .macRow()
        .contextMenu {
            if canChange {
                Button("Change") {
                    if d.id == "account" {
                        Task {
                            if await MacLocalAuth.unlock(reason: "Change the \(label.lowercased()) for \(page.name)") {
                                revealedNumber = nil
                                open(d)
                            }
                        }
                    } else {
                        open(d)
                    }
                }
            }
            if d.id != "account" { Button("Copy") { MacContactActions.copy(raw) } }
            Button("Who set this?") { Task { await lookUpWhoSet(.detail(d.id), key: "d:" + d.id) } }
        }
    }

    /// The account number, after Touch ID or the password.
    private func showAccount() async {
        if revealedNumber != nil { revealedNumber = nil; return }
        guard let number = HomeWords.text(page, "account") else { return }
        let field = PageFacts.isInsurer(page) ? "policy or member number" : "account number"
        if await MacLocalAuth.unlock(reason: "Show the \(field) for \(page.name)") { revealedNumber = number }
    }

    // MARK: Details

    @ViewBuilder private var details: some View {
        let groups = PageFacts.groups(page, featuring: featured)
        let next = canChange && page.left == nil ? EnergyField.next(in: page) : nil
        if !groups.isEmpty || next != nil || !featured.isEmpty || (canChange && (page.entityType == .appliance || (page.entityType == .provider && HomeDetails.known(page).isEmpty))) {
            MacGroup(groups.first?.heading ?? "Details") {
                MacRows {
                    ForEach(Array(groups.enumerated()), id: \.offset) { gi, g in
                        if gi > 0 {
                            Text(g.heading).macText(.small).foregroundStyle(MacPalette.ink2)
                                .padding(.top, MacSpace.m).padding(.bottom, MacSpace.xxs)
                                .accessibilityAddTraits(.isHeader)
                        }
                        // Label and value side by side, the labels in ink 2 on one column (the Mac's columns form).
                        ForEach(g.facts) { f in
                            factCell(f).macRow()
                        }
                    }
                    if let next, let field = EnergyField(rawValue: next.id) {
                        MacAddRow(field.action) { open(next) }
                    }
                    if canChange { addDetailRow }
                }
            }
        }
    }

    private func factCell(_ f: PageFact) -> some View {
        Button { tapFact(f) } label: {
            HStack(alignment: .firstTextBaseline, spacing: MacSpace.s) {
                Text(f.label).macText(.body).foregroundStyle(MacPalette.ink2)
                    .frame(width: MacPageLayout.labelColumn, alignment: .leading)
                VStack(alignment: .leading, spacing: 2) {
                    Text(f.value).macText(.item).foregroundStyle(MacPalette.ink).monospacedDigit()
                        .fixedSize(horizontal: false, vertical: true)
                    if let whoSet, whoSet.id == f.id {
                        Text(whoSet.line).macText(.small).foregroundStyle(MacPalette.ink2)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .topLeading)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover)
        .disabled(!canChange)
        .help(canChange ? "Change \(f.label.lowercased())" : "")
        .contextMenu {
            if canChange { Button("Change") { tapFact(f) } }
            Button("Copy") { MacContactActions.copy(f.value) }
            Button("Who set this?") {
                switch f.target {
                case .detail(let d): Task { await lookUpWhoSet(.detail(d.id), key: f.id) }
                case .free(let free): Task { await lookUpWhoSet(.free(free.name), key: f.id) }
                }
            }
        }
    }

    private func tapFact(_ f: PageFact) {
        switch f.target {
        case .detail(let d): open(d)
        case .free(let free):
            let target = HomeDetailEdit(target: .free(free.name), label: free.displayName, control: .text(.plain),
                                        current: .text(free.value.text ?? ""), reviewOnly: free.requiresUnlock == true)
            if target.reviewOnly {
                Task {
                    if await MacLocalAuth.unlock(reason: "Review the saved number") { edit = target }
                }
            } else {
                edit = target
            }
        }
    }

    /// "Who set this?", answered in a line under it: "Set by Jo on November 3".
    private func lookUpWhoSet(_ target: HomeDetailEdit.Target, key: String) async {
        guard let line = HomeSaving.whoSetLine(target, type: page.entityType) else { return }
        let s = try? await store.read { [id = page.id] in try await $0.whoSet(table: line.table, row: id, column: line.column) }
        whoSet = (key, s.flatMap { HomeWords.setBy($0, today: store.today) } ?? "Nobody has said who set this.")
    }

    @ViewBuilder private var supplies: some View {
        ForEach(featured) { supply in
            MacGroup(supply.label) {
                HouseholdSupplyRows(supply: supply, page: page, store: store,
                                    edit: open, log: { serviceEdit = ServiceEdit(repeatWork: $0) }) { message, entry in
                    router.showToast(message, undo: entry)
                }.macRow(MacSpace.xs)
            }
        }
    }

    @ViewBuilder private var history: some View {
        if let service = page.service {
            MacServiceHistory(page: page, history: service, store: store, router: router,
                              editable: canChange && !store.isChildsDevice && page.left == nil,
                              editInterval: open, edit: $serviceEdit)
                .id(page.id)
        }
    }

    // MARK: Notes

    private var notes: some View {
        MacGroup("Notes") {
            ForEach(page.notes) { n in
                Button { note = MacNoteEdit(note: n) } label: { noteView(n) }
                    .buttonStyle(.macRowHover)
                    .disabled(!canChange)
                    .macRow(MacSpace.s)
                    .contextMenu {
                        if canChange {
                            Button(n.isPrivateNote ? "Show on family screens" : "Keep off family screens") { Task { await toggleNotePrivate(n) } }
                            Button("Remove", role: .destructive) { Task { await removeNote(n) } }
                        }
                    }
            }
            if canChange {
                MacAddRow("Add a note") { note = MacNoteEdit(note: nil) }
            } else if page.notes.isEmpty {
                Text("No notes yet.").macGroupLine()
            }
        }
    }

    private func noteView(_ n: Note) -> some View {
        let who = store.entity(n.by)
        let head = [n.on.map { HomeWords.noteDay($0, today: store.today) }, who?.name].compactMap { $0 }.joined(separator: ", ")
        return VStack(alignment: .leading, spacing: 6) {
            if !head.isEmpty || n.isPrivateNote {
                HStack(spacing: MacSpace.xs) {
                    if let who { MacAvatarView(store: store, id: who.id, name: who.name, picture: who.picture, size: 20) }
                    if !head.isEmpty { Text(head).macText(.small).foregroundStyle(MacPalette.ink2) }
                    if n.isPrivateNote { Label("Private", systemImage: "lock.fill").macText(.small).foregroundStyle(MacPalette.ink2) }
                }
            }
            Text(n.text).macText(.body).foregroundStyle(MacPalette.ink).frame(maxWidth: .infinity, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
        }
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private var foot: some View {
        if canChange, page.left != nil {
            Button("Bring back") { Task { await bringBack() } }
                .buttonStyle(.macPush)
                .frame(maxWidth: .infinity)
        }
    }

    // MARK: Changing

    private func openItem(_ item: HomeComingItem) {
        switch item {
        case .event(let o):
            Task { event = try? await store.read { try await $0.event(o.event, occurrence: o.originalStart?.description) } }
        case .todo(let t): router.openTodo(t.id)
        case .birthday:
            // A birthday comes from the person's own birthday: it changes there.
            if let d = page.columns.first(where: { $0.id == "birthday" }), canChange { open(d) }
        }
    }

    /// Done: the check fills; a repeating one's rhythm empties and says when the next is due, with Undo.
    private func tick(_ t: DueTodo, next: Bool) async {
        let today = store.today
        if !t.repeats { withAnimation(.smooth) { _ = struck.insert(t.id) } }
        do {
            let saved = try await store.change { try await $0.tick(t.id, on: today) }
            if t.repeats, next {
                withAnimation(.smooth(duration: 0.6)) { justDone = (t.id, PageRhythm.doneLine(next: saved.next)) }
            }
            router.showToast(TodoWords.doneNote(after: saved.next, repeats: t.repeats), undo: saved.entry)
        } catch {
            struck.remove(t.id)
            router.showToast(MacWords.failure(error))
        }
    }

    /// Opens a detail's small sheet; a rough age and a registration are changed in Edit, as the iPhone does.
    private func open(_ d: ShownDetail) {
        if d.id == "installed_between" || d.id == "installed" || d.id == "registration_expires" { editing = true; return }
        let control = HomeDetailControl.of(d) ?? .text(.plain)
        let choices = control == .choice ? HomeDetails.choices(for: d, type: page.entityType) : []
        let label = HomeDetails.label(d, on: page)
        edit = HomeDetailEdit(target: .detail(d.id), label: label, control: control, current: HomeDetails.current(d), choices: choices)
        if control == .choice, choices.isEmpty {
            // A typed detail's words come from the core.
            Task {
                let words = (try? await store.read { try await $0.detailChoices(d.id) }) ?? []
                edit = HomeDetailEdit(target: .detail(d.id), label: label, control: control, current: HomeDetails.current(d), choices: words)
            }
        }
    }

    private func bringBack() async {
        do {
            let done = try await store.change { [id = page.id] in try await $0.bringBack(id) }
            router.showToast("Brought back", undo: done.entry)
        } catch {
            router.showToast(MacWords.failure(error))
        }
    }

    private func removeUse(_ id: RowID) async {
        do {
            let done = try await store.change { try await $0.removeUse(id) }
            router.showToast("Link removed", undo: done.entry)
        } catch {
            router.showToast(MacWords.failure(error))
        }
    }

    private func removeNote(_ n: Note) async {
        do {
            let done = try await store.change { try await $0.removeNote(n) }
            router.showToast("Removed", undo: done.entry)
        } catch {
            router.showToast(MacWords.failure(error))
        }
    }

    private func toggleNotePrivate(_ n: Note) async {
        do {
            let done = try await store.change { try await $0.changeNote(n, isPrivate: !n.isPrivateNote) }
            router.showToast("Saved", undo: done.entry)
        } catch {
            router.showToast(MacWords.failure(error))
        }
    }
}

/// The sheets a page opens, kept apart so the page's body stays readable.
private struct MacPageSheets: ViewModifier {
    let page: EntityPage
    let store: HomeStore
    @Bindable var router: MacRouter
    let reload: () async -> Void
    let add: (MacHomeAdding) -> Void
    @Binding var edit: HomeDetailEdit?
    @Binding var picture: Bool
    @Binding var looksAfter: Bool
    @Binding var note: MacNoteEdit?
    @Binding var editing: Bool
    @Binding var changingGone: Bool
    @Binding var asking: Bool
    @Binding var merging: Bool
    @Binding var seeAll: Bool
    @Binding var event: EventView?
    let hasPhone: Bool?
    let rest: [HomeComingItem]

    private var kindWord: String? { page.columns.first { $0.id == HomeWords.kindColumn(page.entityType) }?.value.text }

    func body(content: Content) -> some View {
        content
            .sheet(item: $edit) { e in
                MacDetailSheet(edit: e, page: page, store: store, router: router)
            }
            .sheet(isPresented: $picture) {
                MacPictureSheet(draft: PortraitDraft(page, access: store.accessGeneration, kind: kindWord), store: store, router: router)
            }
            .sheet(isPresented: $looksAfter) {
                MacLooksAfterSheet(page: page, store: store, router: router)
            }
            .sheet(item: $note) { n in
                MacNoteSheet(entity: page.id, edit: n, store: store, router: router)
            }
            .sheet(isPresented: $editing) {
                MacEntityEditSheet(page: page, store: store, router: router, hasPhone: hasPhone, onSaved: reload)
            }
            .sheet(isPresented: $changingGone) {
                MacGoneSheet(page: page, store: store, router: router, changing: true)
            }
            .sheet(isPresented: $asking) {
                MacAskAboutSheet(entityName: store.lists.askSubject(id: page.id, fallback: HomeWords.inSentence(page)), store: store, router: router)
            }
            .sheet(isPresented: $merging) {
                MacMergePersonSheet(target: page, store: store, router: router, onMerged: reload)
            }
            .sheet(isPresented: $seeAll) {
                MacComingUpSheet(name: page.name, items: rest, store: store, router: router)
            }
            .sheet(item: Binding(get: { event.map(EventSheetBox.init) }, set: { if $0 == nil { event = nil } })) { box in
                MacEventDetailPopover(eventView: box.eventView, store: store, router: router) { event = nil }
            }
    }
}

// MARK: A page's pieces

/// The month over the day ("Dec" over "5"), "Today" for today's.
struct MacPageLeaf: View {
    let item: HomeComingItem
    let today: Day

    var body: some View {
        let day = item.day
        VStack(spacing: 0) {
            Text(day.map { $0 == today ? "Today" : PageRows.shortMonth($0.month) } ?? "")
                .macText(.small)
                .foregroundStyle(day == today ? MacPalette.ink : MacPalette.ink2)
                .lineLimit(1)
            Text(day.map { String($0.day) } ?? "–").font(.custom("Onest-SemiBold", size: 20)).foregroundStyle(MacPalette.ink).monospacedDigit()
        }
        .frame(width: 44)
        .accessibilityHidden(true)
    }
}

/// The rule beside a thing coming up: its calendar's colour, gold for a birthday (the only yellow), a faint line
/// for Homefellow's own, none for a to-do.
struct MacPageRule: View {
    let item: HomeComingItem

    var body: some View {
        RoundedRectangle(cornerRadius: 1.5).fill(colour).frame(width: 3).frame(maxHeight: 34)
            .accessibilityHidden(true)
    }

    private var colour: Color {
        switch item {
        case .birthday: return MacPalette.gold
        case .todo: return .clear
        case .event(let o):
            if o.madeBy == PageComing.birthdayRule { return MacPalette.gold }
            guard let c = o.colour else { return MacPalette.ink3 }
            return MacPalette.calendar(c)
        }
    }
}

/// One thing coming up: its leaf, its rule, its title and its line.
struct MacComingLabel: View {
    let item: HomeComingItem
    let today: Day
    var done = false
    let name: (RowID?) -> String?

    var body: some View {
        HStack(spacing: MacSpace.s) {
            MacPageLeaf(item: item, today: today)
            MacPageRule(item: item)
            VStack(alignment: .leading, spacing: 2) {
                Text(PageRows.title(item)).macText(.item).foregroundStyle(MacPalette.ink)
                    .padding(.horizontal, PageRows.isBirthday(item) ? 3 : 0)
                    .background(PageRows.isBirthday(item) ? MacPalette.sunPale : .clear, in: RoundedRectangle(cornerRadius: 3))
                    .strikethrough(done)
                if let sub = PageRows.sub(item, today: today, name: name) {
                    Text(sub).macText(.body).foregroundStyle(MacPalette.ink2).monospacedDigit()
                }
            }
            .opacity(done ? 0.5 : 1)
            Spacer(minLength: 0)
        }
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

/// See all: everything coming up for someone or something.
struct MacComingUpSheet: View {
    let name: String
    let items: [HomeComingItem]
    let store: HomeStore
    @Bindable var router: MacRouter
    @Environment(\.dismiss) private var dismiss
    @State private var event: EventView?

    var body: some View {
        // Something to read and open from: Done (Return) and its × (Escape) close it.
        MacModalSheet("Coming up", width: 480, escapes: true, close: { dismiss() }) {
            // What's coming, as one card: as tall as its rows, then it scrolls inside itself.
            MacSheetScroll(fitsUpTo: 380) {
                MacRows {
                    ForEach(items) { item in
                        Button {
                            switch item {
                            case .event(let o):
                                Task { event = try? await store.read { try await $0.event(o.event, occurrence: o.originalStart?.description) } }
                            case .todo(let t):
                                dismiss()
                                router.openTodo(t.id)
                            case .birthday: break
                            }
                        } label: {
                            MacComingLabel(item: item, today: store.today) { store.entity($0)?.name }
                        }
                        .buttonStyle(.macRowHover)
                        .macRow()
                    }
                }
                .padding(.horizontal, MacModal.rowInset)
                .padding(.vertical, 2)
            }
            .macCard(radius: MacModal.cardRadius, clips: true)
        } foot: {
            MacSheetFoot(done: "Done") { dismiss() }
        }
        .sheet(item: Binding(get: { event.map(EventSheetBox.init) }, set: { if $0 == nil { event = nil } })) { box in
            MacEventDetailPopover(eventView: box.eventView, store: store, router: router) { event = nil }
        }
    }
}

/// The household's picture: the round painting of the lit house.
struct MacHouseholdPicture: View {
    var size: CGFloat = 32

    var body: some View {
        Group {
            if let image = MacAssets.bundledImage(named: Faces.named(Faces.household)?.file.replacingOccurrences(of: ".jpg", with: "") ?? Faces.household) {
                Image(nsImage: image).resizable().scaledToFill()
            } else {
                MacPalette.night
            }
        }
        .frame(width: size, height: size)
        .clipShape(Circle())
        .accessibilityHidden(true)
    }
}

/// The small drawn map beside an address; a click opens Maps on the address alone. Nothing is looked up before.
struct MacMapThumb: View {
    var body: some View {
        Canvas { ctx, size in
            let w = size.width, h = size.height
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Color(rgb: 0xE8E4D8)))
            var road = Path(); road.move(to: CGPoint(x: -4, y: h * 0.7)); road.addLine(to: CGPoint(x: w + 4, y: h * 0.33))
            ctx.stroke(road, with: .color(.white), lineWidth: 7)
            var cross = Path(); cross.move(to: CGPoint(x: w * 0.33, y: -4)); cross.addLine(to: CGPoint(x: w * 0.55, y: h + 4))
            ctx.stroke(cross, with: .color(.white), lineWidth: 5)
            var main = Path(); main.move(to: CGPoint(x: -4, y: h * 0.18)); main.addLine(to: CGPoint(x: w + 4, y: h * 0.18))
            ctx.stroke(main, with: .color(Color(rgb: 0xF5D98A)), lineWidth: 4)
            ctx.fill(Path(roundedRect: CGRect(x: w * 0.67, y: h * 0.56, width: w * 0.26, height: h * 0.22), cornerRadius: 2), with: .color(Color(rgb: 0xCFE0C3)))
            let pin = CGRect(x: w * 0.48 - 7, y: h * 0.5 - 7, width: 14, height: 14)
            ctx.fill(Path(ellipseIn: pin), with: .color(Color(rgb: 0xE5484D)))
            ctx.fill(Path(ellipseIn: pin.insetBy(dx: 4.4, dy: 4.4)), with: .color(.white))
        }
        .frame(width: 48, height: 48)
        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
}

/// The page's picture, blurred and spread behind its top; a pastel from its id when the picture is a letter;
/// greyed for a page that's gone.
struct MacPageWash: View {
    let store: HomeStore
    let picture: String?
    let id: String
    var gone = false
    var height: CGFloat = 300

    @State private var photo: NSImage?

    /// The wash's height over a header `hero` tall (and the to-do `next` tall under it, 32 below): from 24 pt above
    /// the page to 16 pt under the header, half the gap to the first section's heading (32), so the heading and its
    /// rule are on paper.
    static func height(hero: CGFloat, next: CGFloat = 0) -> CGFloat {
        guard hero > 0 else { return 300 }
        return MacSpace.l + hero + (next > 0 ? MacSpace.xl + next : 0) + MacSpace.m
    }

    var body: some View {
        ZStack {
            MacPalette.fill(for: id).opacity(0.55)
            if let image = (photo ?? picture.flatMap(MacAssets.bundledImage(named:))).flatMap(Self.tiny) {
                // Drawn small and blurred wide: the picture's colours, smoothly, never its features or its pixels.
                Image(nsImage: image).resizable().interpolation(.high).scaledToFill()
                    .blur(radius: 48, opaque: true)
                    .opacity(0.5)
            }
        }
        // Cut to its height first, then faded over that height, so it ends in the sheet with no edge.
        .frame(height: height)
        .clipped()
        .saturation(gone ? 0.25 : 1)
        .mask(LinearGradient(stops: [.init(color: .black, location: 0), .init(color: .black.opacity(0.6), location: 0.55),
                                     .init(color: .black.opacity(0), location: 1)], startPoint: .top, endPoint: .bottom))
        .accessibilityHidden(true)
        .task(id: "\(picture ?? "")-\(store.photosVersion)") {
            guard let picture, picture.count == 32, picture.allSatisfy(\.isHexDigit) else { photo = nil; return }
            photo = await store.photoImage(picture)
        }
    }

    /// The picture drawn 16 pixels across: blurred over the page's top it leaves only its colours.
    static func tiny(_ image: NSImage) -> NSImage? {
        let side = 16
        guard let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil),
              let ctx = CGContext(data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0,
                                  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        ctx.interpolationQuality = .high
        ctx.draw(cg, in: CGRect(x: 0, y: 0, width: side, height: side))
        guard let small = ctx.makeImage() else { return nil }
        return NSImage(cgImage: small, size: CGSize(width: side, height: side))
    }
}

/// A contact detail this Mac couldn't open.
struct MacCantOpen: Identifiable, Equatable {
    let id: String
    let raw: String
}

/// A page's layout on a Mac: one column, or from 760 pt two, the side one 300 pt; no wider than 1000.
extension EnvironmentValues {
    /// The width a page has in its pane (the pane less its margins), measured by the pane; nil where nothing says.
    @Entry var macPageWidth: CGFloat? = nil
}

enum MacPageLayout {
    static let side: CGFloat = 300
    static let maxWidth: CGFloat = 1000
    static let labelColumn: CGFloat = 104

    static func twoColumns(width: CGFloat) -> Bool { width >= 760 }
}

/// A menu drawn as an add row ("+ Add a detail ⌄" without the chevron): the plus and the words in ink.
struct MacAddMenuStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: MacSpace.xs) {
            Image(systemName: "plus").font(.system(size: 12, weight: .medium)).frame(width: 16).accessibilityHidden(true)
            configuration.label.macText(.item)
        }
        .foregroundStyle(MacPalette.ink)
        .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
        .contentShape(Rectangle())
        .macHoverLayer(.row(vertical: -2), pressed: configuration.isPressed)
    }
}
