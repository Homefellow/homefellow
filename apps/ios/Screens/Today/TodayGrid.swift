import SwiftUI

/// One arrangement for a personal tablet, the same tablet on the counter, and a dedicated frame.
/// The saved order is never rewritten when the window narrows or the inspector opens.
struct BentoPlan {
    let leading: WidgetPlacement?
    let rows: [[WidgetPlacement]]
    let stack: Bool
    let landscape: Bool

    init(_ cards: [WidgetPlacement], width: CGFloat, height: CGFloat, largeText: Bool = false) {
        landscape = width >= 820 && width > height
        stack = width < 620 || height < 330 || largeText
        if stack {
            leading = nil
            rows = cards.map { [$0] }
            return
        }
        let tall = landscape ? cards.first { $0.size == .leftHalf } : nil
        leading = tall
        let available = tall == nil ? width : width * 0.56
        let columns = landscape && tall == nil ? 12 : 6
        let limit = min(columns / 3, max(1, Int(available / 216)))
        var bands: [[WidgetPlacement]] = []
        var used = 0
        for card in cards where card.id != tall?.id {
            let weight = landscape ? card.size.columns : card.size.portraitColumns
            if bands.isEmpty || used + weight > columns || bands.last?.count == limit {
                bands.append([])
                used = 0
            }
            bands[bands.count - 1].append(card)
            used += weight
        }
        rows = bands
    }

    /// A change of bounds can redistribute the same cards without a change to their saved order.
    var arrangement: [Int] {
        if stack { return [] }
        return [leading == nil ? 0 : 1] + rows.map(\.count)
    }

    func columns(_ item: WidgetPlacement) -> Int {
        landscape ? item.size.columns : item.size.portraitColumns
    }
}

struct TodayGrid<Card: View, Banner: View>: View {
    let cards: [WidgetPlacement]
    let wall: Bool
    let enteringGroceries: Bool
    let groceryCount: Int
    @State private var restingSize = CGSize.zero
    @ScaledMetric(relativeTo: .body) private var largeRowHeight: CGFloat = 300
    @ViewBuilder var banner: () -> Banner
    @ViewBuilder var card: (WidgetPlacement, Bool) -> Card
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(Router.self) private var router

    var body: some View {
        GeometryReader { area in
            let w = area.size.width
            // Opening the keyboard must scroll to the field, never replace its column with a stack.
            // Use the full height for the arrangement, and the current height for the scroll viewport.
            let keepLayout = enteringGroceries && restingSize.width == w
            let h = keepLayout ? max(restingSize.height, area.size.height) : area.size.height
            let plan = BentoPlan(cards, width: w, height: h, largeText: typeSize.isAccessibilitySize)
            let gap: CGFloat = w >= 1020 ? 16 : 12
            ScrollViewReader { proxy in
                ScrollView {
                    if plan.stack {
                        LazyVStack(spacing: gap) {
                            banner()
                            ForEach(cards) { item in
                                card(item, false).id(item.id)
                            }
                        }
                        .id("todayCards")
                        .padding(.vertical, 2)
                        .padding(.bottom, 12)
                    } else {
                        HStack(alignment: .top, spacing: gap) {
                            if let leading = plan.leading {
                                card(leading, true).frame(width: plan.rows.isEmpty ? w : (w - gap) * 0.44, height: h)
                            }
                            if !plan.rows.isEmpty {
                                let n = CGFloat(plan.rows.count)
                                let rowHeight = (h - (n - 1) * gap) / n
                                let minHeight: CGFloat = wall ? 224 : 190
                                // Before accessibility sizes switch to a stack, let tablet rows grow
                                // with the text so a second event fits below the time marker.
                                let grow = !wall && typeSize > .xLarge
                                let height = grow ? max(largeRowHeight, rowHeight) : (rowHeight < minHeight ? 260 : rowHeight)
                                bands(plan, height: height, gap: gap)
                            }
                        }
                    }
                }
                .boardColumns(plan.arrangement, paper: Palette.paper)
                .scrollBounceBehavior(.basedOnSize)
                .scrollDismissesKeyboard(.interactively)
                .onChange(of: area.size, initial: true) { _, size in
                    if !enteringGroceries || size.width != restingSize.width { restingSize = size }
                    if enteringGroceries { proxy.scrollTo("today-grocery-entry", anchor: .bottom) }
                }
                .onChange(of: groceryCount) { _, _ in
                    if enteringGroceries && plan.stack { proxy.scrollTo("today-grocery-entry", anchor: .bottom) }
                }
                .onChange(of: router.toTop[.today]) { _, _ in
                    if plan.stack { withAnimation(reduceMotion ? nil : .default) { proxy.scrollTo("todayCards", anchor: .top) } }
                }
            }
        }
    }

    private func bands(_ plan: BentoPlan, height: CGFloat, gap: CGFloat) -> some View {
        VStack(spacing: gap) {
            ForEach(plan.rows.indices, id: \.self) { i in
                let row = plan.rows[i]
                GeometryReader { space in
                    let available = max(0, space.size.width - CGFloat(row.count - 1) * gap)
                    let weight = row.reduce(0) { $0 + plan.columns($1) }
                    HStack(spacing: gap) {
                        ForEach(row) { item in
                            card(item, true)
                                .frame(width: available * CGFloat(plan.columns(item)) / CGFloat(weight), height: height)
                        }
                    }
                }
                .frame(height: height)
            }
        }
    }
}

extension View {
    func bentoSurface(_ colour: Color = Palette.row, radius: CGFloat = 18) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        return background(colour)
            .clipShape(shape)
            .overlay(shape.strokeBorder(Palette.hairline, lineWidth: 0.6))
            .shadow(color: Palette.fixedInk.opacity(0.04), radius: 6, y: 2)
    }
}

/// A card scrolls internally only when fitted to the viewport. On a phone there is one scroll surface.
struct TodayTile<Content: View, Foot: View>: View {
    let title: String
    var count: Int?
    var add: (() -> Void)?
    var link: String?
    var open: (() -> Void)?
    let fitted: Bool
    let wall: Bool
    @ViewBuilder var content: () -> Content
    @ViewBuilder var foot: () -> Foot

    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            let stacked = typeSize.isAccessibilitySize && (add != nil || open != nil)
            let layout = stacked ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0)) : AnyLayout(HStackLayout(spacing: 6))
            layout {
                HStack(spacing: 6) {
                    Text(title).foregroundStyle(Palette.ink).font(.today(wall ? 19 : 16, bold: true)).accessibilityAddTraits(.isHeader)
                        .fixedSize(horizontal: false, vertical: true)
                    if let count, count > 0 {
                        Text(String(count)).font(.today(wall ? 15 : 13, bold: true)).foregroundStyle(Palette.ink2)
                            .fixedSize().padding(.horizontal, 7).padding(.vertical, 2).background(Palette.hairline.opacity(0.55), in: Capsule())
                    }
                }.frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 6) {
                    if let add {
                        Button(action: add) { Image(systemName: "plus").frame(width: 44, height: 44).contentShape(Rectangle()) }
                            .accessibilityLabel(title == "To-dos" ? "Add to-do" : "Add event")
                    }
                    if let link, let open {
                        Button(action: open) {
                            HStack(spacing: 3) {
                                Text(link)
                                Image(systemName: "chevron.right").font(.caption.bold())
                            }.frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
                        }
                    }
                }
            }
            .font(.today(wall ? 16 : 14)).foregroundStyle(Palette.ink2)
            .frame(minHeight: 44)
            if fitted {
                ScrollView {
                    content().frame(maxWidth: .infinity, alignment: .topLeading)
                }
                .scrollBounceBehavior(.basedOnSize)
            } else {
                content()
            }
            foot()
        }
        .padding(.horizontal, wall ? 16 : 14)
        .padding(.top, 4).padding(.bottom, 14)
        .frame(maxWidth: .infinity, maxHeight: fitted ? .infinity : nil, alignment: .topLeading)
        .bentoSurface()
    }
}

extension Font {
    static func today(_ size: CGFloat, bold: Bool = false) -> Font {
        .custom(bold ? "Onest-SemiBold" : "Onest-Medium", size: size, relativeTo: .body)
    }
}
