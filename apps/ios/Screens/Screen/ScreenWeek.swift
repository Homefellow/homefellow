import SwiftUI

// The week, seven days from today side by side (upright: one under another, two events across), each event's rule
// in its people's colours; and a day by person, the screen's own view: who is where, in a column each.

struct ScreenWeekView: View {
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        let s = model.snapshot
        ScreenFrame(title: "This week") {
            if m.portrait || m.size.width < 1100 {
                ScrollView {
                    VStack(spacing: 0) {
                        ForEach(Array(s.days.enumerated()), id: \.element.day) { i, d in
                            Button { model.touched(); model.sheet = .day(d.day) } label: {
                                HStack(alignment: .top, spacing: m.p(22)) {
                                    DayHead(day: d.day, today: i == 0).frame(width: m.p(132), alignment: .leading)
                                    LazyVGrid(columns: [GridItem(.flexible(), alignment: .topLeading), GridItem(.flexible(), alignment: .topLeading)], alignment: .leading, spacing: m.p(12)) {
                                        ForEach(d.events) { WeekEvent(event: $0, snapshot: s) }
                                    }
                                    if d.events.isEmpty { Text("Nothing on").font(.screen(21, .regular, m)).foregroundStyle(Palette.ink3); Spacer() }
                                }
                                .padding(.vertical, m.p(14))
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            if i < s.days.count - 1 { Rectangle().fill(Palette.hairline).frame(height: 1.5) }
                        }
                    }
                    .padding(.bottom, m.p(30))
                }
                .scrollIndicators(.hidden)
            } else {
                HStack(alignment: .top, spacing: 0) {
                    ForEach(Array(s.days.enumerated()), id: \.element.day) { i, d in
                        if i > 0 { Rectangle().fill(Palette.hairline).frame(width: 1.5) }
                        ScrollView(.vertical, showsIndicators: false) {
                            Button { model.touched(); model.sheet = .day(d.day) } label: {
                                VStack(alignment: .leading, spacing: m.p(16)) {
                                    DayHead(day: d.day, today: i == 0)
                                    ForEach(d.events) { WeekEvent(event: $0, snapshot: s) }
                                    Spacer(minLength: 0)
                                }
                                .padding(.horizontal, m.p(12))
                                .padding(.bottom, m.p(30))
                                .frame(maxWidth: .infinity, minHeight: m.p(300), alignment: .topLeading)
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            .accessibilityHint("Opens \(Wording.weekday(d.day))")
                        }
                    }
                }
                .padding(.horizontal, -m.p(14))
            }
        }
    }
}

private struct DayHead: View {
    let day: Day
    let today: Bool
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        VStack(alignment: .leading, spacing: m.p(4)) {
            HStack(spacing: m.p(10)) {
                Text(String(Wording.weekday(day).prefix(3))).font(.screen(22, .semibold, m)).foregroundStyle(today ? Palette.ink : Palette.ink2)
                Text("\(day.day)").font(.screen(34, .semibold, m))
                    .foregroundStyle(today ? Palette.sheet : Palette.ink)
                    .frame(minWidth: m.p(52), minHeight: m.p(52))
                    .background { if today { Circle().fill(Palette.ink) } }
            }
            if let f = model.weather?.forecast(for: day) {
                let desc = WeatherCodes.describe(code: f.code, isDay: true)
                HStack(spacing: m.p(6)) {
                    Image(systemName: desc.symbol)
                        .font(.system(size: m.f(18), weight: .medium))
                        .foregroundStyle(Palette.ink2)
                    Text("\(f.high)° / \(f.low)°")
                        .font(.screen(17, .medium, m))
                        .foregroundStyle(Palette.ink2)
                        .monospacedDigit()
                }
            }
        }
        .padding(.vertical, m.p(6))
    }
}

private struct WeekEvent: View {
    let event: ScreenEvent
    let snapshot: ScreenSnapshot
    @Environment(\.screenMetrics) private var m

    var body: some View {
        HStack(alignment: .top, spacing: m.p(10)) {
            ScreenRule(colours: colours, busy: event.busy != nil, width: m.p(6)).padding(.vertical, 2)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: m.p(8)) {
                    Text(timeLine).font(.screen(18, .semibold, m)).foregroundStyle(Palette.ink2)
                    if !event.whom.isEmpty, !ScreenWords.isEveryone(event.whom, in: snapshot), event.busy == nil {
                        HStack(spacing: -m.p(7)) { ForEach(event.whom, id: \.self) { ScreenFace(person: snapshot.person($0), side: m.p(24)) } }
                    }
                }
                Text(title).font(.screen(21, event.busy == nil ? .semibold : .medium, m))
                    .foregroundStyle(event.busy == nil ? Palette.ink : Palette.ink2)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    private var title: String {
        if let b = event.busy { return ScreenWords.busy(b, in: snapshot) }
        return event.title ?? "An event"
    }

    private var timeLine: String {
        guard let s = event.start else { return "All day" }
        if event.busy != nil, let e = event.end { return "\(ScreenWords.time(s, half: false)) to \(ScreenWords.time(e, half: false))" }
        return ScreenWords.time(s)
    }

    private var colours: [Color] {
        if let b = event.busy { return [snapshot.person(b)?.colour.colour ?? Palette.ink3] }
        if ScreenWords.isEveryone(event.whom, in: snapshot) { return snapshot.people.filter { $0.kind != .animal }.map(\.colour.colour) }
        return event.whom.compactMap { snapshot.person($0)?.colour.colour }
    }
}

// MARK: A day, by person

/// Who each column is for on a day: everyone with something on, and the grown-ups and children even on a quiet
/// day, so "who's free at three" has an answer. Animals only when something's for them.
enum DayColumns {
    static func people(_ events: [ScreenEvent], family: [ScreenPerson]) -> [ScreenPerson] {
        family.filter { p in p.kind != .animal || events.contains { $0.involves(p.id) && !ScreenWordsEveryone.is($0, family) } }
    }

    /// The hours the day shows: 7 am to 9 pm, stretched to hold anything earlier or later.
    static func hours(_ events: [ScreenEvent]) -> ClosedRange<Int> {
        let starts = events.compactMap(\.start).map { $0.minutes / 60 }
        let ends = events.compactMap(\.end).map { ($0.minutes + 59) / 60 }
        return min(7, starts.min() ?? 7)...max(21, min(24, ends.max() ?? 21))
    }
}

enum ScreenWordsEveryone {
    static func `is`(_ e: ScreenEvent, _ family: [ScreenPerson]) -> Bool {
        let people = family.filter { $0.kind != .animal }
        return people.count >= 3 && people.allSatisfy { e.whom.contains($0.id) }
    }
}

struct ScreenDaySheet: View {
    let day: Day
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        let s = model.snapshot
        let events = model.events(on: day)
        let people = DayColumns.people(events, family: s.people)
        let hours = DayColumns.hours(events)
        let allDay = events.filter(\.allDay)
        let timed = events.filter { !$0.allDay && $0.start != nil }
        let hasUntagged = timed.contains { e in
            !ScreenWordsEveryone.is(e, s.people) && people.indices.filter { e.involves(people[$0].id) }.isEmpty
        }
        let colCount = max(1, people.count + (hasUntagged ? 1 : 0))
        let placed = placeBlocks(timed: timed, people: people, allPeople: s.people, untaggedColumn: hasUntagged ? people.count : nil)
        ScreenSheetFrame(title: "\(Wording.longDay(day))", display: true, full: true) {
            VStack(alignment: .leading, spacing: m.p(16)) {
                HStack(spacing: m.p(14)) {
                    if !allDay.isEmpty {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: m.p(10)) {
                                Text("All day:").font(.screen(22, .semibold, m)).foregroundStyle(Palette.ink2)
                                ForEach(allDay) { e in
                                    let text = e.busy.map { ScreenWords.busy($0, in: s) } ?? e.title ?? "An event"
                                    if model.canAddEvents && e.isHomefellows && e.busy == nil {
                                        Button { model.touched(); model.sheet = .editEvent(e) } label: {
                                            Text(text).font(.screen(22, .semibold, m)).foregroundStyle(Palette.ink)
                                                .padding(.horizontal, m.p(14)).padding(.vertical, m.p(6))
                                                .background(Capsule().fill(Palette.gold.opacity(0.22)))
                                        }
                                        .buttonStyle(.plain)
                                    } else {
                                        Text(text).font(.screen(22, .regular, m)).foregroundStyle(Palette.ink2)
                                    }
                                }
                            }
                        }
                    } else {
                        Spacer()
                    }
                    if model.canAddEvents {
                        Button {
                            model.touched()
                            model.sheet = .addEvent(day)
                        } label: {
                            Label("Add event", systemImage: "plus")
                        }
                        .buttonStyle(.screenMain)
                    }
                }
                GeometryReader { geo in
                    let gutter = m.p(84)
                    let colW = (geo.size.width - gutter) / CGFloat(colCount)
                    let head = m.p(98)
                    let span = CGFloat(hours.upperBound - hours.lowerBound)
                    let hourH = (geo.size.height - head) / span
                    let y: (DayMinute) -> CGFloat = { dm in head + (CGFloat(dm.minutes) / 60 - CGFloat(hours.lowerBound)) * hourH }
                    ZStack(alignment: .topLeading) {
                        ForEach(Array(people.enumerated()), id: \.element.id) { i, p in
                            VStack(spacing: m.p(6)) {
                                ScreenFace(person: p, side: m.p(60), ringed: true)
                                Text(p.name).font(.screen(20, .semibold, m)).foregroundStyle(Palette.ink).lineLimit(1)
                            }
                            .frame(width: colW)
                            .offset(x: gutter + CGFloat(i) * colW)
                        }
                        if hasUntagged {
                            VStack(spacing: m.p(6)) {
                                Image(systemName: "house.fill")
                                    .font(.system(size: m.f(26), weight: .medium))
                                    .foregroundStyle(Palette.ink)
                                    .frame(width: m.p(60), height: m.p(60))
                                    .background(Circle().fill(Palette.paper))
                                Text("Household").font(.screen(20, .semibold, m)).foregroundStyle(Palette.ink).lineLimit(1)
                            }
                            .frame(width: colW)
                            .offset(x: gutter + CGFloat(people.count) * colW)
                        }
                        Rectangle().fill(Palette.hairline).frame(height: 2).offset(y: head - 12)
                        ForEach(Array(stride(from: hours.lowerBound, through: hours.upperBound, by: 2)), id: \.self) { h in
                            HStack(spacing: m.p(8)) {
                                Text(ScreenWords.time(DayMinute(h % 24))).font(.screen(17, .semibold, m)).foregroundStyle(Palette.ink2)
                                Rectangle().fill(Palette.hairline).frame(height: 1)
                            }
                            .offset(y: head + CGFloat(h - hours.lowerBound) * hourH - m.p(11))
                        }
                        ForEach(placed) { block in
                            let e = block.event
                            let top = y(e.start!)
                            let bottom = max(top + m.p(40), y(e.end ?? DayMinute(e.start!.minutes / 60 + 1, e.start!.minutes % 60)))
                            let c: Color = e.busy.flatMap { s.person($0)?.colour.colour }
                                ?? (block.run.count == 1 && block.run.lowerBound < people.count ? people[block.run.lowerBound].colour.colour : (e.isHomefellows ? Palette.gold : Palette.ink))
                            let totalW = colW * CGFloat(block.run.count) - m.p(10)
                            let laneW = totalW / CGFloat(block.of)
                            DayBlock(event: e, snapshot: s, colour: c, brief: bottom - top < m.p(56))
                                .frame(width: max(0, laneW - (block.of > 1 ? 4 : 0)), height: bottom - top)
                                .offset(x: gutter + CGFloat(block.run.lowerBound) * colW + m.p(5) + CGFloat(block.lane) * laneW, y: top)
                                .onTapGesture {
                                    if model.canAddEvents && e.isHomefellows && e.busy == nil {
                                        model.touched()
                                        model.sheet = .editEvent(e)
                                    }
                                }
                        }
                        if day == model.today, !model.dimmed {
                            let now = DayMinute(ScreenClock.now(), calendar: model.calendar)
                            if now.minutes / 60 >= hours.lowerBound, now.minutes / 60 < hours.upperBound {
                                HStack(spacing: 0) {
                                    Circle().fill(Palette.ink).frame(width: 12, height: 12)
                                    Rectangle().fill(Palette.ink).frame(height: 2)
                                }
                                .frame(width: geo.size.width - gutter + m.p(14))
                                .offset(x: gutter - m.p(14), y: y(now) - 6)
                            }
                        }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                }
            }
        }
    }

    private struct PlacedBlock: Identifiable {
        let id: String
        let event: ScreenEvent
        let run: ClosedRange<Int>
        let lane: Int
        let of: Int
    }

    /// Places every timed event into its column runs (putting untagged events in the Household column) and lays out
    /// simultaneous events in the same run side-by-side so they never overlap.
    private func placeBlocks(timed: [ScreenEvent], people: [ScreenPerson], allPeople: [ScreenPerson], untaggedColumn: Int?) -> [PlacedBlock] {
        struct Entry { let key: String; let event: ScreenEvent; let run: ClosedRange<Int>; let start: Int; let end: Int }
        var entries: [Entry] = []
        for e in timed {
            guard let start = e.start else { continue }
            let endMin = max(start.minutes + 30, e.end?.minutes ?? (start.minutes + 60))
            var cols = ScreenWordsEveryone.is(e, allPeople) ? Array(people.indices) : people.indices.filter { e.involves(people[$0].id) }
            if cols.isEmpty, let u = untaggedColumn { cols = [u] }
            for run in columnRuns(cols) {
                entries.append(Entry(key: "\(e.id)|\(run.lowerBound)-\(run.upperBound)", event: e, run: run, start: start.minutes, end: endMin))
            }
        }
        // Group by overlapping column ranges and assign side-by-side lanes per run.
        var out: [PlacedBlock] = []
        let byRun = Dictionary(grouping: entries) { $0.run }
        for (run, group) in byRun {
            let lanes = AgendaPlacing.columns(group.map { ($0.key, $0.start, $0.end) })
            for item in group {
                let l = lanes[item.key] ?? (0, 1)
                out.append(PlacedBlock(id: item.key, event: item.event, run: run, lane: l.column, of: l.of))
            }
        }
        return out
    }

    /// Columns next to each other joined into runs, so an event for Sam and Jo is one block across both.
    private func columnRuns(_ cols: [Int]) -> [ClosedRange<Int>] {
        var runs: [ClosedRange<Int>] = []
        for c in cols.sorted() {
            if let last = runs.last, last.upperBound == c - 1 { runs[runs.count - 1] = last.lowerBound...c } else { runs.append(c...c) }
        }
        return runs
    }
}

private struct DayBlock: View {
    let event: ScreenEvent
    let snapshot: ScreenSnapshot
    let colour: Color
    let brief: Bool
    @Environment(\.screenMetrics) private var m

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(event.busy.map { ScreenWords.busy($0, in: snapshot) } ?? event.title ?? "")
                .font(.screen(19, event.busy == nil ? .semibold : .medium, m)).foregroundStyle(event.busy == nil ? Palette.ink : Palette.ink2)
            if !brief, let s = event.start {
                Text([ScreenWords.time(s) + (event.end.map { " to " + ScreenWords.time($0) } ?? ""), event.place].compactMap { $0 }.joined(separator: ". "))
                    .font(.screen(16, .medium, m)).foregroundStyle(Palette.ink2)
            }
        }
        .padding(.leading, m.p(14)).padding(.trailing, m.p(8)).padding(.vertical, m.p(5))
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(RoundedRectangle(cornerRadius: 12).fill(colour.opacity(event.busy == nil ? 0.16 : 0.1)))
        .overlay(alignment: .leading) { Rectangle().fill(colour).frame(width: 5).clipShape(.rect(topLeadingRadius: 12, bottomLeadingRadius: 12)) }
        .clipped()
        .accessibilityElement(children: .combine)
    }
}
