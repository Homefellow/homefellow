import AppKit
import SwiftUI

// The Mac's shell (ADR 006, "Unified adaptive navigation chrome"): one navigation column at the window's leading
// edge, the full sidebar (your face, the household's name and the status line at its head; Family, then Household
// apps; Settings at its foot) or folded to the slim icon rail, on a ground a shade apart from the paper with one
// hairline between them. The window's own three buttons stand inside the column in both widths, and the button that
// folds and unfolds it (⌃⌘S) is in the column too, never left over the place. Beside the column, the place on the
// paper with its own header; an event or a to-do in the inspector beside it at large, in a popover from what was
// clicked below that; the sheets for short tasks; and the Undo note at the foot.
//
// The column is the app's own rather than `NavigationSplitView`'s: the system's split view keeps its sidebar button
// in the toolbar over the place whenever its sidebar is folded, which no supported way moves into a rail.

struct MacShellView: View {
    /// The inspector's width: 320 for an event or a to-do, 360 for Ask about (its question box, suggestions and
    /// download panel each on one line). One width in both looks: the board beside it is laid out for exactly it.
    static func paneWidth(_ inspected: MacInspected?) -> CGFloat {
        if case .ask = inspected { return 360 }
        return 320
    }

    let store: HomeStore
    @Bindable var router: MacRouter

    /// Remembered per-Mac preference: when true, the navigation column is the slim icon rail shared with iPad,
    /// Android tablets, and Family Screens (ADR 006) rather than the full sidebar.
    @State private var compactRail: Bool = UserDefaults.standard.bool(forKey: "mac.compactRail")
    /// The navigation column as it stands: the full sidebar, or folded to the rail (the preference above).
    @State private var navExpanded: Bool = !UserDefaults.standard.bool(forKey: "mac.compactRail")
    /// The family's lists, for how much there is to get beside Lists.
    @State private var lists: [ListSummary] = []
    @SwiftUI.AppStorage(AppShortcuts.preference) private var favorites = ""
    @State private var showingApps = false
    @State private var appQuery = ""
    @State private var proposedApp: ShellItem<MacSection>?
    @State private var enablingApp = false
    /// What the inspector last showed: it stays in the pane while the pane slides away, never an empty slab.
    @State private var inspectorShowed: MacInspected?
    /// The popover last shown: where it hung, kept while it closes.
    @State private var poppedLast: MacPopped?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.openSettings) private var openSettings

    private var windowContent: some View {
        // The navigation column, then the place, and beside it at Large the system's inspector.
        HStack(spacing: 0) {
            navColumn
            place
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(MacPalette.paper)
        }
        .inspector(isPresented: Binding(get: { router.paneOpen }, set: { if !$0, router.inspected != nil { router.inspect(nil) } })) {
            let width = MacShellView.paneWidth(shownInInspector)
            inspector
                .environment(\.macPaneLeaving, !router.paneOpen)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                .background(MacPalette.sheet)
                // The pane's sheet beside the place's paper: one hairline between the two.
                .overlay(alignment: .leading) { MacVerticalHairline().ignoresSafeArea(.container, edges: .top) }
                .inspectorColumnWidth(min: width, ideal: width, max: width)
        }
        // The window always has its toolbar, whatever the place puts in it, so its three buttons never move.
        .toolbar { MacShellToolbarKeeper() }
        // The toolbar is the place's own ground (the paper), never the system's grey band over the navy or a white one
        // over the cream.
        .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { router.windowWidth = $0 }
        // The column's own button, View's Show Sidebar and ⌃⌘S all turn the sidebar into the rail and back.
        .onChange(of: router.sidebarToggles) { _, _ in toggleNav() }
        .onAppear { router.sidebarShown = navExpanded }
        .onChange(of: router.toTop[.apps]) { appQuery = "" }
        .onChange(of: router.popped) { _, now in
            if let now { poppedLast = now }
        }
        .onChange(of: router.inspected, initial: true) { _, now in
            if let now { inspectorShowed = now; return }
            // Shut: what it showed rides out with the pane, then goes (its toolbar items went at once, macPaneLeaving).
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(MacMotion.layoutDuration + 0.1))
                if router.inspected == nil { inspectorShowed = nil }
            }
        }
        // What's open beside the place follows the tier (MacRouter). The sidebar is the person's own choice at every
        // width the window goes: it never folds by itself.
        .onChange(of: router.tier, initial: true) { old, tier in
            if old != tier { router.tierChanged() }
        }
    }

    var body: some View {
        windowContent
        // Under the launch window the toolbar waits too, so its buttons come with the place in the one dissolve rather
        // than settling one by one over the night ground.
        .toolbarVisibility(router.placeReady ? .automatic : .hidden, for: .windowToolbar)
        .background(MacLiveResizeWatcher(started: { router.liveResizing = true }, ended: {
            router.liveResizing = false
            router.liveResizeEnded()
        }))
        .task(id: "\(store.revision)|\(store.listsEnabled)") { await loadLists() }
        .background(MacPalette.sheet)
        // "Jo's iPhone joined the Riveras." clicked is MacRootView's (a member's Mac, Settings on People and devices).
        .sheet(item: $router.activeSheet) { sheet in
            switch sheet {
            case .newEvent(let day):
                MacEventEditorSheet(store: store, router: router, initialDay: day, editing: nil)
            case .editEvent(let eventView):
                MacEventEditorSheet(store: store, router: router, initialDay: eventView.item.startTime?.day ?? store.today, editing: eventView)
            case .newTodo(let about):
                MacTodoEditorSheet(store: store, router: router, initialAbout: about)
            case .newTodoFor(let about, let title, let due):
                MacTodoEditorSheet(store: store, router: router, initialAbout: about, initialTitle: title, initialDue: due)
            case .todoDetail(let id):
                MacTodoDetailSheet(todoID: id, store: store, router: router)
            case .addEntity(let type):
                MacAddEntitySheet(store: store, router: router, initialType: type)
            case .admitSideBySide:
                MacSideBySideAdmitSheet(store: store, router: router)
            case .inviteLink:
                MacInviteLinkSheet(store: store)
            case .movingOut(let person):
                MacMovingOutSheet(store: store, router: router, person: person)
            case .event(let event, let occurrence):
                MacEventSheet(event: event, occurrence: occurrence, store: store, router: router)
            case .newTodoOn(let day):
                MacTodoEditorSheet(store: store, router: router, initialAbout: nil, day: day)
            case .newTodoBefore(let event, let occurrence):
                MacTodoEditorSheet(store: store, router: router, initialAbout: nil, beforeEvent: event, occurrence: occurrence)
            case .appointment(let draft):
                MacAppointmentForm(draft: draft, store: store, router: router)
            case .calendars:
                MacCalendarsSheet(store: store, router: router)
            case .eventNote(let review):
                MacEventNoteSheet(event: review, note: review.item.note ?? "", store: store, router: router)
            case .editTodo(let todo):
                MacTodoEditorSheet(store: store, router: router, initialAbout: nil, editing: todo)
            case .chooseBooking(let draft):
                // The repeating one's week of events, booking it; Add the appointment adds and books it.
                VStack(alignment: .leading, spacing: 0) {
                    MacBookingList(draft: draft, store: store, router: router) { router.activeSheet = nil } addAppointment: {
                        router.activeSheet = .appointment(draft)
                    }
                    MacSheetFoot(cancel: { router.activeSheet = nil }) { nil }
                }
                .macModal(width: MacBookingList.width)
            }
        }
        // What a popover started that asks first ("Remove Take the bins out?"): the window asks, the popover gone.
        .confirmationDialog(router.question?.title ?? "", isPresented: Binding(get: { router.question != nil }, set: { if !$0 { router.question = nil } }),
                            titleVisibility: .visible, presenting: router.question) { question in
            ForEach(question.answers) { answer in
                Button(answer.words, role: answer.role) { answer.run() }
            }
        }
        .alert(item: Binding(
            get: { store.sameCalendarQuestion },
            set: { store.sameCalendarQuestion = $0 }
        )) { q in
            // The iPhone's words (MainTabs.swift's SameCalendarSheet), as the Mac's own alert.
            Alert(
                title: Text("Is this the same calendar?"),
                message: Text("\(q.name) is already here, from another device."),
                primaryButton: .default(Text("The same calendar")) {
                    Task { await store.calendars.answerSameCalendar(q, same: true) }
                },
                secondaryButton: .cancel(Text("A different one")) {
                    Task { await store.calendars.answerSameCalendar(q, same: false) }
                }
            )
        }
    }

    /// The place, with the Undo note at its foot and the popovers' anchor over it.
    private var place: some View {
        detailContent
            .macSnapshotTarget("detail")
            // The place takes the room the window gives it and asks for none of its own (ideal and least width nil),
            // so nothing in it (a page's longest row) can hold the pane open and push the sidebar aside.
            .frame(minWidth: 0, idealWidth: 0, maxWidth: .infinity, maxHeight: .infinity)
            .background(MacPalette.paper)
            .overlay(alignment: .bottomTrailing) {
                if let toast = router.toast {
                    toastView(toast)
                        .padding(MacSpace.l)
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
            .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: router.toast?.id)
            // Below Large, an event or a to-do opens in a popover from the row clicked (docs/app.md, How things
            // open); the board stays whole under it.
            .overlay(alignment: .topLeading) { popoverHost }
            // The rows' frames (MacRouter.popRows) and the click tracker's points share the place's space.
            .coordinateSpace(.named(MacPopAnchor.space))
            .onGeometryChange(for: CGSize.self) { $0.size } action: { router.placeSize = $0 }
    }

    /// Turns the sidebar into the rail, or the rail back into the sidebar, in one movement. The choice is this Mac's
    /// to keep.
    private func toggleNav() {
        let expanded = !navExpanded
        compactRail = !expanded
        UserDefaults.standard.set(compactRail, forKey: "mac.compactRail")
        withAnimation(MacMotion.layout(reduceMotion: reduceMotion)) {
            navExpanded = expanded
            router.sidebarShown = expanded
        }
    }

    // MARK: The navigation column

    /// The Settings row's height at the sidebar's foot.
    static let settingsFootHeight: CGFloat = 40
    /// How far a sidebar with a disclosure group (Lists) moves its rows in, for the triangle.
    static let disclosureIndent: CGFloat = 9
    /// The icon rail's width (ADR 006). Under the window's compact toolbar its three buttons stand 12 to 72 pt from
    /// the window's edge: in the rail's middle, 12 pt clear of each side, and the rail's tiles are as wide as the
    /// three together.
    static let iconRailWidth: CGFloat = 84
    /// The full sidebar's width.
    static let sidebarWidth: CGFloat = 220
    /// The column's own margin, either width: the edge the window's buttons, the rows and the rail's tiles share.
    static let navInset: CGFloat = 12

    /// The top of a place's page, whose header is in the place rather than the window's toolbar: the same with the
    /// sidebar and with the rail, so nothing moves when one becomes the other. Low enough that a header's controls
    /// (32 pt, on the header's centre line) start under the window's toolbar band, which takes the clicks over it.
    static func pageTop(sidebarShown: Bool) -> CGFloat { 30 }

    /// The column's ground: the paper under a light wash of the ink, a shade apart from the places' paper in light
    /// and dark alike, so the chrome stands as one piece beside them.
    private var navGround: some View {
        ZStack {
            MacPalette.paper
            MacPalette.ink.opacity(0.05)
        }
    }

    /// The navigation column: the sidebar or the rail, each at its own width, the column moving between the two in
    /// one settled movement while one fades into the other. Its ground runs up under the window's three buttons, and
    /// one hairline stands between it and the place.
    private var navColumn: some View {
        ZStack(alignment: .topLeading) {
            if navExpanded {
                sidebar
                    .frame(width: Self.sidebarWidth)
                    .transition(.opacity)
            } else {
                iconRail
                    .frame(width: Self.iconRailWidth)
                    .transition(.opacity)
            }
        }
        .frame(width: navExpanded ? Self.sidebarWidth : Self.iconRailWidth, alignment: .leading)
        .frame(maxHeight: .infinity)
        .clipped()
        .background { navGround.ignoresSafeArea(.container, edges: .top) }
        .overlay(alignment: .trailing) { MacVerticalHairline().ignoresSafeArea(.container, edges: .top) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Sidebar")
    }

    private var destinations: [MacSection] {
        MacSection.visibleSections(store.deviceApps.active)
    }

    private var navigation: AppLayout<MacSection> {
        let items = destinations.map {
            ShellItem(id: $0, name: $0.title, symbol: $0.symbol, app: $0.builtInApp)
        }
        return AppLayout(items, favorites: favorites, capacity: items.count, expanded: true)
    }

    private func showPlace(_ section: MacSection) {
        if section == .apps { router.selectApps(available: destinations) }
        else if router.section == section { router.sidebarClicked(section) }
        else { router.choose(.place(section)) }
    }

    private func picker(_ layout: AppLayout<MacSection>) -> some View {
        AppPicker(items: layout.picker, selection: router.section, editable: true, choose: showPlace) {
            showingApps = false
        }
        .frame(width: 370)
        .fixedSize(horizontal: false, vertical: true)
    }

    /// The button that turns the sidebar into the rail and back (⌃⌘S): the system's own sidebar symbol, in the
    /// column itself.
    private var navToggle: some View {
        Button { toggleNav() } label: {
            Image(systemName: "sidebar.leading")
                .font(.system(size: 14, weight: .regular))
                .foregroundStyle(MacPalette.ink2)
                .frame(width: 30, height: 30)
                .contentShape(Rectangle())
        }
        .buttonStyle(.macGlyphHover)
        .help(navExpanded ? "Hide sidebar (⌃⌘S)" : "Show sidebar (⌃⌘S)")
        .accessibilityLabel(navExpanded ? "Hide sidebar" : "Show sidebar")
    }

    // MARK: Sidebar

    /// The sidebar: your face, the household's name and the status line at its head, with the button that folds it;
    /// Family (Today, Planner, Ask, Household, Apps), then Household apps; at its foot a Settings row (the gear and the word),
    /// which opens the Settings window as ⌘, does and is never a place that's chosen.
    private var sidebar: some View {
        let totalToGet = lists.reduce(0) { $0 + $1.toGet }
        let layout = navigation
        return VStack(alignment: .leading, spacing: 0) {
            sidebarHead
            VStack(alignment: .leading, spacing: 2) {
                sidebarHeading("Family")
                ForEach(layout.primary) { item in sidebarRow(item.id) }
                if !layout.picker.isEmpty {
                    HStack {
                        sidebarHeading("Household apps")
                        Spacer()
                        Button { showingApps = true } label: {
                            Image(systemName: AppShortcuts.symbol).frame(width: 28, height: 28)
                        }
                        .buttonStyle(.macGlyphHover)
                        .accessibilityLabel("Edit shortcuts")
                        .help("Edit shortcuts")
                        .popover(isPresented: $showingApps, arrowEdge: .trailing) { picker(layout) }
                    }
                    .padding(.top, MacSpace.s)
                }
            }
            .padding(.horizontal, Self.navInset)
            .padding(.vertical, MacSpace.xxs)
            ScrollViewReader { reader in
                ScrollView {
                    VStack(alignment: .leading, spacing: 2) {
                        ForEach(layout.shortcuts) { item in
                            sidebarRow(item.id, count: item.id == .lists ? totalToGet : 0).id(item.id)
                        }
                    }
                    .padding(.horizontal, Self.navInset)
                    .padding(.vertical, MacSpace.xxs)
                }
                .onChange(of: router.section, initial: true) { _, section in reader.scrollTo(section) }
            }
            settingsFoot
        }
        .frame(maxHeight: .infinity, alignment: .top)
    }

    private func sidebarHeading(_ words: String) -> some View {
        Text(words)
            .macText(.small)
            .foregroundStyle(MacPalette.ink2)
            .padding(.leading, MacSpace.xs + 2)
            .frame(height: 22, alignment: .leading)
            .accessibilityAddTraits(.isHeader)
    }

    /// The Settings row at the sidebar's foot: the gear in ink 2 and "Settings" in ink, on the rows' own edge. A click
    /// opens the Settings window, as ⌘, does; it's never marked chosen, since Settings isn't a place in this window.
    private var settingsFoot: some View {
        Button { openSettings() } label: {
            HStack(spacing: MacSpace.xs + 2) {
                Image(systemName: "gearshape")
                    .font(.system(size: 14, weight: .regular))
                    .foregroundStyle(MacPalette.ink2)
                    .frame(width: 22)
                Text("Settings").macText(.item).foregroundStyle(MacPalette.ink)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, MacSpace.xs + 2)
            .frame(maxWidth: .infinity, minHeight: Self.rowHeight, alignment: .leading)
            .contentShape(RoundedRectangle(cornerRadius: Self.rowRadius, style: .continuous))
        }
        .buttonStyle(.macTileHover(.rounded(Self.rowRadius)))
        .help("Settings (⌘,)")
        .accessibilityLabel("Settings")
        .padding(.horizontal, Self.navInset)
        .frame(height: MacShellView.settingsFootHeight)
        .padding(.bottom, MacSpace.xxs)
    }

    /// A sidebar row's height and its corners.
    private static let rowHeight: CGFloat = 32
    private static let rowRadius: CGFloat = 9

    /// The household at the column's head: your face, as the sidebar and the rail both show it.
    @ViewBuilder
    private var householdFace: some View {
        if let me = store.entity(store.me) {
            MacAvatarView(store: store, id: me.id, name: me.name, picture: me.picture, size: 32)
        } else {
            Circle()
                .fill(MacPalette.night)
                .frame(width: 32, height: 32)
                .overlay {
                    Image(systemName: "house.fill")
                        .font(.mac(.small))
                        .foregroundStyle(MacPalette.cream)
                }
        }
    }

    private var sidebarHead: some View {
        VStack(alignment: .leading, spacing: MacSpace.xxs) {
            HStack(spacing: MacSpace.xs + 2) {
                householdFace
                VStack(alignment: .leading, spacing: 1) {
                    Text(store.household?.name ?? "Homefellow")
                        .macText(.heading)
                        .foregroundStyle(MacPalette.ink)
                        .lineLimit(1)
                    if let me = store.entity(store.me) {
                        Text(me.name)
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink2)
                            .lineLimit(1)
                    }
                }
                .accessibilityElement(children: .combine)
                Spacer(minLength: 0)
                navToggle
            }
            if let words = store.connection.words {
                Label(words, systemImage: store.connection == .catchingUp ? "arrow.triangle.2.circlepath" : "wifi.slash")
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink2)
            }
            if let notice = store.versionSkewNotice {
                Label(notice, systemImage: "arrow.down.circle")
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink2)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        // The face over the rows' symbols; the button that folds the column on the rows' trailing edge.
        .padding(.leading, Self.navInset + 5)
        .padding(.trailing, Self.navInset - 2)
        .padding(.top, MacSpace.xxs)
        .padding(.bottom, MacSpace.s)
    }

    /// A place in the sidebar: its symbol and its name, and for Lists how much there is to get. The place you're on is
    /// a small card of its own on the column's ground, as on the rail; clicked again, it goes back to its start.
    private func sidebarRow(_ section: MacSection, count: Int = 0) -> some View {
        let active = router.section == section
        let shape = RoundedRectangle(cornerRadius: Self.rowRadius, style: .continuous)
        return Button { showPlace(section) } label: {
            HStack(spacing: MacSpace.xs + 2) {
                Group {
                    if section == .ask { MacCraneMark(width: 21, color: MacPalette.person("teal")) }
                    else { Image(systemName: section.symbol) }
                }
                    .font(.system(size: 14, weight: active ? .semibold : .regular))
                    .foregroundStyle(active ? MacPalette.ink : MacPalette.ink2)
                    .frame(width: 22)
                Text(section.title)
                    .font(.custom(active ? "Onest-SemiBold" : "Onest-Medium", size: 13))
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                Spacer(minLength: MacSpace.xxs)
                if count > 0 {
                    MacCountChip(count, lit: active)
                        .accessibilityHidden(true)
                }
            }
            .padding(.leading, MacSpace.xs + 2)
            .padding(.trailing, MacSpace.xs)
            .frame(maxWidth: .infinity, minHeight: Self.rowHeight, alignment: .leading)
            .background { if active { MacNavChosen(shape: shape) } }
            .contentShape(shape)
        }
        .buttonStyle(.macTileHover(.rounded(Self.rowRadius), active: !active))
        .contextMenu { placeMenu(section) }
        .accessibilityLabel(count > 0 ? "\(section.title), \(ListsWords.toGet(count))" : section.title)
        .accessibilityAddTraits(active ? [.isButton, .isSelected] : .isButton)
    }

    // MARK: The rail

    /// The slim icon rail the sidebar folds to (ADR 006), under the window's three
    /// buttons, with the household's face at its head and, at its foot, the button that unfolds it and Settings.
    private var iconRail: some View {
        return VStack(spacing: 0) {
            // The household at the rail's head: your face, its name and yours in its help.
            householdFace
                .padding(.top, MacSpace.xxs)
                .padding(.bottom, MacSpace.s)
                .help([store.household?.name, store.entity(store.me)?.name].compactMap { $0 }.joined(separator: " \u{00B7} "))
                .accessibilityLabel(store.household?.name ?? "Homefellow")

            ScrollView {
                VStack(spacing: 3) {
                    ForEach(navigation.primary) { item in railItem(item.id, badge: nil) }
                }
                .padding(.vertical, 2)
                .frame(maxWidth: .infinity)
            }
            .scrollBounceBehavior(.basedOnSize)

            // At the foot: the button that unfolds the rail into the sidebar, then Settings.
            VStack(spacing: 2) {
                navToggle
                Button { openSettings() } label: {
                    Image(systemName: "gearshape")
                        .font(.system(size: 14, weight: .regular))
                        .foregroundStyle(MacPalette.ink2)
                        .frame(width: 30, height: 30)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.macGlyphHover)
                .help("Settings (⌘,)")
                .accessibilityLabel("Settings")
            }
            .padding(.top, MacSpace.xs)
            .padding(.bottom, MacSpace.s)
        }
        .frame(maxHeight: .infinity)
    }

    /// A place on the rail: its tile's width, the window's three buttons' own.
    private static let railTile: CGFloat = iconRailWidth - 2 * navInset

    private func railItem(_ section: MacSection, badge: Int?) -> some View {
        let label = section == .contacts ? "Contacts" : section.title
        return railControl(label, symbol: section.symbol, active: router.section == section || (section == .apps && router.section.isHouseholdApp), badge: badge) {
            showPlace(section)
        }
        .contextMenu { placeMenu(section) }
        .help(section.title)
        .accessibilityLabel(badge.map { "\(section.title), \(ListsWords.toGet($0))" } ?? section.title)
    }

    private func railControl(_ label: String, symbol: String, active: Bool, badge: Int?, action: @escaping () -> Void) -> some View {
        let shape = RoundedRectangle(cornerRadius: MacCard.inner + 2, style: .continuous)
        return Button(action: action) {
            VStack(spacing: 3) {
                Group {
                    if symbol == MacSection.ask.symbol { MacCraneMark(width: 26, color: MacPalette.person("teal")) }
                    else { Image(systemName: symbol) }
                }
                    .font(.system(size: 16, weight: active ? .semibold : .regular))
                    .foregroundStyle(active ? MacPalette.ink : MacPalette.ink2)
                    .frame(width: 28, height: 22)
                    .overlay(alignment: .topTrailing) {
                        if let badge {
                            Text("\(min(badge, 99))")
                                .font(.custom("Onest-SemiBold", size: 9))
                                .monospacedDigit()
                                .foregroundStyle(MacPalette.fixedInk)
                                .padding(.horizontal, 4)
                                .frame(minWidth: 15, minHeight: 15)
                                .background(MacPalette.sun, in: Capsule())
                                .offset(x: 9, y: -5)
                        }
                    }
                Text(label)
                    .font(.custom(active ? "Onest-SemiBold" : "Onest-Medium", size: 10))
                    .foregroundStyle(active ? MacPalette.ink : MacPalette.ink2)
                    .lineLimit(1)
            }
            .frame(width: Self.railTile, height: 48)
            // The place you're on is a small card of its own on the rail's ground, as the boards' cards are.
            .background { if active { MacNavChosen(shape: shape) } }
            .contentShape(shape)
        }
        .buttonStyle(.macTileHover(.rounded(MacCard.inner + 2), active: !active))
        .accessibilityAddTraits(active ? [.isButton, .isSelected] : .isButton)
    }

    /// A place's right-click menu: what its + would make, so every row has one.
    @ViewBuilder
    private func placeMenu(_ section: MacSection) -> some View {
        Button("Open \(section.title)") { router.section = section }
        if !store.cannotChange {
            switch section {
            case .today, .calendar:
                Divider()
                Button("New Event…") { router.activeSheet = .newEvent(store.today) }
                Button("New To-Do…") { router.activeSheet = .newTodo(nil) }
            default: EmptyView()
            }
        }
    }

    private func loadLists() async {
        guard store.listsEnabled else { lists = []; return }
        // A failed read keeps what was last shown.
        lists = MacListsRules.kept(try? await store.read { try await $0.familyLists() }, else: lists)
    }

    // MARK: The popover

    /// The popover's anchor, over the place: a point at the click (the row), or under the toolbar's trailing edge.
    /// The click tracker under it notes where each click lands and takes none of them.
    private var popoverHost: some View {
        GeometryReader { geo in
            // From the toolbar's edge, far enough in that the popover, centred under its anchor, stays over the window.
            // A popover closing (its fade) stays hung where it was, never sent to the toolbar's edge as it goes.
            let at = (router.popped ?? poppedLast)?.at ?? CGPoint(x: max(geo.size.width - MacPoppedItem.width / 2 - MacSpace.s, 0), y: 0)
            ZStack(alignment: .topLeading) {
                MacClickTracker { router.lastClick = $0 }
                // Placed by padding, not an offset: a popover hangs from where its view is laid out. AppKit's own
                // popover, not SwiftUI's `.popover`: see MacPopover.
                MacPopover(popped: router.popped, closed: { id in if router.popped?.id == id { router.popped = nil } }) { popped in
                    MacPoppedItem(popped: popped, store: store, router: router)
                        .tint(MacPalette.controlOn)
                }
                .frame(width: 6, height: 6)
                .padding(.leading, min(max(at.x - 3, 0), max(geo.size.width - 6, 0)))
                .padding(.top, min(max(at.y - 3, 0), max(geo.size.height - 6, 0)))
            }
            .frame(width: geo.size.width, height: geo.size.height, alignment: .topLeading)
        }
        .allowsHitTesting(false)
    }

    // MARK: The inspector

    /// What the inspector shows: what's open, or while it closes, what it showed.
    private var shownInInspector: MacInspected? { router.inspected ?? inspectorShowed }

    @ViewBuilder
    private var inspector: some View {
        let shown = shownInInspector
        Group {
            switch shown {
            case .event(let id, let occurrence):
                MacEventSheet(event: id, occurrence: occurrence, store: store, router: router, onClose: { router.inspect(nil) })
            case .todo(let id):
                MacTodoDetailSheet(todoID: id, store: store, router: router, standIn: router.inspectedStandIn, onClose: { router.inspect(nil) })
            case .ask(let name):
                MacAskAboutSheet(entityName: name, store: store, router: router, onClose: { router.inspect(nil) })
            case nil:
                Color.clear
            }
        }
        .id(shown)
    }

    // MARK: Detail

    @ViewBuilder
    private var detailContent: some View {
        switch router.section {
        case .today:
            MacTodayView(store: store, router: router)
        case .calendar:
            MacCalendarView(store: store, router: router)
        case .home:
            MacHomeView(store: store, router: router)
        case .ask:
            MacAskView(store: store, router: router)
        case .apps:
            appsLibrary
        case .lists:
            MacListsView(store: store, router: router)
        case .chores:
            MacChoresView(store: store, router: router)
                .navigationTitle("Chores")
        case .contacts:
            MacContactsView(store: store, router: router)
        case .photos:
            MacPhotosView(store: store, router: router)
        }
    }

    private var availableApps: [ShellItem<MacSection>] {
        let choices = store.deviceApps.discoverable
        return MacSection.allCases.compactMap { section in
            guard let app = section.builtInApp, choices.contains(app) else { return nil }
            return ShellItem(id: section, name: section.title, symbol: section.symbol, app: app)
        }
    }

    private var appsLibrary: some View {
        let query = appQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        let apps = navigation.shortcuts.filter { $0.matches(query) }
        let more = availableApps.filter { $0.matches(query) }
        let links = store.listsEnabled ? AppShortcuts.listLinks(lists, search: query) : []
        return ScrollView {
            VStack(alignment: .leading, spacing: MacSpace.m) {
                HStack {
                    Text("Apps").font(.custom("Gloock-Regular", size: 32))
                    Spacer()
                    if store.canManageHouseholdApps {
                        Button("Manage apps…") { router.settingsTab = "household"; openSettings() }
                    }
                }
                TextField(store.listsEnabled ? "Search apps and lists" : "Search apps", text: $appQuery)
                    .textFieldStyle(.roundedBorder).frame(maxWidth: 450)
                if apps.isEmpty && more.isEmpty && links.isEmpty {
                    if query.isEmpty { ContentUnavailableView("No apps enabled", systemImage: AppShortcuts.symbol) }
                    else { ContentUnavailableView.search(text: query) }
                }
                if !apps.isEmpty { appTiles(apps, setup: false) }
                if !links.isEmpty {
                    MacCardHeading(query.isEmpty ? "Active lists" : "Lists")
                    VStack(spacing: 0) {
                        ForEach(links) { list in
                            if list.id != links.first?.id { MacHairline() }
                            Button { router.choose(.list(list.id)) } label: {
                                HStack(spacing: MacSpace.s) {
                                    Image(systemName: list.groceries ? "cart" : "list.bullet")
                                    Text(list.name).macText(.item)
                                    if list.isPrivateList { Image(systemName: "lock.fill").accessibilityLabel("Private") }
                                    Spacer()
                                    Text(ListsWords.toGet(list.toGet)).macText(.body).foregroundStyle(MacPalette.ink2)
                                    Image(systemName: "chevron.right").font(.caption)
                                }.padding(MacSpace.s).contentShape(Rectangle())
                            }
                            .buttonStyle(.macTileHover(.rounded(MacCard.inner)))
                        }
                    }
                    .padding(.horizontal, MacSpace.xs)
                    .background(MacPalette.row, in: RoundedRectangle(cornerRadius: 14))
                }
                if !more.isEmpty {
                    MacCardHeading("Add to your household")
                    appTiles(more, setup: true).disabled(enablingApp)
                }
            }
            .padding(MacSpace.xl)
            .frame(maxWidth: 850, alignment: .leading)
            .frame(maxWidth: .infinity)
            .foregroundStyle(MacPalette.ink)
        }
        .alert("Turn on \(proposedApp?.name ?? "this app")?",
               isPresented: Binding(get: { proposedApp != nil }, set: { if !$0 { proposedApp = nil } }),
               presenting: proposedApp) { app in
            Button("Turn On") { Task { await enable(app.id) } }
            Button("Cancel", role: .cancel) {}
        } message: { Text($0.setupMessage) }
    }

    @ViewBuilder
    private func appTiles(_ items: [ShellItem<MacSection>], setup: Bool) -> some View {
        // Keep four destinations balanced when narrowing a window with the sidebar open.
        if items.count == 4 {
            ViewThatFits(in: .horizontal) {
                appGrid(items, setup: setup, columns: 4).frame(minWidth: 730)
                appGrid(items, setup: setup, columns: 2).frame(minWidth: 360)
                appGrid(items, setup: setup, columns: 1)
            }
        } else {
            appGrid(items, setup: setup)
        }
    }

    private func appGrid(_ items: [ShellItem<MacSection>], setup: Bool, columns: Int? = nil) -> some View {
        let layout = columns.map { Array(repeating: GridItem(.flexible(), spacing: MacSpace.s), count: $0) }
            ?? [GridItem(.adaptive(minimum: 174), spacing: MacSpace.s)]
        return LazyVGrid(columns: layout, spacing: MacSpace.s) {
            ForEach(items) { app in
                Button {
                    if setup { proposedApp = app } else { showPlace(app.id) }
                } label: {
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        HStack {
                            Image(systemName: app.symbol).font(.system(size: 21))
                                .foregroundStyle(MacPalette.fixedInk)
                                .frame(width: 42, height: 42)
                                .background(app.pickerColor, in: RoundedRectangle(cornerRadius: 13))
                            Spacer()
                            Image(systemName: setup ? "plus.circle" : "chevron.right").foregroundStyle(MacPalette.ink2)
                        }
                        Text(app.name).macText(.heading)
                        Text(app.libraryDetail).macText(.small).foregroundStyle(MacPalette.ink2)
                            .lineLimit(2, reservesSpace: true)
                    }
                    .padding(MacSpace.m)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(app.pickerColor.opacity(setup ? 0 : 0.15))
                    .background(MacPalette.row)
                    .clipShape(RoundedRectangle(cornerRadius: 16))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macTileHover(.rounded(16)))
                .accessibilityLabel(setup ? "Set up \(app.name)" : app.name)
                .accessibilityHint(app.libraryDetail)
                .accessibilityIdentifier((setup ? "appSetup." : "appLibrary.") + app.id.rawValue)
            }
        }
    }

    private func enable(_ app: MacSection) async {
        guard !enablingApp, let key = availableApps.first(where: { $0.id == app })?.app else { return }
        enablingApp = true
        defer { enablingApp = false }
        do {
            try await store.changeApp(key, enabled: true)
            appQuery = ""
        } catch { router.show(MacWords.failure(error)) }
    }

    // MARK: Toast

    private func toastView(_ toast: MacToast) -> some View {
        HStack(spacing: MacSpace.m) {
            if let link = toast.link, link.label == nil {
                // The note's words open where the change went.
                Button {
                    router.dismissToast()
                    link.go()
                } label: {
                    Text(toast.message).macText(.item).foregroundStyle(MacPalette.cream)
                }
                .buttonStyle(.macTextLink)
            } else {
                Text(toast.message)
                    .macText(.item)
                    .foregroundStyle(MacPalette.cream)
            }
            if let link = toast.link, let label = link.label {
                Button(label) {
                    router.dismissToast()
                    link.go()
                }
                .buttonStyle(.macTextLink)
                .macText(.item)
                .foregroundStyle(MacPalette.cream)
                .underline()
            }
            if toast.hasUndo {
                Button("Undo") {
                    router.dismissToast()
                    Task {
                        for entry in toast.undoing { await store.undo(entry) }
                        await toast.undoRun?()
                    }
                }
                .buttonStyle(.macTextLink)
                .macText(.item)
                .foregroundStyle(MacPalette.cream)
                .underline()
            }
            Button {
                router.dismissToast()
            } label: {
                Image(systemName: "xmark")
                    .font(.mac(.small))
                    .foregroundStyle(MacPalette.cream.opacity(0.68))
            }
            .buttonStyle(.macGlyphHover)
            // On the night note, the wash is the cream's, as on the navy.
            .environment(\.colorScheme, .dark)
            .accessibilityLabel("Close")
        }
        .padding(.horizontal, MacSpace.m)
        .padding(.vertical, MacSpace.xs)
        .background(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .fill(MacPalette.night)
                .shadow(color: MacPalette.fixedInk.opacity(0.22), radius: 12, y: 4)
        )
    }
}

/// The place you're on, in the navigation column: a small card of the row's white on the column's ground, with the
/// cards' own hairline and soft lift, in the sidebar's row and the rail's tile alike.
struct MacNavChosen: View {
    let shape: RoundedRectangle
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        shape.fill(MacPalette.row)
            .shadow(color: MacPalette.fixedInk.opacity(0.07), radius: 0.5, x: 0, y: 0.5)
            .shadow(color: MacPalette.fixedInk.opacity(0.06), radius: 6, x: 0, y: 2)
            .overlay { shape.strokeBorder(MacPalette.hairline, lineWidth: 1 / max(displayScale, 1)) }
            .accessibilityHidden(true)
    }
}

/// Keeps the window's toolbar there whatever the place on screen puts in it (most put nothing: their headers are
/// their own), so the window's three buttons stand in one spot from place to place: one item with nothing to see or
/// click, and on macOS 26 none of the glass the system draws behind an item.
struct MacShellToolbarKeeper: ToolbarContent {
    var body: some ToolbarContent {
        if #available(macOS 26.0, *) {
            ToolbarItem(placement: .navigation) { keeper }
                .sharedBackgroundVisibility(.hidden)
        } else {
            ToolbarItem(placement: .navigation) { keeper }
        }
    }

    private var keeper: some View {
        Color.clear
            .frame(width: 1, height: 1)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// An event or a to-do in its popover, below Large: what the inspector shows, at the popover's width, with its Edit
/// and More at its top; a click outside it or Escape closes it.
struct MacPoppedItem: View {
    static let width: CGFloat = 340
    static let maxHeight: CGFloat = 560
    /// The most its scrolling middle takes, under the Edit and More row.
    static let scrollHeight: CGFloat = 520

    let popped: MacPopped
    let store: HomeStore
    let router: MacRouter

    var body: some View {
        switch popped.item {
        case .event(let id, let occurrence):
            MacEventSheet(event: id, occurrence: occurrence, store: store, router: router, onClose: { router.popped = nil }, inPopover: true)
                .id(popped.item)
        case .todo(let id):
            MacTodoDetailSheet(todoID: id, store: store, router: router, standIn: router.inspectedStandIn, onClose: { router.popped = nil },
                               inPopover: true)
                .id(popped.item)
        case .ask:
            // Ask about is never a popover: below Large it's a sheet over the page.
            EmptyView()
        }
    }
}

/// The popover an event or a to-do opens in below Large, hung from a 6 pt anchor: AppKit's `NSPopover` holding the
/// item in a hosting controller that leaves the window's toolbar alone (`sceneBridgingOptions` empty).
///
/// Not SwiftUI's `.popover`: on macOS 26, once one of those has been shown, SwiftUI's toolbar update loses track of
/// what the window's toolbar holds. At the next change of place it inserts items that are still there: a second +
/// and search beside the first, and for `.searchable`'s `com.apple.SwiftUI.search`, which NSToolbar allows only once,
/// an exception that crashed the app (the search is now an ordinary item, MacSearchField). This popover takes no part
/// in the toolbar.
///
/// Shown for `popped`, from its anchor (below it from the toolbar's edge, beside it from a row); a new `popped` id
/// opens afresh, the same id with a new item shows it in the popover already open. Closed by a click outside or
/// Escape, it says so with `closed` (the id it showed); `popped` gone, it closes. Shown and closed after the SwiftUI
/// update that asked, never inside it.
struct MacPopover<Content: View>: NSViewRepresentable {
    let popped: MacPopped?
    let closed: (UUID) -> Void
    @ViewBuilder let content: (MacPopped) -> Content

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSView { NSView() }

    func updateNSView(_ view: NSView, context: Context) {
        let coordinator = context.coordinator
        coordinator.anchor = view
        coordinator.closed = closed
        coordinator.wanted = popped.map { popped in (popped, AnyView(content(popped))) }
        coordinator.settleSoon()
    }

    static func dismantleNSView(_ view: NSView, coordinator: Coordinator) {
        coordinator.wanted = nil
        coordinator.close()
    }

    @MainActor
    final class Coordinator: NSObject, NSPopoverDelegate {
        weak var anchor: NSView?
        var closed: ((UUID) -> Void)?
        /// What should show: the item and its view, or nothing.
        var wanted: (MacPopped, AnyView)?
        private(set) var popover: NSPopover?
        private(set) var shown: MacPopped?
        private var host: NSHostingController<AnyView>?
        private var settling = false

        /// Brings the popover in line with `wanted` once the current update is over.
        func settleSoon() {
            guard !settling else { return }
            settling = true
            DispatchQueue.main.async { [weak self] in
                MainActor.assumeIsolated {
                    self?.settling = false
                    self?.settle()
                }
            }
        }

        func settle() {
            guard let (popped, view) = wanted else { close(); return }
            if let popover, popover.isShown, let host, shown?.id == popped.id {
                shown = popped
                host.rootView = view
                return
            }
            close()
            guard let anchor, anchor.window != nil else { return }
            let host = NSHostingController(rootView: view)
            host.sceneBridgingOptions = []
            host.sizingOptions = .preferredContentSize
            let popover = NSPopover()
            popover.behavior = .transient
            popover.contentViewController = host
            popover.delegate = self
            self.host = host
            self.popover = popover
            shown = popped
            // From the toolbar's edge it hangs below its anchor; from a row, beside it on the side with room.
            popover.show(relativeTo: anchor.bounds, of: anchor, preferredEdge: popped.at == nil ? .minY : popped.opensLeading ? .minX : .maxX)
        }

        /// Closes what's shown without telling: what asked already knows. While the window is being resized by hand
        /// it goes at once, never fading as it hangs beside a window moving under it.
        func close() {
            let open = popover
            popover = nil
            host = nil
            shown = nil
            if anchor?.window?.inLiveResize == true { open?.animates = false }
            open?.close()
        }

        func popoverDidClose(_ notification: Notification) {
            guard let open = notification.object as? NSPopover, open === popover, let id = shown?.id else { return }
            popover = nil
            host = nil
            shown = nil
            closed?(id)
        }
    }
}

/// Tells when the window it's in starts and ends being resized by hand.
struct MacLiveResizeWatcher: NSViewRepresentable {
    let started: () -> Void
    let ended: () -> Void

    func makeNSView(context: Context) -> Watcher { Watcher() }

    func updateNSView(_ view: Watcher, context: Context) {
        view.started = started
        view.ended = ended
    }

    final class Watcher: NSView {
        var started: (() -> Void)?
        var ended: (() -> Void)?
        private var observers: [NSObjectProtocol] = []

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            observers.forEach(NotificationCenter.default.removeObserver)
            observers = []
            guard let window else { return }
            observers = [
                NotificationCenter.default.addObserver(forName: NSWindow.willStartLiveResizeNotification, object: window, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { self?.started?() }
                },
                NotificationCenter.default.addObserver(forName: NSWindow.didEndLiveResizeNotification, object: window, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { self?.ended?() }
                },
            ]
        }

        override func hitTest(_ point: NSPoint) -> NSView? { nil }
    }
}

/// Notes where each click in the place lands, for a popover to hang from the row clicked, and that a click landed
/// elsewhere (in the open popover). It takes no clicks itself: they go on to what's under it.
struct MacClickTracker: NSViewRepresentable {
    let clicked: (MacClick) -> Void

    func makeNSView(context: Context) -> TrackerView {
        let view = TrackerView()
        view.clicked = clicked
        return view
    }

    func updateNSView(_ view: TrackerView, context: Context) { view.clicked = clicked }

    final class TrackerView: NSView {
        var clicked: ((MacClick) -> Void)?
        private var monitor: Any?

        override var isFlipped: Bool { true }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { [weak self] event in
                MainActor.assumeIsolated { self?.note(event) }
                return event
            }
        }

        private func note(_ event: NSEvent) {
            guard let window else { return }
            if event.window === window {
                let point = convert(event.locationInWindow, from: nil)
                clicked?(MacClick(point: point, inContent: bounds.contains(point), at: Date()))
            } else {
                clicked?(MacClick(point: .zero, inContent: false, at: Date()))
            }
        }
    }
}

extension EnvironmentValues {
    /// The inspector's pane is sliding out: what it shows rides out with it, its toolbar items already gone.
    @Entry var macPaneLeaving = false
}
