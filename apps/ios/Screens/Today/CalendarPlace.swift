import SwiftUI

// Agenda, Week and Month share one Calendar destination, reached from Today on phones
// and from the dock or rail on a tablet.

@Observable
final class CalendarPosition {
    var view: TodayView = .agenda
    var weekShown: Day?
    var monthShown: (year: Int, month: Int)?
    var monthChosen: Day?
}

struct CalendarPlace: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.widthTier) private var tier
    @State private var holding = DoneHolding()
    private var position: CalendarPosition { router.calendarPosition }
    @State private var reach: Day?
    @State private var weather: WeatherForecast?
    @State private var newTodo: DayPick?
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var viewport: CGSize = .zero
    private var roomy: Bool { viewport.width >= 910 && viewport.height >= 390 && typeSize <= .xLarge }
    private var selectedDay: Day? {
        switch position.view {
        case .agenda: nil
        case .week: position.weekShown.flatMap { start in
            (start...start.adding(days: 6)).contains(store.today) ? nil : start
        }
        case .month: chosen(in: position.monthShown ?? (store.today.year, store.today.month), today: store.today)
        }
    }

    private func chosen(in shown: (year: Int, month: Int), today: Day) -> Day {
        if let d = position.monthChosen, d.month == shown.month, d.year == shown.year { return d }
        if shown == (today.year, today.month) { return today }
        return Day(year: shown.year, month: shown.month, day: 1) ?? today
    }
    /// The list's height inside its bars, and Week's heading's: Week's seven rows share what's left.
    @State private var listHeight: CGFloat = 0
    @State private var weekHeading: CGFloat = 0
    private var model: TodayModel { .shared }

    var body: some View {
        @Bindable var position = position
        let view = position.view
        let today = store.today
        Group {
            if roomy, view == .week {
                wideWeek(today)
            } else if roomy, view == .month {
                wideMonth(today)
            } else {
                scrolling(view, today: today)
            }
        }
        .contentMargins(.horizontal, 0, for: .scrollContent)
        .id(view)
        .transition(.opacity)
        .padding(.horizontal, tier == .compact ? Space.xs : Space.m)
        .padding(.vertical, Space.xs)
        .background(Palette.paper.ignoresSafeArea())
        .onGeometryChange(for: CGSize.self) { $0.size } action: { viewport = $0 }
        .toolbarBackground(Palette.paper, for: .navigationBar)
        .navigationTitle("Planner")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button("To-dos", systemImage: "checklist") { router.openPlanner(todos: true) }
                    .labelStyle(.iconOnly)
            }
            ToolbarItem(placement: .principal) {
                Picker("Calendar", selection: $position.view.animation(reduceMotion ? nil : TodayViewSwitch.fade)) {
                    ForEach(TodayView.allCases) { Text($0.rawValue).tag($0) }
                }
                .pickerStyle(.segmented)
                .frame(maxWidth: 280)
            }
            if !store.cannotChange {
                ToolbarItem(placement: .topBarTrailing) {
                    Menu {
                        Button("New event", systemImage: "calendar.badge.plus") { router.present(.newEvent(day: selectedDay)) }
                        Button("New to-do", systemImage: "checklist") {
                            if let selectedDay { newTodo = DayPick(day: selectedDay) }
                            else { router.present(.newTodo(beforeEvent: nil)) }
                        }
                    } label: { Image(systemName: "plus") }
                    .accessibilityLabel("Add")
                }
            }
        }
        .sheet(item: $newTodo) { pick in NewTodoSheet(beforeEvent: nil, day: pick.day) }
        .task(id: "\(store.revision)|\(store.today)") { await model.load(store) }
        .task(id: view == .week ? WeatherConfig.from(store.household) : nil) {
            weather = nil
            guard view == .week, let config = WeatherConfig.from(store.household) else { return }
            while !Task.isCancelled {
                let forecast = await WeatherClient.shared.forecast(for: config)
                guard !Task.isCancelled else { return }
                weather = forecast
                try? await Task.sleep(for: .seconds(1800))
            }
        }
        .onChange(of: view) { _, _ in Haptics.selection() }
    }

    private func scrolling(_ view: TodayView, today: Day) -> some View {
        ScrollViewReader { proxy in
            List {
                switch view {
                case .agenda: agenda(today)
                case .week: week(today)
                case .month: month(today)
                }
            }
            .listStyle(.plain)
            .scrollContentBackground(.hidden)
            .environment(\.defaultMinListRowHeight, 0)
            .onScrollGeometryChange(for: CGFloat.self) { $0.containerSize.height - $0.contentInsets.top - $0.contentInsets.bottom } action: { _, h in
                if listHeight != h { listHeight = h }
            }
            .task(id: model.loaded) {
                guard model.loaded, let day = TodayLook.scrollTo else { return }
                TodayLook.scrollTo = nil
                if let next = model.agendaDays.first(where: { $0.day >= day }) {
                    proxy.scrollTo(DayAnchor(day: next.day), anchor: .top)
                }
            }
        }
        .frame(maxWidth: view == .agenda ? 820 : .infinity)
        .bentoSurface()
        .frame(maxWidth: .infinity)
    }

    // MARK: Agenda

    @ViewBuilder
    private func agenda(_ today: Day) -> some View {
        PersonalHeading(title: "Agenda", small: true)
            .padding(.top, Space.m).plainRow(separator: false)
        if model.cutShort || model.notWorkedOut > 0 {
            Text(model.cutShort ? "There's more on the calendar than this list can show." : "Some repeating events couldn't be worked out, so they aren't shown.")
                .hfText(.body).foregroundStyle(Palette.ink2).padding(.vertical, Space.s).plainRow(separator: false)
        } else if model.loaded && model.agendaDays.isEmpty {
            EmptyLine(text: "Nothing coming up.").padding(.vertical, Space.l).plainRow(separator: false)
        }
        let last = reach ?? today.adding(days: AgendaRows.firstReach)
        let rows = model.agendaRows
        let shown = AgendaRows.shown(rows, through: last)
        ForEach(shown) { row in
            switch row.kind {
            case .later:
                Text("Later").hfText(.lead).foregroundStyle(Palette.ink2).accessibilityAddTraits(.isHeader)
                    .padding(.top, Space.xl).plainRow(separator: false)
            case .month(_, _, let title):
                Text(title).hfText(.heading).foregroundStyle(Palette.ink2).accessibilityAddTraits(.isHeader)
                    .padding(.top, Space.s).plainRow(separator: false)
            case .heading(let d, let title):
                Button { router.push(.day(DayRoute(day: d))) } label: {
                    HStack {
                        Text(title).font(.today(17, bold: true))
                        Spacer()
                        Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(Palette.ink2)
                    }
                    .foregroundStyle(Palette.ink)
                    .frame(minHeight: Space.tapTarget).contentShape(Rectangle())
                }
                .accessibilityAddTraits(.isHeader)
                .accessibilityHint("Opens the day")
                .padding(.top, Space.xs)
                .id(DayAnchor(day: d))
                .plainRow()
            case .event(let item, let d, let words):
                eventRow(item, day: d, words: words)
            case .todo(let t, let d):
                TodoListRow(todo: t, holding: holding, shown: model.agendaByDay[d]?.todos ?? [], key: "day-\(d)", keep: true).environment(\.onAgendaGrid, true).plainRow()
            }
        }
        if shown.count < rows.count {
            Color.clear.frame(height: 1).plainRow(separator: false)
                .onAppear { reach = today.adding(days: 2 * max(AgendaRows.firstReach, today.distance(to: last))) }
        }
    }

    private func eventRow(_ item: AgendaItem, day: Day, words: EventWords? = nil) -> some View {
        Button { router.present(.event(item.event, occurrence: item.occurrence)) } label: {
            AgendaEventRow(item: item, day: day, words: words ?? EventWords(item, day: day, store: store))
        }
        .plainRow()
        .modifier(AgendaTitleRule())
    }

    // MARK: Week

    @ViewBuilder
    private func week(_ today: Day) -> some View {
        let thisWeek = TodayDays.weekStart(of: today, weekStarts: model.weekStarts)
        let start = position.weekShown ?? thisWeek
        let days = (0..<7).map { start.adding(days: $0) }
        weekBar(days, thisWeek: thisWeek)
        .padding(.top, Space.s)
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { h in
            if weekHeading != h { weekHeading = h }
        }
        .plainRow(separator: false)
        // The seven share the window's height under the heading, as on the phone (8 Week), so the week fills it
        // rather than stopping part way down.
        let height = WeekFill.rowHeight(room: listHeight - weekHeading - Space.l)
        ForEach(days, id: \.self) { d in
            // The whole row opens the day; no chevron floating a window's width from the day's words.
            Button { router.push(.day(DayRoute(day: d))) } label: {
                WeekDayRow(day: d, today: today, items: model.on(d), todos: model.todosOnDay[d] ?? [], forecast: weather?.forecast(for: d), height: height)
            }
            .sideways { moveWeek($0, from: start) }
            // Rules between days only: none after the last.
            .plainRow(separator: d != days.last)
        }
        .task(id: "\(days[0])|\(model.indexGeneration)") {
            guard model.loaded else { return }
            _ = await model.items(from: days[0], through: days[6], store: store)
        }
    }

    private func weekBar(_ days: [Day], thisWeek: Day) -> some View {
        let start = days[0]
        return calendarBar(TodayWords.weekTitle(first: start, last: days[6]),
                           unit: "week", back: start == thisWeek ? nil : "This week") {
            moveWeek($0, from: $0 == 0 ? thisWeek : start)
        }
    }

    private func wideWeek(_ today: Day) -> some View {
        let thisWeek = TodayDays.weekStart(of: today, weekStarts: model.weekStarts)
        let start = position.weekShown ?? thisWeek
        let days = (0..<7).map { start.adding(days: $0) }
        return VStack(spacing: Space.s) {
            weekBar(days, thisWeek: thisWeek)
            CalendarWeekHours(days: days, weather: weather)
                .sideways { moveWeek($0, from: start) }
                .bentoSurface()
        }
        .task(id: "\(start)|\(model.indexGeneration)") {
            guard model.loaded else { return }
            _ = await model.items(from: days[0], through: days[6], store: store)
        }
    }

    private func calendarBar(_ title: String, unit: String, back: String?, move: @escaping (Int) -> Void) -> some View {
        let layout = viewport.width < 540 || typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0))
            : AnyLayout(HStackLayout(spacing: Space.s))
        return layout {
            PersonalHeading(title: title, small: true)
            HeadingSteps(previous: "Previous \(unit)", next: "Next \(unit)", back: back, move: move)
        }
    }

    private func moveWeek(_ n: Int, from start: Day) {
        Haptics.selection()
        withAnimation(Motion.or(Motion.rowFades, reduce: reduceMotion)) { position.weekShown = start.adding(days: 7 * n) }
    }

    // MARK: Month

    @ViewBuilder
    private func month(_ today: Day) -> some View {
        let shown = position.monthShown ?? (today.year, today.month)
        let chosenDay: Day? = chosen(in: shown, today: today)
        let todos = model.todosOnDay
        monthBar(shown, today: today)
            .padding(.top, Space.s).plainRow(separator: false)
        monthGrid(shown, today: today, wide: false)
            .padding(.vertical, Space.xs)
            .plainRow(insets: EdgeInsets(top: 0, leading: Space.xxs, bottom: 0, trailing: Space.xxs))
        if let d = chosenDay, d.month == shown.month, d.year == shown.year {
            Text(TodayWords.dayHeading(d, today: today)).hfText(.heading).foregroundStyle(Palette.ink)
                .padding(.top, Space.m).padding(.bottom, Space.xs).plainRow()
            let on = model.on(d)
            let dayTodos = todos[d] ?? []
            ForEach(on.filter { AgendaPlacing.isTopOfDay($0, on: d) }) { eventRow($0, day: d) }
            ForEach(holding.list(dayTodos, key: "month")) { t in TodoListRow(todo: t, holding: holding, shown: dayTodos, key: "month").environment(\.onAgendaGrid, true).plainRow() }
            ForEach(on.filter { !AgendaPlacing.isTopOfDay($0, on: d) }) { eventRow($0, day: d) }
            if !store.cannotChange {
                Button { router.present(.newEvent(day: d)) } label: { AgendaAddLabel(text: "Add to \(TodayWords.ownDayName(d, today: today))") }
                    .plainRow(separator: false)
            }
        }
    }

    private func monthBar(_ shown: (year: Int, month: Int), today: Day) -> some View {
        calendarBar(TodayWords.monthTitle(year: shown.year, month: shown.month), unit: "month",
                    back: shown == (today.year, today.month) ? nil : "This month") { n in
            if n == 0 {
                position.monthShown = nil
                position.monthChosen = nil
            } else {
                moveMonth(n, from: shown)
            }
        }
    }

    private func wideMonth(_ today: Day) -> some View {
        let shown = position.monthShown ?? (today.year, today.month)
        return VStack(spacing: Space.s) {
            monthBar(shown, today: today)
            HStack(alignment: .top, spacing: Space.m) {
                ScrollView { monthGrid(shown, today: today, wide: true).padding(Space.s) }
                    .scrollBounceBehavior(.basedOnSize)
                    .bentoSurface()
                CalendarComingUp(day: chosen(in: shown, today: today), includeChosen: true).frame(width: 330)
            }
        }
    }

    private func monthGrid(_ shown: (year: Int, month: Int), today: Day, wide: Bool) -> some View {
        let first = Day(year: shown.year, month: shown.month, day: 1) ?? today
        let last = first.adding(days: TodayDays.daysIn(year: shown.year, month: shown.month) - 1)
        let picked = chosen(in: shown, today: today)
        return MonthGrid(year: shown.year, month: shown.month, weekStarts: model.weekStarts, today: today, chosen: picked,
                         dots: { d in
                             let items = model.on(d)
                             return items.isEmpty && model.todosOnDay[d]?.isEmpty == false ? [Palette.ink2] : dayColours(items)
                         }, tap: { d in
                             if picked == d { router.push(.day(DayRoute(day: d))) }
                             else { position.monthChosen = d }
                         }, previews: wide ? preview : nil)
            .sideways { moveMonth($0, from: shown) }
            .task(id: "\(first)|\(model.indexGeneration)") {
                guard model.loaded else { return }
                _ = await model.items(from: first, through: last.adding(days: 6), store: store)
            }
    }

    private func preview(_ d: Day) -> [String] {
        model.on(d).map { TodayWords.title($0) } + (model.todosOnDay[d] ?? []).map { $0.title }
    }

    private func moveMonth(_ n: Int, from shown: (year: Int, month: Int)) {
        Haptics.selection()
        position.monthChosen = nil
        withAnimation(Motion.or(Motion.rowFades, reduce: reduceMotion)) { position.monthShown = TodayDays.month(shown.year, shown.month, adding: n) }
    }
}

/// The steps beside a week's or a month's heading: back, an optional way to this week, and on. Plain buttons in a
/// row of their own: a ControlGroup in a list row stacked its arrows down a tall empty band.
private struct HeadingSteps: View {
    let previous: String
    let next: String
    let back: String?
    /// -1, 0 (back to this week) or 1.
    let move: (Int) -> Void

    var body: some View {
        HStack(spacing: Space.xxs) {
            step(previous, symbol: "chevron.left") { move(-1) }
            if let back {
                Button(back) { move(0) }
                    .buttonStyle(.borderless)
                    .font(.hf(.item))
                    .tint(Palette.ink)
                    .frame(minHeight: Space.tapTarget)
                    .padding(.horizontal, Space.xxs)
            }
            step(next, symbol: "chevron.right") { move(1) }
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    private func step(_ label: String, symbol: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 17, weight: .semibold))
                .foregroundStyle(Palette.ink)
                .frame(width: Space.tapTarget, height: Space.tapTarget)
                .contentShape(Rectangle())
        }
        .buttonStyle(.borderless)
        .accessibilityLabel(label)
    }
}
