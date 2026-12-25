import CoreLocation
import MapKit
import SwiftUI

// The pieces a page is built from (docs/app.md section 15, site/page-mock.html): a section's heading over its
// white group, rows with hairlines, the month-over-day leaf, the round check, the quiet two-column facts, the small
// map beside an address, and the glass action bar at the foot.

/// A section: its heading, then its rows on a white rounded group (or, `card: false`, its own groups).
/// A page's cards: one corner radius for every card on the page.
enum PageCard {
    static let radius: CGFloat = 18
}

struct PageSection<Content: View>: View {
    let heading: String
    var card = true
    var action: (label: String, run: () -> Void)? = nil
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let action {
                let button = Button(action: action.run) {
                    Text(action.label).hfText(.heading)
                        .frame(minHeight: Space.tapTarget).contentShape(Rectangle())
                }
                ViewThatFits(in: .horizontal) {
                    HStack {
                        PageHeading(text: heading).fixedSize()
                        Spacer(minLength: Space.s)
                        button.fixedSize()
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        PageHeading(text: heading)
                        button.padding(.leading, Space.m)
                    }
                }
                .padding(.trailing, Space.m)
            } else {
                PageHeading(text: heading)
            }
            if card {
                VStack(alignment: .leading, spacing: 0) { content }
                    .bentoSurface(radius: PageCard.radius)
            } else {
                content
            }
        }
    }
}

/// A group's heading on the page: on its card's content edge (16 pt in from the card, over the rows' words), the
/// one rule for grouped headings across the app (Home, To-dos, Settings, the address book).
struct PageHeading: View {
    let text: String
    var body: some View {
        Text(text).hfText(.heading).foregroundStyle(Palette.ink)
            .padding(.leading, Space.m)
            .padding(.bottom, Space.xs)
            .accessibilityAddTraits(.isHeader)
    }
}

/// A hairline between rows in a page's white card, from `inset` on to the card's trailing edge, as the system's
/// grouped lists draw them (docs/app.md, A panel: in a white grouped card the rules run on to its edge).
struct PageDivider: View {
    var inset: CGFloat
    var body: some View {
        Rectangle().fill(Palette.hairline).frame(height: 1).padding(.leading, inset)
    }
}

/// A row's frame: the margins and the least height.
struct PageRowLabel<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        content
            .frame(maxWidth: .infinity, minHeight: 60, alignment: .leading)
            .padding(.horizontal, Space.m)
            .padding(.vertical, 6)
            .contentShape(Rectangle())
    }
}

/// "+ Choose a provider": the plus under the pictures (`inset`), or at the row's start.
struct PageAddLabel: View {
    let text: String
    var inset: Bool
    @Environment(\.dynamicTypeSize) private var typeSize
    var body: some View {
        HStack(spacing: Space.s) {
            Image(systemName: "plus").font(.body.weight(.medium)).foregroundStyle(Palette.ink)
                .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                .frame(width: inset ? PictureSize.picker.side(at: typeSize) : nil)
                .accessibilityHidden(true)
            Text(text).hfText(.item).foregroundStyle(Palette.ink)
                .fixedSize(horizontal: false, vertical: true)
                .multilineTextAlignment(.leading)
                .padding(.vertical, typeSize.isAccessibilitySize ? Space.s : 0)
        }
        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
        .padding(.horizontal, Space.m)
        .contentShape(Rectangle())
    }
}

/// The month over the day ("Dec" over "5"), "Today" for today's.
struct PageLeaf: View {
    let item: HomeComingItem
    let today: Day

    var body: some View {
        let day = item.day
        VStack(spacing: 0) {
            Text(day.map { $0 == today ? "Today" : PageRows.shortMonth($0.month) } ?? "")
                .font(.onest(12, .semibold, follows: .caption)).foregroundStyle(day == today ? Palette.ink : Palette.ink2)
                .lineLimit(1).minimumScaleFactor(0.8)
            Text(day.map { String($0.day) } ?? "–").font(.onest(22, .semibold, follows: .title2)).foregroundStyle(Palette.ink)
                .tabularFigures()
        }
        .frame(width: 44)
        .accessibilityHidden(true)
    }
}

/// The measures of a row coming up on a page: the date leaf (44), then one slot for the rule or the check.
enum PageComingRow {
    static let slot: CGFloat = 24
    /// Where the row's words start, and the hairline between rows with them.
    static let textInset: CGFloat = Space.m + 44 + Space.s + slot + Space.s
}

/// The round check of a to-do: empty, or filled in ink with its tick.
struct PageCheck: View {
    let on: Bool
    let label: String
    var small = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            ZStack {
                Circle().strokeBorder(Palette.ink, lineWidth: 1.5).opacity(on ? 0 : 1)
                Circle().fill(Palette.ink).opacity(on ? 1 : 0)
                Image(systemName: "checkmark").font(.system(size: small ? 11 : 13, weight: .bold)).foregroundStyle(Palette.row)
                    .opacity(on ? 1 : 0).scaleEffect(on ? 1 : 0.6)
            }
            .frame(width: small ? 24 : 26, height: small ? 24 : 26)
            .frame(width: Space.tapTarget, height: Space.tapTarget)
            .contentShape(Rectangle())
            .animation(Motion.or(.smooth(duration: 0.25), reduce: Motion.reduce), value: on)
        }
        .buttonStyle(.padRow)
        .sensoryFeedback(.success, trigger: on) { _, now in now }
        .accessibilityLabel(on ? "Done: \(label)" : "Mark done: \(label)")
    }
}

/// The rule beside a thing coming up: its calendar's colour, gold for a birthday (the only yellow), a faint line for
/// Homefellow's own, none for a to-do.
enum PageColours {
    static func rule(_ item: HomeComingItem) -> Color {
        switch item {
        case .event(let o): rule(o)
        case .birthday: Palette.gold
        case .todo: .clear
        }
    }

    static func rule(_ o: Occurrence) -> Color {
        if o.madeBy == PageComing.birthdayRule { return Palette.gold }
        guard let colour = o.colour else { return Palette.ink3 }
        return Palette.calendar(colour)
    }
}

/// The quiet facts: a label over its value, two to a row with a hairline between, a long one across; Add a detail
/// at the foot of the last group.
struct PageFactGrid: View {
    let facts: [PageFact]
    let canChange: Bool
    let adding: Bool
    let tap: (PageFact) -> Void
    let add: () -> Void
    @Environment(\.dynamicTypeSize) private var typeSize
    /// In a page's side column (from 760 pt): one fact to a row, its label and value side by side.
    @Environment(\.pageFactsAsRows) private var asRows

    var body: some View {
        // At the largest sizes, and in the side column, one to a row.
        let rows = typeSize.isAccessibilitySize || asRows ? facts.map { [$0] } : PageFacts.rows(facts)
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.offset) { i, row in
                if i > 0 { PageDivider(inset: Space.m) }
                HStack(alignment: .top, spacing: 0) {
                    ForEach(Array(row.enumerated()), id: \.element.id) { j, f in
                        if j > 0 { Rectangle().fill(Palette.hairline).frame(width: 1).padding(.vertical, Space.s) }
                        cell(f)
                    }
                    if row.count == 1, !(row.first?.wide ?? false), !typeSize.isAccessibilitySize, !asRows {
                        Color.clear.frame(maxWidth: .infinity)
                    }
                }
                .fixedSize(horizontal: false, vertical: true)
            }
            if adding {
                if !rows.isEmpty { PageDivider(inset: Space.m) }
                Button(action: add) { PageAddLabel(text: "Add a detail", inset: false) }.buttonStyle(.padRow)
            }
        }
        .bentoSurface(radius: PageCard.radius)
    }

    @ViewBuilder
    private func cell(_ f: PageFact) -> some View {
        if asRows {
            Button { tap(f) } label: {
                HStack(alignment: .firstTextBaseline, spacing: Space.s) {
                    Text(f.label).hfText(.body).foregroundStyle(Palette.ink2)
                        .frame(width: PageLayout.factLabel, alignment: .leading)
                    Text(f.value).hfText(.item).foregroundStyle(Palette.ink)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, Space.m)
                .padding(.vertical, Space.s)
                .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.padRow)
            .disabled(!canChange)
        } else {
            gridCell(f)
        }
    }

    private func gridCell(_ f: PageFact) -> some View {
        Button { tap(f) } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(f.label).hfText(.small).foregroundStyle(Palette.ink2)
                Text(f.value).font(.onest(16, .medium, follows: .body)).foregroundStyle(Palette.ink)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, Space.m)
            .padding(.top, 11).padding(.bottom, Space.s)
            .frame(maxWidth: .infinity, minHeight: 60, alignment: .topLeading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
        .disabled(!canChange)
        .accessibilityElement(children: .combine)
    }
}

/// The small map beside an address. Nothing is looked up until it's tapped: then the address alone is found and
/// shown on a MapKit map. Until then, a drawn map.
struct PageMapThumb: View {
    let address: String
    @State private var place: CLLocationCoordinate2D?
    @State private var finding = false

    /// Addresses already found, for this launch.
    @MainActor private static var found: [String: CLLocationCoordinate2D] = [:]

    var body: some View {
        Button {
            guard place == nil, !finding else { return }
            Task { await find() }
        } label: {
            Group {
                if let place {
                    Map(initialPosition: .region(MKCoordinateRegion(center: place, latitudinalMeters: 500, longitudinalMeters: 500)), interactionModes: []) {
                        Marker("", coordinate: place)
                    }
                    .allowsHitTesting(false)
                } else {
                    drawn
                }
            }
            .frame(width: 54, height: 54)
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
        .buttonStyle(.padRow)
        .accessibilityLabel(place == nil ? "Show on a map" : "Map of \(address)")
        .onAppear { place = Self.found[address] }
    }

    private var drawn: some View {
        Canvas { ctx, size in
            let w = size.width, h = size.height
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Color(hex: 0xE8E4D8)))
            var road = Path(); road.move(to: CGPoint(x: -4, y: h * 0.7)); road.addLine(to: CGPoint(x: w + 4, y: h * 0.33))
            ctx.stroke(road, with: .color(.white), lineWidth: 7)
            var cross = Path(); cross.move(to: CGPoint(x: w * 0.33, y: -4)); cross.addLine(to: CGPoint(x: w * 0.55, y: h + 4))
            ctx.stroke(cross, with: .color(.white), lineWidth: 5)
            var main = Path(); main.move(to: CGPoint(x: -4, y: h * 0.18)); main.addLine(to: CGPoint(x: w + 4, y: h * 0.18))
            ctx.stroke(main, with: .color(Color(hex: 0xF5D98A)), lineWidth: 4)
            ctx.fill(Path(roundedRect: CGRect(x: w * 0.67, y: h * 0.56, width: w * 0.26, height: h * 0.22), cornerRadius: 2), with: .color(Color(hex: 0xCFE0C3)))
            let pin = CGRect(x: w * 0.48 - 7, y: h * 0.5 - 7, width: 14, height: 14)
            ctx.fill(Path(ellipseIn: pin), with: .color(Color(hex: 0xE5484D)))
            ctx.fill(Path(ellipseIn: pin.insetBy(dx: 4.4, dy: 4.4)), with: .color(.white))
        }
        .overlay { if finding { ProgressView().controlSize(.small) } }
    }

    private func find() async {
        finding = true
        defer { finding = false }
        let coordinate: CLLocationCoordinate2D?
        if #available(iOS 26, *) {
            if let request = MKGeocodingRequest(addressString: address),
               let item = try? await request.mapItems.first {
                coordinate = item.location.coordinate
            } else {
                coordinate = nil
            }
        } else {
            coordinate = (try? await CLGeocoder().geocodeAddressString(address))?.first?.location?.coordinate
        }
        guard let c = coordinate else { return }
        Self.found[address] = c
        withAnimation(.smooth) { place = c }
    }
}

/// The glass bar at a page's foot, where the tab bar was (like Contacts): Call, Message and Directions when there's
/// contact information for them, Ask about it, and + for a to-do, a note or a detail.
struct PageActionBar: View {
    let page: EntityPage
    let canChange: Bool
    let ask: () -> Void
    let todo: () -> Void
    let note: () -> Void
    let detail: () -> Void
    @Environment(\.openURL) private var openURL

    var body: some View {
        let actions = PageAction.of(page)
        GlassContainer(spacing: 10) {
            HStack(spacing: 10) {
                if !actions.isEmpty {
                    HStack(spacing: 0) {
                        ForEach(actions, id: \.self) { a in
                            Button {
                                if let url = a.url(page) { openURL(url) }
                            } label: {
                                Image(systemName: a.symbol).font(.system(size: 19, weight: .medium)).foregroundStyle(Palette.ink)
                                    .frame(width: 48, height: 50).contentShape(Rectangle())
                            }
                            .buttonStyle(.padRow)
                            .accessibilityLabel(a.label)
                        }
                    }
                    .padding(.horizontal, 3)
                    .glassSurface(interactive: true, in: Capsule())
                }
                Button(action: ask) {
                    HStack(spacing: 9) {
                        Image(systemName: "text.bubble").font(.system(size: 19, weight: .medium))
                        // The whole "Ask about Paws & Claws" where it fits, else "Ask".
                        ViewThatFits(in: .horizontal) {
                            Text(PageAction.askLabel(page, actions: actions)).lineLimit(1)
                            Text("Ask").lineLimit(1)
                        }
                        .font(.onest(16, .medium, follows: .body))
                        Spacer(minLength: 0)
                    }
                    .foregroundStyle(Palette.ink)
                    .padding(.leading, 14).padding(.trailing, 18)
                    .frame(maxWidth: .infinity, minHeight: 50)
                    .contentShape(Capsule())
                }
                .buttonStyle(.padRow)
                .glassSurface(interactive: true, in: Capsule())
                .accessibilityLabel("Ask about \(HomeWords.inSentence(page))")
                if canChange, page.left == nil {
                    Menu {
                        Button("To-do about \(HomeWords.inSentence(page))", systemImage: "checklist", action: todo)
                        Button("Note", systemImage: "note.text", action: note)
                        Button("Detail", systemImage: "list.bullet", action: detail)
                    } label: {
                        Image(systemName: "plus").font(.system(size: 20, weight: .medium)).foregroundStyle(Palette.ink)
                            .frame(width: 50, height: 50).contentShape(Circle())
                    }
                    .glassSurface(interactive: true, in: Circle())
                    .accessibilityLabel("Add a to-do, note or detail")
                }
            }
        }
        .frame(maxWidth: Readable.widest)
        .padding(.horizontal, Space.m)
        .padding(.bottom, 4)
        // Like the tab bar it stands in for, it grows with the text only so far.
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }
}

extension EnvironmentValues {
    /// A page's facts as label and value rows (its side column on a large screen).
    @Entry var pageFactsAsRows = false
}

/// A row's second line of facts: on one line, "Tomorrow, 10 am · Paws & Claws", when it fits; otherwise each fact on
/// its own line, never a fact broken across two ("Paws / & Claws").
struct FactsLine: View {
    let parts: [String]

    var body: some View {
        let half = (parts.count + 1) / 2
        ViewThatFits(in: .horizontal) {
            Text(parts.joined(separator: " · ")).lineLimit(1)
            // Four facts as two short lines of two, each line whole.
            if parts.count > 2 {
                VStack(alignment: .leading, spacing: 2) {
                    Text(parts[..<half].joined(separator: " · ")).lineLimit(1)
                    Text(parts[half...].joined(separator: " · ")).lineLimit(1)
                }
            }
            VStack(alignment: .leading, spacing: 2) {
                ForEach(Array(parts.enumerated()), id: \.offset) { _, p in
                    Text(p).fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .hfText(.body).foregroundStyle(Palette.ink2)
    }
}
