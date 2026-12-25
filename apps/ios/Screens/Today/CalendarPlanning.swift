import SwiftUI

enum CalendarPlanning {
    static func weekend(_ day: Day) -> Bool { day.weekday == 1 || day.weekday == 7 }

    /// The second column stops six calendar days after the selected date, including across months.
    static func following(_ day: Day, hasItems: (Day) -> Bool) -> [Day] {
        (1...6).map { day.adding(days: $0) }.filter(hasItems)
    }

    static func wash(_ day: Day, today: Day) -> Color {
        if day == today { return Palette.capsule.opacity(0.11) }
        return weekend(day) ? Palette.paper.opacity(0.65) : .clear
    }
}

struct WeekConditions: View {
    let forecast: DayForecast

    var body: some View {
        let words = WeatherCodes.describe(code: forecast.code, isDay: true)
        HStack(spacing: 3) {
            WeatherSymbol(code: forecast.code)
            Text("\(forecast.high)° / \(forecast.low)°").tabularFigures()
        }
        .hfText(.small).foregroundStyle(Palette.ink2)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(words.label), high \(forecast.high)°, low \(forecast.low)°")
    }
}

/// A single shared time axis for all seven days. Selecting the day always gives access
/// to its full schedule, including short events and overlapping appointments.
struct CalendarWeekHours: View {
    let days: [Day]
    let weather: WeatherForecast?
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @ScaledMetric(relativeTo: .body) private var hourHeight: CGFloat = 64
    @ScaledMetric(relativeTo: .footnote) private var gutter: CGFloat = 56
    @State private var height: CGFloat = 0
    private var model: TodayModel { .shared }
    private var today: Day { store.today }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                Spacer().frame(width: gutter)
                ForEach(days, id: \.self) { d in
                    Button { router.push(.day(DayRoute(day: d))) } label: {
                        VStack(spacing: Space.xxs) {
                            Text(TodayWords.shortDay(d))
                                .font(.today(15, bold: true)).tabularFigures()
                                .foregroundStyle(d == today ? Palette.row : Palette.ink)
                                .padding(.horizontal, Space.xs).padding(.vertical, Space.xxs)
                                .background(d == today ? Palette.ink : .clear, in: Capsule())
                            if let f = weather?.forecast(for: d) { WeekConditions(forecast: f) }
                        }
                        .frame(maxWidth: .infinity, minHeight: Space.tapTarget)
                        .padding(.vertical, Space.xxs)
                        .contentShape(Rectangle())
                    }.buttonStyle(.padRow)
                    .accessibilityHint("Opens the day")
                }
            }
            Hairline()
            if days.contains(where: { !pinned($0).isEmpty || model.todosOnDay[$0]?.isEmpty == false }) {
                ScrollView {
                    HStack(alignment: .top, spacing: 0) {
                        Text("All day").hfText(.small).foregroundStyle(Palette.ink2).frame(width: gutter)
                        ForEach(days, id: \.self) { d in
                            VStack(spacing: 2) {
                                ForEach(pinned(d)) { item in
                                    Button { open(item) } label: {
                                        Text(TodayWords.title(item)).lineLimit(3)
                                            .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                                            .padding(.horizontal, Space.xxs)
                                            .background((AgendaEventRow.ruleColours(item).first ?? Palette.ink2).opacity(0.15),
                                                        in: RoundedRectangle(cornerRadius: 7))
                                    }
                                }
                                ForEach(model.todosOnDay[d] ?? []) { todo in
                                    Button { router.present(.todo(todo.id)) } label: {
                                        Label(todo.title, systemImage: "checklist").lineLimit(3)
                                            .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                                    }
                                }
                            }
                            .font(.hf(.small)).foregroundStyle(Palette.ink)
                            .buttonStyle(.padRow)
                            .padding(.horizontal, 2)
                            .frame(maxWidth: .infinity)
                        }
                    }
                    .padding(.vertical, Space.xxs)
                }
                .frame(maxHeight: max(58, height * 0.24))
                .scrollBounceBehavior(.basedOnSize)
                Hairline()
            }
            hours
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
    }

    private func pinned(_ day: Day) -> [AgendaItem] {
        model.on(day).filter { AgendaPlacing.isTopOfDay($0, on: day) }
    }

    private func open(_ item: AgendaItem) {
        router.present(.event(item.event, occurrence: item.occurrence))
    }

    private var hours: some View {
        ScrollViewReader { proxy in
            ScrollView {
                ZStack(alignment: .topLeading) {
                    VStack(spacing: 0) {
                        ForEach(0..<24, id: \.self) { h in
                            HStack(alignment: .top, spacing: 0) {
                                Text(TodayWords.clock(WallTime(day: today, hour: h, minute: 0)!, inRange: true))
                                    .hfText(.small).foregroundStyle(Palette.ink2).tabularFigures()
                                    .frame(width: gutter).offset(y: -8)
                                Hairline()
                            }
                            .frame(height: hourHeight, alignment: .top)
                            .id(HourAnchor(hour: h)).accessibilityHidden(true)
                        }
                    }
                    HStack(spacing: 0) {
                        Spacer().frame(width: gutter)
                        ForEach(days, id: \.self) { day in
                            let timed = model.on(day).filter { !AgendaPlacing.isTopOfDay($0, on: day) }
                            CalendarBlocks(day: day, today: today, items: timed, first: 0, hourHeight: hourHeight, open: open)
                                .background(CalendarPlanning.wash(day, today: today))
                                .overlay(alignment: .leading) { Rectangle().fill(Palette.hairline).frame(width: 0.5) }
                        }
                    }
                }
                .frame(height: 24 * hourHeight)
                .padding(.vertical, Space.m)
            }
            .task(id: "\(days.first?.description ?? "")|\(model.loaded)") {
                let spans = days.flatMap { d in model.on(d).compactMap { AgendaPlacing.minutes($0, on: d) } }
                let now = WallTime(.now, in: store.zone)
                let start = DayOpening.startHour(spans: spans, nowMinutes: days.contains(today) ? now.hour * 60 + now.minute : nil,
                                                 inSight: DayOpening.inSight(height * 0.7, hourHeight: hourHeight))
                await Task.yield()
                if !Task.isCancelled { proxy.scrollTo(HourAnchor(hour: start), anchor: .top) }
            }
        }
    }
}

/// Month's chosen day and the next six days with appointments or to-dos, also used beside Day.
struct CalendarComingUp: View {
    let day: Day
    var includeChosen = false
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    private var model: TodayModel { .shared }

    var body: some View {
        let following = CalendarPlanning.following(day) { !model.on($0).isEmpty || model.todosOnDay[$0]?.isEmpty == false }
        ScrollView {
            VStack(alignment: .leading, spacing: Space.s) {
                if includeChosen { section(day) }
                Text("Coming up").font(.today(17, bold: true)).foregroundStyle(Palette.ink)
                    .accessibilityAddTraits(.isHeader)
                if following.isEmpty, model.loaded {
                    Text("Nothing on in the six days after.").hfText(.body).foregroundStyle(Palette.ink2)
                }
                ForEach(following, id: \.self) { d in section(d) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(Space.m)
        }
        .id(day)
        .contentMargins(.horizontal, 0, for: .scrollContent)
        .bentoSurface()
    }

    private func section(_ d: Day) -> some View {
        let events = model.on(d)
        let todos = model.todosOnDay[d] ?? []
        return VStack(alignment: .leading, spacing: 0) {
            Button { router.push(.day(DayRoute(day: d))) } label: {
                HStack {
                    Text(TodayWords.dayHeading(d, today: store.today)).font(.today(16, bold: true))
                    Spacer()
                    Image(systemName: "chevron.right").font(.caption.bold())
                }
                .frame(minHeight: Space.tapTarget)
                .contentShape(Rectangle())
            }.accessibilityAddTraits(.isHeader)
            Hairline()
            ForEach(events) { item in
                Button { router.present(.event(item.event, occurrence: item.occurrence)) } label: {
                    HStack {
                        PersonRule(colours: AgendaEventRow.ruleColours(item))
                        VStack(alignment: .leading, spacing: 2) {
                            Text(TodayWords.weekLine(item, on: d)).hfText(.small).foregroundStyle(Palette.ink2)
                            Text(TodayWords.title(item)).hfText(.item)
                        }
                    }
                    .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                    .padding(.vertical, Space.xxs)
                    .contentShape(Rectangle())
                }
            }
            ForEach(todos) { todo in
                Button { router.present(.todo(todo.id)) } label: {
                    Label(todo.title, systemImage: "checklist").hfText(.item)
                        .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                }
            }
            if events.isEmpty && todos.isEmpty && model.loaded {
                Text("Nothing scheduled").hfText(.body).foregroundStyle(Palette.ink2).padding(.vertical, Space.xs)
            }
        }
        .buttonStyle(.padRow).foregroundStyle(Palette.ink)
    }
}
