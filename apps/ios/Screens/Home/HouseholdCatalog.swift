import SwiftUI

extension HouseholdSuggestion {
    var route: SheetRoute {
        if case .airFilter = self { return .airFilter }
        return .catalog(action, subject: subject)
    }
}

struct HouseholdCatalogGrid: View {
    let width: CGFloat
    @Environment(HomeStore.self) private var store
    @Environment(\.dynamicTypeSize) private var size
    @Environment(Router.self) private var router
    @State private var showingLater = false

    var body: some View {
        let areas = store.householdAreas
        let groups = HouseholdLater.groups(areas)
        let minimum: CGFloat = size >= .xxLarge ? 270 : (width >= 560 ? 180 : 150)
        let count = size.isAccessibilitySize ? 1 : max(1, min(4, Int((width + Space.s) / (minimum + Space.s))))
        if !areas.isEmpty && areas.allSatisfy({ $0.saved.isEmpty }) {
            Text(HouseholdArea.firstUse).hfText(.body).foregroundStyle(Palette.ink2)
        }
        if !groups.isEmpty {
            PersonalCard {
                Button { withAnimation(Motion.moving()) { showingLater.toggle() } } label: {
                    HStack {
                        Label("Later (\(groups.reduce(0) { $0 + $1.count }))", systemImage: "bookmark")
                        Spacer()
                        Image(systemName: showingLater ? "chevron.up" : "chevron.down").font(.footnote)
                    }
                    .hfText(.item).foregroundStyle(Palette.ink)
                    .frame(minHeight: Space.tapTarget).contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
                .accessibilityIdentifier("household.later")
                .accessibilityValue(showingLater ? "Expanded" : "Collapsed")
                if showingLater {
                    ForEach(groups) { group in
                        Hairline()
                        Text(group.id.title).hfText(.small).foregroundStyle(Palette.ink2).accessibilityAddTraits(.isHeader)
                        ForEach(group.saved) { row in
                            LaterLink(row: row)
                        }
                        ForEach(group.deferred, id: \.key) { item in
                            Button { router.present(item.route) } label: {
                                Label(item.laterLabel, systemImage: "plus")
                                    .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.padRow)
                        }
                    }
                }
            }
        }
        HouseholdAreaLayout(columns: count, minimum: minimum, spacing: Space.s) {
            ForEach(areas) { content in
                NavigationLink(value: Pushed.householdArea(content.id)) {
                    HouseholdAreaTile(content: content)
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("household.area." + content.id.rawValue)
            }
        }
        .accessibilityElement(children: .contain)
    }
}

/// The catalog has at most eight areas. Keep one flat set of links as the number of columns changes.
private struct HouseholdAreaLayout: Layout {
    let columns: Int
    let minimum: CGFloat
    let spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let ideal = CGFloat(columns) * minimum + CGFloat(columns - 1) * spacing
        let offered = proposal.width ?? ideal
        let width = offered.isFinite ? max(0, offered) : ideal
        return CGSize(width: width, height: arrange(subviews, width: width))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        _ = arrange(subviews, width: bounds.width, origin: bounds.origin)
    }

    /// Measure each row at its final column width, including a short last row. Only place when given an origin.
    private func arrange(_ subviews: Subviews, width: CGFloat, origin: CGPoint? = nil) -> CGFloat {
        let tile = max(0, (width - CGFloat(columns - 1) * spacing) / CGFloat(columns))
        let measure = ProposedViewSize(width: tile, height: nil)
        var height: CGFloat = 0
        for start in stride(from: 0, to: subviews.count, by: columns) {
            let row = subviews[start..<min(start + columns, subviews.count)]
            let tallest = row.map { $0.sizeThatFits(measure).height }.max() ?? 0
            if start > 0 { height += spacing }
            if let origin {
                let size = ProposedViewSize(width: tile, height: tallest)
                for (column, link) in row.enumerated() {
                    let x = origin.x + CGFloat(column) * (tile + spacing)
                    link.place(at: CGPoint(x: x, y: origin.y + height), proposal: size)
                }
            }
            height += tallest
        }
        return height
    }
}

private struct LaterLink: View {
    let row: EntitySummary

    var body: some View {
        NavigationLink(value: Pushed.page(row.id)) {
            Label("Open " + row.householdName, systemImage: "bookmark.fill")
                .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
    }
}

private struct HouseholdAreaTile: View {
    let content: HouseholdAreaContent
    private var area: HouseholdArea { content.id }

    var body: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            HStack {
                Image(systemName: area.art.symbol).font(.title2).foregroundStyle(Palette.fixedInk)
                    .frame(width: 44, height: 44).background(area.art.fill.colour, in: Circle())
                Spacer()
                Image(systemName: "chevron.right")
                    .font(.subheadline.weight(.semibold)).foregroundStyle(Palette.ink2)
                    .accessibilityHidden(true)
            }
            Text(area.title).font(.today(17, bold: true)).foregroundStyle(Palette.ink)
            if !content.saved.isEmpty {
                Text(area.savedLabel(content.saved)).hfText(.small).foregroundStyle(Palette.ink)
            }
            Text(area.summary(content.saved)).hfText(.small).foregroundStyle(Palette.ink2)
                .fixedSize(horizontal: false, vertical: true)
            if content.later.count > 0 {
                Text("\(content.later.count) for later").hfText(.small).foregroundStyle(Palette.ink)
            }
        }
        .padding(Space.m).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .bentoSurface().accessibilityElement(children: .combine)
    }
}

struct HouseholdAreaDestination: View {
    @Environment(HomeStore.self) private var store
    let area: HouseholdArea
    var body: some View { HouseholdAreaView(area: area, status: store.status) }
}

private struct HouseholdAreaView: View {
    let area: HouseholdArea
    @SwiftUI.AppStorage private var reviewed: Bool
    private var progress: HouseholdProgress { store.householdReviews[area.reviewKey(store.status)] }
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var expanded = false

    init(area: HouseholdArea, status: DeviceStatus?) {
        self.area = area
        _reviewed = SwiftUI.AppStorage(wrappedValue: false, area.reviewKey(status))
    }

    var body: some View {
        let content = store.householdContent(area)
        let saved = content.saved
        ScrollViewReader { proxy in
            areaList(content)
                .onChange(of: HomeNav.shared.addedCount) { _, _ in
                    guard let id = HomeNav.shared.lastAdded, saved.contains(where: { $0.id == id }) else { return }
                    withAnimation(Motion.moving()) { proxy.scrollTo(id, anchor: .center) }
                }
        }
        .navigationTitle(area.title).navigationBarTitleDisplayMode(.inline)
    }

    private func areaList(_ content: HouseholdAreaContent) -> some View {
        let saved = content.saved
        let suggestions = content.suggestions
        let hidden = content.hidden
        return List {
            if !saved.isEmpty {
                Section("Saved") {
                    ForEach(saved) { row in
                        HStack {
                            NavigationLink(value: Pushed.page(row.id)) {
                                HStack(spacing: Space.s) {
                                    if !typeSize.isAccessibilitySize {
                                        if store.lists.appliances.contains(where: { $0.id == row.id }), row.picture == nil {
                                            HomeApplianceSymbol(kind: row.kind, id: row.id)
                                        } else {
                                            PictureView(picture: row.picture, name: row.name, id: row.id, size: .row)
                                                .accessibilityHidden(true)
                                        }
                                    }
                                    VStack(alignment: .leading) {
                                        Text(row.name).hfText(.item).foregroundStyle(Palette.ink)
                                        if let line = HomeLines.line(row) { Text(line).hfText(.small).foregroundStyle(Palette.ink2) }
                                    }
                                }
                                .frame(minHeight: Space.tapTarget)
                            }
                            if !store.cannotChange {
                                let marked = content.later.saved.contains { $0.id == row.id }
                                let name = row.householdName
                                Button {
                                    store.toggleBookmark(row, in: area)
                                } label: {
                                    Image(systemName: marked ? "bookmark.fill" : "bookmark")
                                        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                                        .frame(width: Space.tapTarget, height: Space.tapTarget)
                                }
                                .buttonStyle(.borderless)
                                .accessibilityLabel(marked ? "Remove \(name) from Later" : "Revisit \(name) later")
                            }
                        }
                        .id(row.id)
                        .listRowBackground(HomeJustAddedGround(id: row.id))
                    }
                }
            }
            if !store.cannotChange {
                if !content.later.deferred.isEmpty {
                    Section("Later") {
                        ForEach(content.later.deferred, id: \.key) { item in suggestionRow(item, later: true) }
                    }.listRowBackground(Palette.row)
                }
                if !reviewed && !suggestions.isEmpty {
                    Section {
                        ForEach(Array(suggestions.prefix(expanded ? suggestions.count : 3)), id: \.self) { item in
                            suggestionRow(item)
                        }
                        if !expanded && suggestions.count > 3 { Button("Show all suggestions") { expanded = true } }
                    } header: {
                        Text(saved.isEmpty ? "Start with one thing" : "Suggestions")
                    } footer: {
                        if saved.isEmpty { Text("Save what you know. You can fill in the rest anytime.") }
                    }
                    .listRowBackground(Palette.row)
                }
                if !hidden.isEmpty {
                    Section {
                        DisclosureGroup("Doesn’t apply (\(hidden.count))") {
                            ForEach(hidden, id: \.self) { item in
                                Button("Restore " + item.label) { setChoice(nil, item) }
                                    .buttonStyle(.borderless)
                            }
                        }
                    }.listRowBackground(Palette.row)
                }
                Section {
                    if content.showFilter {
                        Button { router.present(.airFilter) } label: {
                            Label("Air filter", systemImage: "wind")
                        }
                    }
                    if area == .insurance {
                        Button { router.present(.catalog(.helper("insurer"), subject: nil)) } label: {
                            Label("Add by company name", systemImage: "magnifyingglass")
                        }
                    }
                    Menu {
                        switch area {
                        case .vehicles: Button("Car or bike") { router.present(.add(.vehicle)) }
                        case .kitchen, .systems:
                            ForEach(ApplianceKinds.all.filter { HouseholdArea.group(forAppliance: $0.id) == area }) { kind in
                                Button(kind.label) { router.present(HouseholdSuggestion.appliance(kind).route) }
                            }
                            Button("Something else") { router.present(HouseholdSuggestion.appliance(ApplianceKinds.other).route) }
                        case .pets: Button("Pet") { router.present(.addToHome(.pet)) }
                        default: EmptyView()
                        }
                        if area == .systems && !content.showFilter { Button("Air filter") { router.present(.airFilter) } }
                        ForEach(HelperKinds.all.filter { HouseholdArea.group(forJob: $0.id) == area && area != .insurance }) { kind in
                            Button(kind.label) { router.present(HouseholdSuggestion.helper(kind, nil).route) }
                        }
                        Button("Someone who helps") { router.present(.add(.helper)) }
                        Button("Browse all") { router.present(.add(.search)) }
                    } label: {
                        Label(content.addLabel, systemImage: "plus")
                            .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                            .contentShape(Rectangle())
                    }
                    if !suggestions.isEmpty || reviewed {
                        Button { withAnimation(Motion.moving()) { reviewed.toggle() } } label: {
                            Label(reviewed ? "Show suggestions" : "Hide suggestions", systemImage: reviewed ? "arrow.counterclockwise" : "pause.circle")
                        }
                    }
                }.listRowBackground(Palette.row)
            } else if saved.isEmpty {
                ContentUnavailableView("Nothing saved yet", systemImage: area.art.symbol)
            }
        }
        .paperList()
    }

    private func setChoice(_ choice: HouseholdProgress.Choice?, _ item: HouseholdSuggestion) {
        var next = progress
        next[item] = choice
        store.householdReviews[area.reviewKey(store.status)] = next
        if choice == nil { reviewed = false; expanded = true }
    }

    private func suggestionRow(_ item: HouseholdSuggestion, later: Bool = false) -> some View {
        HStack {
            Button { router.present(item.route) } label: {
                AddWayRow(picture: .symbol(item.kind.symbol, item.kind.fill), title: later ? item.laterLabel : item.prompt,
                          chevron: !typeSize.isAccessibilitySize)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("household.add." + item.kind.id)
            Menu {
                if later {
                    Button("Move to suggestions") { setChoice(nil, item) }
                } else {
                    Button("Later") { setChoice(.later, item) }
                }
                Button("Doesn’t apply") { setChoice(.hidden, item) }
            } label: {
                Image(systemName: "ellipsis")
                    .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                    .frame(width: Space.tapTarget, height: Space.tapTarget)
            }
            .buttonStyle(.borderless)
            .accessibilityLabel("Options for " + item.label)
        }
    }
}

enum HouseholdFacts {
    static func actionLabel(_ detail: ShownDetail, on page: EntityPage) -> String {
        switch detail.id {
        case "phone":
            switch page.columns.first(where: { $0.id == "does" })?.value.text {
            case "vet", "doctor", "dentist": return "Add clinic phone"
            case "insurer": return "Add support number"
            case "mechanic": return "Add shop phone"
            default: return "Add phone"
            }
        case "coverage_type": return "Choose coverage"
        case "medical_specialty", "dental_specialty": return "Choose specialty"
        case "registration_expires": return "Registration month"
        case "model": return "Choose model"
        case "year": return "Add year"
        default: return HomeDetails.label(detail.id, core: detail.label)
        }
    }

    static func shortcuts(_ page: EntityPage) -> [ShownDetail] {
        let kind = page.columns.first { $0.id == "kind" }?.value.text
        switch page.entityType {
        case .vehicle where kind == "car":
            // Offer just the next recognition step, then the registration month.
            if let next = PageFacts.nextCarField(page) { return [next] }
            if let registration = page.columns.first(where: { $0.id == "registration_expires" && HomeDetails.current($0) == .clear }) {
                return [registration]
            }
            return Array(page.typedUnfilled.filter { $0.id == "powertrain" }.prefix(1))
        case .provider:
            if PageFacts.isInsurer(page) { return [] } // The policy section owns its one prompt.
            if let phone = PageFacts.missingPhone(page) { return [phone] }
            if let next = page.typedUnfilled.first(where: { ["coverage_type", "medical_specialty", "dental_specialty"].contains($0.id) }) {
                return [next]
            }
            return Array(page.typedUnfilled.prefix(1))
        case .appliance:
            return page.typedUnfilled.filter { ["filter_size", "water_filter_model"].contains($0.id) }
                + [EnergyField.next(in: page)].compactMap { $0 }
        default: return []
        }
    }
}
