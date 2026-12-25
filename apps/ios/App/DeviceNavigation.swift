import SwiftUI

/// The window chooses the edge. The content and its navigation stack stay in the same slot as it turns.
enum NavigationEdge: Equatable {
    case leading, bottom

    static func of(_ size: CGSize) -> NavigationEdge {
        size.width > size.height ? .leading : .bottom
    }

    static func allowsSidebar(_ size: CGSize) -> Bool {
        of(size) == .leading && size.width >= WidthTier.wideFrom
    }
}

struct DeviceNavigation<ID: Hashable, Head: View, Foot: View>: View {
    let edge: NavigationEdge
    let items: [ShellItem<ID>]
    let selection: ID
    var expanded = false
    var wall = false
    var library: ID?
    var ask: ID?
    let choose: (ID) -> Void
    @ViewBuilder var head: Head
    @ViewBuilder var foot: Foot

    @SwiftUI.AppStorage(AppShortcuts.preference) private var favorites = ""
    @State private var showingApps = false
    @ScaledMetric(relativeTo: .caption) private var scaledHeight: CGFloat = 60
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.colorScheme) private var scheme
    @Environment(\.displayScale) private var scale
    @ScaledMetric(relativeTo: .caption) private var labelWidth: CGFloat = 68

    private var side: Bool { edge == .leading }
    private var railWidth: CGFloat {
        if wall { return 100 }
        if expanded { return 220 }
        return min(112, max(84, labelWidth + 16))
    }

    // A compact tile only contains the icon and a single label, even at accessibility sizes.
    private var tileHeight: CGFloat { wall ? 76 : min(104, max(60, scaledHeight)) }

    var body: some View {
        Group {
            if side {
                VStack(spacing: 0) {
                    head
                    if !wall {
                        ScrollView {
                            VStack(spacing: 3) {
                                ForEach(primary) { item in tile(item) }
                                if expanded, !shortcuts.isEmpty {
                                    Divider().padding(.vertical, 7)
                                    ForEach(shortcuts) { item in tile(item) }
                                }
                            }.padding(.vertical, 6)
                        }
                        .scrollBounceBehavior(.basedOnSize)
                    } else {
                        GeometryReader { bounds in
                            let capacity = Int((bounds.size.height - 12 - 18 + 3) / (tileHeight + 3))
                            let layout = AppLayout(items, favorites: "", capacity: capacity)
                            VStack(spacing: 3) {
                                ForEach(layout.primary) { item in tile(item) }
                                if !layout.picker.isEmpty {
                                    Divider().padding(.horizontal, 12).padding(.vertical, 7)
                                    ForEach(layout.shortcuts) { item in tile(item) }
                                    appsButton(layout)
                                }
                            }
                            .padding(.vertical, 6)
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                        }
                    }
                    foot.dynamicTypeSize(...(expanded || wall ? DynamicTypeSize.accessibility5 : .accessibility1))
                }
                .padding(.horizontal, 8)
                .padding(.vertical, wall ? 20 : 8)
                .frame(width: railWidth)
            } else {
                HStack(spacing: 6) {
                    GeometryReader { bounds in
                        let width = wall ? 86 : max(56, labelWidth)
                        let capacity = Int((bounds.size.width + 4) / (width + 4))
                        let layout = AppLayout(items, favorites: wall ? "" : favorites, capacity: capacity)
                        HStack(spacing: 4) {
                            ForEach(wall ? layout.primary + layout.shortcuts : primary) { item in
                                tile(item).frame(maxWidth: wall ? 144 : max(width, 96))
                            }
                            if wall && !layout.picker.isEmpty {
                                appsButton(layout).frame(maxWidth: wall ? 144 : max(width, 96))
                            }
                        }
                        .frame(maxWidth: .infinity)
                    }
                    .frame(height: tileHeight)
                    foot.dynamicTypeSize(...(expanded || wall ? DynamicTypeSize.accessibility5 : .accessibility1))
                }
                .padding(.horizontal, 8)
                .padding(.vertical, 6)
            }
        }
        .background {
            ZStack {
                Palette.paper
                Palette.ink.opacity(scheme == .dark ? 0.05 : 0.035)
            }.ignoresSafeArea(.container)
        }
        .overlay(alignment: side ? .trailing : .top) {
            Rectangle().fill(Palette.hairline)
                .frame(width: side ? 1 / scale : nil, height: side ? nil : 1 / scale)
        }
    }

    private var primary: [ShellItem<ID>] { items.filter { $0.appKey == nil } }
    private var shortcuts: [ShellItem<ID>] {
        AppLayout(items, favorites: favorites, capacity: items.count, expanded: true).shortcuts
    }

    private func appsButton(_ layout: AppLayout<ID>) -> some View {
        let current = layout.inPicker(selection)
        return control(name: "Apps", symbol: AppShortcuts.symbol, active: current, count: 0) {
            showingApps = true
        }
        .accessibilityValue(current ? layout.picker.first { $0.id == selection }?.name ?? "" : "")
        .popover(isPresented: $showingApps, arrowEdge: side ? .leading : .bottom) {
            AppPicker(items: layout.picker, selection: selection, editable: false, wall: true, choose: choose) {
                showingApps = false
            }
            .presentationCompactAdaptation(.sheet)
            .presentationDetents([.medium, .large])
        }
    }

    private func tile(_ item: ShellItem<ID>) -> some View {
        let inApp = items.contains { $0.id == selection && $0.appKey != nil }
        let active = selection == item.id || (library == item.id && inApp && !expanded)
        return control(name: item.name, symbol: item.symbol, active: active, count: item.count, crane: ask == item.id) {
            choose(item.id)
        }
    }

    private func control(name: String, symbol: String, active: Bool, count: Int, crane: Bool = false, action: @escaping () -> Void) -> some View {
        let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
        let layout = expanded ? AnyLayout(HStackLayout(spacing: 12)) : AnyLayout(VStackLayout(spacing: 4))
        let words = name == "Address book" && !expanded ? "Contacts" : name
        return Button(action: action) {
            layout {
                Group {
                    if crane { CraneMark(width: 26, color: Palette.person("teal")) }
                    else { Image(systemName: symbol) }
                }
                    .font(.system(size: wall ? 26 : 20, weight: active ? .semibold : .regular))
                    .frame(width: wall ? 32 : 26, height: wall ? 32 : 24)
                    .overlay(alignment: .topTrailing) {
                        if count > 0 && !expanded { badge(count).offset(x: 12, y: -5) }
                    }
                Text(words)
                    .font(wall ? .custom("Onest-SemiBold", fixedSize: 16) : .onest(expanded ? 16 : 12, active ? .semibold : .medium, follows: .caption))
                    .lineLimit(textSize.isAccessibilitySize && (wall || expanded) ? 2 : 1)
                    .minimumScaleFactor(wall || expanded ? 0.8 : 0.4)
                if expanded {
                    Spacer(minLength: 0)
                    if count > 0 { badge(count) }
                }
            }
            .padding(.horizontal, expanded ? 12 : 2)
            .padding(.vertical, wall ? 10 : 7)
            .frame(maxWidth: .infinity, minHeight: expanded ? 48 : tileHeight)
            .foregroundStyle(active ? Palette.ink : Palette.ink2)
            .background {
                if active {
                    shape.fill(Palette.row)
                        .shadow(color: .black.opacity(0.09), radius: 3, y: 1)
                        .overlay(shape.strokeBorder(Palette.hairline, lineWidth: 1 / scale))
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
        .accessibilityValue(count > 0 ? "\(count) to get" : "")
        .accessibilityAddTraits(active ? .isSelected : [])
    }

    private func badge(_ count: Int) -> some View {
        Text(count > 99 ? "99+" : "\(count)").font(.onest(11, .semibold))
            .foregroundStyle(Palette.row).padding(.horizontal, 4).frame(minWidth: 18, minHeight: 18)
            .background(Palette.ink, in: Capsule())
    }
}
