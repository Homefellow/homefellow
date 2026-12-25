import SwiftUI

struct TodaySchedule: View {
    let snapshot: ScreenSnapshot
    let filter: RowID?
    let today: Day
    let minute: DayMinute
    let weather: WeatherForecast?
    let variant: String
    let wall: Bool
    let fitted: Bool
    let add: (() -> Void)?
    let calendar: () -> Void
    let open: (ScreenEvent) -> Void
    @Environment(\.colorScheme) private var scheme
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var width: CGFloat = 0

    private func events(_ offset: Int) -> [ScreenEvent] {
        let items = snapshot.days.first { $0.day == today.adding(days: offset) }?.events ?? []
        guard let filter else { return items }
        return items.filter { $0.involves(filter) }
    }

    var body: some View {
        let items = events(0)
        TodayTile(title: variant == "threeday" ? "Next 3 days" : "Today’s schedule",
                  count: variant == "threeday" ? nil : items.count,
                  add: add, link: wall ? "Week" : "Calendar", open: calendar, fitted: fitted, wall: wall) {
            switch variant {
            case "person":
                let people = snapshot.people.filter { p in
                    (filter == nil || filter == p.id) && (p.kind != .animal || items.contains { $0.involves(p.id) })
                }
                let other = items.filter { e in !people.contains { e.involves($0.id) } }
                let groups = people.map { p in (Optional(p), items.filter { $0.involves(p.id) }) }
                    + (other.isEmpty && !people.isEmpty ? [] : [(nil, other)])
                columns(groups.count) { i in
                    let (person, rows) = groups[i]
                    HStack {
                        if let person { ScreenFace(person: person, side: wall ? 30 : 24) }
                        Text(person?.name ?? "Family").font(.today(wall ? 19 : 16, bold: true))
                    }
                    ForEach(rows) { row($0, compact: true) }
                    if rows.isEmpty { quiet("Nothing scheduled") }
                }
            case "threeday":
                columns(3) { i in
                    let d = today.adding(days: i)
                    let rows = events(i)
                    HStack {
                        Text(i == 0 ? "Today" : TodayWords.weekday(d)).font(.today(wall ? 19 : 16, bold: true))
                        if let f = weather?.forecast(for: d) {
                            WeatherSymbol(code: f.code)
                            Text("\(f.high)° / \(f.low)°").foregroundStyle(Palette.ink2)
                        }
                    }
                    ForEach(rows) { row($0, compact: true) }
                    if rows.isEmpty { quiet("Nothing scheduled") }
                }
            default:
                timeline(items)
            }
        } foot: { EmptyView() }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }

    private func columns<Content: View>(_ n: Int, @ViewBuilder column: @escaping (Int) -> Content) -> some View {
        let across = max(1, min(n, Int(width / (wall ? 238 : 205))))
        return LazyVGrid(columns: Array(repeating: GridItem(.flexible(), alignment: .topLeading), count: across), spacing: 16) {
            ForEach(0..<n, id: \.self) { i in
                VStack(alignment: .leading, spacing: 8) { column(i) }.frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    private func timeline(_ items: [ScreenEvent]) -> some View {
        let next = items.first { ($0.start?.minutes ?? -1) >= minute.minutes }
        let tomorrow = events(1)
        return VStack(alignment: .leading, spacing: 10) {
            ForEach(items) { event in
                if event.id == next?.id { now }
                row(event, next: event.id == next?.id)
            }
            if items.isEmpty { quiet("Nothing scheduled today.") }
            else if next == nil { now }
            HStack(spacing: 10) {
                Text("Tomorrow").font(.today(wall ? 16 : 14, bold: true)).foregroundStyle(Palette.ink2)
                Rectangle().fill(Palette.hairline).frame(height: 1)
            }.padding(.top, 8)
            if tomorrow.isEmpty { quiet("Nothing scheduled yet.") }
            ForEach(tomorrow) { row($0, tomorrow: true) }
        }
    }

    private var now: some View {
        HStack(spacing: 6) {
            Text("Now \(ScreenWords.time(minute))").font(.today(wall ? 15 : 13, bold: true))
                .foregroundStyle(.white).padding(.horizontal, 8).padding(.vertical, 3)
                .background(Color(hex: 0xCB4329), in: Capsule())
            Capsule().fill(Color(hex: 0xE95B39)).frame(height: 1)
        }
    }

    private func quiet(_ title: String) -> some View {
        Text(title).font(.today(wall ? 18 : 15)).foregroundStyle(Palette.ink2).padding(.vertical, 4)
    }

    private func time(_ event: ScreenEvent) -> String {
        guard let a = event.start else { return "All day" }
        guard let b = event.end, b > a else { return ScreenWords.time(a) }
        return ScreenWords.time(a, half: a.minutes / 720 != b.minutes / 720) + " to " + ScreenWords.time(b)
    }

    private func row(_ event: ScreenEvent, next: Bool = false, compact: Bool = false, tomorrow: Bool = false) -> some View {
        let people = (event.busy.map { [$0] } ?? event.whom).compactMap { snapshot.person($0) }
        let colour = event.calendarColour.map { Palette.calendar($0) } ?? people.first?.colour.colour ?? Palette.gold
        let past = event.day == today && (event.end ?? event.start).map { $0 <= minute } == true
        let title = event.busy.map { ScreenWords.busy($0, in: snapshot) } ?? event.title ?? "Event"
        let who = event.busy == nil && variant != "person" ? ScreenWords.who(event.whom, in: snapshot) : ""
        let detail = [who, event.place ?? ""].filter { !$0.isEmpty }.joined(separator: " · ")
        let sideTime = !compact && typeSize <= .large && width >= (wall ? 456 : 370)
        let minutes = (event.start?.minutes ?? 0) - minute.minutes
        return Button { open(event) } label: {
            HStack(spacing: 10) {
                if sideTime {
                    stamp(event, next: next, minutes: minutes)
                        .frame(width: wall ? 114 : 96, alignment: .leading)
                }
                VStack(alignment: .leading, spacing: 3) {
                    if !sideTime { stamp(event, next: next, minutes: minutes) }
                    Text(title).font(.today(wall ? 20 : 17, bold: !past))
                    if !tomorrow && !detail.isEmpty {
                        Text(detail).font(.today(wall ? 16 : 14)).foregroundStyle(Palette.ink2)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if variant != "person" {
                    HStack(spacing: -5) {
                        ForEach(people.prefix(2)) { ScreenFace(person: $0, side: wall ? 34 : 26).accessibilityHidden(true) }
                    }
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            .padding(.leading, 14)
            .overlay(alignment: .leading) { Capsule().fill(colour).frame(width: 4) }
            .padding(tomorrow ? 6 : 12)
            .frame(minHeight: 44)
            // Quiet a past event with a lighter tint and weight. Fading the whole row dims its secondary text twice.
            .background(colour.opacity(tomorrow ? 0 : past ? 0.05 : scheme == .dark ? 0.16 : 0.095), in: RoundedRectangle(cornerRadius: 13))
            .overlay(RoundedRectangle(cornerRadius: 13).strokeBorder(colour.opacity(tomorrow ? 0 : 0.18)))
            .contentShape(Rectangle())
        }
    }

    private func stamp(_ event: ScreenEvent, next: Bool, minutes: Int) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(time(event)).font(.today(wall ? 16 : 14)).foregroundStyle(Palette.ink2).monospacedDigit()
            if next && (1...60).contains(minutes) {
                Text("In \(minutes) min").font(.today(wall ? 14 : 12, bold: true)).foregroundStyle(Palette.fixedInk)
                    .padding(.horizontal, 7).padding(.vertical, 2).background(Palette.windowLight, in: Capsule())
            }
        }
    }
}
