import SwiftUI

// Today's Week and Month (section 8). Week: the seven days as rows, the day and date on the left ("Tue 24"), its
// events as short lines on the right; swiping sideways moves a week; tapping a day opens it. Month: the month's
// name, the grid of days with dots for what's on; swiping moves a month; tapping a day puts its events and to-dos
// under the grid with "Add to Thursday"; tapping it again opens the day.

/// One day of Week: "Tue 24" (today's date in an ink circle) and up to four short lines ("9 am Dentist").
struct WeekDayRow: View {
    let day: Day
    let today: Day
    let items: [AgendaItem]
    let todos: [DueTodo]
    var forecast: DayForecast? = nil
    /// How tall the row stands at least: the seven share the screen's height (`WeekFill`), its contents centred.
    var height: CGFloat = Space.tapTarget
    @Environment(\.dynamicTypeSize) private var typeSize
    private static let most = 4

    var body: some View {
        let isToday = day == today
        let layout = typeSize > .xLarge ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xs)) : AnyLayout(HStackLayout(alignment: .top, spacing: Space.s))
        layout {
            VStack(alignment: .leading, spacing: Space.xxs) {
                HStack(spacing: Space.xxs) {
                    Text(TodayWords.shortDay(day).split(separator: " ").first.map(String.init) ?? "")
                        .hfText(.item).foregroundStyle(Palette.ink).lineLimit(1).fixedSize()
                    Text("\(day.day)")
                        .hfText(.item)
                        .tabularFigures()
                        .lineLimit(1)
                        .fixedSize()
                        .foregroundStyle(isToday ? Palette.sheet : Palette.ink)
                        .padding(.horizontal, isToday ? Space.xs : 0)
                        .background(Capsule().fill(isToday ? Palette.ink : .clear))
                }
                if let forecast { WeekConditions(forecast: forecast) }
            }
            .frame(width: typeSize > .xLarge ? nil : 96, alignment: .leading)
            VStack(alignment: .leading, spacing: Space.xxs) {
                let lines: [(time: String?, text: String, colours: [Color], isTodo: Bool)] =
                    items.map { (TodayWords.weekLine($0, on: day), TodayWords.title($0), AgendaEventRow.ruleColours($0), false) } +
                    todos.map { (nil, $0.title, [Palette.ink2], true) }
                ForEach(Array(lines.prefix(Self.most).enumerated()), id: \.offset) { _, l in
                    HStack(alignment: .center, spacing: Space.xs) {
                        // One marker column for a to-do's dot and an event's rule, so every title starts on one edge.
                        Group {
                            if l.isTodo {
                                CalendarDot(colour: Palette.ink2, size: 6)
                            } else {
                                PersonRule(colours: l.colours).frame(height: 14)
                            }
                        }
                        .frame(width: 6)
                        // The time in ink 2 before the title in ink, so the column scans.
                        (l.time.map { Text($0 + " ").monospacedDigit().foregroundStyle(Palette.ink2) } ?? Text(""))
                            .font(.hf(.body)) + Text(l.text).foregroundStyle(Palette.ink).font(.hf(.body))
                    }
                    .lineLimit(typeSize.isAccessibilitySize ? nil : 2)
                }
                if lines.count > Self.most {
                    Text("\(lines.count - Self.most) more").hfText(.body).foregroundStyle(Palette.ink2)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.vertical, Space.xs)
        // The day and its lines stand in the middle of the row's share of the height, level with the row's chevron,
        // never hung at the top of a hollow band with the chevron below them.
        .frame(minHeight: height, alignment: .center)
        .padding(.horizontal, Space.xs)
        .background(CalendarPlanning.wash(day, today: today), in: RoundedRectangle(cornerRadius: 12))
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityLabel(accessibility)
    }

    /// "9 am Dentist", "All day School holiday", "1 pm Jo is busy".
    private func line(_ item: AgendaItem) -> String {
        "\(TodayWords.weekLine(item, on: day)) \(TodayWords.title(item))"
    }

    private var accessibility: String {
        let what = items.map { line($0) } + todos.map(\.title)
        let weather = forecast.map { [WeatherCodes.describe(code: $0.code, isDay: true).label, "High \($0.high)°, low \($0.low)°"] } ?? []
        return ([day == today ? "Today, \(TodayWords.longDay(day))" : TodayWords.longDay(day)] + weather + what).joined(separator: ", ")
    }
}

/// How tall Week's seven day rows stand, so the week fills the screen under the controls rather than ending over a
/// band of empty paper: each a seventh of the room, at least 52 pt and at most 104 (the guide's 8 Week).
enum WeekFill {
    static let least: CGFloat = 52
    static let most: CGFloat = 104

    /// `room` is the height left for the seven rows; nothing measured yet (0 or less) gives the least.
    static func rowHeight(room: CGFloat) -> CGFloat {
        guard room > 0 else { return least }
        return min(most, max(least, (room / 7).rounded(.down)))
    }
}

/// Month's grid: the weekday letters, then the weeks; today in an ink circle, the chosen day on a light wash, up to
/// three dots under a day for what's on.
struct MonthGrid: View {
    let year: Int
    let month: Int
    let weekStarts: String?
    let today: Day
    let chosen: Day?
    let dots: (Day) -> [Color]
    let tap: (Day) -> Void
    var previews: ((Day) -> [String])? = nil

    var body: some View {
        let weeks = TodayDays.monthGrid(year: year, month: month, weekStarts: weekStarts)
        let letters = TodayDays.week(of: weeks.first?.compactMap { $0 }.first ?? today, weekStarts: weekStarts).map(TodayWords.stripLetter)
        Grid(horizontalSpacing: 0, verticalSpacing: Space.xxs) {
            // Seven columns can't hold two-digit dates past the first accessibility size on a phone: the grid stops
            // growing there (each day still reads its full date to VoiceOver).
            GridRow {
                ForEach(Array(letters.enumerated()), id: \.offset) { _, l in
                    Text(l).hfText(.small).foregroundStyle(Palette.ink2).frame(maxWidth: .infinity).accessibilityHidden(true)
                }
            }
            ForEach(Array(weeks.enumerated()), id: \.offset) { _, week in
                GridRow {
                    ForEach(Array(week.enumerated()), id: \.offset) { _, d in
                        if let d { cell(d) } else { Color.clear.frame(maxWidth: .infinity, minHeight: Space.tapTarget) }
                    }
                }
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
    }

    private func cell(_ d: Day) -> some View {
        let isToday = d == today
        let titles = previews?(d)
        return Button { Haptics.selection(); tap(d) } label: {
        VStack(spacing: 3) {
            Text("\(d.day)")
                .hfText(.item)
                .tabularFigures()
                .lineLimit(1)
                .fixedSize()
                .foregroundStyle(isToday ? Palette.sheet : Palette.ink)
                .padding(Space.xxs)
                .frame(minWidth: 34, minHeight: 34)
                .background(Circle().fill(isToday ? Palette.ink : .clear))
            HStack(spacing: 3) {
                ForEach(Array(dots(d).prefix(3).enumerated()), id: \.offset) { _, c in CalendarDot(colour: c, size: 5) }
            }
            .frame(height: 5)
            if let titles {
                VStack(alignment: .leading, spacing: 2) {
                    ForEach(Array(titles.prefix(2).enumerated()), id: \.offset) { _, title in
                        Text(title).hfText(.small).foregroundStyle(Palette.ink)
                            .lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                    }
                    if titles.count > 2 { Text("+\(titles.count - 2)").hfText(.small).foregroundStyle(Palette.ink2) }
                }
                .padding(.horizontal, Space.xxs)
                .frame(maxWidth: .infinity, minHeight: 56, alignment: .topLeading)
            }
        }
        .frame(maxWidth: .infinity, minHeight: Space.tapTarget)
        .padding(.vertical, 2)
        .background(CalendarPlanning.wash(d, today: today), in: RoundedRectangle(cornerRadius: 10))
        .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(d == chosen ? Palette.ink : .clear, lineWidth: 1.5))
        .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
        .accessibilityLabel(isToday ? "Today, \(TodayWords.longDay(d))" : TodayWords.longDay(d))
        .accessibilityValue(titles?.joined(separator: ", ") ?? (dots(d).isEmpty ? "" : "Something on"))
        .accessibilityAddTraits(d == chosen ? .isSelected : [])
    }
}

/// Up to three colours for what's on a day: each person's colour, busy-only owner, gold for Homefellow's own, or ink 3.
func dayColours(_ items: [AgendaItem]) -> [Color] {
    var keys: [String] = []
    var out: [Color] = []
    func add(_ key: String, _ colour: Color) {
        guard !keys.contains(key), out.count < 3 else { return }
        keys.append(key)
        out.append(colour)
    }
    for item in items {
        let people = item.forWhom.compactMap(\.colour)
        if !people.isEmpty {
            for word in people { add("p:\(word)", Palette.person(word)) }
        } else if item.isBusyOnly, let owner = item.calendar?.busyOwner?.colour ?? item.calendar?.whose?.colour {
            add("p:\(owner)", Palette.person(owner))
        } else if let colour = item.calendar?.colour {
            add("c:\(colour)", Palette.calendar(colour))
        } else if item.isHomefellows {
            add("gold", Palette.gold)
        } else {
            add("none", Palette.ink3)
        }
    }
    return out
}

/// A sideways swipe, for Week's and Month's "swiping moves": -1 back, 1 on.
struct SidewaysSwipe: ViewModifier {
    let move: (Int) -> Void
    func body(content: Content) -> some View {
        content.simultaneousGesture(DragGesture(minimumDistance: 30).onEnded { g in
            guard abs(g.translation.width) > 2 * abs(g.translation.height), abs(g.translation.width) > 60 else { return }
            move(g.translation.width < 0 ? 1 : -1)
        })
    }
}

extension View {
    func sideways(_ move: @escaping (Int) -> Void) -> some View { modifier(SidewaysSwipe(move: move)) }
}
