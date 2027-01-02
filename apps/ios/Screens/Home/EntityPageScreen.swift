import MapKit
import SwiftUI

// docs/app.md section 15, "A page", as drawn in site/page-mock.html: pushed from Home, search, an event, a to-do or
// another page, read first and changed by tapping. The top is the page's own: its picture spread behind as a wash,
// the picture, name and summary. Contacts and links, parts, maintenance or care, upcoming work,
// grouped details and notes keep their place as the household grows. A thin page offers
// a few taps for what most people add next. On a phone the tab bar gives way to the glass action bar: Call, Message
// and Directions when there's contact information, Ask about it (a sheet over the page), and +. On a large width
// (the iPad's shell, from medium up) those are in the toolbar instead, as on Android and the Mac, and there is no bar;
// at wide, Ask opens in the inspector beside the page, and leaving the page closes it.

struct EntityPageScreen: View {
    let entity: RowID
    /// Drawn off screen once a launch (PageWarming.swift): nothing is read or opened.
    var warming = false
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    /// On an iPad, the room the readable column leaves at each side: the wash reaches out over it.
    @Environment(\.readableExtra) private var extra
    @Environment(\.openURL) private var openURL
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.widthTier) private var tier
    @State private var page: EntityPage?
    @State private var pageAccess: Int?

    init(entity: RowID, warming: Bool = false) {
        self.entity = entity
        self.warming = warming
        // Drawn ahead off screen, it shows a made-up page; otherwise the page as last read (PageReadAhead), so it
        // slides in whole, its wash, words and buttons all part of the push, and reads its own again as it appears.
        _page = State(initialValue: warming ? PageWarming.cached(entity) : PageReadAhead.page(entity))
    }
    @State private var edit: HomeDetailEdit?
    @State private var picture = false
    @State private var looksAfter = false
    @State private var serviceEdit: ServiceEdit?
    @State private var serviceFeedback: UndoNote?
    @State private var note: HomeNoteEdit?
    @State private var editing = false
    @State private var nameUnderBar = false
    /// The page's own width, for its layout: one column, or two from 760 pt.
    @State private var pageWidth: CGFloat = 0
    @State private var scrolled = false
    @State private var accountShown = false
    /// A contact detail whose tap couldn't open (no phone to call): Copy and Change.
    @State private var contactMenu: ShownDetail?
    @State private var addingDetail = false
    @State private var changingGone = false
    @State private var detailToOpen: HomeAddDetailSheet.Choice?
    @State private var newTodo = false
    @State private var asking = false
    @State private var merging = false
    /// The next thing just ticked: it stays as the next thing, its rhythm emptied, saying when the next is due.
    @State private var justDone: (id: RowID, line: String)?
    /// One-off to-dos ticked here, struck until the page reloads without them.
    @State private var struck: Set<RowID> = []
    @State private var once = HomeOnce()
    @Environment(\.scenePhase) private var scenePhase

    private var canChange: Bool { !store.cannotChange }
    /// From medium up (the iPad's own shell, App/WidthTier.swift): the page's actions are in the toolbar, not a bar
    /// at its foot.
    private var wide: Bool { tier != .compact }

    /// Ask about this page: at wide in the inspector beside it (the shell's, App/WideShell.swift), else a sheet.
    private func ask(_ page: EntityPage) {
        if tier == .wide { router.sheet = .askAbout(page.id, name: store.lists.askSubject(id: page.id, fallback: HomeWords.inSentence(page))) } else { asking = true }
    }

    private var content: some View {
        ScrollView {
            if let page {
                let items = PageComing.items(page)
                let thin = PageThin.isThin(page, items: items)
                let split = split(items, page)
                let lookup = PageFacts.lookupFirst(page)
                let vehicle = PageFacts.motorVehicle(page)
                let showLinks = PageFacts.showLinks(page, thin: thin)
                let parts = PageFacts.supplies(on: page, editable: canChange && !store.isChildsDevice)
                if PageLayout.twoColumns(width: pageWidth, typeSize: typeSize) {
                    // From 760 pt (an iPad's content): the portrait beside the name, then two columns, the main one
                    // with what needs doing, Coming up and Notes, a side one (320) with About and Who looks after.
                    VStack(alignment: .leading, spacing: 0) {
                        hero(page, thin: thin, parts: parts, next: nil, beside: true)
                        HStack(alignment: .top, spacing: Space.l) {
                            VStack(alignment: .leading, spacing: Space.l) {
                                if PageFacts.isInsurer(page) { contact(page, only: .policy) }
                                if !vehicle { supplies(page, parts) }
                                maintenance(page)
                                if vehicle { supplies(page, parts) }
                                if let next = split.next, page.left == nil { nextCard(next, page) }
                                coming(page, split.rest)
                                notes(page)
                                foot(page)
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            VStack(alignment: .leading, spacing: Space.l) {
                                contact(page, only: .contact)
                                if showLinks { links(page) }
                                details(page, parts)
                            }
                            .environment(\.pageFactsAsRows, true)
                            .frame(width: PageLayout.side)
                        }
                        .padding(.horizontal, Space.margin)
                        .padding(.top, Space.l)
                        .padding(.bottom, Space.l)
                    }
                } else {
                VStack(alignment: .leading, spacing: 0) {
                    hero(page, thin: thin, parts: parts, next: lookup ? nil : split.next)
                    VStack(alignment: .leading, spacing: Space.l) {
                        if !vehicle { supplies(page, parts) }
                        contact(page)
                        if showLinks { links(page) }
                        maintenance(page)
                        if vehicle { supplies(page, parts) }
                        if lookup, let next = split.next { nextCard(next, page) }
                        coming(page, split.rest)
                        details(page, parts)
                        notes(page)
                        foot(page)
                    }
                    // The cards on the hero's own 20 pt margin.
                    .padding(.horizontal, Space.margin)
                    .padding(.top, Space.l)
                    .padding(.bottom, Space.l)
                }
                }
            }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { pageWidth = $0 }
        .background { Palette.paper.ignoresSafeArea() }
        // Nothing reads through the Ask bar's glass, or shows below it: on iOS 26 the system's hard scroll edge under
        // the bar; below it, the page fades into the paper above it (on a large width, into the window's foot).
        .scrollEdgeHardBottom()
        .footFade(Palette.paper)
        .contentMargins(.bottom, FootFade.room, for: .scrollContent)
        // The wash runs up under the bar; once the page is scrolled, the bar's soft edge comes back.
        .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > 24 } action: { _, now in scrolled = now }
        .scrollEdgeHiddenTop(!scrolled)
        // Use the native inline title. On iPad a custom principal item can be hosted
        // outside the page environment while the navigation bar is being measured.
        .navigationTitle(nameUnderBar ? page?.name ?? "" : "")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if wide, let page { wideActions(page) }
            if canChange, page != nil {
                ToolbarItem(placement: .topBarTrailing) { Button("Edit") { editing = true } }
            }
            // A person's page: put a duplicate together with them, on a grown-up's phone.
            if canChange, !store.isChildsDevice, let page, page.entityType == .person, page.left == nil,
               store.lists.people.contains(where: { $0.id != page.id }) {
                ToolbarItem(placement: .topBarTrailing) {
                    Menu {
                        Button("Put two people together", systemImage: "person.2") { merging = true }
                    } label: { Image(systemName: "ellipsis") }
                    .accessibilityLabel("More")
                }
            }
        }
        // Like Contacts: on a page the tab bar gives way to the page's own bar.
        .toolbar(.hidden, for: .tabBar)
        // The system's bar, so what scrolls under it fades under its soft edge rather than reading through the glass.
        .bottomSafeAreaBar {
            if let page, !wide { PageActionBar(page: page, canChange: canChange && !store.isChildsDevice, ask: { ask(page) }, todo: { newTodo = true },
                                        note: { note = HomeNoteEdit(note: nil) }, detail: { addingDetail = true }) }
        }
        .sheet(item: $serviceEdit) { edit in
            if let page, let history = page.service {
                ServiceSheet(page: page, history: history, edit: edit) { serviceFeedback = $0 }
            }
        }
        .sheet(isPresented: $merging) {
            if let page { MergePersonSheet(target: page) }
        }
        .task(id: "\(store.revision)-\(store.today)") { if !warming { await load() } }
        .onAppear { if !warming { PageWarming.personOpened = true } }
        // Leaving the page closes its Ask in the inspector.
        .onDisappear {
            accountShown = false
            if !warming, case .askAbout(let id, _)? = router.sheet, id == entity { router.sheet = nil }
        }
        // Leaving the app hides the account number again, before the app switcher takes its picture.
        .onChange(of: scenePhase) { _, phase in if phase != .active { accountShown = false } }
    }

    var body: some View {
        sheets(page: page, base: content)
    }

    /// On a large width, the phone's foot bar in the toolbar (as the Mac's and Android's pages have it): Call, Message
    /// and Directions where there's contact information, Ask about it, and + for a to-do, a note or a detail.
    @ToolbarContentBuilder
    private func wideActions(_ page: EntityPage) -> some ToolbarContent {
        let actions = PageAction.of(page)
        ToolbarItemGroup(placement: .topBarTrailing) {
            ForEach(actions, id: \.self) { a in
                Button(a.label, systemImage: a.symbol) { if let url = a.url(page) { openURL(url) } }
            }
            Button("Ask about \(HomeWords.inSentence(page))", systemImage: "text.bubble") { ask(page) }
            if canChange, !store.isChildsDevice, page.left == nil {
                Menu {
                    Button("To-do about \(HomeWords.inSentence(page))", systemImage: "checklist") { newTodo = true }
                    Button("Note", systemImage: "note.text") { note = HomeNoteEdit(note: nil) }
                    Button("Detail", systemImage: "list.bullet") { addingDetail = true }
                } label: { Image(systemName: "plus") }
                .accessibilityLabel("Add a to-do, note or detail")
            }
        }
    }

    /// The sheets a page opens, in two runs so the compiler can follow them.
    private func sheets(page: EntityPage?, base: some View) -> some View {
        moreSheets(page: page, base: base
        .sheet(item: $edit) { e in
            if let page { HomeDetailSheet(edit: e, entity: page.id, type: page.entityType, revision: page.editRevision ?? "", child: page.entityType == .person && kindWord(page) == "child") }
        }
        .sheet(isPresented: $picture) {
            if let page {
                HomePictureSheet(draft: PortraitDraft(page, access: store.accessGeneration, kind: kindWord(page)))
            }
        }
        .sheet(isPresented: $looksAfter) {
            if let page { HomeLooksAfterSheet(page: page) }
        }
        .sheet(item: Binding(get: { HomeNav.shared.todoDay.map(HomeTodoDay.init) }, set: { HomeNav.shared.todoDay = $0?.day })) { d in
            NewTodoSheet(beforeEvent: nil, day: d.day)
        }
        .sheet(isPresented: $newTodo) {
            if let page { NewTodoSheet(beforeEvent: nil, about: [page.id]) }
        }
        .sheet(isPresented: $asking) {
            if let page { AskAboutSheet(name: store.lists.askSubject(id: page.id, fallback: HomeWords.inSentence(page))) }
        })
    }

    private func moreSheets(page: EntityPage?, base: some View) -> some View {
        base
        .sheet(isPresented: $changingGone) {
            if let page { HomeGoneSheet(page: page, moved: {}, changing: true) }
        }
        .sheet(item: $note) { n in
            if let page { HomeNoteSheet(entity: page.id, edit: n) }
        }
        .sheet(isPresented: $editing) {
            if let page { HomePageEditForm(page: page) }
        }
        // "Add a detail" as its own small sheet, so its list never covers the page's name and picture.
        .sheet(isPresented: $addingDetail, onDismiss: {
            if let next = detailToOpen, let page { detailToOpen = nil; openChoice(next, page) }
        }) {
            if let page { HomeAddDetailSheet(page: page) { choice in detailToOpen = choice } }
        }
        .confirmationDialog(contactMenu.flatMap { $0.value.text } ?? "", isPresented: Binding(get: { contactMenu != nil }, set: { if !$0 { contactMenu = nil } }),
                            titleVisibility: .visible, presenting: contactMenu) { d in
            Button("Copy") { UIPasteboard.general.string = d.value.text }
            if canChange, let page { Button("Change") { open(d, page) } }
            Button("Cancel", role: .cancel) {}
        }
    }

    /// The next thing and the rest; a repeating to-do just ticked here stays the next thing.
    private func split(_ items: [HomeComingItem], _ page: EntityPage) -> (next: HomeComingItem?, rest: [HomeComingItem]) {
        if let done = justDone, let t = page.todos.first(where: { $0.id == done.id }) {
            return (.todo(t), items.filter { $0.id != "t:" + t.id })
        }
        return PageComing.split(items)
    }

    /// What "Add a detail" chose: a detail of its kind, or Something else.
    private func openChoice(_ choice: HomeAddDetailSheet.Choice, _ page: EntityPage) {
        switch choice {
        case .detail(let d): open(d, page)
        case .free: edit = HomeDetailEdit(target: .free(nil), label: "Something else", control: .text(.plain), current: .clear)
        }
    }

    // MARK: The top

    private func hero(_ page: EntityPage, thin: Bool, parts: [HouseholdSupply], next: HomeComingItem?, beside: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            if beside || (PageFacts.lookupFirst(page) && pageWidth >= 350 && typeSize <= .xxLarge) {
                HStack(alignment: .center, spacing: beside ? Space.l : Space.m) {
                    heroPortrait(page, size: beside ? .hero : .portrait)
                    heroWords(page, thin: thin, beside: true)
                }
            } else {
                heroPortrait(page, size: PageFacts.lookupFirst(page) ? .portrait : .hero)
                heroWords(page, thin: thin, beside: false)
            }
            if canChange, let field = PageFacts.nextCarField(page) {
                AddCapsule(label: PageFacts.carPrompt(field), symbol: "plus") { open(field, page) }
                    .padding(.top, Space.m)
            }
            if canChange, let prompt = PageFacts.appliancePrompt(page, featuring: parts) {
                AddCapsule(label: prompt.label, symbol: "plus") { open(prompt.detail, page) }
                    .padding(.top, Space.m)
            }
            if let next, page.left == nil { nextCard(next, page).padding(.top, Space.l - 4) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Space.margin)
        .padding(.top, Space.m)
        .background(alignment: .top) {
            // The wash rises from just under the bar, never behind it: the bar's Back and Edit keep the quiet
            // glass of every other pushed screen rather than taking the wash's colour as a pale sun fill.
            PageWash(picture: page.picture, id: page.id, gone: page.left != nil)
                .opacity(PageFacts.motorVehicle(page) ? 0.32 : 1)
                .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.16)],
                                     startPoint: .top, endPoint: .bottom))
                .padding(.top, -Space.l)
                .padding(.horizontal, -extra)
        }
    }

    private func heroPortrait(_ page: EntityPage, size: PictureSize = .hero) -> some View {
            Button { picture = true } label: {
                Group {
                    if page.entityType == .appliance, page.picture == nil {
                        HomeApplianceSymbol(kind: kindWord(page), id: page.id, pictureSize: size)
                    } else {
                        PictureView(picture: page.picture, name: page.name, id: page.id, size: size)
                    }
                }
                .saturation(page.left == nil ? 1 : 0.25)
                .overlay { HeroRing() }
                .shadow(color: Palette.fixedInk.opacity(0.16), radius: 14, y: 8)
            }
            .buttonStyle(.padRow)
            .disabled(!canChange)
            .accessibilityLabel("\(page.name)'s picture")
            .accessibilityHint(canChange ? "Changes the picture" : "")
    }

    @ViewBuilder private func heroWords(_ page: EntityPage, thin: Bool, beside: Bool) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(page.name).hfText(.display).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                .padding(.top, beside ? 0 : Space.m)
                .onGeometryChange(for: Bool.self) { $0.frame(in: .global).maxY < 116 } action: { nameUnderBar = $0 }
            if let summary = PageSummary.line(page, today: store.today) {
                Text(summary).hfText(.item).fontWeight(.regular).foregroundStyle(Palette.ink2).padding(.top, 6)
            }
            if !page.otherNames.isEmpty {
                Text("Also called " + HomeWords.list(page.otherNames.map(\.name))).hfText(.body).foregroundStyle(Palette.ink2).padding(.top, 2)
            }
            if let left = page.left {
                Text(HomeWords.goneLine(left)).hfText(.body).foregroundStyle(Palette.ink2).padding(.top, Space.xs)
                if canChange {
                    Button("Change when and why") { changingGone = true }.plainWords().frame(minHeight: Space.tapTarget)
                }
            }
            if thin, canChange, !PageFacts.lookupFirst(page) { invites(page).padding(.top, Space.m) }
        }
    }

    /// A thin page's taps: Birthday, Phone, Picture, Who looks after Gran.
    private func invites(_ page: EntityPage) -> some View {
        HomeFlowLayout(spacing: Space.xs) {
            let separateHelpers = page.entityType == .vehicle || page.entityType == .animal
            ForEach(PageThin.invites(page.entityType).filter { !separateHelpers || $0 != .helper }, id: \.self) { i in
                Button { invite(i, page) } label: {
                    Label(PageThin.label(i, page), systemImage: PageThin.symbol(i))
                        .font(.hf(.item))
                        .foregroundStyle(Palette.ink)
                        .padding(.horizontal, Space.m)
                        .frame(minHeight: Space.tapTarget)
                        .overlay(Capsule().strokeBorder(Palette.ink.opacity(0.25)))
                        .contentShape(Capsule())
                }
                .buttonStyle(.padRow)
            }
        }
    }

    private func invite(_ i: PageThin.Invite, _ page: EntityPage) {
        switch i {
        case .picture: picture = true
        case .helper, .looksAfter: looksAfter = true
        default:
            guard let id = PageThin.detail(i), let d = (page.columns + page.typed + page.typedUnfilled).first(where: { $0.id == id }) else { return }
            open(d, page)
        }
    }

    // MARK: The next thing

    private func nextCard(_ item: HomeComingItem, _ page: EntityPage) -> some View {
        let todo: DueTodo? = if case .todo(let t) = item { t } else { nil }
        let done = todo.map { justDone?.id == $0.id || struck.contains($0.id) } ?? false
        let rhythm = todo.flatMap { PageRhythm.of($0, today: store.today) }.map { done && justDone != nil ? $0.emptied() : $0 }
        return VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .center, spacing: Space.s) {
                if let todo {
                    PageCheck(on: done, label: todo.title) { Task { await tick(todo, next: true) } }
                        .allowsHitTesting(canChange && !done)
                } else {
                    PageLeaf(item: item, today: store.today)
                }
                Button { openItem(item) } label: {
                    HStack(spacing: 10) {
                        if case .event(let o) = item { CalendarRule(colour: PageColours.rule(o)) }
                        VStack(alignment: .leading, spacing: 2) {
                            Text(PageRows.title(item)).hfText(.item).foregroundStyle(Palette.ink)
                                .strikethrough(done && rhythm == nil)
                            if let sub = (done ? justDone?.line : nil) ?? PageRows.sub(item, today: store.today, name: { store.entity($0)?.name }) {
                                Text(sub).hfText(.body).foregroundStyle(Palette.ink2)
                            }
                        }
                        .opacity(done && rhythm == nil ? 0.5 : 1)
                        Spacer(minLength: 0)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
            }
            if let rhythm {
                VStack(spacing: 7) {
                    HStack(spacing: 3) {
                        ForEach(0..<rhythm.segments, id: \.self) { i in
                            Capsule().fill(Palette.hairline)
                                .overlay(alignment: .leading) {
                                    GeometryReader { g in Capsule().fill(Palette.ink).frame(width: g.size.width * rhythm.fill(i)) }
                                }
                                .frame(height: 6)
                        }
                    }
                    HStack {
                        Text(rhythm.from)
                        Spacer()
                        Text(rhythm.every)
                    }
                    .hfText(.small).foregroundStyle(Palette.ink2)
                }
                .padding(.top, 12)
                .overlay(alignment: .top) { Rectangle().fill(Palette.hairline).frame(height: 1) }
                .padding(.top, 14)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("\(rhythm.from). \(rhythm.every).")
                .animation(Motion.or(.smooth(duration: 0.6), reduce: Motion.reduce), value: rhythm.filled)
            }
        }
        .padding(.horizontal, Space.m)
        .padding(.vertical, 14)
        .bentoSurface(radius: PageCard.radius)
    }

    // MARK: Sections

    @ViewBuilder private func coming(_ page: EntityPage, _ rest: [HomeComingItem]) -> some View {
        if !rest.isEmpty, page.left == nil {
            PageSection(heading: PageComing.heading(page)) {
                ForEach(Array(rest.prefix(3).enumerated()), id: \.element.id) { i, item in
                    if i > 0 { PageDivider(inset: PageComingRow.textInset) }
                    comingRow(item)
                }
                if rest.count > 3 {
                    PageDivider(inset: PageComingRow.textInset)
                    NavigationLink {
                        HomeComingUpScreen(name: page.name, items: rest)
                    } label: {
                        PageRowLabel { Text("See all \(rest.count)").hfText(.item).foregroundStyle(Palette.ink) }
                    }
                    .buttonStyle(.padRow)
                }
            }
        }
    }

    /// A row coming up: the date leads every row on one edge, then one slot that holds an event's colour rule or a
    /// to-do's check, then the words, which take the rest of the row (so no row reserves a column it doesn't use).
    private func comingRow(_ item: HomeComingItem) -> some View {
        let todo: DueTodo? = if case .todo(let t) = item { t } else { nil }
        let done = todo.map { struck.contains($0.id) } ?? false
        return HStack(spacing: Space.s) {
            Button { openItem(item) } label: { PageLeaf(item: item, today: store.today).contentShape(Rectangle()) }
                .buttonStyle(.padRow)
            Group {
                if let todo, canChange {
                    PageCheck(on: done, label: todo.title, small: true) { Task { await tick(todo, next: false) } }.allowsHitTesting(!done)
                        .padding(.horizontal, -(Space.tapTarget - PageComingRow.slot) / 2)
                } else {
                    CalendarRule(colour: PageColours.rule(item)).padding(.vertical, 2)
                }
            }
            .frame(width: PageComingRow.slot)
            Button { openItem(item) } label: {
                HStack(spacing: Space.s) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(PageRows.title(item)).hfText(.item).foregroundStyle(Palette.ink)
                            .padding(.horizontal, PageRows.isBirthday(item) ? 3 : 0)
                            .background(PageRows.isBirthday(item) ? Palette.sunPale : .clear, in: RoundedRectangle(cornerRadius: 3))
                            .strikethrough(done)
                            .fixedSize(horizontal: false, vertical: true)
                        let parts = PageRows.subParts(item, today: store.today, name: { store.entity($0)?.name })
                        if !parts.isEmpty { FactsLine(parts: parts) }
                    }
                    .opacity(done ? 0.5 : 1)
                    Spacer(minLength: 0)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.padRow)
        }
        .padding(.horizontal, Space.m)
        .padding(.vertical, 10)
        .frame(minHeight: 60)
        // As tall as its words: the rule never stretches to a taller column beside it.
        .fixedSize(horizontal: false, vertical: true)
    }

    private func suggestedHelpers(_ page: EntityPage) -> [HouseholdSuggestion] {
        guard page.left == nil, page.entityType == .animal || page.entityType == .vehicle else { return [] }
        let area: HouseholdArea = page.entityType == .animal ? .pets : .vehicles
        return area.suggestions(in: store.lists).filter { suggestion in
            if case .helper(_, let subject) = suggestion { return subject?.id == page.id }
            return false
        }
    }

    @ViewBuilder private func links(_ page: EntityPage) -> some View {
        let isProvider = page.entityType == .provider
        let links = isProvider ? page.looksAfter : page.providers
        let rows = HomeWords.jobRows(links)
        let inset: CGFloat = typeSize.isAccessibilitySize ? Space.m : 72
        if !rows.isEmpty || canChange {
            PageSection(heading: PageLinks.heading(page)) {
                ForEach(Array(rows.enumerated()), id: \.element.uses) { i, r in
                    if i > 0 { PageDivider(inset: inset) }
                    linkRow(r, isProvider: isProvider, jobs: links.filter { r.uses.contains($0.id) })
                }
                if canChange {
                    if !rows.isEmpty { PageDivider(inset: inset) }
                    let jobs = suggestedHelpers(page)
                    ForEach(jobs, id: \.self) { job in
                        Button { router.present(job.route) } label: {
                            PageAddLabel(text: job.prompt, inset: !typeSize.isAccessibilitySize)
                        }.buttonStyle(.padRow)
                        PageDivider(inset: inset)
                    }
                    Button { looksAfter = true } label: {
                        PageAddLabel(text: jobs.isEmpty ? PageLinks.addLabel(page) : "Add someone else", inset: !typeSize.isAccessibilitySize)
                    }.buttonStyle(.padRow)
                }
            }
        }
    }

    private func linkRow(_ r: (id: RowID?, name: String, line: String, uses: [RowID]), isProvider: Bool, jobs: [Job]) -> some View {
        let other = store.entity(r.id)
        let sub = isProvider && jobs.allSatisfy({ $0.job == "insurer" })
            ? (other.flatMap(HomeLines.line) ?? "")
            : HomeWords.linkLine(r.line, other: other, fromProvider: isProvider)
        let label = r.id == nil ? "The whole household" : r.name
        return HStack(spacing: 0) {
            Button {
                if let id = r.id { router.open(id) }
            } label: {
                PageRowLabel {
                    HStack(spacing: Space.s) {
                        // Keep the navigation and link controls while giving large names the picture's space.
                        if !typeSize.isAccessibilitySize {
                            if let other {
                                PictureView(picture: other.picture, name: other.name, id: other.id, size: .picker)
                                    .accessibilityHidden(true)
                            } else if r.id == nil {
                                HouseholdPicture(size: PictureSize.picker.side(at: typeSize)).accessibilityHidden(true)
                            }
                        }
                        VStack(alignment: .leading, spacing: 2) {
                            Text(label).hfText(.item).foregroundStyle(Palette.ink)
                            if !sub.isEmpty { Text(sub).hfText(.body).foregroundStyle(Palette.ink2) }
                            if let phone = jobs.compactMap(\.phone).first {
                                Text(phone).hfText(.body).foregroundStyle(Palette.ink)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .fixedSize(horizontal: false, vertical: true)
                        if r.id != nil {
                            Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                                .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                                .accessibilityHidden(true)
                        }
                    }
                }
            }
            .buttonStyle(.padRow)
            .disabled(r.id == nil)
            .contextMenu { if canChange { unlinkActions(jobs) } }
            .accessibilityElement(children: .combine)
            if canChange {
                Menu {
                    unlinkActions(jobs)
                } label: {
                    Image(systemName: "ellipsis.circle")
                        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                        .frame(width: Space.tapTarget, height: Space.tapTarget)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel("Manage links with \(label)")
            }
        }
    }

    @ViewBuilder private func unlinkActions(_ jobs: [Job]) -> some View {
        ForEach(jobs) { job in
            Button(HomeWords.unlinkLabel(job), role: .destructive) { Task { await removeUse(job.id) } }
        }
    }

    @ViewBuilder private func contact(_ page: EntityPage, only: PageFacts.ProviderSection? = nil) -> some View {
        let sections = PageFacts.providerSections(page)
        if canChange, only != .contact, let prompt = PageFacts.policyPrompt(page) {
            AddCapsule(label: prompt.label, symbol: "plus") { open(prompt.detail, page) }
        } else if canChange, let phone = PageFacts.missingPhone(page) {
            AddCapsule(label: HouseholdFacts.actionLabel(phone, on: page), symbol: "plus") { open(phone, page) }
        }
        ForEach(sections.filter { only == nil || $0.kind == only }, id: \.kind) { section in
            PageSection(heading: section.kind.rawValue) {
                ForEach(Array(section.rows.enumerated()), id: \.element.id) { i, d in
                    if i > 0 { PageDivider(inset: Space.m) }
                    contactRow(d, page)
                }
                if canChange && page.free.isEmpty && section.kind == sections.last?.kind {
                    PageDivider(inset: Space.m)
                    Button { addingDetail = true } label: { PageAddLabel(text: "Add a detail", inset: false) }.buttonStyle(.padRow)
                }
            }
        }
    }

    @ViewBuilder private func details(_ page: EntityPage, _ parts: [HouseholdSupply]) -> some View {
        if canChange && page.left == nil && PageFacts.nextCarField(page) == nil {
            let missing = HouseholdFacts.shortcuts(page).filter { detail in
                detail.id != "phone" && PageFacts.appliancePrompt(page, featuring: parts) == nil
                    && !(page.entityType == .appliance && !parts.isEmpty)
            }
            if !missing.isEmpty {
                HomeFlowLayout(spacing: Space.xs) {
                    ForEach(missing) { detail in
                        AddCapsule(label: HouseholdFacts.actionLabel(detail, on: page), symbol: "plus") { open(detail, page) }
                    }
                }
            }
        }
        let groups = PageFacts.groups(page, featuring: parts)
        if !groups.isEmpty {
            PageSection(heading: groups[0].heading, card: false) {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(Array(groups.enumerated()), id: \.offset) { gi, g in
                        if gi > 0 {
                            // Every group's heading the same: the page's heading style on the cards' edge.
                            PageHeading(text: g.heading).padding(.top, Space.l)
                        }
                        PageFactGrid(facts: g.facts, canChange: canChange, adding: gi == groups.count - 1 && canChange,
                                     tap: { tapFact($0, page) }, add: { addingDetail = true })
                    }
                }
            }
        } else if canChange && (page.entityType == .appliance || !parts.isEmpty || (page.entityType == .provider && HomeDetails.known(page).isEmpty)) {
            PageSection(heading: "Details") {
                Button { addingDetail = true } label: { PageAddLabel(text: "Add a detail", inset: false) }.buttonStyle(.padRow)
            }
        }
    }

    private func tapFact(_ f: PageFact, _ page: EntityPage) {
        switch f.target {
        case .detail(let d): open(d, page)
        case .free(let free):
            let target = HomeDetailEdit(target: .free(free.name), label: free.displayName, control: .text(.plain),
                                        current: .text(free.value.text ?? ""), reviewOnly: free.requiresUnlock == true)
            if target.reviewOnly {
                Task {
                    if await HomeFaceID.unlock(reason: "Review the saved number") { edit = target }
                }
            } else {
                edit = target
            }
        }
    }

    @ViewBuilder private func supplies(_ page: EntityPage, _ parts: [HouseholdSupply]) -> some View {
        ForEach(parts) { supply in
            PageSection(heading: supply.label) {
                HouseholdSupplyRows(supply: supply, page: page, store: store,
                                    edit: { open($0, page) }, log: { serviceEdit = ServiceEdit(repeatWork: $0) }) { message, entry in
                    router.show(message, undo: entry.map { AddModel.undoing($0, store: store, router: router) })
                }
                .padding(.horizontal, Space.m).padding(.vertical, Space.xs)
            }
        }
    }

    @ViewBuilder private func maintenance(_ page: EntityPage) -> some View {
        if let history = page.service {
            MaintenanceSection(history: history, supplies: page.supplies ?? [], pet: page.entityType == .animal,
                               vehicle: PageFacts.motorVehicle(page),
                               editable: canChange && page.left == nil && !store.isChildsDevice,
                               interval: PageFacts.oilInterval(page), editInterval: { open($0, page) },
                               feedback: $serviceFeedback) {
                serviceEdit = $0
            }
        }
    }

    private func notes(_ page: EntityPage) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            PageHeading(text: "Notes")
            ForEach(Array(page.notes.enumerated()), id: \.element.id) { i, n in
                if i > 0 { Rectangle().fill(Palette.hairline).frame(height: 1) }
                Button { note = HomeNoteEdit(note: n) } label: { noteView(n) }
                    .buttonStyle(.padRow)
                    .disabled(!canChange)
                    .contextMenu {
                        if canChange {
                            Button(n.isPrivateNote ? "Show on family screens" : "Keep off family screens",
                                   systemImage: n.isPrivateNote ? "lock.open" : "lock") {
                                Task { await toggleNotePrivate(n) }
                            }
                            Button("Remove", systemImage: "trash", role: .destructive) { Task { await removeNote(n) } }
                        }
                    }
            }
            if canChange {
                if !page.notes.isEmpty { Rectangle().fill(Palette.hairline).frame(height: 1) }
                Button { note = HomeNoteEdit(note: nil) } label: {
                    Label("Add a note", systemImage: "plus").font(.hf(.item)).foregroundStyle(Palette.ink)
                        .padding(.horizontal, 4)
                        .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading).contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
            }
        }
    }

    private func noteView(_ n: Note) -> some View {
        let who = store.entity(n.by)
        let head = [n.on.map { HomeWords.noteDay($0, today: store.today) }, who?.name].compactMap { $0 }.joined(separator: ", ")
        return VStack(alignment: .leading, spacing: 6) {
            if !head.isEmpty || n.isPrivateNote {
                HStack(spacing: Space.xs) {
                    if let who { PictureView(picture: who.picture, name: who.name, id: who.id, size: .event) }
                    if !head.isEmpty { Text(head).hfText(.small).foregroundStyle(Palette.ink2) }
                    if n.isPrivateNote {
                        Label("Private", systemImage: "lock.fill")
                            .hfText(.small).foregroundStyle(Palette.ink2)
                    }
                }
            }
            Text(n.text).font(.onest(16, follows: .body)).foregroundStyle(Palette.ink).frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.vertical, Space.s)
        .padding(.horizontal, 4)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private func foot(_ page: EntityPage) -> some View {
        if canChange, page.left != nil {
            Button("Bring back") { Task { await once.run { await bringBack(page) } } }
                .borderedCapsule()
                .disabled(once.busy)
                .frame(maxWidth: .infinity)
        }
    }

    // MARK: Contact rows: a tap does what the value is for

    private func contactRow(_ d: ShownDetail, _ page: EntityPage) -> some View {
        let label = HomeDetails.label(d, on: page)
        let raw = d.value.text ?? ""
        let actionable = canChange || d.id == "account" || HomeContact.url(d.id, raw) != nil
        let shown = d.id == "account" && accountShown ? raw : (HomeWords.value(d) ?? "")
        return HStack(spacing: Space.s) {
            Button {
                if d.id == "account" {
                    Task { await showAccount() }
                } else if let url = HomeContact.url(d.id, raw) {
                    // Calls, writes, opens Safari or Maps; where the phone can't, the small menu shows.
                    openURL(url) { opened in if HomeContact.needsMenu(opened: opened) { contactMenu = d } }
                } else {
                    open(d, page)
                }
            } label: {
                HStack(spacing: Space.s) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(label).hfText(.small).foregroundStyle(Palette.ink2)
                        Text(shown).font(.onest(16, .medium, follows: .body)).foregroundStyle(Palette.ink)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    Spacer(minLength: 0)
                    if actionable && d.id != "address" {
                        Image(systemName: d.id == "account" ? (accountShown ? "lock.open" : "lock") : HomeContact.symbol(d.id) ?? "pencil")
                            .font(.footnote.weight(.semibold))
                            .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                            .foregroundStyle(Palette.ink)
                            .frame(width: 34, height: 34)
                            .background(Palette.hairline.opacity(0.5), in: Circle())
                    }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.padRow)
            .disabled(!actionable)
            if d.id == "account", accountShown, canChange {
                Button {
                    accountShown = false
                    open(d, page)
                } label: {
                    Image(systemName: "pencil").frame(width: Space.tapTarget, height: Space.tapTarget)
                }
                .accessibilityLabel("Change " + label.lowercased())
            }
            if d.id == "address" { PageMapThumb(address: raw) }
        }
        .padding(.horizontal, Space.m)
        .padding(.vertical, 10)
        .frame(minHeight: 60)
        .contextMenu {
            if canChange {
                Button("Change", systemImage: "pencil") {
                    // The account number is shown to change only after Face ID.
                    if d.id == "account" {
                        Task {
                            if await HomeFaceID.unlock(reason: "Change the " + label.lowercased()) {
                                accountShown = false
                                open(d, page)
                            }
                        }
                    } else {
                        open(d, page)
                    }
                }
            }
            if d.id != "account" { Button("Copy", systemImage: "doc.on.doc") { UIPasteboard.general.string = raw } }
        }
        .accessibilityHint(d.id == "account" && !accountShown ? "Shows it after Face ID" : "")
    }

    /// The account number, after Face ID (or the passcode).
    private func showAccount() async {
        if accountShown { accountShown = false; return }
        guard let page, let number = HomeWords.text(page, "account") else { return }
        let reason = PageFacts.isInsurer(page) ? "Show the policy or member number" : "Show the account number"
        if await HomeFaceID.unlock(reason: reason), let current = self.page, HomeWords.text(current, "account") == number {
            accountShown = true
        }
    }

    // MARK: Changing

    private func openItem(_ item: HomeComingItem) {
        switch item {
        case .event(let o): router.present(.event(o.event, occurrence: o.originalStart?.description))
        case .todo(let t): router.present(.todo(t.id))
        case .birthday:
            // A birthday comes from the person's own birthday: it changes there.
            if let page, let d = page.columns.first(where: { $0.id == "birthday" }), canChange { open(d, page) }
        }
    }

    /// Done: the check fills; a repeating one's rhythm empties and says when the next is due, with Undo.
    private func tick(_ t: DueTodo, next: Bool) async {
        let today = store.today
        if !t.repeats { withAnimation(Motion.or(.smooth, reduce: Motion.reduce)) { _ = struck.insert(t.id) } }
        do {
            let saved = try await store.change { try await $0.tick(t.id, on: today) }
            if t.repeats, next {
                withAnimation(Motion.or(.smooth(duration: 0.6), reduce: Motion.reduce)) { justDone = (t.id, PageRhythm.doneLine(next: saved.next)) }
            }
            router.show(TodoWords.doneNote(after: saved.next, repeats: t.repeats), undo: {
                struck.remove(t.id)
                if justDone?.id == t.id { justDone = nil }
                await store.undo(saved.entry)
            })
        } catch {
            struck.remove(t.id)
            router.show("That didn't work. Try again.")
        }
    }

    private func open(_ d: ShownDetail, _ page: EntityPage) {
        // Edit handles the interplay between an exact installation date and an age range.
        if d.id == "installed_between" || d.id == "installed" { editing = true; return }
        let control = HomeDetailControl.of(d) ?? .text(.plain)
        let choices = control == .choice ? HomeDetails.choices(for: d, type: page.entityType) : []
        edit = HomeDetailEdit(target: .detail(d.id), label: HomeDetails.label(d, on: page), control: control,
                          current: HomeDetails.current(d), choices: choices)
        if control == .choice, choices.isEmpty {
            // A typed detail's words come from the core.
            Task {
                let words = (try? await store.read { try await $0.detailChoices(d.id) }) ?? []
                edit = HomeDetailEdit(target: .detail(d.id), label: HomeDetails.label(d, on: page), control: control,
                                  current: HomeDetails.current(d), choices: words)
            }
        }
    }

    /// Bring back: off No longer here and into Home's lists again, with Undo.
    private func bringBack(_ page: EntityPage) async {
        guard let done = try? await store.change({ try await $0.bringBack(page.id) }) else { return }
        router.show("Brought back", undo: { await store.undo(done.entry) })
    }

    private func removeUse(_ id: RowID) async {
        do {
            let done = try await store.change { try await $0.removeUse(id) }
            router.show("Link removed", undo: { await store.undo(done.entry) })
        } catch {
            router.show("Couldn’t remove this link. Try again.")
        }
    }

    private func removeNote(_ n: Note) async {
        do {
            let done = try await store.change { try await $0.removeNote(n) }
            router.show("Removed", undo: { await store.undo(done.entry) })
        } catch let refusal as CoreRefusal {
            router.show(refusal.words(for: .saving) ?? "Couldn’t save this change. Try again.")
        } catch {
            router.show("Couldn’t remove this note. Try again.")
        }
    }

    private func toggleNotePrivate(_ n: Note) async {
        do {
            let saved = try await store.change { try await $0.changeNote(n, isPrivate: !n.isPrivateNote) }
            router.show("Saved", undo: { await store.undo(saved.entry) })
        } catch let refusal as CoreRefusal {
            router.show(refusal.words(for: .saving) ?? "Couldn’t save this change. Try again.")
        } catch {
            router.show("Couldn’t change this note’s privacy. Try again.")
        }
    }

    private func load() async {
        // A save can start a new task on the outgoing page during a user switch.
        // Keep that page bound to the access under which it first opened.
        let access = store.accessGeneration
        if pageAccess == nil { pageAccess = access }
        guard pageAccess == access else { return }
        let revision = store.revision
        do {
            let loaded = try await store.read { [entity, today = store.today] in try await $0.entityPage(entity, today: today) }
            guard !Task.isCancelled, access == store.accessGeneration, revision == store.revision else { return }
            // A one-off ticked here has gone from the page: nothing left to strike.
            struck = struck.filter { id in loaded.todos.contains { $0.id == id && !$0.done } }
            if page.flatMap({ HomeWords.text($0, "account") }) != HomeWords.text(loaded, "account") { accountShown = false }
            if page != loaded { page = loaded }
            PageReadAhead.keep(loaded)
            #if DEBUG
            if let sheet = HomeDebug.pageSheet, let page {
                HomeDebug.pageSheet = nil
                switch sheet {
                case "picture": picture = true
                case "looks": looksAfter = true
                case "gone": if page.left != nil { changingGone = true } else { editing = true }
                case "edit": editing = true
                case "service": serviceEdit = ServiceEdit()
                case "note": note = HomeNoteEdit(note: nil)
                case "account": await showAccount()
                case "ask": ask(page)
                case "done":
                    if case .todo(let t)? = PageComing.split(PageComing.items(page)).next { await tick(t, next: true) }
                case "more": break
                default:
                    let id = sheet.replacingOccurrences(of: "detail:", with: "")
                    if let d = (page.columns + page.typed + page.typedUnfilled).first(where: { $0.id == id }) { open(d, page) }
                }
            }
            #endif
        } catch let refusal as CoreRefusal where refusal.code == .notThere || refusal.code == .rowNotThere || refusal.code == .noEntity {
            // Taken back (the add's Undo) or deleted: there's no page to show.
            guard !Task.isCancelled, access == store.accessGeneration, revision == store.revision else { return }
            PageReadAhead.remove([entity])
            router.removeMissingPages([entity])
        } catch {
            // What was last shown stays.
        }
    }

    private func kindWord(_ page: EntityPage) -> String? {
        page.columns.first { $0.id == HomeWords.kindColumn(page.entityType) }?.value.text
    }
}

extension View {
    /// A page's row on the sheet, with the design's margins and hairlines.
    func homeRow() -> some View {
        listRowBackground(Palette.sheet)
            .listSectionSeparator(.hidden)
            .listRowSeparatorTint(Palette.hairline)
            .listRowInsets(EdgeInsets(top: 0, leading: Space.margin, bottom: 0, trailing: Space.margin))
    }
}

/// See all: everything coming up for someone or something.
struct HomeComingUpScreen: View {
    let name: String
    let items: [HomeComingItem]

    var body: some View {
        List {
            ForEach(items) { item in HomeComingRow(item: item) }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .sheetBackground()
        .navigationTitle("Coming up")
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// One thing coming up, in See all: an event with its when, a to-do with its line, a birthday. A tap opens it.
struct HomeComingRow: View {
    let item: HomeComingItem
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router

    var body: some View {
        Button {
            switch item {
            case .event(let o): router.present(.event(o.event, occurrence: o.originalStart?.description))
            case .todo(let t): router.present(.todo(t.id))
            case .birthday: break
            }
        } label: {
            HStack(spacing: Space.s) {
                PageLeaf(item: item, today: store.today)
                CalendarRule(colour: PageColours.rule(item)).padding(.vertical, 2)
                VStack(alignment: .leading, spacing: 2) {
                    Text(PageRows.title(item)).hfText(.item).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                    if let sub = PageRows.sub(item, today: store.today, name: { store.entity($0)?.name }) { Text(sub).hfText(.body).foregroundStyle(Palette.ink2) }
                }
                Spacer(minLength: 0)
            }
            .frame(minHeight: Space.tapTarget)
            .padding(.vertical, Space.xxs)
            .contentShape(Rectangle())
            .accessibilityElement(children: .combine)
        }
        .homeRow()
    }
}

/// A day for a sheet: New to-do asked for from a note.
struct HomeTodoDay: Identifiable {
    let day: Day
    var id: String { day.description }
}

/// "Put two people together": a duplicate of this person, chosen from the household's people, moves onto this
/// page (the Mac's sheet, in the iPhone's form). Undo in the note.
struct MergePersonSheet: View {
    let target: EntityPage
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var duplicate: RowID?
    @State private var busy = false
    @State private var failure: String?

    private var others: [EntitySummary] { store.lists.people.filter { $0.id != target.id } }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text("Everything about the other one moves onto \(HomeWords.possessive(target.name)) page.")
                        .hfText(.body).foregroundStyle(Palette.ink2)
                }
                .listRowBackground(Color.clear)
                Section {
                    ForEach(others) { p in
                        Button { duplicate = p.id } label: {
                            HStack {
                                Text(p.name).hfText(.item).foregroundStyle(Palette.ink)
                                Spacer()
                                if duplicate == p.id { Image(systemName: "checkmark").foregroundStyle(Palette.ink) }
                            }
                            .contentShape(Rectangle())
                        }
                        .accessibilityAddTraits(duplicate == p.id ? .isSelected : [])
                    }
                } header: {
                    FormHeading("The same person as")
                } footer: {
                    if let failure { FailedLine(text: failure) }
                }
                .listRowBackground(Palette.row)
            }
            .paperList()
            .navigationTitle("Put two people together")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Put together") { Task { await merge() } }.disabled(busy || duplicate == nil)
                }
            }
        }
    }

    private func merge() async {
        guard let from = duplicate else { return }
        busy = true
        defer { busy = false }
        let into = target.id
        do {
            let access = store.accessGeneration
            try await store.mergePeople(from, into: into, message: "Put together as \(target.name)")
            guard access == store.accessGeneration else { return }
            dismiss()
        } catch is CancellationError {
            return
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving) ?? "That didn't work. Try again."
        } catch {
            failure = "That didn't work. Try again."
        }
    }
}

/// The ring round a page's picture: a paper ring in light; in dark a cream hairline, not a navy band cut into the
/// wash.
private struct HeroRing: View {
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        if scheme == .dark {
            Circle().strokeBorder(Palette.cream.opacity(0.22), lineWidth: 1)
        } else {
            Circle().strokeBorder(Palette.paper, lineWidth: 4)
        }
    }
}

/// A page's layout by its width. Checked in Tests/PolishLayoutTests.swift.
enum PageLayout {
    /// From this width a page has two columns.
    static let twoColumnsFrom: CGFloat = 760
    /// The side column (About, Who looks after): wide enough that a microchip's number keeps the card's inset and
    /// "Add who looks after Biscuit" stays on one line.
    static let side: CGFloat = 320
    /// A fact's label in the side column ("Microchip").
    static let factLabel: CGFloat = 84

    static func twoColumns(width: CGFloat, typeSize: DynamicTypeSize) -> Bool {
        width >= twoColumnsFrom && !typeSize.isAccessibilitySize
    }
}
