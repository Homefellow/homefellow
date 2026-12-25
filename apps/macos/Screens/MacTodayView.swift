import AppKit
import SwiftUI

// Today on a Mac (ADR 006): the unified composable Bento Today shared across desktop, tablet, and Family Screen.
// No heavy painting banner, no auto-opening inspector. A calm compact header holds the Gloock weekday, date, inline
// family filter pills, proportional clickable multicolor weather, quiet Ask & Customize triggers, and the sun `+`.
// Below it sits a viewport-locked 12×2 Bento grid of crisp row cards on warm paper, backed by `today_board` in core.

/// An invite's link, to show as a code.
struct MacPhoneCode: Identifiable {
    let id = UUID()
    let url: URL
}

struct MacTodayView: View {
    /// The top of Today's panels, kept for compatibility with sidebar re-click scrolls.
    static let topID = "today.top"
    let store: HomeStore
    @Bindable var router: MacRouter

    @State private var holding = MacDoneHolding()
    /// Chores, Groceries, Bento board, and featured photo as last read, kept while Today is left.
    private var reads: MacTodayReads { router.todayReads }
    private var choresDay: ChoresDay? { reads.choresDay }
    private var groceries: FamilyList? { reads.groceries }
    private var resolvedBoard: ResolvedTodayBoard { reads.board ?? .fallback() }
    private var featuredPhoto: PhotoPick? { reads.featuredPhoto }

    @State private var groceryFailure: String?
    @State private var offersTick = 0
    /// Add your phone, from the first-day card: this Mac's own invite as a code to scan.
    @State private var phoneCode: MacPhoneCode?
    /// Selected family member filter on Today (`nil` = All).
    private var selectedPerson: RowID? {
        guard let id = router.todayPerson, householdPeople.contains(where: { $0.id == id }) else { return nil }
        return id
    }
    /// Whether the Customize Bento drawer is open.
    @State private var customizing = false
    private var savingBoard: Bool { reads.savingBoard }
    /// On-demand Ask sheet triggered from Today's quiet header button.
    @State private var showingAskSheet = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var model: TodayModel { .shared }
    static let paintingHeight: CGFloat = 210
    /// The header's height with the family's strip under the day: the Gloock line, the gap and the capsules.
    static let headerHeight: CGFloat = 68

    var body: some View {
        ZStack(alignment: .trailing) {
            VStack(spacing: 0) {
                if router.todayAllTodos {
                    MacAllTodosView(store: store, router: router)
                } else {
                    todayBento
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(MacPalette.paper)

            if customizing, !router.todayAllTodos {
                MacTodayCustomizeDrawer(
                    board: resolvedBoard,
                    saving: savingBoard,
                    onApplyPreset: { presetID in Task { await saveBoard(preset: presetID) } },
                    onUpdateWidgets: { widgets in Task { await saveWidgets(widgets) } },
                    onReset: { Task { await saveBoard() } },
                    onClose: { withAnimation(reduceMotion ? nil : .easeOut(duration: 0.22)) { customizing = false } }
                )
                // A panel of its own over the board's trailing cards, hung under the header (whose Customize stays in
                // reach to close it), inside the page's margins.
                .padding(.top, MacShellView.pageTop(sidebarShown: router.sidebarShown) + Self.headerHeight + MacSpace.s)
                .padding(.trailing, MacPage.margin)
                .padding(.bottom, MacPage.foot)
                .ignoresSafeArea(.container, edges: .top)
                .transition(.move(edge: .trailing).combined(with: .opacity))
                .zIndex(5)
            }
        }
        .navigationTitle(router.todayAllTodos ? "To-dos" : "Today")
        .modifier(MacHidesToolbarTitle(hidden: store.connection != .catchingUp))
        .navigationSubtitle(store.connection == .catchingUp ? (store.connection.words ?? "") : "")
        .toolbar { toolbar }
        // ⌘K opens the on-demand Ask panel from Today.
        .background {
            Button("") { showingAskSheet = true }
                .keyboardShortcut("k", modifiers: .command)
                .opacity(0)
                .accessibilityHidden(true)
        }
        .sheet(isPresented: $showingAskSheet) {
            MacAskAboutSheet(entityName: store.household?.name ?? "our home", store: store, router: router)
        }
        .sheet(item: $phoneCode) { code in
            MacInviteCodeSheet(title: InviteCodeWords.yoursTitle, url: code.url,
                               line: InviteCodeWords.yoursLine(household: store.household?.name)) { phoneCode = nil }
        }
        .task(id: "\(store.revision)|\(store.today)") {
            await model.load(store)
            guard !Task.isCancelled else { return }
            await loadBoard()
            guard !Task.isCancelled else { return }
            let visible = Set(resolvedBoard.activeWidgets.map(\.id))
            // A reached reward still needs its notification when the Chores card is hidden.
            if visible.contains("chores") || RewardsTold.tells(store) { await loadChores() }
            else { reads.choresDay = nil }
            guard !Task.isCancelled else { return }
            if visible.contains("groceries") { await loadGroceries() }
            else { reads.groceries = nil }
            guard !Task.isCancelled else { return }
            // The agenda and lists are usable while the featured collection is being read.
            reads.read = true
            router.placeReady = true
            if visible.contains("photo") { await loadFeaturedPhoto() }
            else { reads.featuredPhoto = nil }
        }
        .task(id: "\(model.loaded)|\(model.calendars.isEmpty)") {
            guard model.loaded, model.calendars.isEmpty, !store.calendars.switchedOn.isEmpty else { return }
            await store.calendars.readSwitchedOn()
        }
        .onAppear { store.calendars.refreshAccess() }
        .onChange(of: router.inspected) { _, now in if now != nil { MacInspectorMemory.shut = false } }
        .onDisappear { holding.releaseKept() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            store.calendars.refreshAccess()
            offersTick += 1
        }
    }

    // MARK: The toolbar

    private var nextForInspector: MacInspected? {
        MacInspectorMemory.next(model.agendaRows, todos: store.todayTodos, today: store.today)
    }

    private func openInspector(animated: Bool = true) {
        guard let next = nextForInspector else { return }
        if case .ask = next { return }
        if animated { router.inspect(next) } else { router.inspect(next, animated: false) }
    }

    private var ready: Bool { model.loaded && reads.read }

    /// People who live in this household (excluding non-resident address-book family like Grandma Rose).
    private var householdPeople: [EntitySummary] {
        store.lists.people.filter { $0.livesHere != false }
    }

    @ToolbarContentBuilder
    private var toolbar: some ToolbarContent {
        // All to-dos now renders its own unified MacPageHeader (with ‹ Today and + New to-do).
        ToolbarItemGroup(placement: .automatic) {
            EmptyView()
        }
    }

    // MARK: Bento Today

    private var todayBento: some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            bentoHeader

            if MacCopyStateBanner.hasSomething(store, onToday: true) {
                MacCopyStateBanner(store: store, router: router, onToday: true)
                    .padding(.horizontal, MacSpace.m)
                    .padding(.vertical, MacSpace.xs)
                    .macCard(radius: MacTodayBoard.radius)
            }

            // The first week on the Mac that set up or joined: the first-day card, where the one quiet offer sits.
            if showsFirstDay {
                MacFirstDayCard(store: store, actions: firstDayActions, act: act) {
                    FirstDay.dismissed = true
                    withAnimation(reduceMotion ? nil : .easeOut(duration: 0.2)) { offersTick += 1 }
                }
            } else {
                slimOfferBar
            }

            let active = resolvedBoard.activeWidgets
            if active.isEmpty {
                // Every card switched off: what Today can show, and the way to bring cards back.
                MacZeroCard {
                    MacEmptyState(symbol: "square.grid.2x2", title: "All cards are hidden.",
                                  line: "Today can show the day's schedule, to-dos, chores, groceries and a photo. Choose the ones you want.",
                                  centred: true) {
                        if !store.cannotChange {
                            Button {
                                withAnimation(reduceMotion ? nil : .easeOut(duration: 0.22)) { customizing = true }
                            } label: { MacHeaderLabel("Customize Today", symbol: "slider.horizontal.3") }
                            .buttonStyle(.macHeaderQuiet)
                        }
                    }
                }
            } else {
                MacBentoGrid(placements: active) { placement in
                    bentoCard(for: placement)
                }
                .opacity(ready ? 1 : 0)
            }
        }
        .macPage(sidebarShown: router.sidebarShown)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .ignoresSafeArea(.container, edges: .top)
    }

    // MARK: Compact Calm Header

    private var bentoHeader: some View {
        HStack(alignment: .center, spacing: MacSpace.m) {
            // Leading: the day in Gloock with its date beside it, and under them who to show the day for.
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                HStack(alignment: .firstTextBaseline, spacing: MacSpace.xs) {
                    Text(TodayWords.weekday(store.today))
                        .macText(.display)
                        .foregroundStyle(MacPalette.ink)
                        .accessibilityAddTraits(.isHeader)
                    Text(TodayWords.monthDay(store.today))
                        .macText(.lead)
                        .foregroundStyle(MacPalette.ink2)
                }
                .lineLimit(1)
                if householdPeople.count > 1 {
                    familyFilterStrip
                }
            }

            Spacer(minLength: MacSpace.m)

            // Trailing: the weather, Ask and Customize as quiet capsules, and the sun's +.
            HStack(alignment: .center, spacing: MacSpace.xs) {
                if let forecast = router.forecast {
                    MacWeatherHeaderButton(
                        forecast: forecast,
                        today: store.today,
                        zone: store.zone,
                        canOpenSettings: !store.isChildsDevice
                    )
                    .padding(.trailing, MacSpace.xxs)
                }

                Button { showingAskSheet = true } label: { MacHeaderLabel("Ask", symbol: "text.bubble") }
                    .buttonStyle(.macHeaderQuiet)
                    .help("Ask about your home (⌘K)")

                if !store.cannotChange {
                    Button {
                        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.22)) {
                            customizing.toggle()
                        }
                    } label: { MacHeaderLabel("Customize", symbol: "slider.horizontal.3") }
                        .buttonStyle(.macHeaderQuiet(chosen: customizing))
                        .help("Customize cards and layout on Today")

                    Menu {
                        Button("New event") { router.activeSheet = .newEvent(store.today) }
                        Button("New to-do") { router.activeSheet = .newTodo(nil) }
                    } label: {
                        Label("Add event or to-do", systemImage: "plus")
                    }
                    .menuStyle(.button)
                    .buttonStyle(.macHeaderSunSymbol)
                    .menuIndicator(.hidden)
                    .fixedSize()
                    .help("New event or to-do")
                    .accessibilityLabel("Add event or to-do")
                }
            }
        }
    }

    private var familyFilterStrip: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 6) {
                filterPill(title: "All", color: nil, avatar: nil, selected: selectedPerson == nil) {
                    router.todayPerson = nil
                }
                ForEach(householdPeople) { person in
                    let accent = MacPalette.person(person.colour)
                    filterPill(
                        title: person.name,
                        color: accent,
                        avatar: (person.id, person.name, person.picture),
                        selected: selectedPerson == person.id
                    ) {
                        router.todayPerson = selectedPerson == person.id ? nil : person.id
                    }
                }
            }
            // Room for the pills' own edges, which a scroll would otherwise cut by half a point.
            .padding(.vertical, 1)
            .padding(.horizontal, 1)
        }
        .scrollIndicators(.hidden)
        .padding(.horizontal, -1)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Show the day for")
    }

    /// Who the day is shown for: "All" in ink while it's everyone; someone chosen, their capsule takes their own
    /// colour (a wash of it under their face and name, its edge round them), the colour their events carry below.
    private func filterPill(
        title: String,
        color: Color?,
        avatar: (String, String, String?)?,
        selected: Bool,
        action: @escaping () -> Void
    ) -> some View {
        let edge: Color = selected ? (color ?? MacPalette.ink) : MacPalette.hairline
        return Button(action: action) {
            HStack(spacing: 6) {
                if let avatar {
                    MacAvatarView(store: store, id: avatar.0, name: avatar.1, picture: avatar.2, ring: color, size: 18)
                }
                Text(title)
                    .font(.custom(selected ? "Onest-SemiBold" : "Onest-Medium", size: 12))
                    .foregroundStyle(selected && color == nil ? MacPalette.sheet : MacPalette.ink)
            }
            .padding(.leading, avatar == nil ? MacSpace.s : MacSpace.xxs)
            .padding(.trailing, MacSpace.s)
            .frame(height: 26)
            .background {
                Capsule(style: .continuous).fill(selected && color == nil ? MacPalette.ink : MacPalette.row)
                    .overlay { if selected, let color { Capsule(style: .continuous).fill(color.opacity(0.16)) } }
            }
            .overlay(Capsule(style: .continuous).strokeBorder(edge, lineWidth: selected && color != nil ? 1.5 : 1))
            .contentShape(Capsule(style: .continuous))
        }
        .buttonStyle(.macTileHover(.capsule))
        .accessibilityLabel(title)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }

    // MARK: Bento Card Dispatch

    @ViewBuilder
    private func bentoCard(for placement: WidgetPlacement) -> some View {
        let spec = resolvedBoard.spec(for: placement.id)
        let variantLabel = spec?.variants.first(where: { $0.id == placement.variant })?.label
        let cycleAction: (() -> Void)? = {
            guard !savingBoard, let spec, spec.variants.count > 1 else { return nil }
            return { Task { await cycleVariant(for: placement.id, in: spec) } }
        }()

        switch placement.id {
        case "schedule":
            MacBentoScheduleCard(
                variant: placement.variant,
                store: store,
                router: router,
                selectedPerson: selectedPerson,
                forecast: router.forecast,
                customizing: customizing,
                variantLabel: variantLabel,
                onCycleVariant: cycleAction
            )
        case "todos":
            MacBentoTodosCard(
                variant: placement.variant,
                store: store,
                router: router,
                holding: holding,
                selectedPerson: selectedPerson,
                customizing: customizing,
                variantLabel: variantLabel,
                onCycleVariant: cycleAction
            )
        case "chores":
            MacBentoChoresCard(
                variant: placement.variant,
                store: store,
                router: router,
                choresDay: choresDay,
                selectedPerson: selectedPerson,
                onTickChore: { choreID, childID in await tickChore(choreID, child: childID) },
                customizing: customizing,
                variantLabel: variantLabel,
                onCycleVariant: cycleAction
            )
        case "groceries":
            MacBentoGroceriesCard(
                variant: placement.variant,
                store: store,
                router: router,
                groceries: groceries,
                groceryFailure: groceryFailure,
                onAdd: { addGrocery($0, retry: $1) },
                onTick: { await tickGrocery($0) },
                customizing: customizing,
                variantLabel: variantLabel,
                onCycleVariant: cycleAction
            )
        case "photo":
            MacBentoPhotoCard(
                store: store,
                router: router,
                featuredPhoto: featuredPhoto,
                customizing: customizing,
                variantLabel: variantLabel,
                onCycleVariant: cycleAction
            )
        case "note":
            MacBentoNoteCard(
                householdID: store.status?.household ?? "",
                customizing: customizing,
                variantLabel: variantLabel,
                onCycleVariant: cycleAction
            )
        default:
            EmptyView()
        }
    }

    // MARK: The first-day card

    /// The welcome card makes room for the first entry before offering more connections.
    private var firstDayActions: [FirstDay.Action] {
        #if DEBUG
        // The walk-through's household is a full one, with nothing left to offer: `-HFFirstDay 1` pictures the card
        // as a household just set up sees it, with its own people in the offers.
        if store.isPreview, UserDefaults.standard.bool(forKey: "HFFirstDay") {
            return FirstDay.actions(inviting: store.grownUps.filter { $0.id != store.me }.prefix(1).map(\.name), onlyThisDevice: true,
                                    canConnect: false)
        }
        #endif
        if store.today == FirstDay.started, model.loaded, model.items.isEmpty, model.todos.isEmpty, model.calendars.isEmpty {
            return [.event, .todo]
        }
        let inviting = store.isChildsDevice ? [] : TodayOffers.inviting(grownUps: store.grownUps, me: store.me, devices: model.devices)
        let devices = model.devices.filter { $0.removedAt == nil }
        return FirstDay.actions(inviting: inviting.map(\.name), onlyThisDevice: model.loaded && devices.count <= 1, canConnect: showsInvitation)
    }

    private var showsFirstDay: Bool {
        let _ = offersTick
        guard ready else { return false }
        var started = FirstDay.started, dismissed = FirstDay.dismissed
        #if DEBUG
        // The walk-through's Today on its first day: `-HFFirstDay 1`.
        if UserDefaults.standard.bool(forKey: "HFFirstDay") { started = store.today; dismissed = false }
        #endif
        return FirstDay.shows(started: started, today: store.today, dismissed: dismissed, role: store.status?.role,
                              familyScreen: store.status?.familyScreen == true, cannotChange: store.cannotChange,
                              actions: firstDayActions.count)
    }

    private func act(_ action: FirstDay.Action) {
        switch action {
        case .invite: router.activeSheet = .inviteLink
        case .calendars: router.activeSheet = .calendars
        case .addPhone: Task { await showPhoneCode() }
        case .event: router.activeSheet = .newEvent(store.today)
        case .todo: router.activeSheet = .newTodo(nil)
        }
    }

    /// Add your phone: an invite of this Mac's own, as a code for the phone's camera.
    private func showPhoneCode() async {
        do {
            let text = try await store.read { try await $0.invite(adult: true) }
            phoneCode = MacPhoneCode(url: InviteLink(invite: text).url)
        } catch {
            router.show(InviteRules.inviteFailure(error))
        }
    }

    // MARK: Slim Inline Offer

    private var showsInvitation: Bool {
        TodayOffers.showsInvitation(loaded: model.loaded, householdHasCalendars: !model.calendars.isEmpty, cannotChange: store.cannotChange,
                                    access: store.calendars.access, nothingToConnect: store.calendars.nothingToConnect)
    }

    @ViewBuilder
    private var slimOfferBar: some View {
        let _ = offersTick
        let _ = store.revision
        let inviting = TodayOffers.inviting(grownUps: store.grownUps, me: store.me, devices: model.devices)
        let offers = model.loaded ? TodayOffers.all(cannotChange: store.cannotChange, access: store.calendars.access, showsInvitation: showsInvitation,
                                                   nothingToConnect: store.calendars.nothingToConnect, inviting: inviting.map(\.name),
                                                   child: store.isChildsDevice) : []
        if let o = TodayOffers.shown(offers, today: store.today, hiddenUntil: TodayOffers.hiddenUntil) {
            // One quiet offer from Homefellow: its symbol on the sun's pale ground, the words, then Not now and the way in.
            HStack(spacing: MacSpace.s) {
                Image(systemName: o == .invite ? "person.badge.plus" : "calendar")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(MacPalette.ink)
                    .frame(width: 28, height: 28)
                    .background(MacPalette.sunPale, in: Circle())
                    .accessibilityHidden(true)
                Text(o.words(inviting: inviting.map(\.name)))
                    .macText(.item)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                Spacer(minLength: MacSpace.xs)
                Button("Not now") { putOff(o) }
                    .buttonStyle(.macPanelLink)
                    .macText(.small)
                    .padding(.trailing, MacSpace.xxs)
                Button(o.button) { act(o) }
                    .buttonStyle(.macCapsule)
            }
            .padding(.leading, MacSpace.s)
            .padding(.trailing, MacSpace.s)
            .padding(.vertical, MacSpace.xs)
            .macCard(radius: MacTodayBoard.radius + 2)
        }
    }

    private func putOff(_ o: TodayOffers.Offer) {
        TodayOffers.putOff(o, today: store.today)
        offersTick += 1
    }

    private func act(_ o: TodayOffers.Offer) {
        switch o {
        case .calendarAccess: MacCalendarsPanel.openPrivacySettings()
        case .calendars: router.activeSheet = .calendars
        case .invite: router.activeSheet = .inviteLink
        }
    }

    // MARK: Data Loading & Mutations

    private func loadBoard() async {
        if let b = try? await store.read({ try await $0.todayBoard() }), !Task.isCancelled {
            reads.board = b
        }
    }

    private func saveWidgets(_ widgets: [WidgetPlacement]) async {
        await saveBoard(board: TodayBoard(preset: nil, widgets: widgets))
    }

    /// Keep the last confirmed layout until the local commit succeeds, including reset and presets.
    private func saveBoard(board: TodayBoard? = nil, preset: String? = nil) async {
        let state = reads
        guard !store.cannotChange, !state.savingBoard else { return }
        state.savingBoard = true
        defer { state.savingBoard = false }
        do {
            try await store.change { try await $0.setTodayBoard(board: board, preset: preset) }
            await loadBoard()
        } catch {
            guard state === reads else { return }
            router.show(MacWords.failure(error))
        }
    }

    private func cycleVariant(for widgetID: String, in spec: WidgetSpec) async {
        guard let idx = resolvedBoard.widgets.firstIndex(where: { $0.id == widgetID }),
              !spec.variants.isEmpty else { return }
        let current = resolvedBoard.widgets[idx].variant
        let curIdx = spec.variants.firstIndex(where: { $0.id == current }) ?? 0
        let nextVariant = spec.variants[(curIdx + 1) % spec.variants.count].id
        var copy = resolvedBoard.widgets
        copy[idx].variant = nextVariant
        await saveWidgets(copy)
    }

    private func loadChores() async {
        guard store.choresEnabled else { reads.choresDay = nil; return }
        let chart = try? await store.read { [today = store.today] in try await $0.chores(on: today) }
        guard !Task.isCancelled else { return }
        reads.choresDay = chart
        guard let c = chart else { return }
        if RewardsTold.tells(store) {
            for (g, name) in RewardsTold.newlyReached(c) { RewardsTold.notify(g, name: name, revision: store.status?.accessRevision) }
        }
    }

    private func tickChore(_ choreID: ChartTarget, child: RowID) async {
        let state = reads
        let key = choreID.id + "|" + child
        guard !store.cannotChange, state.savingChores.insert(key).inserted else { return }
        defer { state.savingChores.remove(key) }
        do {
            let today = store.today
            let d = try await store.change { try await $0.tickChore(choreID, child: child, on: today) }
            await loadChores()
            guard d.entry != nil else { return }
            if !store.isChildsDevice {
                router.show("Star earned", undo: { await store.undo(d.entry) })
            } else {
                router.show("Star earned")
            }
        } catch {
            router.show(MacWords.failure(error))
        }
    }

    private func loadGroceries() async {
        guard store.listsEnabled else { reads.groceries = nil; return }
        if let l = try? await store.read({ try await $0.familyList(nil) }), !Task.isCancelled { reads.groceries = l }
    }

    private func loadFeaturedPhoto() async {
        guard store.showsPhotos else { reads.featuredPhoto = nil; return }
        let collections = try? await store.read { try await $0.photoCollections() }
        guard !Task.isCancelled else { return }
        guard let preferred = collections?.first(where: \.isFrame) ?? collections?.first else {
            reads.featuredPhoto = nil
            return
        }
        let page = try? await store.read { try await $0.photoCollection(preferred.id) }
        guard !Task.isCancelled else { return }
        reads.featuredPhoto = page?.picksWithProof.first ?? page?.picks.first
    }

    private func addGrocery(_ list: FamilyList, retry: ListEntryDraft.Unsent?) {
        let draft = store.listDraft(list.id)
        guard !store.cannotChange, let item = draft.take(retry: retry) else { return }
        Task {
            do {
                try await store.saveItem(item, from: draft)
                groceryFailure = nil
                await loadGroceries()
            } catch is CancellationError {
                return
            } catch {
                groceryFailure = MacWords.failure(error)
                if router.section != .today { router.show(MacWords.failure(error)) }
            }
        }
    }

    private func tickGrocery(_ item: ListItem) async {
        guard !store.cannotChange else { return }
        do {
            _ = try await store.change { try await $0.tickListItem(item.id, ticked: true) }
            groceryFailure = nil
            await loadGroceries()
        } catch {
            groceryFailure = MacWords.failure(error)
        }
    }
}

/// The window's toolbar band over a place that has scrolled its painting away: the sheet's paper under the toolbar,
/// fading out over the 16 pt below it.
struct MacToolbarBand: View {
    let height: CGFloat

    var body: some View {
        let fade = MacSpace.m
        LinearGradient(stops: [.init(color: MacPalette.sheet, location: 0),
                               .init(color: MacPalette.sheet, location: height / max(height + fade, 1)),
                               .init(color: MacPalette.sheet.opacity(0), location: 1)],
                       startPoint: .top, endPoint: .bottom)
            .frame(height: height + fade)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// What Today read for its cards beyond the shared TodayModel (board, chores, Groceries, featured photo), kept
/// while Today is left so it comes back whole, and whether that first read has landed.
@MainActor
@Observable
final class MacTodayReads {
    var savingBoard = false
    var savingChores = Set<String>()
    var board: ResolvedTodayBoard?
    var choresDay: ChoresDay?
    var groceries: FamilyList?
    var featuredPhoto: PhotoPick?
    var read = false
}

/// Today's board: by the width of the place, the panels go two across or
/// one, and the agenda's panel sits beside them or (narrowest) under them.
enum MacTodayBoard {
    struct Layout: Hashable {
        let leftColumns: Int
        let agendaBeside: Bool
        let agendaWidth: CGFloat
    }

    /// The board's margin and gutter, on the space scale, and the panels' radius.
    static let margin: CGFloat = 24
    static let gutter: CGFloat = 16
    static let radius: CGFloat = 12
    /// How much of Groceries the panel shows before "3 more".
    static let groceriesShown = 6

    /// `width` is the place's own (the window less the sidebar and any inspector). This week stays beside the
    /// panels down to the narrowest window the Mac allows, so the first screen of Today always shows the day's
    /// events (the window at its least, 900 pt, less its sidebar is 680); only a place narrower than two readable
    /// columns (an inspector open beside a small window) puts it under them.
    static let agendaBesideFrom: CGFloat = 600

    static func layout(width: CGFloat) -> Layout {
        let inner = width - margin * 2
        if width < agendaBesideFrom {
            return Layout(leftColumns: 1, agendaBeside: false, agendaWidth: 0)
        }
        let agenda: CGFloat = width >= 1000 ? 340 : 300
        return Layout(leftColumns: inner - gutter - agenda >= 560 ? 2 : 1, agendaBeside: true, agendaWidth: agenda)
    }

    /// How many days This week reaches on Today, from today: the iPad board's span (TodayBoardLayout.agendaDays).
    static let agendaDays = 7

    /// How far This week reaches on Today: the seven days from today, never the Later and month headings; the rest
    /// is the Calendar's.
    static func agendaShown(_ rows: [AgendaRows.Row], today: Day) -> (rows: [AgendaRows.Row], more: Bool) {
        let shown = rows.filter { r in
            guard let d = r.day else { return false }
            return d >= today && d < today.adding(days: agendaDays)
        }
        return (shown, shown.count < rows.count)
    }
}

/// A panel on a board: the boards' one card (`macCard`), never nested. Its heading (Onest SemiBold) has a small link
/// at its trailing end.
struct MacPanel<Trailing: View, Content: View>: View {
    let heading: String?
    @ViewBuilder var trailing: Trailing
    @ViewBuilder var content: Content

    init(_ heading: String, @ViewBuilder trailing: () -> Trailing, @ViewBuilder content: () -> Content) {
        self.heading = heading
        self.trailing = trailing()
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let heading {
                HStack(spacing: MacSpace.xs) {
                    Text(heading).macText(.heading).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                    Spacer(minLength: MacSpace.xs)
                    trailing
                }
                .frame(minHeight: MacSpace.l)
                .padding(.bottom, MacSpace.xs)
            }
            MacRows { content }
        }
        .padding(MacCard.padding)
        // Side by side, the panel's card reaches the foot of a taller neighbour.
        .frame(maxWidth: .infinity, maxHeight: fills ? .infinity : nil, alignment: .topLeading)
        .macCard()
    }

    @Environment(\.macPanelFills) private var fills
}

extension EnvironmentValues {
    /// Panels side by side in a row fill its height (`.environment(\.macPanelFills, true)` on the row).
    @Entry var macPanelFills = false
}

/// An open row's mark on a board or in a list while its item is in the inspector: the ink wash, inset a little
/// past the row's edges.
struct MacChosenWash: View {
    let on: Bool
    /// In a split's index (All to-dos): the open row is the index's small raised card, as a list's or a household's.
    @Environment(\.macChosenRaised) private var raised

    var body: some View {
        if raised {
            Group { if on { MacSplitChosen(radius: 8) } }
                .padding(.horizontal, -MacSpace.xs)
        } else {
            RoundedRectangle(cornerRadius: 6, style: .continuous)
                .fill(on ? MacPalette.selection : .clear)
                .padding(.horizontal, -MacSpace.xs)
                .accessibilityHidden(true)
        }
    }
}

extension EnvironmentValues {
    /// Rows mark the one that's open as a split index does (a raised card on the paper), not with the board's wash.
    @Entry var macChosenRaised = false
}

/// A row of a list column that a click chooses, marked on the app's ink wash while chosen (Address book, Photos and
/// Ask's chats alike), never the system's grey selection slab. Controls inside keep their own clicks.
struct MacChosenRow: ViewModifier {
    let on: Bool
    let choose: () -> Void

    func body(content: Content) -> some View {
        content
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
            .background(
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .fill(on ? MacPalette.selection : .clear)
                    .padding(.horizontal, -MacSpace.xs)
            )
            .onTapGesture(perform: choose)
            // Under the pointer, the hover wash (MacHover); pressed, the selection's. Outside the tap, so its press
            // runs beside the click rather than taking it.
            .macHover(.row(vertical: 0), chosen: on, pressable: true)
            .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
            .accessibilityAction { choose() }
    }
}

extension MacPanel where Trailing == EmptyView {
    /// A panel with no heading (an offer).
    init(@ViewBuilder content: () -> Content) {
        self.heading = nil
        self.trailing = EmptyView()
        self.content = content()
    }

    /// A panel with a heading and nothing at its trailing end.
    init(_ heading: String, @ViewBuilder content: () -> Content) {
        self.heading = heading
        self.trailing = EmptyView()
        self.content = content()
    }
}

/// A panel's small link: "All to-dos ›", "7 to get ›".
struct MacPanelLink: View {
    let words: String
    let action: () -> Void

    init(_ words: String, action: @escaping () -> Void) {
        self.words = words
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 2) {
                Text(words).macText(.small)
                Image(systemName: "chevron.right").font(.system(size: 9, weight: .semibold))
            }
            .contentShape(Rectangle())
        }
        // Ink 2, deepening to ink and underlined under the pointer, with the pointing hand (MacHover).
        .buttonStyle(.macPanelLink)
    }
}

/// What a child (or everyone) is saving for, with a bar of the stars they have.
struct MacGoalBar: View {
    let name: String
    let goal: Goal

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.xxs) {
            HStack {
                Text("\(name): \(goal.title)").macText(.small).foregroundStyle(MacPalette.ink)
                Spacer(minLength: MacSpace.xs)
                Text("\(min(goal.have, goal.stars)) of \(goal.stars)").macText(.small).foregroundStyle(MacPalette.ink2).monospacedDigit()
            }
            GeometryReader { g in
                ZStack(alignment: .leading) {
                    Capsule().fill(MacPalette.hairline)
                    Capsule().fill(MacPalette.gold)
                        .frame(width: g.size.width * CGFloat(min(1, Double(goal.have) / Double(max(1, goal.stars)))))
                }
            }
            .frame(height: 5)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(name): \(goal.title). \(ChoresWords.goal(goal))")
    }
}

/// What Today's place shows: search results whenever something is typed, else All to-dos or Today.
enum MacTodayBody: Equatable {
    case search, allTodos, today
    static func of(allTodos: Bool, query: String) -> MacTodayBody {
        if !query.trimmingCharacters(in: .whitespaces).isEmpty { return .search }
        return allTodos ? .allTodos : .today
    }
}



// MARK: The painting

/// The household's hour painted across the top, with the day's name (the screen's one Gloock) and the date high on
/// its sky. At night with nothing needing you it's the night at rest, and its window breathes once. At the top of
/// each hour it turns, and the day's words fade out and back.
struct MacTodayPainting: View {
    let store: HomeStore
    let nothingNeedsYou: Bool
    let hour: Int
    /// The window's toolbar over the painting's top: the day's words start under it, and the house is framed in
    /// what's left, so the roof is never under the toolbar's row.
    var topInset: CGFloat = 0
    @State private var shown = true
    @State private var glow: Double = 0.18
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// The painting's name: the hour's, the night at rest when nothing needs you (Paintings.swift).
    static func painting(hour: Int, nothingNeedsYou: Bool) -> String {
        let name = MacAssets.bannerPainting(hour: hour)
        return name == "plate-night" && nothingNeedsYou ? "ending-night" : name
    }

    /// Where the painting is drawn in a frame of `area` with the toolbar's `topInset` over its top: filling the
    /// frame, and placed so the house's roof (about 38% down the picture) sits under the toolbar's row and the lit
    /// window shows above the sheet's edge.
    static func frame(image: CGSize, in area: CGSize, topInset: CGFloat) -> CGRect {
        let scale = max(area.width / max(1, image.width), area.height / max(1, image.height))
        let w = image.width * scale, h = image.height * scale
        let x = (area.width - w) / 2
        // Centred, then moved down so the roof clears the toolbar, never leaving a gap at the top or bottom.
        let centred = (area.height - h) / 2
        let roof = centred + h * roofTop
        let wanted = topInset + MacSpace.xs
        let y = min(0, max(area.height - h, centred + max(0, wanted - roof)))
        return CGRect(x: x, y: y, width: w, height: h)
    }

    /// The top of the house's roof (its chimney), as a share of the painting's height.
    static let roofTop: CGFloat = 0.30

    /// The middle of the house's lit window, as a share of the painting (Paintings.swift's litWindow).
    static let litWindow = CGPoint(x: 0.77, y: 0.645)
    static let litWindowSize = CGSize(width: 0.14, height: 0.13)

    var body: some View {
        let h = WallTime(.now, in: store.zone).hour
        let name = Self.painting(hour: h, nothingNeedsYou: nothingNeedsYou)
        GeometryReader { geo in
            ZStack(alignment: .topLeading) {
                MacPalette.night
                if let img = MacAssets.bundledImage(named: name) {
                    // Filled, the house kept in view; the window glows on the house's own lit window.
                    let size = img.size
                    let frame = MacTodayPainting.frame(image: size, in: geo.size, topInset: topInset)
                    let w = frame.width, ht = frame.height
                    let x0 = frame.minX, y0 = frame.minY
                    Image(nsImage: img).resizable().frame(width: w, height: ht).offset(x: x0, y: y0)
                    if nothingNeedsYou {
                        let win = CGSize(width: w * Self.litWindowSize.width, height: ht * Self.litWindowSize.height)
                        Ellipse()
                            .fill(RadialGradient(colors: [Color(rgb: 0xFFD98A).opacity(glow), Color(rgb: 0xFFD98A).opacity(glow * 0.4), .clear],
                                                 center: .center, startRadius: 0, endRadius: max(win.width, win.height) * 0.6))
                            .frame(width: win.width * 1.3, height: win.height * 1.3)
                            .position(x: x0 + w * Self.litWindow.x, y: y0 + ht * Self.litWindow.y)
                            .blendMode(.plusLighter)
                            .allowsHitTesting(false)
                            .accessibilityHidden(true)
                    }
                }
                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    Text(TodayWords.weekday(store.today)).macText(.display).foregroundStyle(MacPalette.cream)
                        .shadow(color: MacPalette.night.opacity(0.55), radius: 6)
                        .accessibilityAddTraits(.isHeader)
                    Text(TodayWords.monthDay(store.today)).macText(.heading).foregroundStyle(MacPalette.cream)
                        .shadow(color: MacPalette.night.opacity(0.55), radius: 6)
                }
                .padding(.leading, MacSpace.l)
                .padding(.top, topInset + MacSpace.m)
                .opacity(shown ? 1 : 0)
                .accessibilityElement(children: .combine)
            }
        }
        .clipped()
        .onChange(of: hour) { _, _ in
            guard !reduceMotion else { return }
            withAnimation(.easeIn(duration: 0.3)) { shown = false }
            withAnimation(.easeOut(duration: 0.5).delay(0.35)) { shown = true }
        }
        .onChange(of: nothingNeedsYou, initial: true) { _, now in
            guard now else { glow = 0.18; return }
            if reduceMotion { glow = 0.30; return }
            withAnimation(.easeInOut(duration: 1.4)) { glow = 0.40 }
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.4) { withAnimation(.easeInOut(duration: 1.4)) { glow = 0.30 } }
        }
    }
}

// MARK: The week strip

/// Seven days under a line naming their month (both ends when they span two): each a letter and its date, today in an ink circle, the chosen day in a
/// thin ink circle, up to three dots in the colours of the people its events are for. It shows the week of the day at
/// the agenda's top. A click chooses a day and scrolls the agenda to it; a right-click opens the day, or moves a week
/// (the iPhone's long press and swipe); it never goes before this week.
struct MacWeekStrip: View {
    let store: HomeStore
    let top: Day?
    @Binding var chosen: Day?
    let scrollTo: (Day) -> Void
    let open: (Day) -> Void
    private var model: TodayModel { .shared }

    var body: some View {
        let today = store.today
        let start = StripWeek.start(top: top, today: today, weekStarts: model.weekStarts)
        let days = (0..<7).map { start.adding(days: $0) }
        // The week's month, or both its ends in full when it runs across two ("November 29 \u{2013} December 5").
        let month = StripWeek.title(weekStart: start)
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            // The line naming the week shown (it follows the agenda into the next): a quiet line under the panel's
            // heading, never a second heading.
            Text(month).macText(.body).foregroundStyle(MacPalette.ink2)
            HStack(spacing: 0) {
                ForEach(days, id: \.self) { d in day(d, today: today) }
            }
            .gesture(DragGesture(minimumDistance: 24).onEnded { g in
                guard abs(g.translation.width) > abs(g.translation.height), abs(g.translation.width) > 40 else { return }
                move(g.translation.width < 0 ? 1 : -1, from: start)
            })
        }
        .contextMenu {
            Button("Next week") { move(1, from: start) }
            Button("Previous week") { move(-1, from: start) }.disabled(start <= TodayDays.weekStart(of: today, weekStarts: model.weekStarts))
        }
        .accessibilityAction(named: "Next week") { move(1, from: start) }
        .accessibilityAction(named: "Previous week") { move(-1, from: start) }
    }

    private func day(_ d: Day, today: Day) -> some View {
        let isToday = d == today
        return VStack(spacing: MacSpace.xxs) {
            Text(TodayWords.stripLetter(d)).macText(.small).foregroundStyle(MacPalette.ink2)
            Text("\(d.day)")
                .macText(.small)
                .monospacedDigit()
                .foregroundStyle(isToday ? MacPalette.sheet : MacPalette.ink)
                .frame(width: 28, height: 28)
                .background(Circle().fill(isToday ? MacPalette.ink : .clear))
                .overlay(Circle().strokeBorder(d == chosen && !isToday ? MacPalette.ink.opacity(0.45) : .clear, lineWidth: 1))
            HStack(spacing: 3) {
                ForEach(Array(MacDayColours.of(model.on(d), store: store).prefix(3).enumerated()), id: \.offset) { _, c in
                    Circle().fill(c).frame(width: 5, height: 5)
                }
            }
            .frame(height: 5)
        }
        .frame(maxWidth: .infinity, minHeight: 44)
        .contentShape(Rectangle())
        .onTapGesture(count: 2) { open(d) }
        .onTapGesture {
            chosen = d
            scrollTo(d)
        }
        .macHover(.row(bleed: 0, vertical: 0, radius: 6), pressable: true)
        .contextMenu {
            Button("Open \(TodayWords.weekday(d))") { open(d) }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(isToday ? "Today, \(TodayWords.longDay(d))" : TodayWords.longDay(d))
        .accessibilityAddTraits(d == chosen ? [.isButton, .isSelected] : .isButton)
        // A gesture, not a button (one click chooses, a double-click opens): VoiceOver's press chooses it too.
        .accessibilityAction {
            chosen = d
            scrollTo(d)
        }
        .accessibilityAction(named: "Open the day") { open(d) }
    }

    private func move(_ n: Int, from start: Day) {
        let today = store.today
        let thisWeek = TodayDays.weekStart(of: today, weekStarts: model.weekStarts)
        let next = max(thisWeek, start.adding(days: 7 * n))
        guard next != start else { return }
        chosen = nil
        scrollTo(max(next, today))
    }
}

/// Up to three colours for what's on a day: each person's colour (the people an event is for, as the core says:
/// those said on it, or with nobody said its calendar's person), gold for Homefellow's own, or ink 3 for no one
/// (TodayWeekMonth.swift's dayColours).
enum MacDayColours {
    /// The colour words, in order, at most three: "p:teal", "gold", "none".
    static func keys(_ items: [AgendaItem], colour: (RowID) -> String? = { _ in nil }) -> [String] {
        var keys: [String] = []
        func add(_ k: String) { if !keys.contains(k), keys.count < 3 { keys.append(k) } }
        for item in items {
            // Where the agenda doesn't carry someone's colour, their own from the home's lists.
            let people = item.forWhom.compactMap { $0.colour ?? colour($0.entity) }
            if !people.isEmpty { people.forEach { add("p:\($0)") } }
            else if item.isHomefellows { add("gold") }
            else { add("none") }
        }
        return keys
    }

    @MainActor
    static func of(_ items: [AgendaItem], store: HomeStore) -> [Color] {
        keys(items, colour: { store.entity($0)?.colour }).map { k in
            if k == "gold" { return MacPalette.gold }
            if k == "none" { return MacPalette.ink3 }
            return MacPalette.person(String(k.dropFirst(2)))
        }
    }
}

// MARK: An event row

/// An event row in the agenda: a 3 pt rule in the colour of each person it's for, the time in its own column ("9:00
/// am", "All day", "5 to 6 pm", "From 6 pm"), the title (on a pale ground for Homefellow's own; it flashes when just
/// added), "Until Friday, November 27" for one that runs on, and a second line with who it's for (faces and names)
/// and the place. A busy-only one reads "Jo is busy" with the time.
struct MacAgendaEventRow: View {
    /// The agenda's grid: the time's column (wide enough for "10 to 11 am" on one line), between the rule and the titles. A to-do on a
    /// day puts its check in the same column, so every title starts on one edge.
    static let timeColumn: CGFloat = 80
    /// Where the titles start: the rule, its gap, the time column and its gap.
    static let titleEdge: CGFloat = 3 + MacSpace.s + timeColumn + MacSpace.s

    /// The second line with the spaces round each middle dot kept together.
    static func unbroken(_ line: String) -> String {
        line.replacingOccurrences(of: " \u{00B7} ", with: "\u{00A0}\u{00B7}\u{00A0}")
    }

    let item: AgendaItem
    let day: Day
    let words: EventWords
    let store: HomeStore
    var showsNotes = false
    /// The time column's width: the agenda's 80, or what a list's longest time needs (`timeColumn(fitting:)`).
    var timeWidth: CGFloat = MacAgendaEventRow.timeColumn
    private var model: TodayModel { .shared }

    /// The time column a list of rows needs for each time to stay on one line ("4:30 to 5:15 pm" beside the
    /// month), from the agenda's 80 up to 112, so every title in that list starts on one edge.
    static func timeColumn(fitting times: [String]) -> CGFloat {
        guard let face = NSFont(name: MacTypeStyle.body.face, size: MacTypeStyle.body.size) else { return timeColumn }
        let digits = face.fontDescriptor.addingAttributes([.featureSettings: [[
            NSFontDescriptor.FeatureKey.typeIdentifier: kNumberSpacingType,
            NSFontDescriptor.FeatureKey.selectorIdentifier: kMonospacedNumbersSelector,
        ]]])
        let font = NSFont(descriptor: digits, size: face.pointSize) ?? face
        let widest = times.map { ($0 as NSString).size(withAttributes: [.font: font]).width }.max() ?? 0
        return min(112, max(timeColumn, ceil(widest) + 2))
    }

    var body: some View {
        HStack(alignment: .top, spacing: MacSpace.s) {
            MacPersonRule(colours: MacPersonRule.colours(for: item, in: store))
            Text(words.column)
                .macText(.body)
                .foregroundStyle(MacPalette.ink2)
                .monospacedDigit()
                .fixedSize(horizontal: false, vertical: true)
                .frame(width: timeWidth, alignment: .leading)
            VStack(alignment: .leading, spacing: 2) {
                Text(words.title)
                    .macText(.item)
                    .foregroundStyle(MacPalette.ink)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, item.isHomefellows ? MacSpace.xxs : 0)
                    .background(item.isHomefellows ? MacPalette.sunPale : .clear, in: RoundedRectangle(cornerRadius: 4))
                    .padding(.horizontal, item.isHomefellows ? -MacSpace.xxs : 0)
                    .macAddedFlash(model.flashToken(item.event))
                if showsNotes, let first = words.notesFirstLine {
                    Text(first).macText(.body).foregroundStyle(MacPalette.ink2).lineLimit(1)
                }
                if let until = words.until {
                    Text(until).macText(.body).foregroundStyle(MacPalette.ink2).monospacedDigit()
                }
                if let second = words.secondLine {
                    HStack(alignment: .center, spacing: MacSpace.xxs) {
                        ForEach(words.faces, id: \.id) { f in
                            MacAvatarView(store: store, id: f.id, name: f.name, picture: f.picture, size: 20)
                        }
                        // Never broken after a middle dot: "Nora ·" is never left at a line's end.
                        Text(MacAgendaEventRow.unbroken(second)).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.vertical, MacSpace.xs)
        .frame(minHeight: 36)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
    }
}

struct EventSheetBox: Identifiable {
    let eventView: EventView
    var id: String { eventView.item.id }
}

/// A place whose own heading stands in for the window's title (Today's day on its painting, a list's Gloock name):
/// the toolbar shows no title, so the name isn't said twice, while the window keeps its title for the Window menu,
/// Mission Control and VoiceOver. The title's words are made clear where the toolbar draws them; their room stays, so
/// the toolbar's items keep to its trailing edge.
struct MacHidesToolbarTitle: ViewModifier {
    let hidden: Bool

    func body(content: Content) -> some View {
        content.background(MacWindowTitleShown(shown: !hidden).frame(width: 0, height: 0))
    }
}

/// Shows or hides the window's title in its toolbar while this place is on screen. The title is hidden while any
/// place on screen asks for it, so the order places come and go in doesn't matter; leaving, it shows again.
struct MacWindowTitleShown: NSViewRepresentable {
    let shown: Bool

    func makeNSView(context: Context) -> TitleView { TitleView() }

    func updateNSView(_ view: TitleView, context: Context) {
        view.shown = shown
        view.apply()
    }

    static func dismantleNSView(_ view: TitleView, coordinator: ()) { view.leave() }

    final class TitleView: NSView {
        /// The views asking to hide each window's title.
        private static var hiding: [ObjectIdentifier: Set<ObjectIdentifier>] = [:]

        var shown = true
        private weak var host: NSWindow?
        private var watching: [NSObjectProtocol] = []
        private var titleWatch: NSKeyValueObservation?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            watching.forEach { NotificationCenter.default.removeObserver($0) }
            watching = []
            titleWatch = nil
            guard let window else {
                leave()
                return
            }
            host = window
            apply()
            // The toolbar draws its title afresh as the title changes and the window resizes or comes forward: each
            // time, the words are made clear again.
            let again: @Sendable (Notification) -> Void = { note in
                MainActor.assumeIsolated { (note.object as? NSWindow).map(Self.settle) }
            }
            for name in [NSWindow.didResizeNotification, NSWindow.didBecomeKeyNotification, NSWindow.didUpdateNotification] {
                watching.append(NotificationCenter.default.addObserver(forName: name, object: window, queue: .main, using: again))
            }
            titleWatch = window.observe(\.title) { window, _ in
                DispatchQueue.main.async { MainActor.assumeIsolated { Self.settle(window) } }
            }
            DispatchQueue.main.async { [weak self] in MainActor.assumeIsolated { self?.apply() } }
        }

        func apply() {
            guard let host, window != nil else { return }
            let key = ObjectIdentifier(host)
            if shown { Self.hiding[key]?.remove(ObjectIdentifier(self)) } else { Self.hiding[key, default: []].insert(ObjectIdentifier(self)) }
            Self.settle(host)
        }

        func leave() {
            guard let host else { return }
            Self.hiding[ObjectIdentifier(host)]?.remove(ObjectIdentifier(self))
            Self.settle(host)
        }

        /// The title's words in the toolbar, clear while a place on screen hides them.
        private static func settle(_ window: NSWindow) {
            let alpha: CGFloat = hiding[ObjectIdentifier(window)]?.isEmpty == false ? 0 : 1
            guard let bar = window.standardWindowButton(.closeButton)?.superview else { return }
            for field in titleFields(in: bar) where field.alphaValue != alpha { field.alphaValue = alpha }
        }

        private static func titleFields(in view: NSView) -> [NSView] {
            if String(describing: type(of: view)).hasSuffix("ToolbarTitleField") { return [view] }
            return view.subviews.flatMap { titleFields(in: $0) }
        }
    }
}
