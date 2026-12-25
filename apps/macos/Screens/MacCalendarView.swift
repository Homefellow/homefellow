import SwiftUI

// The Calendar place on a Mac (docs/app.md sections 8 and 9, "On a Mac": a place of its own beside Today): a day, the
// week and the month, with the iPhone's rules and words. Week: seven columns, each headed "Tue 24" (today's date in
// an ink circle), its events as short lines ("9 am Dentist", "Until 12:30 am") with the rule in the colours of the
// people they're for, and its to-dos with a small dot; a click on a day's heading opens the day. Month: "November
// 2026", the grid of days, a day always chosen (today in this month, else the 1st), its events and to-dos beside the
// grid with Add to Thursday; clicking the chosen day again opens it. Day (the iPhone's day page): "Thursday, November
// 26", the all-day events and that day's to-dos above the hours, then the hours from 6 am to midnight with each timed
// event a block tinted with its first person's colour, side by side when they overlap, a line at now on today;
// "Nothing on Thursday." with Add to Thursday when empty. The arrows (and ⌘← ⌘→) move a day, week or month, where the
// iPhone swipes; "This week" comes back once moved. `+` adds an event or a to-do on the day in view.

struct MacCalendarView: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    @State private var monthChosen: Day?
    /// The month grid's width as drawn, which decides whether its cells can hold titles (MacMonthCell.showsTitles).
    @State private var monthGridWidth: CGFloat?
    /// The week's hours' height as drawn, for how many are in sight.
    @State private var weekHoursHeight: CGFloat = 0
    @State private var holding = MacDoneHolding()
    @State private var query = ""
    private var model: TodayModel { .shared }

    private var mode: MacCalendarMode { router.calendarMode }
    /// The day the view is on.
    private var anchor: Day { router.calendarDay ?? store.today }
    private var weekStarts: String? { model.weekStarts ?? store.household?.weekStarts }
    private var weekStart: Day { TodayDays.weekStart(of: anchor, weekStarts: weekStarts) }
    private var weekDays: [Day] { (0..<7).map { weekStart.adding(days: $0) } }
    private var monthFirst: Day { Day(year: anchor.year, month: anchor.month, day: 1) ?? anchor }

    /// The day New event opens on: the day in view, the same weekday of a week paged to, a month's chosen day.
    private var addDay: Day {
        switch mode {
        case .day: anchor
        case .week: weekDays.contains(store.today) ? store.today : anchor
        case .month: chosenInMonth
        }
    }

    private var chosenInMonth: Day {
        if let monthChosen, monthChosen.month == anchor.month, monthChosen.year == anchor.year { return monthChosen }
        return (anchor.year, anchor.month) == (store.today.year, store.today.month) ? store.today : monthFirst
    }

    var body: some View {
        VStack(alignment: .leading, spacing: MacPage.gutter) {
            calendarHeader

            Group {
                switch mode {
                case .day:
                    // The day's hours, and in a place wide enough for both a card beside them with the days after.
                    dayView
                case .week:
                    weekGrid
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .macCard(clips: true)
                case .month:
                    // The month and the chosen day's agenda: two cards side by side, as a list and what's chosen in it.
                    monthView
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .macPage(sidebarShown: router.sidebarShown)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(MacPalette.paper)
        .ignoresSafeArea(.container, edges: .top)
        .navigationTitle(title)
        .modifier(MacHidesToolbarTitle(hidden: true))
        .task(id: "\(store.revision)|\(store.today)") { await model.load(store) }
        .task(id: "\(mode.rawValue)|\(anchor)") { await loadRange() }
    }

    /// The place's header: what's in view in Gloock, back and forward with "This week" between them beside it, then
    /// Day, Week and Month and the sun's + at the trailing end.
    private var calendarHeader: some View {
        MacPageHeader(title, subtitle: summary) {
            HStack(spacing: 0) {
                Button { move(-1) } label: {
                    Image(systemName: "chevron.left")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(MacPalette.ink)
                        .frame(width: 28, height: 26)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.macTileHover(.capsule))
                .keyboardShortcut(.leftArrow, modifiers: .command)
                .help("Previous \(mode.rawValue.lowercased())")
                .accessibilityLabel("Previous \(mode.rawValue.lowercased())")

                Button(backToToday ?? MacCalendarView.todayWord(mode)) {
                    router.calendarDay = store.today
                    monthChosen = nil
                }
                .buttonStyle(MacCalendarTodayStyle())
                .disabled(backToToday == nil)
                .keyboardShortcut("t", modifiers: .command)
                .help("Back to today (⌘T)")

                Button { move(1) } label: {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(MacPalette.ink)
                        .frame(width: 28, height: 26)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.macTileHover(.capsule))
                .keyboardShortcut(.rightArrow, modifiers: .command)
                .help("Next \(mode.rawValue.lowercased())")
                .accessibilityLabel("Next \(mode.rawValue.lowercased())")
            }
            .padding(.horizontal, 3)
            .frame(height: MacHeaderControl.height)
            .background(Capsule(style: .continuous).fill(MacPalette.row))
            .overlay(Capsule(style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1))
            .fixedSize()
        } trailing: {
            MacSegmented(options: MacCalendarMode.allCases.map { (value: $0, label: $0.rawValue) },
                         selection: $router.calendarMode, name: "View")

            if !store.cannotChange {
                Menu {
                    Button("New event") { router.activeSheet = .newEvent(addDay) }
                    Button("New to-do") { router.activeSheet = .newTodoOn(addDay) }
                } label: {
                    Label("Add to \(TodayWords.weekday(addDay))", systemImage: "plus")
                }
                .menuStyle(.button)
                .buttonStyle(.macHeaderSunSymbol)
                .menuIndicator(.hidden)
                .fixedSize()
                .help("Add to \(TodayWords.ownDayName(addDay, today: store.today))")
                .accessibilityLabel("Add to \(TodayWords.weekday(addDay))")
            }
        }
    }

    // MARK: The bar

    /// The days in view: the day, the week's seven, or the month's own.
    private var daysInView: [Day] {
        switch mode {
        case .day: [anchor]
        case .week: weekDays
        case .month: (0..<TodayDays.daysIn(year: anchor.year, month: anchor.month)).map { monthFirst.adding(days: $0) }
        }
    }

    /// The line under the title: what's in view, counted ("5 events · 2 to-dos"). With it the title stands where
    /// every place's does, over one line, and the header's controls stay on the centre line of the two. Blank (its
    /// room kept) until the first read lands.
    private var summary: String {
        guard model.loaded else { return " " }
        var events = Set<String>(), todos = Set<RowID>()
        for d in daysInView {
            for item in model.on(d) { events.insert("\(item.event)|\(item.occurrence ?? "")") }
            for t in model.todosOnDay[d] ?? [] { todos.insert(t.id) }
        }
        return MacCalendarSummary.line(events: events.count, todos: todos.count)
    }

    private var title: String {
        switch mode {
        case .day: TodayWords.longDay(anchor)
        case .week: TodayWords.weekTitle(first: weekDays[0], last: weekDays[6])
        case .month: TodayWords.monthTitle(year: anchor.year, month: anchor.month)
        }
    }

    /// The words of the back-to-today button while it waits (the view is already on today).
    static func todayWord(_ mode: MacCalendarMode) -> String {
        switch mode {
        case .day: "Today"
        case .week: "This week"
        case .month: "This month"
        }
    }

    /// "This week" (or "Today", "This month") once the view has moved off today; nil while it's on today.
    private var backToToday: String? {
        let today = store.today
        switch mode {
        case .day: return anchor == today ? nil : "Today"
        case .week: return weekDays.contains(today) ? nil : "This week"
        case .month: return (anchor.year, anchor.month) == (today.year, today.month) ? nil : "This month"
        }
    }

    /// The toolbar: back and forward and "This week" at the leading edge, Day, Week and
    /// Month in the centre (below Large one pop-up beside +), + at the trailing edge. The title is the window's.
    @ToolbarContentBuilder
    private var toolbar: some ToolbarContent {
        // ‹ Today › at the leading edge (as Calendar's), Day, Week and Month in the centre, search and + trailing.
        ToolbarItemGroup(placement: .navigation) {
            Button { move(-1) } label: { Image(systemName: "chevron.left") }
                .keyboardShortcut(.leftArrow, modifiers: .command)
                .help("Previous \(mode.rawValue.lowercased())")
                .accessibilityLabel("Previous \(mode.rawValue.lowercased())")
            // "This week" is always there (On a Mac), waiting while the view is already on now; the title's room
            // comes from Day, Week and Month folding into one pop-up below Large.
            Button(backToToday ?? MacCalendarView.todayWord(mode)) { router.calendarDay = store.today; monthChosen = nil }
                .disabled(backToToday == nil)
                .keyboardShortcut("t", modifiers: .command)
                .help("Back to today (⌘T)")
            Button { move(1) } label: { Image(systemName: "chevron.right") }
                .keyboardShortcut(.rightArrow, modifiers: .command)
                .help("Next \(mode.rawValue.lowercased())")
                .accessibilityLabel("Next \(mode.rawValue.lowercased())")
        }
        // Day, Week and Month as a segmented control in the centre at Large; below it folded into one pop-up beside +
        // ("Week ⌄"), as a Mac does with a full toolbar, so the window's title ("November 29 – December 5") has the
        // room between the arrows and it and is never cut short, down to the window's narrowest (720).
        switch MacCalendarView.modeControl(router.tier) {
        case .segmented: ToolbarItem(placement: .principal) { modePicker }
        case .popUp: ToolbarItem(placement: .primaryAction) { modePopUp }
        }
        ToolbarItemGroup(placement: .primaryAction) {
            if !store.cannotChange {
                Menu {
                    Button("New event") { router.activeSheet = .newEvent(addDay) }
                    Button("New to-do") { router.activeSheet = .newTodoOn(addDay) }
                } label: { Image(systemName: "plus") }
                    .menuIndicator(.hidden).tint(.primary)
                    .help("Add to \(TodayWords.ownDayName(addDay, today: store.today))")
                    .accessibilityLabel("Add to \(TodayWords.weekday(addDay))")
            }
        }
    }

    /// How Day, Week and Month sit in the toolbar: side by side at Large, one pop-up showing the view below it.
    enum ModeControl: Equatable { case segmented, popUp }

    static func modeControl(_ tier: MacWidthTier) -> ModeControl { tier == .large ? .segmented : .popUp }

    /// Day, Week and Month folded: the view in view ("Week") with the menu's arrow, its menu the three with a tick
    /// beside the one shown.
    private var modePopUp: some View {
        Menu {
            Picker("View", selection: $router.calendarMode) {
                ForEach(MacCalendarMode.allCases) { Text($0.rawValue).tag($0) }
            }
            .pickerStyle(.inline)
            .labelsHidden()
        } label: {
            Text(mode.rawValue)
        }
        .fixedSize()
        .help("Day, week or month")
        .accessibilityLabel("View, \(mode.rawValue)")
    }

    private var modePicker: some View {
        Picker("View", selection: $router.calendarMode) {
            ForEach(MacCalendarMode.allCases) { Text($0.rawValue).tag($0) }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .fixedSize()
    }

    private func move(_ n: Int) {
        switch mode {
        case .day: router.calendarDay = anchor.adding(days: n)
        case .week: router.calendarDay = anchor.adding(days: 7 * n)
        case .month:
            let next = TodayDays.month(anchor.year, anchor.month, adding: n)
            router.calendarDay = Day(year: next.year, month: next.month, day: 1)
            monthChosen = nil
        }
    }

    private func loadRange() async {
        switch mode {
        // A day, and the six after it for the card beside it.
        case .day: _ = await model.items(from: anchor, through: anchor.adding(days: MacDayColumn.days), store: store)
        case .week: _ = await model.items(from: weekDays[0], through: weekDays[6], store: store)
        case .month:
            let last = monthFirst.adding(days: TodayDays.daysIn(year: anchor.year, month: anchor.month) - 1)
            _ = await model.items(from: TodayDays.weekStart(of: monthFirst, weekStarts: weekStarts), through: last.adding(days: 7), store: store)
        }
    }

    // MARK: Week

    /// The week as Calendar draws it: the days across the top, then an all-day strip (all-day events and each
    /// day's to-dos), then the hours, each timed event a block tinted with its people's colour at its time, the line
    /// at now on today, scrolled to the morning.
    private var weekGrid: some View {
        let gutter = MacTimeline.labelWidth + MacSpace.xs
        return VStack(spacing: 0) {
            HStack(spacing: 0) {
                Color.clear.frame(width: gutter, height: 1)
                ForEach(weekDays, id: \.self) { day in
                    weekHeading(day)
                        .padding(.vertical, MacSpace.xs)
                        .frame(maxHeight: .infinity)
                        .background { MacDayWash(day: day, today: store.today) }
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            MacHairline()
            let tops = weekDays.map { d in (model.on(d).filter { AgendaPlacing.isTopOfDay($0, on: d) }, model.todosOnDay[d] ?? []) }
            if tops.contains(where: { !$0.0.isEmpty || !$0.1.isEmpty }) {
                HStack(alignment: .top, spacing: 0) {
                    Text("All day").macText(.small).foregroundStyle(MacPalette.ink2)
                        .frame(width: MacTimeline.labelWidth, alignment: .trailing)
                        .padding(.trailing, MacSpace.xs)
                        .padding(.top, 4)
                    ForEach(Array(weekDays.enumerated()), id: \.element) { i, day in
                        VStack(alignment: .leading, spacing: 3) {
                            ForEach(tops[i].0) { item in weekAllDay(item, day: day) }
                            ForEach(tops[i].1) { t in weekTodo(t) }
                        }
                        .padding(.horizontal, 3)
                        .padding(.vertical, MacSpace.xxs)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                        .background { MacDayWash(day: day, today: store.today) }
                        .overlay(alignment: .leading) { MacVerticalHairline() }
                    }
                }
                .fixedSize(horizontal: false, vertical: true)
                MacHairline()
            }
            ScrollViewReader { proxy in
                ScrollView {
                    MacWeekTimeline(days: weekDays, today: store.today, hourHeight: MacDayView.hourHeight, store: store, router: router)
                        .padding(.bottom, MacSpace.xl)
                }
                // The hours run clean to the window's edge, as Calendar's: no scroller beside Saturday.
                .scrollIndicators(.never)
                // Opens on its hour in its first frame, never at midnight first (MacScrollsToHour).
                .modifier(MacScrollsToHour(proxy: proxy, key: "\(weekStart)|\(model.loaded)", height: $weekHoursHeight) { weekStartHour(inSight: $0) })
            }
        }
    }

    /// The week opens on the morning, or this week on its first event while now stays in sight, else an hour before
    /// now, moved up to take in whole a block that would otherwise peek in as a sliver at the top (as the day's).
    private func weekStartHour(inSight height: CGFloat) -> Int {
        guard weekDays.contains(store.today) else { return 8 }
        let spans = weekDays.flatMap { d in
            model.on(d).filter { !AgendaPlacing.isTopOfDay($0, on: d) }.compactMap { AgendaPlacing.minutes($0, on: d) }
        }
        let now = WallTime(.now, in: store.zone)
        return MacDayView.startHour(spans: spans, nowMinutes: now.hour * 60 + now.minute, inSight: MacDayView.hoursInSight(height),
                                    latest: MacHourAnchors.latest(first: 0, bottom: MacSpace.xl, viewport: height, row: MacDayView.hourHeight))
    }

    private func weekHeading(_ day: Day) -> some View {
        let isToday = day == store.today
        let weatherDay = router.forecast?.forecast(for: day)
        return Button { router.openDay(day) } label: {
            VStack(spacing: 3) {
                HStack(spacing: 6) {
                    Text(TodayWords.shortDay(day).split(separator: " ").first.map(String.init) ?? "")
                        .macText(.item).foregroundStyle(isToday ? MacPalette.ink : MacPalette.ink2)
                    Text("\(day.day)")
                        .font(.custom("Onest-SemiBold", size: 13)).monospacedDigit()
                        .foregroundStyle(isToday ? MacPalette.sheet : MacPalette.ink)
                        .frame(minWidth: 24, minHeight: 24)
                        .background(Circle().fill(isToday ? MacPalette.ink : .clear))
                }
                if let weatherDay {
                    MacWeatherDayChip(day: weatherDay)
                }
            }
            .frame(maxWidth: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover(bleed: -MacSpace.xxs, vertical: MacSpace.xxs, radius: 8))
        .help("Open \(TodayWords.longDay(day))")
        .contextMenu { dayMenu(day) }
    }

    /// An all-day event in the week's strip: a small block tinted with its people's colour.
    private func weekAllDay(_ item: AgendaItem, day: Day) -> some View {
        let tint = MacPersonRule.colours(for: item, in: store).first ?? MacPalette.ink3
        return Button { router.openEvent(item.event, occurrence: item.occurrence) } label: {
            // A long title wraps (up to three lines) in a narrow week rather than being cut.
            Text(TodayWords.title(item))
                .macText(.small).foregroundStyle(MacPalette.ink).lineLimit(3)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.leading, 9).padding(.trailing, 5).padding(.vertical, 3)
                .frame(maxWidth: .infinity, minHeight: 22, alignment: .leading)
                // Its people's colour washed over the card's white, so today's own wash never muddies it.
                .background(item.isHomefellows ? MacPalette.sunPale : tint.opacity(MacEventTint.fill), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .background(MacPalette.row, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .overlay(alignment: .leading) { Rectangle().fill(item.isHomefellows ? MacPalette.gold : tint).frame(width: 3) }
                .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                .contentShape(Rectangle())
        }
        .buttonStyle(.macTileHover(.rounded(6)))
        .help(TodayWords.title(item))
    }

    /// A to-do on its day in the week's strip: its circle, then its title running on from it.
    private func weekTodo(_ t: DueTodo) -> some View {
        Button { router.openTodo(t.id) } label: {
            // The circle leads the first line as part of the words, so the title has the day's whole width under it:
            // whole in a narrow week ("Renew the Honda's registration" over four lines), no word broken mid-letter.
            Text("\(Text(Image(systemName: "circle")).font(.system(size: 8, weight: .medium)).foregroundStyle(MacPalette.ink2)) \(t.title)")
                .macText(.small).foregroundStyle(MacPalette.ink).lineLimit(4)
                .multilineTextAlignment(.leading)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, 6).padding(.vertical, 3)
                .frame(maxWidth: .infinity, minHeight: 22, alignment: .leading)
                // A pill of the events' shape beside them: the card's white with an edge, so events and to-dos read
                // as one strip and a to-do is never taken for an event.
                .background(MacPalette.row, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1))
                .contentShape(Rectangle())
        }
        .buttonStyle(.macTileHover(.rounded(6)))
        .help(t.title)
        .accessibilityLabel(t.title)
    }

    @ViewBuilder
    private func dayMenu(_ day: Day) -> some View {
        Button("Open \(TodayWords.weekday(day))") { router.openDay(day) }
        if !store.cannotChange {
            Divider()
            Button("New event on \(TodayWords.weekday(day))") { router.activeSheet = .newEvent(day) }
            Button("New to-do on \(TodayWords.weekday(day))") { router.activeSheet = .newTodoOn(day) }
        }
    }

    // MARK: Day

    /// A day: its hours on a card; and in a place wide enough for both, a card beside it with the days after (as the
    /// month has the chosen day beside its grid), so a wide window is the day and what's coming rather than one event
    /// drawn the window's width.
    private var dayView: some View {
        let following = MacMonthColumn.following(anchor, has: { !model.on($0).isEmpty || !(model.todosOnDay[$0] ?? []).isEmpty })
        // One time column for the whole card, wide enough that "4:30 to 5:15 pm" stays on one line; the card grows
        // by what that takes (as the month's does), so the titles and second lines keep their room.
        let timeWidth = MacAgendaEventRow.timeColumn(fitting: following.flatMap { day in model.on(day).map(TodayWords.column) })
        let column = MacDayColumn.width + timeWidth - MacAgendaEventRow.timeColumn
        return GeometryReader { geo in
            HStack(alignment: .top, spacing: MacPage.gutter) {
                MacDayView(day: anchor, store: store, router: router, holding: holding)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .macCard(clips: true)
                if MacDayColumn.shows(width: geo.size.width) {
                    ScrollView {
                        daysAfter(following, timeWidth: timeWidth)
                            .padding(.horizontal, MacCard.roomy)
                            .padding(.vertical, MacCard.padding)
                    }
                    .frame(width: column)
                    .frame(maxHeight: .infinity)
                    .macCard(clips: true)
                }
            }
        }
    }

    /// The days after the one in view that have something on, each under its own heading (a click opens that day);
    /// with nothing on in any of them, one quiet line.
    private func daysAfter(_ following: [Day], timeWidth: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(MacDayColumn.heading).macText(.lead).foregroundStyle(MacPalette.ink)
                .frame(maxWidth: .infinity, minHeight: MacSpace.l, alignment: .leading)
                .accessibilityAddTraits(.isHeader)
            if following.isEmpty {
                MacHairline().padding(.top, MacSpace.xs)
                Text(MacDayColumn.clear).macText(.body).foregroundStyle(MacPalette.ink2)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, MacSpace.s)
            } else {
                ForEach(Array(following.enumerated()), id: \.element) { n, next in
                    daySection(next, timeWidth: timeWidth, key: "day-after-\(next)", top: n == 0 ? MacSpace.s : MacSpace.l)
                }
            }
        }
    }

    /// One of the days after, under its own heading: its all-day events, its to-dos, then its timed events.
    @ViewBuilder
    private func daySection(_ next: Day, timeWidth: CGFloat, key: String, top: CGFloat = MacSpace.l) -> some View {
        Button { router.openDay(next) } label: {
            Text(TodayWords.dayHeading(next, today: store.today)).macText(.heading).foregroundStyle(MacPalette.ink)
                .frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover)
        .help("Open \(TodayWords.longDay(next))")
        .padding(.top, top)
        .padding(.bottom, MacSpace.xs)
        MacHairline()
        ForEach(model.on(next).filter { AgendaPlacing.isTopOfDay($0, on: next) }) { eventRow($0, day: next, timeWidth: timeWidth) }
        ForEach(model.todosOnDay[next] ?? []) { t in
            MacTodoRow(todo: t, store: store, router: router, holding: holding, shown: model.todosOnDay[next] ?? [], key: key)
        }
        ForEach(model.on(next).filter { !AgendaPlacing.isTopOfDay($0, on: next) }) { eventRow($0, day: next, timeWidth: timeWidth) }
    }

    // MARK: Month

    private var monthView: some View {
        let chosen = chosenInMonth
        let following = MacMonthColumn.following(chosen, has: { !model.on($0).isEmpty || !(model.todosOnDay[$0] ?? []).isEmpty })
        // One time column for the whole column, wide enough that "4:30 to 5:15 pm" stays on one line; the column
        // grows by what that takes, so the titles and second lines keep their room.
        let timeWidth = MacAgendaEventRow.timeColumn(fitting: ([chosen] + following).flatMap { day in model.on(day).map(TodayWords.column) })
        let full = 320 + timeWidth - MacAgendaEventRow.timeColumn
        return GeometryReader { geo in
            // The grid always has its days' room (a number and its dots each); in a narrow window the agenda's card
            // gives way first, so neither card is ever pushed past the page's edge.
            let agenda = max(240, min(full, geo.size.width - MacPage.gutter - 7 * MacMonthCell.narrowest))
            HStack(alignment: .top, spacing: MacPage.gutter) {
                monthGrid(chosen: chosen)
                    .frame(width: max(0, geo.size.width - MacPage.gutter - agenda))
                    .frame(maxHeight: .infinity, alignment: .top)
                    .macCard(clips: true)
                ScrollView {
                    chosenDay(chosen, following: following, timeWidth: timeWidth)
                        .padding(.horizontal, agenda < full ? MacCard.padding : MacCard.roomy)
                        .padding(.vertical, MacCard.padding)
                }
                .frame(width: agenda)
                .frame(maxHeight: .infinity)
                .macCard(clips: true)
            }
        }
    }

    private func monthGrid(chosen: Day) -> some View {
        let weeks = TodayDays.monthGrid(year: anchor.year, month: anchor.month, weekStarts: weekStarts)
        // The week the names are read from (a Sunday's or a Monday's first), and which of its days are the weekend's.
        let nameDays = TodayDays.week(of: monthFirst, weekStarts: weekStarts)
        let letters = nameDays.map { TodayWords.shortDay($0).split(separator: " ").first.map(String.init) ?? "" }
        // One grid for the names and the days, so every column's rule runs straight down; names on the days' edge.
        let titled = MacMonthCell.showsTitles(gridWidth: monthGridWidth ?? (router.tier == .large ? 760 : 360))
        // The rules are drawn, one under each row and one after each column but the last: the cells themselves are
        // the card's own white, so nothing shows between them but the rules.
        return Grid(horizontalSpacing: 0, verticalSpacing: 0) {
            GridRow {
                ForEach(Array(letters.enumerated()), id: \.offset) { i, l in
                    // Centred over the day numbers' 24 pt column, so a name and its days share one axis.
                    Text(l).macText(.small).foregroundStyle(MacPalette.ink2)
                        .fixedSize()
                        .frame(width: 24)
                        .padding(.horizontal, MacSpace.xs)
                        .frame(maxWidth: .infinity, minHeight: 30, alignment: .leading)
                        .background { if MacWeekend.isWeekend(nameDays[i]) { MacWeekendWash() } }
                        .overlay(alignment: .bottom) { MacHairline() }
                        .overlay(alignment: .trailing) { if i < 6 { MacVerticalHairline() } }
                }
            }
            ForEach(Array(weeks.enumerated()), id: \.offset) { row, week in
                GridRow {
                    ForEach(Array(week.enumerated()), id: \.offset) { i, d in
                        Group {
                            if let d {
                                monthCell(d, chosen: chosen, titled: titled)
                            } else {
                                // A day of the month before or after: the paper, so the month's own days stand out.
                                MacPalette.paper.opacity(0.55).frame(maxWidth: .infinity, maxHeight: .infinity)
                            }
                        }
                        .overlay(alignment: .bottom) { if row < weeks.count - 1 { MacHairline() } }
                        .overlay(alignment: .trailing) { if i < 6 { MacVerticalHairline() } }
                    }
                }
            }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { monthGridWidth = $0 }
    }

    private func monthCell(_ d: Day, chosen: Day, titled: Bool) -> some View {
        let isToday = d == store.today
        let isChosen = d == chosen
        let on = model.on(d)
        let todos = model.todosOnDay[d] ?? []
        let dots = MacDayColours.of(on, store: store) + (todos.isEmpty || !on.isEmpty ? [] : [MacPalette.ink2])
        let shown = on.prefix(on.count > 3 ? 2 : 3)
        // A button, so a click, the keyboard and VoiceOver all choose it (and open it once chosen); under the pointer
        // it takes the hover wash, pressed the selection's (MacHover).
        return Button {
            if d == chosen { router.openDay(d) } else { monthChosen = d }
        } label: {
        VStack(alignment: .leading, spacing: 2) {
            Text("\(d.day)")
                .font(.custom(isToday || isChosen ? "Onest-SemiBold" : "Onest-Medium", size: 13)).monospacedDigit()
                .foregroundStyle(isToday ? MacPalette.sheet : MacPalette.ink)
                .frame(width: 24, height: 24)
                .background(Circle().fill(isToday ? MacPalette.ink : .clear))
                .padding(.leading, MacSpace.xxs)
                .padding(.bottom, 2)
            if titled {
                // Each event a small pill in its people's colour (a wash of it, its rule on the leading edge, its
                // title on one line), nearly the cell's width; the rest as "2 more".
                ForEach(shown) { item in
                    MacMonthPill(title: TodayWords.title(item), tint: MacPersonRule.colours(for: item, in: store).first ?? MacPalette.ink3,
                                 homefellows: item.isHomefellows)
                }
                if on.count > shown.count {
                    Text("\(on.count - shown.count) more").macText(.small).foregroundStyle(MacPalette.ink2).padding(.leading, MacSpace.xs)
                }
                if on.isEmpty, !todos.isEmpty {
                    HStack(spacing: 3) { Circle().fill(MacPalette.ink2).frame(width: 5, height: 5) }.frame(height: 12)
                        .padding(.leading, MacSpace.s + 1)
                }
            } else {
                // Too narrow for a title (a word would break mid-letter): a dot for each event in its people's
                // colour, and one in ink for the day's to-dos, as Calendar's month does in a small window.
                let tints = on.map { item in item.isHomefellows ? MacPalette.gold : (MacPersonRule.colours(for: item, in: store).first ?? MacPalette.ink3) }
                    + (todos.isEmpty ? [] : [MacPalette.ink2])
                if !tints.isEmpty {
                    // Drawn over a line of their height, so four dots never push a narrow day's column wider.
                    Color.clear.frame(height: 12)
                        .overlay(alignment: .leading) {
                            HStack(spacing: 3) {
                                ForEach(Array(tints.prefix(MacMonthCell.dotsAtMost).enumerated()), id: \.offset) { _, c in
                                    Circle().fill(c).frame(width: 5, height: 5)
                                }
                            }
                            .fixedSize()
                            .padding(.leading, MacSpace.xxs + 2)
                        }
                }
            }
            Spacer(minLength: 0)
        }
        // The pills run nearly the cell's width; the day's number keeps the column's own edge.
        .padding(.horizontal, MacSpace.xxs)
        .padding(.vertical, MacSpace.xs)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        // A six-week month in a short window keeps every week on the card: a day gives up height before a week goes.
        .frame(minHeight: titled ? 72 : 56)
        .clipped()
        // The chosen day: the ink wash, inset from the cell's rules; today in this month wears the sun's pale wash;
        // a Saturday or a Sunday, the weekend's quiet one under either.
        .background {
            if isChosen {
                RoundedRectangle(cornerRadius: 8, style: .continuous).fill(MacPalette.selection).padding(3)
            } else if isToday {
                MacTodayWash()
            }
        }
        .background { if !isToday, MacWeekend.isWeekend(d) { MacWeekendWash() } }
        .contentShape(Rectangle())
        }
        .buttonStyle(MacHoverButtonStyle(kind: .tile(.rect), chosen: isChosen))
        .contextMenu { dayMenu(d) }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(isToday ? "Today, \(TodayWords.longDay(d))" : TodayWords.longDay(d))
        .accessibilityValue(dots.isEmpty ? "" : "Something on")
        .accessibilityAddTraits(d == chosen ? [.isButton, .isSelected] : .isButton)
    }

    /// The chosen day's all-day events, then its to-dos, then its timed events; Add to Thursday at the end. Nothing is
    /// said for an empty day.
    private func chosenDay(_ d: Day, following: [Day], timeWidth: CGFloat) -> some View {
        let on = model.on(d)
        let todos = model.todosOnDay[d] ?? []
        return VStack(alignment: .leading, spacing: 0) {
            Button { router.openDay(d) } label: {
                Text(TodayWords.dayHeading(d, today: store.today)).macText(.lead).foregroundStyle(MacPalette.ink)
                    .frame(maxWidth: .infinity, minHeight: MacSpace.l, alignment: .leading).contentShape(Rectangle())
            }
            .buttonStyle(.macRowHover)
            .help("Open \(TodayWords.longDay(d))")
            .padding(.bottom, MacSpace.xs)
            MacHairline()
            ForEach(on.filter { AgendaPlacing.isTopOfDay($0, on: d) }) { eventRow($0, day: d, timeWidth: timeWidth) }
            // A to-do in its own shape: its circle then its title on the leading edge, above the timed events.
            ForEach(holding.list(todos, key: "month", today: store.today)) { t in
                MacTodoRow(todo: t, store: store, router: router, holding: holding, shown: todos, key: "month")
            }
            ForEach(on.filter { !AgendaPlacing.isTopOfDay($0, on: d) }) { eventRow($0, day: d, timeWidth: timeWidth) }
            if !store.cannotChange {
                MacAddRow("Add to \(TodayWords.ownDayName(d, today: store.today))") { router.activeSheet = .newEvent(d) }
            }
            // Then the rest of that week, each day with something on it under its own heading, so the column reads
            // on to what's coming rather than ending in blank paper.
            ForEach(following, id: \.self) { next in
                daySection(next, timeWidth: timeWidth, key: "month-\(next)")
            }
        }
    }

    private func eventRow(_ item: AgendaItem, day: Day, timeWidth: CGFloat) -> some View {
        Button { router.openEvent(item.event, occurrence: item.occurrence) } label: {
            MacAgendaEventRow(item: item, day: day, words: EventWords(item, day: day, store: store), store: store, timeWidth: timeWidth)
        }
        .buttonStyle(.macRowHover(vertical: 0, radius: 6))
        .overlay(alignment: .bottom) { MacHairline() }
    }
}

/// A day in the month's grid: its events' titles while a cell is wide enough for a word to stay whole, else dots.
enum MacMonthCell {
    /// The narrowest cell that holds titles: below it (the grid in a window at its least width, about 50 pt a day)
    /// a word like "Dentist" would break mid-letter.
    static let titlesFrom: CGFloat = 92
    static let dotsAtMost = 4
    /// The narrowest a day's column goes: its number in its 24 pt circle and the cell's own padding.
    static let narrowest: CGFloat = 40

    static func showsTitles(gridWidth: CGFloat) -> Bool { (gridWidth - 6) / 7 >= titlesFrom }
}

/// The card beside a day's hours in a wide place: the six days after it that have something on.
enum MacDayColumn {
    /// How many days after the one in view it reads on.
    static let days = 6
    /// The card's width: the month's column's own.
    static let width: CGFloat = 320
    /// The least the day's own card keeps beside it: its hours' labels and an event with its time on one line.
    static let leastDay: CGFloat = 560
    static let heading = "Coming up"
    static let clear = "Nothing on in the six days after."

    /// Whether a place `width` wide has room for both cards.
    static func shows(width: CGFloat) -> Bool { width >= leastDay + MacPage.gutter + self.width }
}

/// The month's column beside the grid: the chosen day, then the six days after it that have something on.
enum MacMonthColumn {
    static func following(_ day: Day, has: (Day) -> Bool) -> [Day] {
        (1...6).map { day.adding(days: $0) }.filter(has)
    }
}

// MARK: A day (docs/app.md section 9)

struct MacDayView: View {
    let day: Day
    let store: HomeStore
    let router: MacRouter
    let holding: MacDoneHolding
    private var model: TodayModel { .shared }
    static let hourHeight: CGFloat = 52
    /// The hours' height as drawn, for how many are in sight.
    @State private var hoursHeight: CGFloat = 0
    /// How far the hours run up under the toolbar (nothing pinned over them).
    @State private var hoursUnder: CGFloat = 0

    var body: some View {
        let today = store.today
        let all = model.on(day)
        let top = all.filter { AgendaPlacing.isTopOfDay($0, on: day) }
        let timed = all.filter { !AgendaPlacing.isTopOfDay($0, on: day) }
        let todos = (model.todosOnDay[day] ?? []).sorted { $0.title < $1.title }
        let shownTodos = holding.list(todos, key: "day", today: today)
        if all.isEmpty && todos.isEmpty && model.loaded {
            // An empty day is still a day: its hours, with one quiet line and the way to add in the middle.
            ScrollView {
                MacTimeline(day: day, today: today, items: [], hourHeight: Self.hourHeight, store: store, router: router)
                    .padding(.vertical, MacSpace.m)
                    .padding(.horizontal, MacSpace.l)
            }
            .scrollDisabled(true)
            .overlay {
                // A small card of its own over the hours: the line, the way to add, and while the household has no
                // calendars yet, the way to bring them in.
                let invites = TodayOffers.showsInvitation(loaded: model.loaded, householdHasCalendars: !model.calendars.isEmpty,
                                                          cannotChange: store.cannotChange, access: store.calendars.access,
                                                          nothingToConnect: store.calendars.nothingToConnect)
                MacEmptyState(symbol: "sun.max", title: "Nothing on \(TodayWords.weekday(day)).",
                              line: invites ? "Connect the calendars you already use and what's on them shows here." : nil,
                              centred: true, sunny: true, compact: true) {
                    if !store.cannotChange {
                        Button { router.activeSheet = .newEvent(day) } label: {
                            MacHeaderLabel("Add to \(TodayWords.ownDayName(day, today: today))")
                        }
                        .buttonStyle(.macCapsule)
                        if invites {
                            Button("Connect calendars") { router.activeSheet = .calendars }
                                .buttonStyle(.macCapsule)
                        }
                    }
                }
                .padding(.vertical, MacSpace.xxs)
                .frame(maxWidth: 380)
                .macCard()
            }
        } else {
            VStack(spacing: 0) {
                // The all-day events and the day's to-dos stay in view above the hours.
                if !top.isEmpty || !shownTodos.isEmpty {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 0) {
                            ForEach(top) { item in
                                Button { router.openEvent(item.event, occurrence: item.occurrence) } label: {
                                    MacAgendaEventRow(item: item, day: day, words: EventWords(item, day: day, store: store), store: store, showsNotes: true)
                                }
                                .buttonStyle(.macRowHover(vertical: 0, radius: 6))
                                .overlay(alignment: .bottom) { MacHairline() }
                            }
                            ForEach(shownTodos) { t in
                                MacTodoRow(todo: t, store: store, router: router, holding: holding, shown: todos, key: "day")
                            }
                        }
                        .padding(.horizontal, MacSpace.l)
                    }
                    .frame(maxHeight: 220)
                    .fixedSize(horizontal: false, vertical: true)
                    .overlay(alignment: .bottom) { MacHairline() }
                }
                ScrollViewReader { proxy in
                    ScrollView {
                        // Room over the first hour shown, so its label is whole under the pinned rows (MacHourAnchors).
                        MacTimeline(day: day, today: today, items: timed, hourHeight: Self.hourHeight, store: store, router: router,
                                    topRoom: MacHourAnchors.room)
                            .padding(.bottom, MacSpace.xxl)
                            .padding(.horizontal, MacSpace.l)
                    }
                    .scrollIndicators(.never)
                    .modifier(MacScrollsToHour(proxy: proxy, key: "\(day)|\(model.loaded)", height: $hoursHeight, under: $hoursUnder) {
                        startHour(today: today, timed: timed, inSight: $0)
                    })
                    // With nothing pinned over them the hours run up under the toolbar: the sheet's own paper there,
                    // fading out just above the toolbar's foot, so no earlier hour shows as a sliver behind its
                    // controls and what scrolls up goes under the toolbar rather than through it.
                    .overlay(alignment: .top) {
                        if hoursUnder > 0 {
                            MacToolbarBand(height: max(0, hoursUnder - MacSpace.m))
                                .offset(y: -hoursUnder)
                        }
                    }
                }
            }
        }
    }

    /// Scrolled to the first event; on today to it too while now stays in sight, else to an hour before now, moved up
    /// to take in whole an event still on (or just over) then, so no block shows as a sliver cut by the pinned rows.
    private func startHour(today: Day, timed: [AgendaItem], inSight height: CGFloat) -> Int {
        let spans = timed.compactMap { AgendaPlacing.minutes($0, on: day) }
        let now = WallTime(.now, in: store.zone)
        let first = min(MacTimeline.firstHour, spans.map { $0.start / 60 }.min() ?? MacTimeline.firstHour)
        return MacDayView.startHour(spans: spans, nowMinutes: day == today ? now.hour * 60 + now.minute : nil,
                                    inSight: MacDayView.hoursInSight(height),
                                    latest: MacHourAnchors.latest(first: first, bottom: MacSpace.xxl, viewport: height, row: MacDayView.hourHeight))
    }

    /// The whole hours a timeline `height` tall shows (8, the smallest window's, before it's measured).
    static func hoursInSight(_ height: CGFloat) -> Int { height > 0 ? max(1, Int(height / hourHeight)) : 8 }

    /// `latest`: the last hour the scroll can bring to its top (late in the day the grid runs out below), so the hour
    /// it opens on is one it can show whole with its label.
    static func startHour(spans: [(start: Int, end: Int)], nowMinutes: Int?, inSight: Int = 8, latest: Int = 23) -> Int {
        let first = spans.map { max(0, $0.start / 60) }.min()
        guard let nowMinutes else { return min(first ?? MacTimeline.firstHour, latest) }
        // The morning's first event when it and now both fit in sight (Wednesday's 9 am Dentist seen at 3:50 pm),
        // so nothing earlier is hidden above; else an hour before now.
        if let first, first < nowMinutes / 60, nowMinutes / 60 + 1 - first <= inSight { return min(first, latest) }
        var hour = min(max(0, nowMinutes / 60 - 1), latest)
        // An event ending within the 20 minutes over the hour (or later) would peek in as a sliver: start at its hour,
        // and again for any that would then peek in over that one.
        while let earlier = spans.filter({ $0.end > hour * 60 - 20 && $0.start < hour * 60 }).map({ $0.start / 60 }).min(), earlier < hour {
            hour = max(0, earlier)
        }
        return hour
    }
}

struct MacHourAnchor: Hashable { let hour: Int }

/// An hour's label in the hours' column ("6 pm"). Where today's hours show, the label that now's coral pill stands on
/// steps aside for it (and comes back as the pill moves on), so the pill never sits on half a label.
struct MacHourLabel: View {
    let words: String
    let hour: Int
    let hourHeight: CGFloat
    /// The household's zone where the hours are today's (the pill is there); nil on any other day.
    let zone: TimeZone?

    /// Whether the pill (18 pt high, at `nowMinutes`) and this hour's label (14 pt, on the hour) would touch.
    static func meets(hour: Int, nowMinutes: Int, hourHeight: CGFloat) -> Bool {
        abs(CGFloat(nowMinutes - hour * 60) / 60 * hourHeight) < 17
    }

    var body: some View {
        if let zone {
            TimelineView(.periodic(from: .now, by: 60)) { context in
                let now = WallTime(context.date, in: zone)
                label.opacity(Self.meets(hour: hour, nowMinutes: now.hour * 60 + now.minute, hourHeight: hourHeight) ? 0 : 1)
            }
        } else {
            label
        }
    }

    private var label: some View {
        Text(words).macText(.small).foregroundStyle(MacPalette.ink2).monospacedDigit()
    }
}

/// The hours of a day, from 6 am (earlier if something starts earlier) to midnight, each timed event a block at its
/// time, side by side when they overlap, and on today a thin ink line at now.
struct MacTimeline: View {
    let day: Day
    let today: Day
    let items: [AgendaItem]
    let hourHeight: CGFloat
    let store: HomeStore
    let router: MacRouter
    /// Room over the first hour, for its label and its scroll anchor (MacHourAnchors), in a scrolling day.
    var topRoom: CGFloat = 0
    static let firstHour = 6
    static let labelWidth: CGFloat = 52
    private var labelWidth: CGFloat { Self.labelWidth }

    var body: some View {
        let spans = items.compactMap { item in AgendaPlacing.minutes(item, on: day).map { (item: item, start: $0.start, end: $0.end) } }
        let first = min(Self.firstHour, spans.map { $0.start / 60 }.min() ?? Self.firstHour)
        let columns = AgendaPlacing.columns(spans.map { ($0.item.id, $0.start, $0.end) })
        ZStack(alignment: .topLeading) {
            VStack(spacing: 0) {
                ForEach(first..<24, id: \.self) { h in
                    HStack(alignment: .top, spacing: MacSpace.xs) {
                        MacHourLabel(words: TodayWords.clock(WallTime(day: day, hour: h, minute: 0)!, inRange: true), hour: h,
                                     hourHeight: hourHeight, zone: day == today ? store.zone : nil)
                            .frame(width: labelWidth, alignment: .trailing)
                            .offset(y: -8)
                        MacHairline().frame(maxWidth: .infinity)
                    }
                    .frame(height: hourHeight, alignment: .top)
                    .id(MacHourAnchor(hour: h))
                    .accessibilityHidden(true)
                }
            }
            TimelineView(.periodic(from: .now, by: 60)) { context in
                GeometryReader { geo in
                    let width = geo.size.width - labelWidth - MacSpace.xs - MacSpace.xxs
                    ForEach(spans, id: \.item.id) { s in
                        let c = columns[s.item.id] ?? (0, 1)
                        let w = width / CGFloat(c.of)
                        Button { router.openEvent(s.item.event, occurrence: s.item.occurrence) } label: {
                            MacTimeBlock(item: s.item, store: store)
                        }
                        .buttonStyle(.macTileHover(.rounded(7)))
                        .frame(width: max(0, w - 3), height: max(22, CGFloat(s.end - s.start) / 60 * hourHeight - 3))
                        .offset(x: labelWidth + MacSpace.xs + CGFloat(c.column) * w, y: CGFloat(s.start - first * 60) / 60 * hourHeight + 1)
                    }
                    // Live coral-red current-time line + wall-clock time pill in the household's zone.
                    if day == today {
                        let now = WallTime(context.date, in: store.zone)
                        let minutes = now.hour * 60 + now.minute
                        if minutes >= first * 60 {
                            let y = CGFloat(minutes - first * 60) / 60 * hourHeight
                            // Now's time on its pill in the hours' column (over the hour's own label when they
                            // meet, never through it), then the line across the day.
                            HStack(spacing: 0) {
                                MacNowPill(words: MacNow.short(now))
                                    .frame(width: labelWidth + MacSpace.xxs, height: 18, alignment: .trailing)
                                    .background(MacPalette.row)
                                Capsule()
                                    .fill(MacNow.colour)
                                    .frame(width: max(0, width + MacSpace.xs), height: 1.5)
                                    .overlay(alignment: .leading) { Circle().fill(MacNow.colour).frame(width: 7, height: 7).offset(x: -1) }
                            }
                            .offset(y: y - 9)
                            .allowsHitTesting(false)
                            .accessibilityHidden(true)
                        }
                    }
                }
            }
        }
        .frame(height: CGFloat(24 - first) * hourHeight)
        .padding(.top, topRoom)
    }
}

/// Where an hour grid scrolls to: its hour's row placed `room` below the top of the scroll, so the hour's label (drawn
/// 8 pt above its line) is whole there, never sliced by the rows pinned over it. The grid is drawn `room` below its own
/// top, so its first hour's label is whole at the top of the scroll too.
enum MacHourAnchors {
    static let room: CGFloat = MacSpace.m

    /// The last hour a grid from `first` to midnight, `room` over it and `bottom` under it, can scroll to its place
    /// (its row `room` below the top) in a scroll `viewport` tall; past it the scroll stops short at its foot, and the
    /// hour at its top would be cut wherever the foot falls.
    static func latest(first: Int, bottom: CGFloat, viewport: CGFloat, row: CGFloat) -> Int {
        guard viewport > 0 else { return 23 }
        let content = room + CGFloat(24 - first) * row + bottom
        let reach = max(0, content - viewport)
        return min(23, first + Int(reach / row))
    }

    /// The unit point of the row that `scrollTo` lines up with the same point of the scroll: one whose row's top lands
    /// `room` below the scroll's top, in a scroll `viewport` tall of rows `row` tall.
    /// `under`: how much of the scroll's top runs under the window's toolbar (no rows pinned over it); the row goes
    /// `room` below that.
    static func anchor(viewport: CGFloat, row: CGFloat, under: CGFloat = 0) -> UnitPoint {
        let top = max(0, under) + room
        guard viewport > row + top else { return .top }
        return UnitPoint(x: 0.5, y: top / (viewport - row))
    }
}

/// A timed event on a day's hours: tinted 14% with its first person's colour (sun pale for Homefellow's own, ink 3 for
/// no one), the rule on its leading edge, its title, its time and the first line of its calendar notes.
struct MacTimeBlock: View {
    let item: AgendaItem
    let store: HomeStore
    /// Whether the block is wide enough for its time on one line ("4:30 to 5:15 pm").
    var showsTime = true

    /// Below this a block shows its title alone.
    static func showsTime(width: CGFloat) -> Bool { width >= 112 }

    private var title: some View {
        Text(TodayWords.title(item))
            .font(.custom("Onest-SemiBold", size: 12.5))
            .foregroundStyle(MacPalette.ink)
            .fixedSize(horizontal: false, vertical: true)
    }

    var body: some View {
        let colours = MacPersonRule.colours(for: item, in: store)
        let tint = colours.first ?? MacPalette.ink3
        HStack(alignment: .top, spacing: 6) {
            MacPersonRule(colours: colours)
            // A narrow block keeps its title whole (wrapping) and leaves the time to its help and its sheet, rather
            // than cutting both; a short one drops the time before the title, then takes the smaller type on two
            // lines before it's ever cut.
            ViewThatFits(in: .vertical) {
                VStack(alignment: .leading, spacing: 0) {
                    title
                    if showsTime {
                        Text(TodayWords.time(item)).macText(.small).foregroundStyle(MacPalette.ink2).monospacedDigit().lineLimit(1)
                        if let first = item.calendarNotes?.split(whereSeparator: \.isNewline).first {
                            Text(String(first)).macText(.small).foregroundStyle(MacPalette.ink2).lineLimit(1)
                        }
                    }
                }
                VStack(alignment: .leading, spacing: 0) {
                    title
                    if showsTime { Text(TodayWords.time(item)).macText(.small).foregroundStyle(MacPalette.ink2).monospacedDigit().lineLimit(1) }
                }
                title
                Text(TodayWords.title(item)).macText(.small).foregroundStyle(MacPalette.ink).lineLimit(2)
                    .fixedSize(horizontal: false, vertical: true)
                Text(TodayWords.title(item)).macText(.small).foregroundStyle(MacPalette.ink).lineLimit(1)
            }
            .padding(.vertical, 3)
            Spacer(minLength: 0)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        // The person's colour washed over the card's white (never over the hours' rules), its rule on the leading edge.
        .background(item.isHomefellows ? MacPalette.sunPale : tint.opacity(0.17), in: RoundedRectangle(cornerRadius: 7, style: .continuous))
        .background(MacPalette.row, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 7, style: .continuous).strokeBorder(item.isHomefellows ? MacPalette.gold.opacity(0.3) : tint.opacity(0.22), lineWidth: 1))
        .clipShape(RoundedRectangle(cornerRadius: 7, style: .continuous))
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
        .help("\(TodayWords.title(item)), \(TodayWords.time(item))")
    }
}

/// The week's hours: one gutter of hour labels, then seven day columns, each timed event a block at its time (side
/// by side when they overlap), the line at now across today's column.
struct MacWeekTimeline: View {
    let days: [Day]
    let today: Day
    let hourHeight: CGFloat
    let store: HomeStore
    let router: MacRouter
    private var model: TodayModel { .shared }


    var body: some View {
        let first = 0
        ZStack(alignment: .topLeading) {
            VStack(spacing: 0) {
                ForEach(first..<24, id: \.self) { h in
                    HStack(alignment: .top, spacing: MacSpace.xs) {
                        MacHourLabel(words: h == 0 ? "" : TodayWords.clock(WallTime(day: today, hour: h, minute: 0)!, inRange: true), hour: h,
                                     hourHeight: hourHeight, zone: days.contains(today) ? store.zone : nil)
                            .frame(width: MacTimeline.labelWidth, alignment: .trailing)
                            .offset(y: -8)
                        MacHairline().frame(maxWidth: .infinity)
                    }
                    .frame(height: hourHeight, alignment: .top)
                    .id(MacHourAnchor(hour: h))
                    .accessibilityHidden(true)
                }
            }
            HStack(spacing: 0) {
                Color.clear.frame(width: MacTimeline.labelWidth + MacSpace.xs)
                ForEach(days, id: \.self) { day in
                    column(day, first: first)
                        .frame(maxWidth: .infinity)
                        .background { MacDayWash(day: day, today: today) }
                        .overlay(alignment: .leading) { MacVerticalHairline() }
                }
            }
            // Now's time on its coral pill in the hours' column, at the head of the line across today.
            if days.contains(today) {
                TimelineView(.periodic(from: .now, by: 60)) { context in
                    let now = WallTime(context.date, in: store.zone)
                    MacNowPill(words: MacNow.short(now))
                        .frame(width: MacTimeline.labelWidth + MacSpace.xxs, height: 18, alignment: .trailing)
                        .background(MacPalette.row)
                        .offset(y: CGFloat(now.hour * 60 + now.minute - first * 60) / 60 * hourHeight - 9)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
            }
        }
        .frame(height: CGFloat(24 - first) * hourHeight)
        .padding(.top, MacHourAnchors.room)
    }

    private func column(_ day: Day, first: Int) -> some View {
        let timed = model.on(day).filter { !AgendaPlacing.isTopOfDay($0, on: day) }
        let spans = timed.compactMap { item in AgendaPlacing.minutes(item, on: day).map { (item: item, start: $0.start, end: $0.end) } }
        let columns = AgendaPlacing.columns(spans.map { ($0.item.id, $0.start, $0.end) })
        return TimelineView(.periodic(from: .now, by: 60)) { context in
            GeometryReader { geo in
                let width = geo.size.width - 4
                ForEach(spans, id: \.item.id) { s in
                    let c = columns[s.item.id] ?? (0, 1)
                    let w = width / CGFloat(c.of)
                    Button { router.openEvent(s.item.event, occurrence: s.item.occurrence) } label: {
                        MacTimeBlock(item: s.item, store: store, showsTime: MacTimeBlock.showsTime(width: w - 2))
                    }
                    .buttonStyle(.macTileHover(.rounded(7)))
                    .frame(width: max(0, w - 3), height: max(22, CGFloat(s.end - s.start) / 60 * hourHeight - 3))
                    .offset(x: 2 + CGFloat(c.column) * w, y: CGFloat(s.start - first * 60) / 60 * hourHeight + 1)
                }
                if day == today {
                    let now = WallTime(context.date, in: store.zone)
                    let minutes = now.hour * 60 + now.minute
                    Rectangle().fill(MacNow.colour).frame(width: geo.size.width, height: 1.5)
                        .overlay(alignment: .leading) { Circle().fill(MacNow.colour).frame(width: 7, height: 7).offset(x: -3.5) }
                        .offset(y: CGFloat(minutes - first * 60) / 60 * hourHeight)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
            }
        }
    }
}

/// An hour grid's scroll: at its opening hour from its first frame. The grid stays unseen until its height is known
/// and it has been scrolled there (in the same layout pass, before anything is drawn), so a week never shows
/// midnight and then jumps to the morning; afterwards a new week or day, the first read landing, or a height that
/// shows a different number of hours scrolls it again at once.
/// A scroll that runs up under the window's toolbar (a day with nothing pinned over its hours: its frame starts below
/// the toolbar, but what it scrolls runs `under` it) places its hour `MacHourAnchors.room` below the toolbar.
struct MacScrollsToHour: ViewModifier {
    let proxy: ScrollViewProxy
    let key: String
    @Binding var height: CGFloat
    /// How far what it scrolls runs up under the toolbar, for a band over it there.
    var under: Binding<CGFloat> = .constant(0)
    let hour: (CGFloat) -> Int
    @State private var placed = false
    /// The scroll's own height and how much of what it scrolls runs under the toolbar.
    @State private var frame = MacHourScrollFrame(height: 0, under: 0)
    /// When it was last scrolled to its hour: while the rows over it settle (an all-day title wrapping, a pinned
    /// to-do read), a new height scrolls it there again, so its hour's label stays whole under them.
    @State private var placedAt = Date.distantPast

    func body(content: Content) -> some View {
        content
            .opacity(placed ? 1 : 0)
            .onGeometryChange(for: MacHourScrollFrame.self) { MacHourScrollFrame(height: $0.size.height, under: $0.safeAreaInsets.top) } action: { f in
                let before = MacDayView.hoursInSight(height)
                frame = f
                height = f.height
                if under.wrappedValue != f.under { under.wrappedValue = f.under }
                guard f.height > 0 else { return }
                if !placed || MacDayView.hoursInSight(f.height) != before {
                    place(fresh: true)
                    placed = true
                } else if Date().timeIntervalSince(placedAt) < 1.5 {
                    place(fresh: false)
                }
            }
            .onChange(of: key) { _, _ in
                guard placed else { return }
                place(fresh: true)
            }
    }

    private func place(fresh: Bool) {
        proxy.scrollTo(MacHourAnchor(hour: hour(frame.height)), anchor: frame.anchor(row: MacDayView.hourHeight))
        if fresh { placedAt = Date() }
    }
}

/// An hour grid's scroll as laid out: its frame's height, and how far over its frame what it scrolls runs up under the
/// window's toolbar (its safe area's top; 0 under pinned rows). The scroll lines up `scrollTo`'s anchor over the whole
/// run, so the row's point is placed in a viewport `height + under` tall, `under + room` down.
struct MacHourScrollFrame: Equatable {
    let height: CGFloat
    let under: CGFloat

    func anchor(row: CGFloat) -> UnitPoint {
        MacHourAnchors.anchor(viewport: height + max(0, under), row: row, under: under)
    }
}

/// "This week" between the Calendar's back and forward: ink words once the view has moved off today, waiting in ink 3
/// while it's already there.
private struct MacCalendarTodayStyle: ButtonStyle {
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.custom("Onest-Medium", size: 12))
            .lineLimit(1)
            .foregroundStyle(isEnabled ? MacPalette.ink : MacPalette.ink3)
            .padding(.horizontal, MacSpace.xs)
            .frame(height: 26)
            .macHoverLayer(.tile(.capsule), pressed: configuration.isPressed)
            .contentShape(Capsule(style: .continuous))
    }
}

/// Today, down a week's column and on a month's day: the sun's own warmth, quiet under the events. The sun's pale
/// wash on the card's white; on the navy, a breath of the sun itself, so the day is lit rather than dimmed.
/// Saturday and Sunday on the calendar: a quiet wash of the ink, cooler and fainter than today's sun, so the week's
/// shape reads at a glance and is never taken for today.
struct MacWeekendWash: View {
    var body: some View {
        MacPalette.ink.opacity(0.03).accessibilityHidden(true)
    }
}

/// A day's column on the week: today's wash, else the weekend's, else none.
struct MacDayWash: View {
    let day: Day
    let today: Day

    var body: some View {
        if day == today {
            MacTodayWash()
        } else if MacWeekend.isWeekend(day) {
            MacWeekendWash()
        }
    }
}

enum MacWeekend {
    /// Saturday or Sunday (`Day.weekday`: 1 is Sunday, 7 Saturday).
    static func isWeekend(_ day: Day) -> Bool { day.weekday == 1 || day.weekday == 7 }

}

/// How strongly an event's own colour washes its pill or block over the card's white.
enum MacEventTint {
    static let fill = 0.18
}

/// An event in a month's day: a small pill washed in its people's colour (the sun's pale for Homefellow's own) with
/// its rule on the leading edge and its title on one line, as Calendar's month draws one.
struct MacMonthPill: View {
    let title: String
    let tint: Color
    var homefellows = false

    static let height: CGFloat = 18

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 4, style: .continuous)
        Text(title)
            .font(.custom("Onest-Medium", size: 11))
            .foregroundStyle(MacPalette.ink)
            .lineLimit(1)
            .truncationMode(.tail)
            .padding(.leading, 8)
            .padding(.trailing, 4)
            .frame(maxWidth: .infinity, minHeight: Self.height, maxHeight: Self.height, alignment: .leading)
            .background(homefellows ? MacPalette.sunPale : tint.opacity(MacEventTint.fill), in: shape)
            .background(MacPalette.row, in: shape)
            .overlay(alignment: .leading) { Rectangle().fill(homefellows ? MacPalette.gold : tint).frame(width: 3) }
            .clipShape(shape)
            .help(title)
    }
}

/// The line under the Calendar's title: what's in view, counted.
enum MacCalendarSummary {
    static func line(events: Int, todos: Int) -> String {
        var parts: [String] = []
        if events > 0 { parts.append(events == 1 ? "1 event" : "\(events) events") }
        if todos > 0 { parts.append(todos == 1 ? "1 to-do" : "\(todos) to-dos") }
        return parts.isEmpty ? "Nothing on the calendar" : parts.joined(separator: " \u{00B7} ")
    }
}

struct MacTodayWash: View {
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        (scheme == .dark ? MacPalette.sun.opacity(0.07) : MacPalette.sunPale.opacity(0.32))
            .accessibilityHidden(true)
    }
}
