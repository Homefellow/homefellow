import AppKit
import SwiftUI

// Unified Composable Today Bento (ADR 006) on macOS:
// - Viewport-locked 12×2 Bento grid at every size the window goes (from 900 by 640: the schedule beside a column
//   of cards with the sidebar open, the full grid with it folded or in a wider window), falling back to a vertical
//   stack only in a place too narrow or too short for two cards (an inspector open beside a small window).
// - Elevated MacPalette.row cards on the warm MacPalette.paper canvas, subtle 1-pixel border, zero clutter.
// - Each card renders multiple UI variants over the same underlying household data (Calendar: timeline / person /
//   threeday; To-dos: list / compact; Chores: dots / list; Groceries: list / twocol; Photo: frame; Note: sticky).
// - Customize drawer slides in on demand, revealing card-level ↻ style pills only while open.

// MARK: Bento Grid Engine

/// Computes how active Bento placements partition the landscape 12×2 viewport without overflowing or leaving
/// dangling cards.
enum MacBentoTopology {
    /// One tall `6x2` card on the left half; remaining cards packed cleanly into 1 or 2 rows on the right half.
    case splitHalf(left: WidgetPlacement, rightTop: [WidgetPlacement], rightBottom: [WidgetPlacement])
    /// Full-width rows (`12x1` or balanced multi-column top row, balanced multi-column bottom row).
    case rows(top: [WidgetPlacement], bottom: [WidgetPlacement])

    static func arrange(_ active: [WidgetPlacement]) -> MacBentoTopology {
        guard !active.isEmpty else { return .rows(top: [], bottom: []) }
        if let leftIdx = active.firstIndex(where: { $0.size == .leftHalf }) {
            let left = active[leftIdx]
            let others = active.enumerated().filter { $0.offset != leftIdx }.map(\.element)
            var top: [WidgetPlacement] = []
            var bottom: [WidgetPlacement] = []
            var topCols = 0
            for w in others {
                let cols = min(6, w.size.columns)
                if top.isEmpty || (topCols + cols <= 6 && bottom.isEmpty) {
                    top.append(w)
                    topCols += cols
                } else {
                    bottom.append(w)
                }
            }
            return .splitHalf(left: left, rightTop: top, rightBottom: bottom)
        }

        // Row-band topology: pack up to 12 cols in the top row, the rest in the bottom row.
        var top: [WidgetPlacement] = []
        var bottom: [WidgetPlacement] = []
        var topCols = 0
        for w in active {
            let cols = w.size.columns
            if top.isEmpty || (topCols + cols <= 12 && bottom.isEmpty) {
                top.append(w)
                topCols += cols
            } else {
                bottom.append(w)
            }
        }
        return .rows(top: top, bottom: bottom)
    }
}

/// The bento's own measures.
enum MacBento {
    /// Under this the cards stand one over another and scroll: narrower than two readable cards, or shorter than
    /// two rows of a card's least height. The window at its least (900 by 640) is inside it either way, the offer's
    /// bar over the board included.
    static let stacksUnder = CGSize(width: 620, height: 340)
    /// From this width the grid is whole (the tall card beside two rows of cards); under it, the tall card beside
    /// one column of cards that scrolls.
    static let fullFrom: CGFloat = 840
    /// The least a card in that column is high: its heading and four rows (two children's chores, four to-dos).
    static let cardLeast: CGFloat = 240
}

/// Renders the active Today Bento cards inside the available viewport.
struct MacBentoGrid<CardContent: View>: View {
    let placements: [WidgetPlacement]
    let gutter: CGFloat = MacPage.gutter
    @ViewBuilder let card: (WidgetPlacement) -> CardContent

    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let h = geo.size.height
            let stacked = w < MacBento.stacksUnder.width || h < MacBento.stacksUnder.height
            let tightSplit = !stacked && w < MacBento.fullFrom

            let topology = MacBentoTopology.arrange(placements)
            let full: Bool = if case .splitHalf = topology { !stacked && !tightSplit } else { false }
            Group {
                if stacked {
                    MacCardScroll {
                        VStack(alignment: .leading, spacing: gutter) {
                            ForEach(placements) { p in
                                card(p)
                                    .frame(minHeight: p.id == "schedule" ? 320 : 210)
                            }
                        }
                    }
                } else {
                    switch topology {
                    case .splitHalf(let left, let rightTop, let rightBottom):
                        // Give right-side cards 55% on wide screens so To-dos/Chores/Groceries titles never feel cramped.
                        let leftShare: CGFloat = tightSplit ? 0.5 : 0.44
                        let leftWidth = max(290, (w - gutter) * leftShare)
                        let rightWidth = max(280, w - gutter - leftWidth)
                        let rightCards = rightTop + rightBottom
                        HStack(alignment: .top, spacing: gutter) {
                            card(left)
                                .frame(width: leftWidth, height: h)
                            if !rightCards.isEmpty {
                                if tightSplit {
                                    ScrollView {
                                        VStack(spacing: gutter) {
                                            ForEach(rightCards) { item in
                                                // Half the board's height each while that holds a card whole; in a
                                                // short window a card keeps its own height and the next shows under
                                                // it, the column scrolling, never two cards cut at their feet.
                                                card(item)
                                                    .frame(width: rightWidth, height: max(MacBento.cardLeast, (h - gutter) * 0.5))
                                            }
                                        }
                                    }
                                    .scrollIndicators(.hidden)
                                    .frame(width: rightWidth, height: h)
                                } else {
                                    VStack(spacing: gutter) {
                                        if !rightTop.isEmpty {
                                            let rowH = rightBottom.isEmpty ? h : max(160, (h - gutter) * 0.5)
                                            weightedRow(rightTop, width: rightWidth, height: rowH)
                                        }
                                        if !rightBottom.isEmpty {
                                            let rowH = rightTop.isEmpty ? h : max(160, h - gutter - max(160, (h - gutter) * 0.5))
                                            weightedRow(rightBottom, width: rightWidth, height: rowH)
                                        }
                                    }
                                    .frame(width: rightWidth, height: h)
                                }
                            }
                        }

                    case .rows(let top, let bottom):
                        VStack(spacing: gutter) {
                            if !top.isEmpty {
                                let topH = bottom.isEmpty ? h : max(200, (h - gutter) * 0.54)
                                weightedRow(top, width: w, height: topH)
                            }
                            if !bottom.isEmpty {
                                let bottomH = top.isEmpty ? h : max(170, h - gutter - max(200, (h - gutter) * 0.54))
                                weightedRow(bottom, width: w, height: bottomH)
                            }
                        }
                    }
                }
            }
            .boardColumns(stacked ? 1 : (full ? 3 : 2), wider: full, paper: MacPalette.paper)
        }
    }

    @ViewBuilder
    private func weightedRow(_ items: [WidgetPlacement], width: CGFloat, height: CGFloat) -> some View {
        let totalCols = max(1, items.reduce(0) { $0 + $1.size.columns })
        let availableWidth = max(0, width - gutter * CGFloat(max(0, items.count - 1)))
        HStack(spacing: gutter) {
            ForEach(items) { item in
                let share = availableWidth * CGFloat(item.size.columns) / CGFloat(totalCols)
                card(item)
                    .frame(width: max(120, share), height: height)
            }
        }
    }
}

// MARK: Shared Bento Card Chrome

/// One crisp Bento card on the warm paper canvas, with optional header action and a quiet `↻` variant pill
/// revealed only while Customize is open.
struct MacBentoCard<Trailing: View, Content: View>: View {
    let title: String
    var countBadge: String? = nil
    var customizing: Bool = false
    var variantLabel: String? = nil
    var onCycleVariant: (() -> Void)? = nil
    var tintSurface: Color? = nil
    var padded: Bool = true
    @ViewBuilder var trailing: Trailing
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !title.isEmpty {
                HStack(alignment: .center, spacing: MacSpace.xs) {
                    Text(title)
                        .macText(.heading)
                        .foregroundStyle(MacPalette.ink)
                        .lineLimit(1)
                        .accessibilityAddTraits(.isHeader)
                    if let countBadge, let count = Int(countBadge) {
                        MacCountChip(count)
                    }
                    Spacer(minLength: MacSpace.xs)
                    if customizing, let variantLabel, let onCycleVariant {
                        Button(action: onCycleVariant) {
                            HStack(spacing: MacSpace.xxs) {
                                Image(systemName: "arrow.trianglehead.2.clockwise")
                                    .font(.system(size: 10, weight: .semibold))
                                Text(variantLabel)
                                    .macText(.small)
                            }
                            .foregroundStyle(MacPalette.fixedInk)
                            .padding(.horizontal, MacSpace.xs)
                            .frame(height: 22)
                            .background(MacPalette.sun, in: Capsule())
                            .contentShape(Capsule())
                        }
                        .buttonStyle(.macTileHover(.capsule))
                        .help("Switch card style")
                    } else {
                        trailing
                    }
                }
                .frame(minHeight: MacSpace.l)
                .padding(.horizontal, MacCard.padding)
                .padding(.top, MacSpace.s)
                .padding(.bottom, MacSpace.xs)
            }
            if padded {
                content
                    .padding(.horizontal, MacCard.padding)
                    .padding(.bottom, MacCard.padding)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            } else {
                content
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            }
        }
        .macCard(tint: tintSurface, clips: !padded)
        // While Customize is open, each card wears a dashed ink outline: this is what can be changed.
        .overlay {
            if customizing {
                RoundedRectangle(cornerRadius: MacCard.radius, style: .continuous)
                    .strokeBorder(MacPalette.ink.opacity(0.38), style: StrokeStyle(lineWidth: 1.5, dash: [5, 4]))
                    .allowsHitTesting(false)
            }
        }
    }
}

// MARK: 1. Calendar / Schedule Bento Card

enum MacTodayFilter {
    static func includes(_ event: AgendaItem, person: RowID) -> Bool {
        if event.isBusyOnly {
            return (event.calendar?.busyOwner?.entity ?? event.calendar?.whose?.entity) == person
        }
        return event.forWhom.contains { $0.entity == person }
    }

    static func tasks(_ rows: [DueTodo], person: RowID?) -> [DueTodo] {
        guard let person else { return rows }
        return rows.filter { $0.who == person }
    }

    static func children(_ day: ChoresDay?, person: RowID?) -> [ChildChores] {
        (day?.children ?? []).filter { person == nil || $0.child == person }
    }
}

struct MacBentoScheduleCard: View {
    let variant: String
    let store: HomeStore
    @Bindable var router: MacRouter
    let selectedPerson: RowID?
    let forecast: WeatherForecast?
    let customizing: Bool
    let variantLabel: String?
    let onCycleVariant: (() -> Void)?

    private var model: TodayModel { .shared }

    var body: some View {
        let title: String = switch variant {
        case "person": "Today by person"
        case "threeday": "Next 3 days"
        default: "Today's schedule"
        }
        let todayItems = filtered(model.on(store.today))

        MacBentoCard(
            title: title,
            countBadge: variant == "threeday" ? nil : (todayItems.isEmpty ? nil : "\(todayItems.count)"),
            customizing: customizing,
            variantLabel: variantLabel,
            onCycleVariant: onCycleVariant
        ) {
            HStack(spacing: MacSpace.xs) {
                if !store.cannotChange {
                    Button { router.activeSheet = .newEvent(store.today) } label: {
                        Image(systemName: "plus")
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(MacPalette.ink2)
                            .frame(width: MacSpace.l, height: MacSpace.l)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.macGlyphHover)
                    .help("New event")
                    .accessibilityLabel("New event")
                }
                MacPanelLink("Calendar") { router.section = .calendar }
            }
        } content: {
            if TodayOffers.showsInvitation(
                loaded: model.loaded,
                householdHasCalendars: !model.calendars.isEmpty,
                cannotChange: store.cannotChange,
                access: store.calendars.access,
                nothingToConnect: store.calendars.nothingToConnect
            ) && todayItems.isEmpty {
                connectCalendarsEmpty
            } else {
                switch variant {
                case "person":
                    personColumnsView(todayItems)
                case "threeday":
                    threeDayView
                default:
                    timelineView(todayItems)
                }
            }
        }
    }

    private func filtered(_ items: [AgendaItem]) -> [AgendaItem] {
        guard let person = selectedPerson else { return items }
        return items.filter { MacTodayFilter.includes($0, person: person) }
    }

    /// No calendars yet and nothing today: what connecting gives, and the way to do it (quiet: Today's sun is its +).
    private var connectCalendarsEmpty: some View {
        MacEmptyState(symbol: "calendar", title: "Everyone's week, in one place.",
                      line: "Connect the calendars you already use so everyone sees what's ahead.", centred: true, sunny: true, compact: true) {
            Button("Connect calendars") { router.activeSheet = .calendars }
                .buttonStyle(.macCapsule)
        }
        .frame(maxHeight: .infinity)
    }

    // MARK: Timeline variant (live wall-clock Now indicator in household time zone)

    /// How many of tomorrow's events the timeline names under today's.
    static let tomorrowShown = 4

    private func timelineView(_ items: [AgendaItem]) -> some View {
        let allDay = items.filter(\.allDay)
        let timed = items.filter { !$0.allDay }
        // Under today, a quiet look at tomorrow, so a light day's card reads on rather than ending in blank paper.
        let tomorrow = store.today.adding(days: 1)
        let next = filtered(model.on(tomorrow))

        return TimelineView(.periodic(from: .now, by: 60)) { context in
            let nowWall = WallTime(context.date, in: store.zone)
            let nowMinutes = nowWall.hour * 60 + nowWall.minute
            let nowLabel = TodayWords.clock(nowWall, inRange: true)
            let spans: [(item: AgendaItem, start: Int, end: Int)] = timed.map { item in
                let m = AgendaPlacing.minutes(item, on: store.today)
                return (item: item, start: m?.start ?? 0, end: m?.end ?? 24 * 60)
            }
            let anyInProgress = spans.contains { $0.start <= nowMinutes && nowMinutes < $0.end }
            let firstUpcomingIdx = spans.firstIndex { $0.start > nowMinutes }

            Group {
                if items.isEmpty && next.isEmpty {
                    // Nothing today or tomorrow: said warmly, with the way to put something on the day.
                    MacEmptyState(symbol: "sun.max", title: "A clear day ahead.", line: "Nothing on the calendar for today.",
                                  centred: true, sunny: true, compact: true) {
                        if !store.cannotChange {
                            Button { router.activeSheet = .newEvent(store.today) } label: { MacHeaderLabel("New event") }
                                .buttonStyle(.macCapsule)
                        }
                    }
                    .frame(maxHeight: .infinity)
                } else {
                    ScrollView {
                        VStack(alignment: .leading, spacing: MacSpace.xs) {
                            if items.isEmpty {
                                Text("Nothing on the calendar for today.")
                                    .macText(.body)
                                    .foregroundStyle(MacPalette.ink2)
                                    .padding(.vertical, MacSpace.xs)
                            }
                            if !allDay.isEmpty {
                                VStack(alignment: .leading, spacing: 6) {
                                    ForEach(allDay) { item in
                                        timelineEventCard(item, past: false, liveNow: false, upNextMinutes: nil)
                                    }
                                }
                                if !timed.isEmpty {
                                    MacHairline().padding(.vertical, 2)
                                }
                            }

                            ForEach(Array(spans.enumerated()), id: \.element.item.id) { idx, entry in
                                if !anyInProgress, let firstUpcomingIdx, idx == firstUpcomingIdx {
                                    nowDivider(label: nowLabel)
                                }
                                let isPast = entry.end <= nowMinutes
                                let isLive = entry.start <= nowMinutes && nowMinutes < entry.end
                                let minsUntil: Int? = {
                                    guard !anyInProgress, idx == firstUpcomingIdx else { return nil }
                                    let delta = entry.start - nowMinutes
                                    return (1...60).contains(delta) ? delta : nil
                                }()
                                timelineEventCard(entry.item, past: isPast, liveNow: isLive, upNextMinutes: minsUntil)
                            }

                            if !anyInProgress, firstUpcomingIdx == nil, !spans.isEmpty {
                                nowDivider(label: nowLabel)
                            }

                            if !next.isEmpty {
                                tomorrowTail(next, day: tomorrow)
                            }
                        }
                        .padding(.vertical, 2)
                    }
                    .scrollIndicators(.hidden)
                }
            }
        }
    }

    /// Now, between what's done and what's next: the coral pill with the time, its line running on to the card's edge.
    private func nowDivider(label: String) -> some View {
        HStack(spacing: 6) {
            MacNowPill(words: "Now \(label)")
            Capsule()
                .fill(MacNow.colour.opacity(0.55))
                .frame(height: 1.5)
        }
        .padding(.vertical, 2)
        .accessibilityHidden(true)
    }

    private func timelineEventCard(_ item: AgendaItem, past: Bool, liveNow: Bool, upNextMinutes: Int?) -> some View {
        let accent = eventAccent(item)
        let words = EventWords(item, day: store.today, store: store)
        let chosen = router.opened == .event(item.event, occurrence: item.occurrence)
        let shape = RoundedRectangle(cornerRadius: MacCard.inner + 2, style: .continuous)

        return Button { router.openEvent(item.event, occurrence: item.occurrence) } label: {
            HStack(alignment: .top, spacing: MacSpace.s) {
                Capsule(style: .continuous)
                    .fill(accent)
                    .frame(width: 4)

                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    Text(words.column)
                        .font(.custom("Onest-Medium", size: 12))
                        .foregroundStyle(MacPalette.ink2)
                        .monospacedDigit()
                        .lineLimit(1)
                    if liveNow {
                        MacNowPill(words: "Now")
                    } else if let mins = upNextMinutes {
                        Text("In \(mins) min")
                            .font(.custom("Onest-SemiBold", size: 10))
                            .foregroundStyle(MacPalette.fixedInk)
                            .monospacedDigit()
                            .padding(.horizontal, 6)
                            .frame(height: 16)
                            .background(MacPalette.sun, in: Capsule())
                    }
                }
                .frame(width: 78, alignment: .leading)

                VStack(alignment: .leading, spacing: 2) {
                    Text(words.title)
                        .font(past ? .custom("Onest-Regular", size: 14, relativeTo: .body) : .macRowTitle)
                        .foregroundStyle(MacPalette.ink)
                        .lineLimit(2)
                        .fixedSize(horizontal: false, vertical: true)
                    if let second = words.secondLine {
                        Text(MacAgendaEventRow.unbroken(second))
                            .font(.custom("Onest-Regular", size: 12))
                            .foregroundStyle(MacPalette.ink2)
                            .lineLimit(1)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)

                if !words.faces.isEmpty {
                    HStack(spacing: -6) {
                        ForEach(words.faces.prefix(3), id: \.id) { f in
                            MacAvatarView(store: store, id: f.id, name: f.name, picture: f.picture, size: 26)
                                .overlay(Circle().strokeBorder(MacPalette.row, lineWidth: 1.5))
                        }
                    }
                }
            }
            .padding(.leading, MacSpace.xs)
            .padding(.trailing, MacSpace.s)
            .padding(.vertical, MacSpace.xs + 2)
            .frame(minHeight: 52)
            // The calendar stripe stays visible when Now changes the outline.
            .background {
                shape.fill(MacPalette.row)
                    .overlay(shape.fill(chosen ? MacPalette.selection : accent.opacity(past ? 0.06 : 0.13)))
            }
            .overlay(
                shape.strokeBorder(liveNow ? MacNow.colour.opacity(0.6) : accent.opacity(chosen ? 0.6 : past ? 0.12 : 0.2),
                                   lineWidth: liveNow ? 1.5 : 1)
            )
            .contentShape(shape)
        }
        .buttonStyle(.macTileHover(.rounded(MacCard.inner + 2)))
        .macPopsFrom("bento-event:\(item.event):\(item.occurrence ?? "")", router: router)
        .contextMenu {
            Button("Open") { router.openEvent(item.event, occurrence: item.occurrence) }
            Button("Open today in Calendar") { router.openDay(store.today) }
        }
    }

    /// Tomorrow, under today: a small heading that opens the day, then each event as one quiet line (its people's
    /// colour, its time, its title), never a second set of cards competing with today's.
    private func tomorrowTail(_ items: [AgendaItem], day: Day) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: MacSpace.xs) {
                Text("Tomorrow")
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink2)
                    .accessibilityAddTraits(.isHeader)
                MacHairline()
            }
            .padding(.top, MacSpace.s)
            .padding(.bottom, MacSpace.xxs)
            ForEach(items.prefix(Self.tomorrowShown)) { item in
                let words = EventWords(item, day: day, store: store)
                Button { router.openEvent(item.event, occurrence: item.occurrence) } label: {
                    HStack(alignment: .center, spacing: MacSpace.s) {
                        Capsule(style: .continuous)
                            .fill(eventAccent(item))
                            .frame(width: 4, height: 18)
                        Text(words.column)
                            .font(.custom("Onest-Medium", size: 12))
                            .foregroundStyle(MacPalette.ink2)
                            .monospacedDigit()
                            .lineLimit(1)
                            .frame(width: 78, alignment: .leading)
                        Text(words.title)
                            .macText(.item)
                            .foregroundStyle(MacPalette.ink)
                            .lineLimit(2)
                            .fixedSize(horizontal: false, vertical: true)
                        Spacer(minLength: MacSpace.xxs)
                        HStack(spacing: -5) {
                            ForEach(words.faces.prefix(3), id: \.id) { f in
                                MacAvatarView(store: store, id: f.id, name: f.name, picture: f.picture, size: 20)
                                    .overlay(Circle().strokeBorder(MacPalette.row, lineWidth: 1))
                            }
                        }
                    }
                    // On today's cards' own edges: the rule under theirs, the faces under theirs.
                    .padding(.leading, MacSpace.xs)
                    .padding(.trailing, MacSpace.s)
                    .padding(.vertical, MacSpace.xxs)
                    .frame(maxWidth: .infinity, minHeight: 32, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover(bleed: 0, vertical: 0, radius: MacCard.inner))
                .accessibilityLabel("Tomorrow, \(words.column), \(words.title)")
            }
            if items.count > Self.tomorrowShown {
                MacPanelLink("\(items.count - Self.tomorrowShown) more tomorrow") { router.openDay(day) }
                    .padding(.leading, MacSpace.xs)
                    .padding(.top, MacSpace.xxs)
            }
        }
    }

    // MARK: By Person variant (Nori-style)

    private func personColumnsView(_ items: [AgendaItem]) -> some View {
        let people: [EntitySummary] = {
            if let person = selectedPerson, let e = store.entity(person) { return [e] }
            return store.lists.people.filter { $0.livesHere != false }
        }()
        // A busy-only entry has no public attendees. Place it in its owner's column once.
        let sharedItems = items.filter { item in
            item.isBusyOnly ? !people.contains { MacTodayFilter.includes(item, person: $0.id) } : item.forWhom.isEmpty
        }

        return ScrollView(.horizontal) {
            HStack(alignment: .top, spacing: 10) {
                ForEach(people) { person in
                    let personColor = MacPalette.person(person.colour)
                    let mine = items.filter { MacTodayFilter.includes($0, person: person.id) }
                    personColumn(
                        name: person.name,
                        accent: personColor,
                        avatar: (person.id, person.name, person.picture),
                        items: mine
                    )
                }
                if !sharedItems.isEmpty && selectedPerson == nil {
                    personColumn(
                        name: "Family",
                        accent: MacPalette.gold,
                        avatar: nil,
                        items: sharedItems
                    )
                }
            }
            .frame(minHeight: 160, alignment: .top)
        }
        .scrollIndicators(.hidden)
    }

    private func personColumn(name: String, accent: Color, avatar: (String, String, String?)?, items: [AgendaItem]) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                if let avatar {
                    MacAvatarView(store: store, id: avatar.0, name: avatar.1, picture: avatar.2, ring: accent, size: 22)
                } else {
                    Circle().fill(accent.opacity(0.25)).frame(width: 22, height: 22)
                        .overlay { Image(systemName: "house.fill").font(.system(size: 10)).foregroundStyle(MacPalette.ink) }
                }
                Text(name)
                    .macText(.heading)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                Spacer(minLength: 0)
            }
            .padding(.bottom, 2)
            Capsule().fill(accent.opacity(0.7)).frame(height: 2)

            if items.isEmpty {
                Text("Free today")
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink3)
                    .padding(.top, 4)
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(items) { item in
                            compactEventPill(item, accent: accent, day: store.today)
                        }
                    }
                }
                .scrollIndicators(.hidden)
            }
            Spacer(minLength: 0)
        }
        .padding(MacSpace.s)
        .frame(minWidth: 165, maxWidth: 240, maxHeight: .infinity, alignment: .topLeading)
        .macInset(tint: accent.opacity(0.07))
    }

    // MARK: 3-Day Glance variant (Skylight-style)

    private var threeDayView: some View {
        let days = (0..<3).map { store.today.adding(days: $0) }
        return HStack(alignment: .top, spacing: 10) {
            ForEach(days, id: \.self) { day in
                let dayItems = filtered(model.on(day))
                let isToday = day == store.today
                VStack(alignment: .leading, spacing: 6) {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Text(isToday ? "Today" : TodayWords.weekday(day))
                            .macText(.heading)
                            .foregroundStyle(isToday ? MacPalette.ink : MacPalette.ink2)
                            .lineLimit(1)
                        Text("\(day.day)")
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink3)
                            .monospacedDigit()
                        Spacer(minLength: 2)
                        if let weatherDay = forecast?.forecast(for: day) {
                            MacWeatherDayChip(day: weatherDay)
                        }
                    }
                    MacHairline()
                    if dayItems.isEmpty {
                        Text("Clear")
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink3)
                            .padding(.top, 4)
                    } else {
                        ScrollView {
                            VStack(alignment: .leading, spacing: 6) {
                                ForEach(dayItems) { item in
                                    compactEventPill(item, accent: eventAccent(item), day: day)
                                }
                            }
                        }
                        .scrollIndicators(.hidden)
                    }
                    Spacer(minLength: 0)
                }
                .padding(MacSpace.s)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .macInset(tint: isToday ? MacPalette.sunPale.opacity(0.45) : nil)
            }
        }
    }

    private func compactEventPill(_ item: AgendaItem, accent: Color, day: Day) -> some View {
        let words = EventWords(item, day: day, store: store)
        return Button { router.openEvent(item.event, occurrence: item.occurrence) } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(words.column)
                    .font(.custom("Onest-Medium", size: 10))
                    .foregroundStyle(MacPalette.ink2)
                    .monospacedDigit()
                Text(words.title)
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(2)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.leading, MacSpace.s)
            .padding(.trailing, MacSpace.xs)
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background {
                RoundedRectangle(cornerRadius: 8, style: .continuous).fill(MacPalette.row)
                    .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(accent.opacity(0.14)))
            }
            .overlay(alignment: .leading) {
                Capsule(style: .continuous)
                    .fill(accent)
                    .frame(width: 3)
                    .padding(.vertical, 5)
                    .padding(.leading, 4)
            }
            .contentShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
        }
        .buttonStyle(.macTileHover(.rounded(8)))
    }

    private func eventAccent(_ item: AgendaItem) -> Color {
        if !item.isBusyOnly, let hex = item.calendar?.colour { return MacPalette.calendar(hex) }
        let owner = item.isBusyOnly ? (item.calendar?.busyOwner ?? item.calendar?.whose) : item.forWhom.first
        if let owner, let name = owner.colour ?? store.entity(owner.entity)?.colour { return MacPalette.person(name) }
        return MacPalette.gold
    }
}

// MARK: 2. To-dos Bento Card

struct MacBentoTodosCard: View {
    let variant: String
    let store: HomeStore
    @Bindable var router: MacRouter
    let holding: MacDoneHolding
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let selectedPerson: RowID?
    let customizing: Bool
    let variantLabel: String?
    let onCycleVariant: (() -> Void)?

    private var model: TodayModel { .shared }

    var body: some View {
        let allOpen = NeedsYou.pick(MacTodayFilter.tasks(store.todayTodos, person: selectedPerson))
        let held = holding.list(allOpen.rows, key: "bento-todos", today: store.today)
        let rows = MacTodayFilter.tasks(held, person: selectedPerson)
        let compact = variant == "compact"

        MacBentoCard(
            title: "To-dos",
            countBadge: rows.isEmpty ? nil : "\(rows.count)",
            customizing: customizing,
            variantLabel: variantLabel,
            onCycleVariant: onCycleVariant
        ) {
            HStack(spacing: MacSpace.xs) {
                if !store.cannotChange {
                    Button { router.activeSheet = .newTodo(nil) } label: {
                        Image(systemName: "plus")
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(MacPalette.ink2)
                            .frame(width: MacSpace.l, height: MacSpace.l)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.macGlyphHover)
                    .help("New to-do")
                    .accessibilityLabel("New to-do")
                }
                MacPanelLink(NeedsYouSplit.linkWords(more: allOpen.more)) { router.todayAllTodos = true }
            }
        } content: {
            if rows.isEmpty {
                MacEmptyState(symbol: "checkmark", title: "Nothing needs you right now.", line: "To-dos land here as they come due.",
                              centred: true, sunny: true, compact: true) {
                    if !store.cannotChange {
                        Button { router.activeSheet = .newTodo(nil) } label: { MacHeaderLabel("New to-do") }
                            .buttonStyle(.macCapsule)
                    }
                }
                .frame(maxHeight: .infinity)
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: compact ? 2 : MacSpace.xxs) {
                        ForEach(rows) { todo in
                            todoRow(todo, compact: compact, shown: rows)
                        }
                    }
                    .padding(.leading, 2)
                }
                .scrollIndicators(.hidden)
                // The checks stand on the heading's edge and the faces on its link's: the rows' own room (their
                // hover wash) reaches into the card's margin.
                .padding(.horizontal, -MacSpace.xs)
            }
        }
    }

    private func todoRow(_ todo: DueTodo, compact: Bool, shown: [DueTodo]) -> some View {
        let struck = holding.isHeld(todo.id)
        let chosen = router.opened == .todo(todo.id)

        return HStack(alignment: .center, spacing: 2) {
            if !store.cannotChange {
                Button {
                    holding.done(todo, in: shown, key: "bento-todos", keep: false, today: store.today, reduceMotion: reduceMotion) {
                        if !(await model.done(todo, store: store, router: router)) { holding.release(todo.id) }
                    }
                } label: {
                    Image(systemName: struck ? "checkmark.circle.fill" : "circle")
                        .font(.system(size: 20, weight: .regular))
                        .foregroundStyle(struck ? MacPalette.ink : MacPalette.ink2)
                        .frame(width: 32, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.macGlyphHover)
                .disabled(struck)
                .accessibilityLabel(struck ? "Completed \(todo.title)" : "Mark \(todo.title) done")
            }
            Button { router.openTodo(todo.id) } label: {
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(todo.title)
                            .font(compact ? .mac(.item) : .macRowTitle)
                            .foregroundStyle(struck ? MacPalette.ink3 : MacPalette.ink)
                            .strikethrough(struck)
                            .lineLimit(compact ? 1 : 2)
                            .fixedSize(horizontal: false, vertical: true)
                        if !compact, let due = dueBadge(todo) {
                            Text(due.text)
                                .font(.custom("Onest-Medium", size: 11))
                                .foregroundStyle(due.overdue ? MacPalette.error : MacPalette.ink2)
                        }
                    }
                    Spacer(minLength: 4)
                    if compact, let due = dueBadge(todo) {
                        Text(due.text)
                            .font(.custom("Onest-Medium", size: 11))
                            .foregroundStyle(due.overdue ? MacPalette.error : MacPalette.ink3)
                    }
                    if let who = todo.who, let person = store.entity(who) {
                        MacAvatarView(store: store, id: person.id, name: person.name, picture: person.picture, size: 22)
                    }
                }
                .frame(maxWidth: .infinity, minHeight: compact ? 30 : 36, alignment: .leading)
                .padding(.vertical, 3)
                .padding(.horizontal, MacSpace.xs)
                .background(chosen ? MacPalette.selection : .clear, in: RoundedRectangle(cornerRadius: MacCard.inner, style: .continuous))
                .contentShape(Rectangle())
            }
            .buttonStyle(.macRowHover(chosen: chosen, bleed: 0, vertical: 0, radius: MacCard.inner))
            .macPopsFrom("bento-todo:\(todo.id)", router: router)
        }
    }

    private func dueBadge(_ todo: DueTodo) -> (text: String, overdue: Bool)? {
        if todo.overdue { return ("Overdue", true) }
        guard let due = todo.due else { return nil }
        if due == store.today { return ("Today", false) }
        if due == store.today.adding(days: 1) { return ("Tomorrow", false) }
        return (TodayWords.monthDay(due), false)
    }
}

// MARK: 3. Chores & Stars Bento Card

struct MacBentoChoresCard: View {
    let variant: String
    let store: HomeStore
    @Bindable var router: MacRouter
    let choresDay: ChoresDay?
    let selectedPerson: RowID?
    let onTickChore: (ChartTarget, RowID) async -> Void
    let customizing: Bool
    let variantLabel: String?
    let onCycleVariant: (() -> Void)?

    var body: some View {
        MacBentoCard(
            title: "Chores",
            customizing: customizing,
            variantLabel: variantLabel,
            onCycleVariant: onCycleVariant
        ) {
            MacPanelLink("Stars") { router.section = .chores }
        } content: {
            let children = MacTodayFilter.children(choresDay, person: selectedPerson)
            if !children.isEmpty {
                if variant == "list" {
                    choresChecklist(children)
                } else {
                    choresDots(children)
                }
            } else if selectedPerson != nil {
                Text("No chores today.").macText(.body).foregroundStyle(MacPalette.ink2)
            } else {
                MacEmptyState(symbol: "star", title: "No chores set up yet.", line: "A daily chart for the children, with stars to save up.",
                              centred: true, sunny: true, compact: true) {
                    Button("Open Chores") { router.section = .chores }
                        .buttonStyle(.macCapsule)
                }
                .frame(maxHeight: .infinity)
            }
        }
    }

    private func choresDots(_ children: [ChildChores]) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                ForEach(children) { child in
                    let accent = MacPalette.person(child.colour)
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        HStack(spacing: 8) {
                            MacAvatarView(store: store, id: child.id, name: child.name, picture: child.picture, ring: accent, size: 28)
                            Text(child.name)
                                .macText(.item)
                                .foregroundStyle(MacPalette.ink)
                            Spacer(minLength: 4)
                            MacStarCount(stars: child.stars)
                        }
                        if !child.chores.isEmpty {
                            HStack(spacing: 8) {
                                ForEach(child.chores) { chore in
                                    let done = chore.done != nil
                                    Button {
                                        guard !done, !store.cannotChange else { return }
                                        Task { await onTickChore(chore.target, child.child) }
                                    } label: {
                                        MacChoreTile(icon: chore.icon, colour: accent, done: done, side: 36, onTint: true)
                                    }
                                    .buttonStyle(.macTileHover(.rounded(11)))
                                    .help(done ? "\(chore.title) (done)" : "Mark \(chore.title) done for \(child.name)")
                                    .accessibilityLabel("\(child.name): \(chore.title), \(done ? "done" : "to do")")
                                }
                                Spacer(minLength: 0)
                                Text(ChoresWords.left(child.left))
                                    .macText(.small)
                                    .foregroundStyle(MacPalette.ink3)
                            }
                        }
                    }
                    .padding(MacSpace.xs + 2)
                    .macInset(tint: accent.opacity(0.07))
                }
            }
        }
        .scrollIndicators(.hidden)
    }

    private func choresChecklist(_ children: [ChildChores]) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 4) {
                ForEach(children) { child in
                    let accent = MacPalette.person(child.colour)
                    ForEach(child.chores) { chore in
                        let done = chore.done != nil
                        Button {
                            guard !done, !store.cannotChange else { return }
                            Task { await onTickChore(chore.target, child.child) }
                        } label: {
                            HStack(spacing: 10) {
                                Image(systemName: done ? "checkmark.circle.fill" : "circle")
                                    .font(.system(size: 19))
                                    .foregroundStyle(done ? accent : MacPalette.ink2)
                                Text(chore.title)
                                    .font(.macRowTitle)
                                    .foregroundStyle(done ? MacPalette.ink3 : MacPalette.ink)
                                    .strikethrough(done)
                                    .lineLimit(1)
                                Spacer(minLength: 4)
                                MacAvatarView(store: store, id: child.id, name: child.name, picture: child.picture, ring: accent, size: 22)
                            }
                            .padding(.leading, MacSpace.xs - 2)
                            .padding(.trailing, MacSpace.xs)
                            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.macRowHover(bleed: 0, vertical: 0, radius: MacCard.inner))
                    }
                }
            }
        }
        .scrollIndicators(.hidden)
        .padding(.horizontal, -MacSpace.xs)
    }
}

// MARK: 4. Groceries Bento Card (Clean Checklist, never pill chips)

struct MacBentoGroceriesCard: View {
    let variant: String
    let store: HomeStore
    @Bindable var router: MacRouter
    let groceries: FamilyList?
    let groceryFailure: String?
    let onAdd: (FamilyList, ListEntryDraft.Unsent?) -> Void
    let onTick: (ListItem) async -> Void
    let customizing: Bool
    let variantLabel: String?
    let onCycleVariant: (() -> Void)?

    var body: some View {
        let list = groceries
        MacBentoCard(
            title: list?.name ?? "Groceries",
            countBadge: list.flatMap { $0.toGet.isEmpty ? nil : "\($0.toGet.count)" },
            customizing: customizing,
            variantLabel: variantLabel,
            onCycleVariant: onCycleVariant
        ) {
            if let list {
                MacPanelLink("Open list") { router.choose(.list(list.id)) }
            }
        } content: {
            if let list {
                VStack(alignment: .leading, spacing: 8) {
                    if list.toGet.isEmpty {
                        // Nothing to get: said warmly, the field under it ready for the next thing.
                        MacEmptyState(symbol: "checkmark", title: "All clear", line: store.cannotChange ? "Nothing to get." : "Nothing to get. Add the next thing below.",
                                      centred: true, sunny: true, compact: true)
                            .frame(maxHeight: .infinity)
                    } else if variant == "twocol" {
                        ScrollView {
                            LazyVGrid(columns: [GridItem(.flexible(), spacing: 10), GridItem(.flexible(), spacing: 10)], alignment: .leading, spacing: 4) {
                                ForEach(list.toGet) { item in
                                    groceryRow(item, list: list, compact: true)
                                }
                            }
                        }
                        .scrollIndicators(.hidden)
                    } else {
                        ScrollView {
                            VStack(alignment: .leading, spacing: 2) {
                                ForEach(list.toGet) { item in
                                    groceryRow(item, list: list, compact: false)
                                }
                            }
                        }
                        .scrollIndicators(.hidden)
                        // The circles stand on the heading's edge: the rows' hover wash reaches into the margin.
                        .padding(.horizontal, -MacSpace.xs)
                    }

                    if !store.cannotChange {
                        @Bindable var draft = store.listDraft(list.id)
                        ForEach(draft.unsent) { item in
                            Button("Retry “\(item.text)”") { onAdd(list, item) }.buttonStyle(.macTextLink)
                        }
                        HStack(spacing: MacSpace.xs) {
                            Image(systemName: "plus")
                                .font(.system(size: 11, weight: .semibold))
                                .foregroundStyle(MacPalette.ink2)
                                .accessibilityHidden(true)
                            TextField("", text: $draft.text, prompt: Text("Add to \(list.name)…").foregroundStyle(MacPalette.ink3))
                                .textFieldStyle(.plain)
                                .font(.mac(.body))
                                .foregroundStyle(MacPalette.ink)
                                .onSubmit { onAdd(list, nil) }
                                .accessibilityLabel("Add to \(list.name)")
                        }
                        .padding(.horizontal, MacSpace.s)
                        .frame(height: 34)
                        .macInset()
                    }
                    if let groceryFailure {
                        Text(groceryFailure)
                            .macText(.small)
                            .foregroundStyle(MacPalette.error)
                    }
                }
            } else {
                MacEmptyState(symbol: "cart", title: "Groceries is ready when you are.", centred: true, compact: true)
                    .frame(maxHeight: .infinity)
            }
        }
    }

    private func groceryRow(_ item: ListItem, list: FamilyList, compact: Bool) -> some View {
        Button {
            guard !store.cannotChange else { return }
            Task { await onTick(item) }
        } label: {
            HStack(spacing: 10) {
                Image(systemName: "circle")
                    .font(.system(size: 19))
                    .foregroundStyle(MacPalette.ink2)
                Text(item.text)
                    .font(compact ? .mac(.item) : .macRowTitle)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                Spacer(minLength: 4)
                if !compact, let p = item.added?.person, ListAdders.shown(p, me: store.me), let e = store.entity(p) {
                    MacAvatarView(store: store, id: e.id, name: e.name, picture: e.picture, size: 20)
                }
            }
            // The circle's own drawn edge on the heading's (its symbol carries 2 pt of room each side).
            .padding(.leading, MacSpace.xs - 2)
            .padding(.trailing, MacSpace.xs)
            .frame(maxWidth: .infinity, minHeight: compact ? 30 : 36, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover(bleed: 0, vertical: 0, radius: MacCard.inner))
        .accessibilityLabel("Tick off \(item.text)")
        .contextMenu {
            if !store.cannotChange { Button("Tick Off") { Task { await onTick(item) } } }
            Button("Open \(list.name)") { router.choose(.list(list.id)) }
        }
    }
}

// MARK: 5. Family Photo Bento Card

struct MacBentoPhotoCard: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    let featuredPhoto: PhotoPick?
    let customizing: Bool
    let variantLabel: String?
    let onCycleVariant: (() -> Void)?

    var body: some View {
        MacBentoCard(
            title: "",
            customizing: customizing,
            variantLabel: variantLabel,
            onCycleVariant: onCycleVariant,
            padded: false
        ) {
            EmptyView()
        } content: {
            Button { router.section = .photos } label: {
                ZStack(alignment: .bottomLeading) {
                    if let pick = featuredPhoto {
                        MacPhotoThumbnail(store: store, file: pick.file, pixels: 900, elsewhere: pick.isElsewhere, fill: true)
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                            .clipped()
                    } else if let img = MacAssets.bundledImage(named: "plate-afternoon") {
                        Image(nsImage: img)
                            .resizable()
                            .scaledToFill()
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                            .clipped()
                    } else {
                        MacPalette.night
                    }

                    LinearGradient(
                        colors: [MacPalette.night.opacity(0), MacPalette.night.opacity(0.7)],
                        startPoint: .center,
                        endPoint: .bottom
                    )

                    HStack(alignment: .bottom) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(featuredPhoto?.caption ?? (store.household?.name ?? "Family photos"))
                                .macText(.item)
                                .foregroundStyle(MacPalette.cream)
                                .lineLimit(1)
                            if let taken = featuredPhoto.flatMap({ PhotosWords.taken($0.takenOn) }) {
                                Text(taken)
                                    .macText(.small)
                                    .foregroundStyle(MacPalette.cream.opacity(0.8))
                            } else {
                                Text("Photos")
                                    .macText(.small)
                                    .foregroundStyle(MacPalette.cream.opacity(0.8))
                            }
                        }
                        Spacer()
                    }
                    .padding(MacCard.padding)
                }
                .contentShape(RoundedRectangle(cornerRadius: MacCard.radius, style: .continuous))
            }
            .buttonStyle(.macTileHover(.rounded(MacCard.radius)))
            .help("Open Photos")
        }
    }
}

// MARK: 6. Family Note Bento Card

struct MacBentoNoteCard: View {
    let householdID: String
    let customizing: Bool
    let variantLabel: String?
    let onCycleVariant: (() -> Void)?

    @State private var noteText = ""
    private var storageKey: String { "today.family_note.\(householdID.isEmpty ? "default" : householdID)" }

    var body: some View {
        MacBentoCard(
            title: "Family note",
            customizing: customizing,
            variantLabel: variantLabel,
            onCycleVariant: onCycleVariant,
            tintSurface: MacPalette.sunPale.opacity(0.5)
        ) {
            Text("Only on this Mac").macText(.small).foregroundStyle(MacPalette.ink2)
        } content: {
            TextEditor(text: $noteText)
                .font(.mac(.body))
                .foregroundStyle(MacPalette.ink)
                .scrollContentBackground(.hidden)
                .background(.clear)
                .overlay(alignment: .topLeading) {
                    if noteText.isEmpty {
                        Text("Leave a reminder or a kind word.")
                            .macText(.body)
                            .foregroundStyle(MacPalette.ink3)
                            .padding(.top, 2)
                            .padding(.leading, 4)
                            .allowsHitTesting(false)
                    }
                }
                .onChange(of: storageKey, initial: true) {
                    noteText = UserDefaults.standard.string(forKey: storageKey) ?? ""
                }
                .onChange(of: noteText) { _, val in
                    UserDefaults.standard.set(val, forKey: storageKey)
                }
        }
    }
}

// MARK: Customize Drawer

struct MacTodayCustomizeDrawer: View {
    let board: ResolvedTodayBoard
    let saving: Bool
    let onApplyPreset: (String) -> Void
    let onUpdateWidgets: ([WidgetPlacement]) -> Void
    let onReset: () -> Void
    let onClose: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Customize Today")
                        .macText(.lead)
                        .foregroundStyle(MacPalette.ink)
                    Text("Pick a layout or mix card styles.")
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                }
                Spacer()
                Button(action: onClose) {
                    Image(systemName: "xmark")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(MacPalette.ink2)
                        .frame(width: 28, height: 28)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.macGlyphHover)
                .keyboardShortcut(.cancelAction)
                .accessibilityLabel("Close Customize")
            }
            .padding(MacSpace.m)
            MacHairline()

            ScrollView {
                VStack(alignment: .leading, spacing: MacSpace.m) {
                    // Starter presets
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        Text("Starter layouts")
                            .macText(.heading)
                            .foregroundStyle(MacPalette.ink)
                        // Two across, each row one height, every description whole (never cut mid-sentence).
                        MacEqualGrid(minimum: 120, spacing: MacSpace.xs, maxColumns: 2) {
                            ForEach(board.presets) { preset in
                                let active = board.preset == preset.id
                                Button { onApplyPreset(preset.id) } label: {
                                    VStack(alignment: .leading, spacing: 3) {
                                        Text(preset.label)
                                            .macText(.item)
                                            .foregroundStyle(MacPalette.ink)
                                            .lineLimit(1)
                                        Text(preset.description)
                                            .macText(.small)
                                            .foregroundStyle(MacPalette.ink2)
                                            .multilineTextAlignment(.leading)
                                            .fixedSize(horizontal: false, vertical: true)
                                    }
                                    .padding(MacSpace.s)
                                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                                    .background(active ? MacPalette.sunPale : MacPalette.row,
                                                in: RoundedRectangle(cornerRadius: MacCard.inner, style: .continuous))
                                    .overlay(
                                        RoundedRectangle(cornerRadius: MacCard.inner, style: .continuous)
                                            .strokeBorder(active ? MacPalette.ink : MacPalette.hairline, lineWidth: active ? 1.5 : 1)
                                    )
                                    .contentShape(RoundedRectangle(cornerRadius: MacCard.inner, style: .continuous))
                                }
                                .buttonStyle(.macTileHover(.rounded(MacCard.inner)))
                                .accessibilityAddTraits(active ? .isSelected : [])
                            }
                        }
                    }

                    MacHairline()

                    // Per-card customization
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        Text("Cards on Today")
                            .macText(.heading)
                            .foregroundStyle(MacPalette.ink)
                        ForEach(Array(board.widgets.enumerated()), id: \.element.id) { index, placement in
                            if let spec = board.spec(for: placement.id) {
                                widgetConfigRow(placement: placement, spec: spec, index: index)
                            }
                        }
                    }
                }
                .padding(MacSpace.m)
            }
            .scrollIndicators(.automatic)
            .disabled(saving)

            MacHairline()
            HStack {
                if board.customized {
                    Button("Reset to default", action: onReset)
                        .buttonStyle(.macTextLink)
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                        .disabled(saving)
                }
                Spacer()
                Button("Done", action: onClose)
                    .buttonStyle(.macHeaderSun)
            }
            .padding(MacSpace.m)
        }
        .frame(width: 332)
        .frame(maxHeight: .infinity)
        // A panel lifted over the board: the sheet's cream, the cards' own radius, and a deeper lift than theirs.
        .clipShape(RoundedRectangle(cornerRadius: MacCard.radius, style: .continuous))
        .background {
            RoundedRectangle(cornerRadius: MacCard.radius, style: .continuous).fill(MacPalette.sheet)
                .shadow(color: MacPalette.fixedInk.opacity(0.1), radius: 1, x: 0, y: 1)
                .shadow(color: MacPalette.fixedInk.opacity(0.2), radius: 28, x: 0, y: 12)
        }
        .overlay {
            RoundedRectangle(cornerRadius: MacCard.radius, style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1)
                .allowsHitTesting(false)
        }
    }

    private func widgetConfigRow(placement: WidgetPlacement, spec: WidgetSpec, index: Int) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Text(spec.name)
                    .macText(.item)
                    .foregroundStyle(placement.on ? MacPalette.ink : MacPalette.ink2)
                Spacer()
                HStack(spacing: 2) {
                    Button { move(from: index, delta: -1) } label: {
                        Image(systemName: "chevron.up").font(.system(size: 10, weight: .semibold))
                    }
                    .buttonStyle(.macGlyphHover)
                    .disabled(index == 0)
                    .accessibilityLabel("Move \(spec.name) up")

                    Button { move(from: index, delta: 1) } label: {
                        Image(systemName: "chevron.down").font(.system(size: 10, weight: .semibold))
                    }
                    .buttonStyle(.macGlyphHover)
                    .disabled(index >= board.widgets.count - 1)
                    .accessibilityLabel("Move \(spec.name) down")
                }
                Toggle(spec.name, isOn: Binding(
                    get: { placement.on },
                    set: { on in
                        var copy = board.widgets
                        copy[index].on = on
                        onUpdateWidgets(copy)
                    }
                ))
                .macSwitch()
            }

            if placement.on {
                if spec.variants.count > 1 {
                    HStack(spacing: 4) {
                        Text("Style")
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink3)
                            .frame(width: 36, alignment: .leading)
                        ForEach(spec.variants) { v in
                            let chosen = placement.variant == v.id
                            Button(v.label) {
                                var copy = board.widgets
                                copy[index].variant = v.id
                                onUpdateWidgets(copy)
                            }
                            .buttonStyle(MacDrawerChoiceStyle(chosen: chosen))
                        }
                    }
                }
                if spec.sizes.count > 1 {
                    HStack(spacing: 4) {
                        Text("Size")
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink3)
                            .frame(width: 36, alignment: .leading)
                        ForEach(spec.sizes) { s in
                            let chosen = placement.size == s.size
                            Button(s.label) {
                                var copy = board.widgets
                                copy[index].size = s.size
                                onUpdateWidgets(copy)
                            }
                            .buttonStyle(MacDrawerChoiceStyle(chosen: chosen))
                        }
                    }
                }
            }
        }
        .padding(MacSpace.s)
        .background(MacPalette.row, in: RoundedRectangle(cornerRadius: MacCard.inner, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: MacCard.inner, style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1))
        .opacity(placement.on ? 1 : 0.75)
    }

    private func move(from index: Int, delta: Int) {
        let target = index + delta
        guard target >= 0, target < board.widgets.count else { return }
        var copy = board.widgets
        let moved = copy.remove(at: index)
        copy.insert(moved, at: target)
        onUpdateWidgets(copy)
    }
}

/// A style or a size to choose in the Customize drawer: a small capsule on the paper, filled ink once chosen.
private struct MacDrawerChoiceStyle: ButtonStyle {
    let chosen: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.mac(.small))
            .lineLimit(1)
            .foregroundStyle(chosen ? MacPalette.sheet : MacPalette.ink)
            .padding(.horizontal, MacSpace.xs)
            .frame(height: 24)
            .background(Capsule(style: .continuous).fill(chosen ? MacPalette.ink : MacPalette.paper))
            .macHoverLayer(.tile(.capsule), pressed: configuration.isPressed, chosen: chosen)
            .contentShape(Capsule(style: .continuous))
            .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// A child's stars: the star and their count on the sun's pale ground.
struct MacStarCount: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let stars: Int
    @State private var gains = 0
    /// Larger on the Chores place, where it heads a child's own card.
    var large = false

    var body: some View {
        HStack(spacing: large ? 5 : MacSpace.xxs) {
            MacStar(size: large ? 15 : 12)
                .phaseAnimator([1.0, 1.18, 1.0], trigger: gains) { star, scale in
                    star.scaleEffect(scale).rotationEffect(.degrees((1 - scale) * 50))
                } animation: { _ in .easeOut(duration: 0.16) }
                .onChange(of: stars) { old, new in
                    if new > old && !reduceMotion { gains += 1 }
                }
            Text("\(stars)")
                .contentTransition(.numericText(value: Double(stars)))
                .animation(reduceMotion ? nil : .easeOut(duration: 0.24), value: stars)
                .font(.custom("Onest-SemiBold", size: large ? 15 : 13))
                .foregroundStyle(MacPalette.ink)
                .monospacedDigit()
        }
        .padding(.horizontal, large ? MacSpace.s : MacSpace.xs)
        .frame(height: large ? 30 : 24)
        .background(Capsule(style: .continuous).fill(MacPalette.sunPale))
        .overlay(Capsule(style: .continuous).strokeBorder(MacPalette.gold.opacity(0.35), lineWidth: 1))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(ChoresWords.stars(stars))
    }
}
