import SwiftUI

/// The same board in the personal navigation stack and inside the awake Family Screen.
/// The wall only consumes ScreenModel's privacy-filtered snapshot and its existing actions.
struct TodayBoardView: View {
    var wall = false
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.widthTier) private var tier
    private struct ReadStamp: Equatable {
        let device: RowID?
        let day: Day
        let revision: Int
        let wall: Bool
    }
    private var readStamp: ReadStamp {
        ReadStamp(device: store.status?.device, day: today, revision: store.revision, wall: wall)
    }
    @State private var loadedStamp: ReadStamp?
    @State private var board: ResolvedTodayBoard?
    @State private var personal = ScreenSnapshot.empty
    @State private var weather: WeatherForecast?
    @State private var filterID: RowID?
    @State private var customizing = false
    @State private var forecast = false
    @State private var offersTick = 0
    @State private var inviting = false
    @State private var inviteTarget: RowID?
    @State private var holding = DoneHolding()
    @State private var loadFailed = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var activeChores = Set<String>()
    @State private var activeItems = Set<String>()
    @FocusState private var enteringGroceries: Bool
    private var screen: ScreenModel { .shared }
    private var model: TodayModel { .shared }
    private var snapshot: ScreenSnapshot { wall ? screen.snapshot : personal }
    private var today: Day { wall ? screen.today : store.today }
    private var outlook: WeatherForecast? { wall ? screen.weather : weather }
    private var filter: RowID? { snapshot.person(wall ? screen.filter : filterID)?.id }
    private var isShared: Bool { wall && (snapshot.isSharedDevice || store.status?.role == "shared") }
    private var editable: Bool { !store.cannotChange && (!wall || (screen.loaded && (!isShared || snapshot.codeSet))) }
    private var cards: [WidgetPlacement] {
        board?.activeWidgets.filter { item in
            switch item.id {
            case "todos": snapshot.showsTodos
            case "chores": snapshot.showsChores && store.choresEnabled
            case "groceries": snapshot.showsLists && store.listsEnabled
            case "photo": store.showsPhotos
            case "schedule", "note": true
            default: false
            }
        } ?? []
    }

    var body: some View {
        Group {
            if wall {
                page
            } else {
                page.navigationTitle("").navigationBarTitleDisplayMode(.inline)
                    .toolbarBackground(Palette.paper, for: .navigationBar)
                    .toolbar {
                        if #available(iOS 26, *) {
                            ToolbarItem(placement: .topBarLeading) { toolbarDay }
                                .sharedBackgroundVisibility(.hidden)
                        } else {
                            ToolbarItem(placement: .topBarLeading) { toolbarDay }
                        }
                        if editable && tier != .compact {
                            ToolbarItem(placement: .topBarTrailing) { customize }
                        }
                    }
                    .placeToolbar(add: {
                        Button("New event", systemImage: "calendar.badge.plus") { router.present(.newEvent(day: nil)) }
                        Button("New to-do", systemImage: "checklist") { router.present(.newTodo(beforeEvent: nil)) }
                        Button("Add to home…", systemImage: "house") { router.present(.add(.search)) }
                    })
            }
        }
        .task(id: readStamp) {
            if loadedStamp != readStamp { await read() }
        }
        .task(id: wall ? nil : WeatherConfig.from(store.household)) {
            guard !wall else { return }
            #if DEBUG
            if store.isPreview, let sky = UserDefaults.standard.string(forKey: "HFPreviewWeather") {
                weather = .preview(day: today, zone: store.zone, night: sky == "night")
                return
            }
            #endif
            weather = nil
            guard let config = WeatherConfig.from(store.household) else { return }
            while !Task.isCancelled {
                let current = await WeatherClient.shared.forecast(for: config)
                guard !Task.isCancelled else { return }
                weather = current
                try? await Task.sleep(for: .seconds(1800))
            }
        }
        .task(id: wall ? nil : model.loaded && model.calendars.isEmpty) {
            guard !wall, model.loaded, model.calendars.isEmpty, !store.calendars.switchedOn.isEmpty else { return }
            await store.calendars.readSwitchedOn()
        }
        .onAppear {
            if !wall {
                store.calendars.refreshAccess()
                TodayLook.store = store
            }
        }
        .onChange(of: store.today) { holding.releaseKept() }
        .onChange(of: router.toTop[.today]) { enteringGroceries = false }
        .onDisappear { holding.releaseKept() }
        .onChange(of: editable) { _, canEdit in
            if !canEdit { customizing = false }
        }
        .sheet(isPresented: $customizing) {
            if let board { TodayCustomize(initial: board, needsCode: isShared) { await read() } }
        }
        .sheet(isPresented: $inviting) {
            SetupInvitations(target: inviteTarget) { inviting = false }
        }
        .sheet(isPresented: $forecast) {
            if let outlook { TodayForecast(weather: outlook, day: today, zone: store.zone) }
        }
    }

    private var page: some View {
        GeometryReader { area in
            let wide = area.size.width >= 620
            let inset: CGFloat = wide ? (area.size.width >= 1000 ? 24 : 18) : 14
            VStack(alignment: .leading, spacing: wide ? 14 : 10) {
                if wall { wallHeader(wide: wide) }
                VStack(alignment: .leading, spacing: 0) {
                    filterBar(wide: wide)
                    if !wall {
                        if store.connection == .notConnected { NotConnectedLine() }
                        if store.connection == .catchingUp, let words = store.connection.words {
                            Text(words).foregroundStyle(Palette.ink2)
                        }
                        if let notice = store.versionSkewNotice { VersionSkewLine(text: notice) }
                        CopyStateBanner(onToday: true)
                    }
                }
                if wide, !wall { welcomeOrOffer(wide: true) }
                if let board {
                    if cards.isEmpty {
                        ContentUnavailableView {
                            Label("Today", systemImage: "sun.max")
                        } description: { Text("Choose what you want to see here.") }
                        actions: { if editable { Button("Customize Today") { customizing = true } } }
                    } else {
                        TodayGrid(cards: cards, wall: wall, enteringGroceries: enteringGroceries,
                                  groceryCount: snapshot.lists.first(where: \.groceries)?.items.count ?? 0, banner: {
                            if !wide, !wall { welcomeOrOffer(wide: false) }
                        }) { item, fitted in
                            tile(item, fitted: fitted, device: board.device)
                        }
                    }
                } else if loadFailed {
                    Button("Try again") { Task { await read() } }
                } else {
                    ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .padding(.top, wall ? 20 : 6).padding(.horizontal, inset).padding(.bottom, wide ? 18 : 0)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
        .buttonStyle(.plain).font(.today(wall ? 19 : 16)).foregroundStyle(Palette.ink)
        .background(Palette.paper.ignoresSafeArea())
    }

    private func filterBar(wide: Bool) -> some View {
        HStack(spacing: 10) {
            filters
            if !wall, tier == .compact, board != nil, !cards.contains(where: { $0.id == "schedule" }) {
                Button(action: calendar) { Image(systemName: "calendar").frame(width: 44, height: 44).contentShape(Rectangle()) }
                    .accessibilityLabel("Calendar")
            }
            if !wall, board != nil, snapshot.showsTodos, !cards.contains(where: { $0.id == "todos" }) {
                Button { router.openPlanner(todos: true) } label: {
                    Image(systemName: "checklist").frame(width: 44, height: 44)
                }.accessibilityLabel("All to-dos")
            }
            if !wall && tier == .compact && editable {
                customize.labelStyle(.iconOnly)
                    .background(Palette.row, in: Circle())
            }
            if !wall, let outlook { conditions(outlook, wide: wide) }
        }
    }

    @ViewBuilder private var toolbarDay: some View {
        if tier == .compact {
            VStack(alignment: .leading, spacing: 0) {
                dayName
                Text(TodayWords.monthDay(today)).font(.today(13)).foregroundStyle(Palette.ink2)
            }.fixedSize().accessibilityAddTraits(.isHeader)
        } else {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                dayName
                monthDay
            }.fixedSize().accessibilityAddTraits(.isHeader)
        }
    }

    private var date: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .firstTextBaseline, spacing: 9) {
                dayName
                monthDay
            }.fixedSize()
            dayName.minimumScaleFactor(0.62)
        }.accessibilityAddTraits(.isHeader)
    }

    private var dayName: some View {
        Text(TodayWords.weekday(today))
            .font(.custom("Gloock-Regular", size: wall ? 38 : tier == .compact ? 25 : 31, relativeTo: .title2))
            .foregroundStyle(Palette.ink).lineLimit(1)
    }

    private var monthDay: some View {
        Text(TodayWords.monthDay(today)).font(.today(wall ? 21 : 16, bold: true)).foregroundStyle(Palette.ink2)
    }

    private var customize: some View {
        Button { customizing = true } label: {
            Label("Customize", systemImage: "slider.horizontal.3")
                .frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
        }.accessibilityLabel("Customize Today").disabled(board == nil)
    }

    private func wallHeader(wide: Bool) -> some View {
        HStack(spacing: 14) {
            date
            Spacer(minLength: 4)
            if let s = store.status, s.role != "shared", s.familyScreen == true {
                BackToTheApp(device: s.device).labelStyle(.iconOnly)
            }
            if editable { customize.labelStyle(.iconOnly) }
            if let outlook { conditions(outlook, wide: wide) }
            TimelineView(.everyMinute) { _ in
                Text(ScreenWords.clock(ScreenClock.now(), zone: screen.zone))
                    .font(.today(wide ? 38 : 26, bold: true)).monospacedDigit()
            }
            .onLongPressGesture(minimumDuration: 1.2) { screen.touched(); ScreenJoin.shared.helpShown = true }
            .accessibilityAction(named: "Keep it on this screen") { ScreenJoin.shared.helpShown = true }
        }
    }

    private func conditions(_ w: WeatherForecast, wide: Bool) -> some View {
        let condition = WeatherCodes.describe(code: w.currentCode, isDay: w.isDay)
        return Button { forecast = true } label: {
            HStack(spacing: 6) {
                WeatherSymbol(code: w.currentCode, daytime: w.isDay)
                Text("\(w.currentTemp)°").monospacedDigit()
                if wide, let f = w.forecast(for: today) {
                    Text("H \(f.high)°  L \(f.low)°").font(.today(wall ? 17 : 14)).foregroundStyle(Palette.ink2)
                }
            }.font(.today(wall ? 26 : 20, bold: true)).frame(minHeight: 44)
            .padding(.horizontal, 10)
            .background(Palette.row, in: Capsule())
            .contentShape(Capsule())
        }
        .accessibilityLabel("Weather, \(condition.label), \(w.currentTemp)°\(w.unit.uppercased())")
        .accessibilityHint("Opens the weather forecast")
        .accessibilityIdentifier("today.weather")
    }

    private var filters: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: tier == .compact && !wall ? 5 : 7) {
                chip(nil)
                ForEach(snapshot.people) { chip($0) }
            }
        }
        .scrollBounceBehavior(.basedOnSize).contentMargins(.all, 0, for: .scrollContent)
        .fixedSize(horizontal: false, vertical: true)
    }

    private func chip(_ person: ScreenPerson?) -> some View {
        let selected = filter == person?.id
        let tight = tier == .compact && !wall
        return Button {
            let target = selected ? nil : person?.id
            guard target != filter else { return }
            Haptics.selection()
            if wall { screen.touched(); screen.filter = target } else { filterID = target }
        } label: {
            HStack(spacing: tight ? 4 : 6) {
                if let person { ScreenFace(person: person, side: wall ? 31 : 22, ringed: true).accessibilityHidden(true) }
                Text(person?.name ?? "All").font(.today(wall ? 18 : 14, bold: true))
            }
            .foregroundStyle(selected ? Palette.row : Palette.ink)
            .padding(.leading, person == nil ? 13 : tight ? 4 : 6).padding(.trailing, tight ? 9 : 13)
            .frame(minHeight: wall ? 44 : 35)
            .background(selected ? Palette.ink : Palette.row, in: Capsule())
            .animation(reduceMotion ? nil : .easeOut(duration: 0.16), value: selected)
            .overlay(Capsule().strokeBorder(Palette.hairline))
            .frame(minHeight: 44).contentShape(Rectangle())
        }
        .accessibilityLabel(person?.name ?? "All")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    @ViewBuilder
    private func tile(_ item: WidgetPlacement, fitted: Bool, device: RowID) -> some View {
        switch item.id {
        case "schedule":
            TimelineView(.everyMinute) { context in
                var system: Calendar { var c = Calendar(identifier: .gregorian); c.timeZone = store.zone; return c }
                TodaySchedule(snapshot: scheduleSnapshot, filter: filter, today: today,
                              minute: DayMinute(wall ? ScreenClock.now() : context.date, calendar: wall ? screen.calendar : system),
                              weather: outlook, variant: item.variant, wall: wall, fitted: fitted,
                              add: canAddEvent ? addEvent : nil, calendar: calendar, open: open)
            }
        case "todos": todos(fitted: fitted, compact: item.variant == "compact")
        case "chores": chores(fitted: fitted, dots: item.variant == "dots")
        case "groceries": groceries(fitted: fitted, two: item.variant == "twocol")
        case "photo":
            TodayPhoto(wall: wall, fitted: fitted) { openApp(.photos) }
        case "note":
            TodayNote(device: device, wall: wall, fitted: fitted, editable: editable, needsCode: isShared)
        default: EmptyView()
        }
    }

    /// Observe the agenda directly. A concurrent load from a sheet can finish after the board read.
    private var scheduleSnapshot: ScreenSnapshot {
        if wall { return screen.snapshot }
        var data = personal
        let days = (0..<3).map { today.adding(days: $0) }
        var seen = Set<String>()
        let events = days.flatMap { model.on($0) }.filter { seen.insert($0.id).inserted }
        data.days = ScreenReading.events(events, days: days, family: data.people)
        return data
    }

    private var canAddEvent: Bool { wall ? screen.canAddEvents : !store.cannotChange }

    private func addEvent() {
        if wall { screen.sheet = .addEvent(today) } else { router.present(.newEvent(day: today)) }
    }

    private func calendar() {
        if wall { screen.go(.week) }
        else { router.openPlanner() }
    }

    private func open(_ e: ScreenEvent) {
        if wall { screen.sheet = .day(e.day); return }
        if let item = model.on(e.day).first(where: { $0.id + "|" + e.day.description == e.id }) {
            router.present(.event(item.event, occurrence: item.occurrence))
        }
    }

    private func openApp(_ app: Place) {
        if tier == .compact, let page = Router.appPage(app) { router.openApp(page) }
        else { router.choose(.place(app)) }
    }

    private func todos(fitted: Bool, compact: Bool) -> some View {
        let tasks = snapshot.todos.filter { filter == nil || $0.who == filter }
        let shown = wall ? [] : holding.list(store.todayTodos, key: "today").filter { filter == nil || $0.who == filter }
        let add: (() -> Void)? = wall || store.cannotChange ? nil : { router.present(.newTodo(beforeEvent: nil)) }
        return TodayTile(title: "To-dos", count: wall ? tasks.count : shown.count, add: add, link: wall ? nil : "All to-dos",
                         open: { router.openPlanner(todos: true) }, fitted: fitted, wall: wall) {
            VStack(alignment: .leading, spacing: 4) {
                if wall {
                    ForEach(tasks) { task in
                        Button { screen.tapTodo(task) } label: {
                            checkRow(task.title, line: compact ? nil : task.line, person: task.who)
                        }
                    }
                } else {
                    ForEach(shown) { task in
                        TodoListRow(todo: task, holding: holding, shown: shown, key: "today", opening: .board, compact: compact)
                    }
                }
                if wall ? tasks.isEmpty : shown.isEmpty { quiet("Nothing due today.") }
            }
        } foot: { EmptyView() }
    }

    private func checkRow(_ title: String, line: String? = nil, person: RowID?) -> some View {
        HStack(spacing: 12) {
            Image(systemName: "circle").font(.system(size: wall ? 26 : 22)).foregroundStyle(Palette.ink2)
            VStack(alignment: .leading, spacing: 3) {
                Text(title)
                if let line { Text(line).font(.today(wall ? 16 : 14)).foregroundStyle(Palette.ink2) }
            }
            Spacer(minLength: 0)
            if let p = snapshot.person(person) { ScreenFace(person: p, side: wall ? 32 : 24) }
        }.frame(minHeight: wall ? 54 : 44).contentShape(Rectangle())
    }

    private func quiet(_ message: String) -> some View {
        Text(message).foregroundStyle(Palette.ink2).padding(.vertical, 6)
    }

    private func chores(fitted: Bool, dots: Bool) -> some View {
        let children = snapshot.children.filter { (filter == nil || $0.id == filter) && snapshot.stars[$0.id] != nil }
        return TodayTile(title: "Chores", link: "Stars", open: {
            if wall { screen.go(.chores) } else { openApp(.chores) }
        }, fitted: fitted, wall: wall) {
            if !wall && store.isChildsDevice {
                if filter == nil || filter == store.me { ChoresOnToday(childsOwn: true) }
                else { quiet("No chores today.") }
            } else {
                VStack(alignment: .leading, spacing: 8) {
                    if children.isEmpty { quiet("No chores today.") }
                    ForEach(children) { child in
                        let rows = snapshot.chores(of: child.id)
                        VStack(alignment: .leading, spacing: 5) {
                            HStack {
                                ScreenFace(person: child, side: wall ? 34 : 28)
                                Text(child.name).font(.today(wall ? 19 : 15, bold: true))
                                Spacer(minLength: 0)
                                StarCount(count: snapshot.stars[child.id] ?? 0, size: wall ? 22 : 16)
                                    .padding(.vertical, 4).padding(.horizontal, 8)
                                    .background(Palette.sunPale, in: Capsule())
                            }
                            if rows.isEmpty { quiet("All clear") }
                            if dots {
                                HStack {
                                    ScreenFlow(spacing: 5) {
                                        ForEach(rows) { chore($0, colour: child.colour.colour, dot: true) }
                                    }
                                    if !rows.isEmpty {
                                        Spacer(minLength: 0)
                                        let left = rows.filter { !$0.done }.count
                                        Text(left == 0 ? "All done" : "\(left) to do")
                                            .font(.today(wall ? 16 : 13)).foregroundStyle(Palette.ink2)
                                            .fixedSize()
                                    }
                                }
                            } else {
                                ForEach(rows) { chore($0, colour: child.colour.colour, dot: false) }
                            }
                        }.padding(10).background(child.colour.colour.opacity(0.08), in: RoundedRectangle(cornerRadius: 14))
                    }
                }
            }
        } foot: { EmptyView() }
    }

    private func chore(_ c: ScreenChore, colour: Color, dot: Bool) -> some View {
        Button {
            if wall { screen.tapChore(c) }
            else {
                guard !c.done, !store.cannotChange, activeChores.insert(c.id).inserted else { return }
                Task {
                    defer { activeChores.remove(c.id) }
                    do {
                        let result = try await store.change { [today] in try await $0.tickChore(c.target, child: c.child, on: today) }
                        guard result.entry != nil else { return }
                        Haptics.success()
                        router.show("Star earned", undo: { await store.undo(result.entry) })
                    } catch { router.show(ScreenWords.refusal(error)) }
                }
            }
        } label: {
            HStack {
                Image(systemName: c.done ? "checkmark" : dot ? c.symbol : "circle")
                    .foregroundStyle(c.done ? Palette.row : colour).font(.system(size: wall ? 22 : 16, weight: .semibold))
                    .frame(width: wall ? 50 : 44, height: wall ? 50 : 44)
                    .background(c.done ? colour : Palette.row, in: RoundedRectangle(cornerRadius: 12))
                    .contentTransition(.opacity)
                    .animation(reduceMotion ? nil : .easeOut(duration: 0.18), value: c.done)
                    .symbolEffect(.bounce, options: .nonRepeating, value: !reduceMotion && c.done)
                if !dot { Text(c.title).strikethrough(c.done) }
            }
        }
        .disabled(!wall && (store.cannotChange || c.done || activeChores.contains(c.id)))
        .accessibilityLabel(c.title).accessibilityValue(c.done ? "Done" : ScreenWords.stars(c.stars))
    }

    @ViewBuilder
    private func groceries(fitted: Bool, two: Bool) -> some View {
        if let list = snapshot.lists.first(where: \.groceries) {
            TodayTile(title: list.name, count: list.items.count, link: "Open list", open: {
                if wall { screen.list = list.id; screen.go(.lists) }
                else if tier == .compact {
                    router.openApp(.lists, detail: [.list(ListRoute(id: list.id, name: list.name))])
                } else { router.choose(.list(list.id)) }
            }, fitted: fitted, wall: wall) {
                if list.items.isEmpty { quiet("All caught up.") }
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), alignment: .leading), count: two && !typeSize.isAccessibilitySize ? 2 : 1)) {
                    ForEach(list.items) { item in
                        Button {
                            if wall { screen.tick(item, in: list.id) }
                            else { tick(item) }
                        } label: { checkRow(item.text, person: item.by) }
                        .disabled(!wall && (store.cannotChange || activeItems.contains(item.id)))
                        .accessibilityHint("Ticks it off")
                    }
                }
            } foot: {
                if wall {
                    HStack {
                        Button { screen.sheet = .type(list.id) } label: { Label("Add", systemImage: "plus") }
                        Spacer()
                        if ScreenSpeech.offered {
                            Button { screen.sheet = .listen(list.id) } label: { Image(systemName: "mic.fill").frame(width: 48, height: 48) }
                                .accessibilityLabel("Say it")
                        }
                    }.padding(.horizontal, 14).frame(minHeight: 50).background(Palette.paper, in: Capsule())
                } else if !store.cannotChange {
                    @Bindable var draft = store.listDraft(list.id)
                    ForEach(draft.unsent) { item in
                        Button("Retry “\(item.text)”") { addItem(draft, retry: item) }
                    }
                    HStack {
                        if enteringGroceries {
                            Button { enteringGroceries = false } label: {
                                Image(systemName: "keyboard.chevron.compact.down")
                                    .font(.system(size: 19)).frame(width: 44, height: 44).contentShape(Rectangle())
                            }.accessibilityLabel("Hide keyboard")
                        } else if !typeSize.isAccessibilitySize {
                            Image(systemName: "plus").accessibilityHidden(true)
                        }
                        let label = "Add to \(list.name)"
                        TextField(label, text: $draft.text, prompt: FieldPrompt.of(typeSize.isAccessibilitySize ? "Add" : label), axis: .vertical)
                            .accessibilityLabel(label)
                            .lineLimit(1)
                            .frame(minHeight: Space.tapTarget)
                            .focused($enteringGroceries)
                            .accessibilityIdentifier("today.groceries.add")
                            .submitLabel(.done)
                            .onSubmit { addItem(draft) }
                            .onChange(of: draft.text) { _, text in
                                guard text.contains("\n") else { return }
                                draft.text = ListTyping.withoutReturns(text)
                                addItem(draft)
                            }
                        if !draft.text.trimmed.isEmpty {
                            Button { addItem(draft) } label: {
                                Text("Add").frame(minWidth: Space.tapTarget, minHeight: Space.tapTarget).contentShape(Rectangle())
                            }
                        }
                    }
                    .padding(.horizontal, 12).frame(minHeight: 44)
                    .background(Palette.paper, in: RoundedRectangle(cornerRadius: 12))
                    .id("today-grocery-entry")
                }
            }
        } else {
            Button("Open Groceries") {
                if wall { screen.go(.lists) } else { openApp(.lists) }
            }.frame(maxWidth: .infinity, minHeight: 80, maxHeight: .infinity).bentoSurface()
        }
    }

    private func tick(_ item: ScreenItem) {
        guard !store.cannotChange, activeItems.insert(item.id).inserted else { return }
        Task {
            defer { activeItems.remove(item.id) }
            do {
                _ = try await store.change { try await $0.tickListItem(item.id, ticked: true) }
                Haptics.success()
            } catch { router.show(ScreenWords.refusal(error)) }
        }
    }

    private func addItem(_ draft: ListEntryDraft, retry: ListEntryDraft.Unsent? = nil) {
        guard !wall, !store.cannotChange, let item = draft.take(retry: retry) else { return }
        Task {
            do {
                let saved = try await store.saveItem(item, from: draft)
                if saved.entry != nil { Haptics.success() }
            } catch is CancellationError {
                return
            } catch {
                router.show(ScreenWords.refusal(error))
            }
        }
    }

    private func read() async {
        let stamp = readStamp
        let day = stamp.day
        var complete = true
        if !wall { await model.load(store) }
        guard !Task.isCancelled else { return }
        guard let layout = try? await store.read({ try await $0.todayBoard() }) else {
            if !Task.isCancelled { loadFailed = true }
            return
        }
        // A screen gets all data from ScreenHousehold, never the personal Today model.
        if !wall {
            var data = ScreenSnapshot.empty
            data.people = ScreenReading.family(store.lists)
            let visible = Set(layout.activeWidgets.map(\.id))
            if store.choresEnabled && visible.contains("chores") {
                if let chart = try? await store.read({ try await $0.chores(on: day) }) {
                    guard !Task.isCancelled, stamp == readStamp else { return }
                    ScreenReading.chores(chart, into: &data)
                    if RewardsTold.tells(store) {
                        for (goal, name) in RewardsTold.newlyReached(chart) { RewardsTold.notify(goal, name: name, revision: store.status?.accessRevision) }
                    }
                } else { complete = false }
            }
            if store.listsEnabled && visible.contains("groceries") {
                if let list = try? await store.read({ try await $0.familyList(nil) }) {
                    data.lists = [ScreenReading.list(list)]
                } else { complete = false }
            }
            guard !Task.isCancelled, stamp == readStamp else { return }
            personal = data
        }
        guard !Task.isCancelled, stamp == readStamp else { return }
        loadFailed = false
        board = layout
        loadedStamp = complete ? stamp : nil
    }

    @ViewBuilder
    private func welcomeOrOffer(wide: Bool) -> some View {
        let _ = offersTick
        let started = SetupLocal.started(store)
        if model.loaded, store.status?.familyScreen != true, SetupLocal.withinWeek(started: started, today: today) {
            let active = model.devices.filter { $0.removedAt == nil }
            let people = SetupLocal.people(store)
            let missing = people.filter { person in
                person.kind == "adult" && person.id != store.me && !active.contains { $0.person == person.id }
            }
            let add = active.count <= 1 && store.me != nil
            let connect = model.calendars.isEmpty && !store.calendars.nothingToConnect && (missing.isEmpty || !add)
            if today == started || add || connect || !missing.isEmpty {
                let faces = people + store.lists.animals
                let firstEntry = today == started && model.items.isEmpty && model.todos.isEmpty && model.calendars.isEmpty
                WrapLayout(spacing: 10) {
                    HStack(spacing: -5) {
                        ForEach(faces.prefix(wide ? 8 : 5)) { person in
                            PictureView(picture: person.picture, name: person.name, id: person.id, size: .row)
                                .padding(2).overlay(Circle().stroke(Palette.person(person.colour), lineWidth: 2))
                        }
                    }.accessibilityElement(children: .ignore)
                        .accessibilityLabel(ListFormatter.localizedString(byJoining: faces.map(\.name)))
                    Text(firstEntry ? "What’s coming up first?" : SetupLocal.greeting(store.household?.name))
                        .hfText(.lead).accessibilityAddTraits(.isHeader)
                    if firstEntry {
                        Button("Add an event") { router.present(.newEvent(day: nil)) }
                            .buttonStyle(.borderedProminent).buttonBorderShape(.capsule)
                            .tint(Palette.sun).foregroundStyle(Palette.fixedInk).frame(minHeight: 44)
                        Button("Add a to-do") { router.present(.newTodo(beforeEvent: nil)) }.borderedCapsule()
                    } else if let other = missing.first {
                        Button(missing.count == 1 ? "Invite \(other.name)" : "Invite family") {
                            inviteTarget = missing.count == 1 ? other.id : nil
                            inviting = true
                        }.borderedCapsule()
                    }
                    if add && !firstEntry {
                        Button("Add another device") { inviteTarget = store.me; inviting = true }.borderedCapsule()
                    }
                    if connect && !firstEntry {
                        Button("Connect calendars") { router.present(.calendars) }.borderedCapsule()
                    }
                    Button("Not now") {
                        SetupLocal.dismiss()
                        for id in ["calendar-access", "calendars", "invite"] {
                            UserDefaults.standard.set(OfferHiding.until(swipedOn: today).description, forKey: "today.offer.\(id)")
                        }
                        offersTick += 1
                    }.foregroundStyle(Palette.ink2).frame(minHeight: Space.tapTarget)
                }
                .padding(12).frame(maxWidth: .infinity, alignment: .leading).bentoSurface(radius: 18)
            }
        } else if let offer = currentOffer(today) {
            offerBar(offer, wide: wide)
        }
    }

    private func offerBar(_ offer: Offer, wide: Bool) -> some View {
        let stacked = typeSize >= .xxLarge
        let layout = stacked ? AnyLayout(VStackLayout(alignment: .leading, spacing: 6)) : AnyLayout(HStackLayout(spacing: 8))
        return layout {
            if wide && !stacked {
                Image(systemName: offer.id == "invite" ? "person.badge.plus" : "calendar")
                    .frame(width: 32, height: 32).background(Palette.sunPale, in: Circle())
            }
            Text(offer.text).font(.today(15, bold: true))
                .fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: 6) {
                Button {
                    UserDefaults.standard.set(OfferHiding.until(swipedOn: today).description, forKey: "today.offer.\(offer.id)")
                    offersTick += 1
                } label: {
                    if wide && !stacked { Text("Not now") }
                    else { Image(systemName: "xmark").frame(width: 44, height: 44).contentShape(Rectangle()) }
                }.accessibilityLabel("Not now").foregroundStyle(Palette.ink2)
                Button(offer.button, action: offer.action).borderedCapsule()
            }.fixedSize(horizontal: !stacked, vertical: true)
        }
        .font(.today(14)).padding(.horizontal, 12).padding(.vertical, 5).bentoSurface(radius: 14)
    }

    private struct Offer: Identifiable {
        let id: String
        let text: String
        let button: String
        let action: () -> Void
    }

    /// Show one offer at a time, calendars before invitations. Not now hides it for a week.
    private func currentOffer(_ today: Day) -> Offer? {
        let _ = offersTick
        let _ = store.revision
        guard !store.cannotChange, model.loaded else { return nil }
        var list: [Offer] = []
        let access = store.calendars.access
        if access == .denied || access == .addOnly {
            list.append(Offer(id: "calendar-access", text: "Homefellow can't see your calendars", button: "Open Settings") {
                if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
            })
        } else if !store.calendars.nothingToConnect {
            list.append(Offer(id: "calendars", text: "Connect your calendars", button: "Connect") { router.present(.calendars) })
        }
        let withPhones = Set(model.devices.filter { $0.removedAt == nil }.compactMap(\.person))
        let others = store.grownUps.filter { $0.id != store.me && !withPhones.contains($0.id) }
        if !others.isEmpty, !store.isChildsDevice {
            let text = others.count == 1 ? "Invite \(others[0].name)" : "Invite someone"
            list.append(Offer(id: "invite", text: text, button: "Invite") { router.present(.invite) })
        }
        return list.first { !OfferHiding.hidden(until: UserDefaults.standard.string(forKey: "today.offer.\($0.id)").flatMap(Day.init), today: today) }
    }

}

/// The Home board still uses these margins and panels.
enum TodayBoardLayout {
    static func margin(tier: WidthTier) -> CGFloat { tier == .wide ? Space.xl : Space.l }
    static let panelRadius: CGFloat = 20
}

/// A board's panel: paper on the sheet, 20 pt corners, no shadow, its heading with a link at the trailing end.
struct BoardPanel<Content: View>: View {
    let title: String
    var link: String?
    var action: () -> Void = {}
    @ViewBuilder let content: () -> Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline) {
                Text(title).hfText(.heading).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                Spacer(minLength: Space.xs)
                if let link {
                    Button(action: action) {
                        HStack(spacing: Space.xxs) {
                            Text(link).hfText(.body)
                            Image(systemName: "chevron.right").font(.caption.weight(.semibold))
                        }
                        .foregroundStyle(Palette.ink2)
                        .frame(minHeight: Space.tapTarget)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.padRow)
                }
            }
            content()
        }
        // As much room over the heading as under the last row: every panel's heading on one line across the board.
        .padding(.horizontal, Space.m + Space.xxs)
        .padding(.top, Space.xs)
        .padding(.bottom, Space.s)
        // As tall as what it holds, never stretched to meet a neighbour's foot.
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .background(Palette.paper, in: RoundedRectangle(cornerRadius: TodayBoardLayout.panelRadius, style: .continuous))
    }
}
