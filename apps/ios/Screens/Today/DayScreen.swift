import SwiftUI

// docs/app.md section 9, "A day": pushed from a long press on the week strip, a day in Week, or a second tap in Month.
// The title "Thursday, November 26" (inline, system font), the all-day events, that day's to-dos, then the hours
// from 6 am to midnight, scrolled to the first event; on today to it too while it and now both fit on the screen,
// else to an hour before now (DayOpening). Each timed event is a block at its
// time, tinted 14% with its calendar's colour, the 3 pt rule on its leading edge, its title and time; overlapping
// ones sit side by side; today has a thin ink line at the current time. Swiping left and right moves a day; `+`
// adds to this day. Empty: "Nothing on Thursday." and Add to Thursday (sun).

struct DayScreen: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.widthTier) private var tier
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var day: Day
    @State private var holding = DoneHolding()
    @State private var asList = false
    @State private var newTodo: DayPick?
    @ScaledMetric(relativeTo: .body) private var hourHeight: CGFloat = 56
    /// The hours' scroll view's height, for the hours it shows at once.
    @State private var hoursHeight: CGFloat = 0
    private var model: TodayModel { .shared }

    init(day: Day) { _day = State(initialValue: day) }

    var body: some View {
        let today = store.today
        let all = model.on(day)
        let top = all.filter { AgendaPlacing.isTopOfDay($0, on: day) }
        let timed = all.filter { !AgendaPlacing.isTopOfDay($0, on: day) }
        let todos = (model.todosOnDay[day] ?? []).sorted { $0.title < $1.title }
        let shownTodos = holding.list(todos, key: "day")
        GeometryReader { container in
            HStack(spacing: Space.m) {
                VStack(alignment: .leading, spacing: 0) {
                    if all.isEmpty && shownTodos.isEmpty && model.loaded {
                        ScrollView {
                            VStack(alignment: .leading, spacing: Space.l) {
                                EmptyLine(text: "Nothing on \(TodayWords.weekday(day)).")
                                if !store.cannotChange {
                                    Button("Add to \(TodayWords.ownDayName(day, today: today))") {
                                        router.present(.newEvent(day: day))
                                    }.buttonStyle(.main)
                                }
                            }
                            .padding(.vertical, Space.l)
                            .sideMargins()
                            .frame(maxWidth: .infinity, alignment: .topLeading)
                        }
                        .scrollBounceBehavior(.basedOnSize)
                        .contentShape(Rectangle())
                    } else if typeSize.isAccessibilitySize || asList {
                        ScrollView {
                            VStack(alignment: .leading, spacing: 0) {
                                PersonalHeading(title: TodayWords.longDay(day), small: true).padding(.bottom, Space.s)
                                ForEach(top) { item in agendaEntry(item) }
                                ForEach(shownTodos) { todo in
                                    DayTodoRow(todo: todo, holding: holding, shown: todos)
                                    Hairline()
                                }
                                ForEach(timed) { item in agendaEntry(item) }
                            }
                            .sideMargins()
                            .padding(.vertical, Space.m)
                        }
                        .id(day)
                    } else {
                        // The all-day events and the day's to-dos stay in view above the hours; only the hours scroll
                        // (and these too, when there are more than a third of the screen holds).
                        if !top.isEmpty || !shownTodos.isEmpty {
                            PinnedTop(maxHeight: container.size.height * 0.38) {
                                VStack(alignment: .leading, spacing: 0) {
                                    ForEach(top) { item in agendaEntry(item) }
                                    ForEach(shownTodos) { t in
                                        DayTodoRow(todo: t, holding: holding, shown: todos)
                                        Hairline()
                                    }
                                }
                                .sideMargins()
                            }
                        }
                        ScrollViewReader { proxy in
                            ScrollView {
                                Timeline(day: day, today: today, items: timed, hourHeight: hourHeight, open: open)
                                    .padding(.bottom, Space.xxl)
                            }
                            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { hoursHeight = $0 }
                            .task(id: "\(day)|\(model.loaded)|\(DayOpening.inSight(hoursHeight, hourHeight: hourHeight))") {
                                // The first event; on today it too while now stays in sight (DayOpening).
                                try? await Task.sleep(for: .milliseconds(80))
                                guard !Task.isCancelled else { return }
                                proxy.scrollTo(HourAnchor(hour: timedStart(today: today, timed: timed)), anchor: .top)
                            }
                        }
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .bentoSurface()
                if container.size.width >= 940 && !typeSize.isAccessibilitySize {
                    CalendarComingUp(day: day).frame(width: 330)
                }
            }
            .padding(.horizontal, container.size.width >= 620 ? Space.m : Space.xs)
            .padding(.vertical, Space.xs)
        }
        .contentMargins(.horizontal, 0, for: .scrollContent)
        .sideways(move)
        .background(Palette.paper.ignoresSafeArea())
        .toolbarBackground(Palette.paper, for: .navigationBar)
        .task(id: "\(store.revision)|\(store.today)") { await model.load(store) }
        .task(id: "\(day)|\(model.indexGeneration)") {
            guard model.loaded else { return }
            _ = await model.items(from: day, through: day.adding(days: 6), store: store)
        }
        .navigationTitle(tier == .compact ? TodayWords.compactDay(day) : TodayWords.longDay(day))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    if !typeSize.isAccessibilitySize {
                        Button(asList ? "Show hours" : "Show as list", systemImage: asList ? "clock" : "list.bullet") { asList.toggle() }
                    }
                    Button("Previous day", systemImage: "chevron.left") { move(-1) }
                        .keyboardShortcut(.leftArrow, modifiers: .command)
                    Button("Next day", systemImage: "chevron.right") { move(1) }
                        .keyboardShortcut(.rightArrow, modifiers: .command)
                } label: {
                    Image(systemName: "calendar")
                }.accessibilityLabel("Day options")
            }
            if !store.cannotChange {
                ToolbarItem(placement: .topBarTrailing) {
                    Menu {
                        Button("New event", systemImage: "calendar.badge.plus") { router.present(.newEvent(day: day)) }
                        Button("New to-do", systemImage: "checklist") { newTodo = DayPick(day: day) }
                    } label: {
                        Image(systemName: "plus").accessibilityLabel("Add to \(TodayWords.weekday(day))")
                    }
                }
            }
        }
        .sheet(item: $newTodo) { r in NewTodoSheet(beforeEvent: nil, day: r.day) }
        .accessibilityAction(named: "Next day") { move(1) }
        .accessibilityAction(named: "Previous day") { move(-1) }
    }

    private func agendaEntry(_ item: AgendaItem) -> some View {
        VStack(spacing: 0) {
            Button { open(item) } label: {
                AgendaEventRow(item: item, day: day, showsNotes: true, words: EventWords(item, day: day, store: store))
            }.buttonStyle(.padRow)
            Hairline()
        }
    }

    /// The hour to scroll to (DayOpening), from the day's timed events and, on today, now.
    private func timedStart(today: Day, timed: [AgendaItem]) -> Int {
        let spans = timed.compactMap { AgendaPlacing.minutes($0, on: day) }
        let now = WallTime(.now, in: store.zone)
        return DayOpening.startHour(spans: spans.map { ($0.start, $0.end) },
                                    nowMinutes: day == today ? now.hour * 60 + now.minute : nil,
                                    inSight: DayOpening.inSight(hoursHeight, hourHeight: hourHeight))
    }

    private func open(_ item: AgendaItem) { router.present(.event(item.event, occurrence: item.occurrence)) }

    private func move(_ n: Int) {
        Haptics.selection()
        withAnimation(Motion.or(Motion.rowFades, reduce: reduceMotion)) { day = day.adding(days: n) }
    }
}

/// A to-do on a day's page: the row with its check and long press (a page has no swipe actions).
private struct DayTodoRow: View {
    let todo: DueTodo
    let holding: DoneHolding
    let shown: [DueTodo]
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var confirmStop = false
    private var model: TodayModel { .shared }

    var body: some View {
        let struck = holding.isHeld(todo.id)
        Button { router.present(.todo(todo.id)) } label: {
            TodoRow(title: todo.title, line: model.line(todo, today: store.today), who: store.face(todo.who), done: struck,
                    onCheck: store.cannotChange ? nil : { done(by: nil) })
                // Every line of the title shows, at any text size.
                .fixedSize(horizontal: false, vertical: true)
        }
        .buttonStyle(.padRow)
            .contextMenu {
                if !store.cannotChange {
                    Button("Done", systemImage: "checkmark") { done(by: nil) }
                    DoneByMenu { done(by: $0) }
                    if todo.repeats { Button("Skip this time", systemImage: "arrow.uturn.forward") { Task { await model.skip(todo, store: store, router: router) } } }
                    Button("Not needed", systemImage: "xmark") {
                        if todo.repeats { confirmStop = true } else { Task { await model.notNeeded(todo, store: store, router: router) } }
                    }
                    Button("Edit", systemImage: "pencil") { router.present(.todo(todo.id)) }
                }
            }
            .confirmationDialog(StopWords.question(todo.title), isPresented: $confirmStop, titleVisibility: .visible) {
                Button("Stop it", role: .destructive) { Task { await model.notNeeded(todo, store: store, router: router) } }
                Button("Cancel", role: .cancel) {}
            }
    }

    private func done(by: RowID?) {
        holding.done(todo, in: shown, key: "day", reduceMotion: reduceMotion) { await model.done(todo, by: by, store: store, router: router) }
    }
}

struct HourAnchor: Hashable { let hour: Int }

/// The hour a day opens on (docs/app.md 9, and the Mac's own rule): its first event; on today that first event too
/// while it and now both fit in sight (Wednesday's 9 am Dentist seen at 3:50 pm), so nothing earlier is hidden
/// above; else an hour before now, moved up to take in whole an event still on (or ending just over) then, so no
/// block shows as a sliver at the top.
enum DayOpening {
    /// `spans` are (start, end) minutes from midnight; `nowMinutes` only when the day is today.
    static func startHour(spans: [(start: Int, end: Int)], nowMinutes: Int?, inSight: Int = 8) -> Int {
        let first = spans.map { max(0, $0.start / 60) }.min()
        guard let nowMinutes else { return first ?? Timeline.firstHour }
        let nowHour = nowMinutes / 60
        if let first, first < nowHour, nowHour + 1 - first <= inSight { return first }
        var hour = max(0, nowHour - 1)
        while let earlier = spans.filter({ $0.end > hour * 60 - 20 && $0.start < hour * 60 }).map({ $0.start / 60 }).min(),
              earlier < hour {
            hour = max(0, earlier)
        }
        return hour
    }

    /// The whole hours a scroll view `height` tall shows (8 before it's measured).
    static func inSight(_ height: CGFloat, hourHeight: CGFloat) -> Int {
        height > 0 && hourHeight > 0 ? max(1, Int(height / hourHeight)) : 8
    }
}

/// What sits above a day's hours: as tall as it needs, up to `maxHeight`, scrolling itself beyond that.
private struct PinnedTop<Content: View>: View {
    let maxHeight: CGFloat
    @ViewBuilder var content: Content
    @State private var height: CGFloat = 0

    var body: some View {
        // The content measures itself inside the scroll view; the frame is that, up to `maxHeight`.
        ScrollView {
            content.onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(height: min(height, max(0, maxHeight)))
        .overlay(alignment: .bottom) { Hairline() }
    }
}

/// A day chosen to add a to-do on, for a local sheet.
struct DayPick: Identifiable, Hashable { let day: Day; var id: Day { day } }

/// The hours of a day, from 6 am (earlier if something starts earlier) to midnight, with each timed event as a block.
struct Timeline: View {
    let day: Day
    let today: Day
    let items: [AgendaItem]
    let hourHeight: CGFloat
    let open: (AgendaItem) -> Void
    @Environment(HomeStore.self) private var store
    static let firstHour = 6
    /// Wide enough for "11 pm" at the text size in use.
    @ScaledMetric(relativeTo: .footnote) private var labelWidth: CGFloat = 52

    var body: some View {
        let spans = items.compactMap { item in AgendaPlacing.minutes(item, on: day).map { (item: item, start: $0.start, end: $0.end) } }
        let earliest = min(Self.firstHour, spans.map { $0.start / 60 }.min() ?? Self.firstHour)
        let first = day == today ? min(earliest, WallTime(.now, in: store.zone).hour) : earliest
        let height = CGFloat(24 - first) * hourHeight
        ZStack(alignment: .topLeading) {
            // The hours.
            VStack(spacing: 0) {
                ForEach(first..<24, id: \.self) { h in
                    HStack(alignment: .top, spacing: Space.xs) {
                        Text(TodayWords.clock(WallTime(day: day, hour: h, minute: 0)!, inRange: true))
                            .hfText(.small).foregroundStyle(Palette.ink2).tabularFigures()
                            .lineLimit(1)
                            .minimumScaleFactor(0.6)
                            .frame(width: labelWidth, alignment: .trailing)
                            .offset(y: -8)
                        Hairline().frame(maxWidth: .infinity)
                    }
                    // Include the space above the rule in each scroll target so the first label is visible.
                    .padding(.top, Space.m)
                    .frame(height: hourHeight, alignment: .top)
                    .id(HourAnchor(hour: h))
                    .accessibilityHidden(true)
                }
            }
            CalendarBlocks(day: day, today: today, items: items, first: first, hourHeight: hourHeight, open: open)
                .padding(.leading, labelWidth + Space.xs)
                .padding(.top, Space.m)
        }
        .frame(height: height + Space.m, alignment: .top)
        .sideMargins()
    }
}

/// Day and Week use the same positioning, overlap calculation and live minute indicator.
struct CalendarBlocks: View {
    let day: Day
    let today: Day
    let items: [AgendaItem]
    let first: Int
    let hourHeight: CGFloat
    let open: (AgendaItem) -> Void
    @Environment(HomeStore.self) private var store

    var body: some View {
        let spans = items.compactMap { item in AgendaPlacing.minutes(item, on: day).map { (item: item, start: $0.start, end: $0.end) } }
        let columns = AgendaPlacing.columns(spans.map { ($0.item.id, $0.start, $0.end) })
        GeometryReader { geo in
            ForEach(spans, id: \.item.id) { s in
                let c = columns[s.item.id] ?? (column: 0, of: 1)
                let width = geo.size.width / CGFloat(c.of)
                let height = max(16, CGFloat(s.end - s.start) / 60 * hourHeight - 2)
                Button { open(s.item) } label: {
                    Block(item: s.item, compact: width < 126 || height < 42)
                        .frame(width: max(0, width - 2), height: height)
                }
                .buttonStyle(.padRow)
                .accessibilityLabel("\(TodayWords.title(s.item)), \(TodayWords.when(s.item))")
                .offset(x: CGFloat(c.column) * width + 1, y: CGFloat(s.start - first * 60) / 60 * hourHeight)
            }
            if day == today {
                TimelineView(.everyMinute) { context in
                    let now = WallTime(context.date, in: store.zone)
                    let minutes = now.hour * 60 + now.minute
                    if minutes >= first * 60 {
                        Rectangle().fill(Color(hex: 0xE95B39)).frame(height: 1.5)
                            .overlay(alignment: .leading) {
                                Circle().fill(Color(hex: 0xCB4329)).frame(width: 7, height: 7)
                            }
                            .offset(y: CGFloat(minutes - first * 60) / 60 * hourHeight)
                    }
                }
                .allowsHitTesting(false).accessibilityHidden(true)
            }
        }
    }
}

/// A timed event on a day's hours: tinted 14% with its person's colour, the rule on its leading edge, its title
/// and time.
private struct Block: View {
    let item: AgendaItem
    let compact: Bool

    var body: some View {
        let colours = AgendaEventRow.ruleColours(item)
        let tint = colours.first ?? Palette.ink3
        HStack(alignment: .top, spacing: compact ? 3 : Space.xs) {
            PersonRule(colours: colours)
            VStack(alignment: .leading, spacing: 0) {
                Text(TodayWords.title(item)).hfText(.small).foregroundStyle(Palette.ink)
                if !compact { Text(TodayWords.time(item)).hfText(.small).foregroundStyle(Palette.ink2) }
                if !compact, !item.isBusyOnly, let first = item.calendarNotes?.split(whereSeparator: \.isNewline).first {
                    Text(String(first)).hfText(.small).foregroundStyle(Palette.ink2).lineLimit(1)
                }
            }
            .padding(.vertical, 2)
            Spacer(minLength: 0)
        }
        .background(item.isHomefellows ? Palette.sunPale : tint.opacity(0.14), in: RoundedRectangle(cornerRadius: 6))
        .clipShape(RoundedRectangle(cornerRadius: 6))
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
    }
}
