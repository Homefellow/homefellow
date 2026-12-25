import SwiftUI

/// The page heading scrolls with the content. The standard navigation bar keeps Back and actions.
struct PersonalHeading: View {
    let title: String
    var subtitle: String? = nil
    var small = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.xxs) {
            Text(title).hfText(small ? .title : .display).foregroundStyle(Palette.ink)
                .accessibilityAddTraits(.isHeader)
            if let subtitle {
                Text(subtitle).hfText(.body).foregroundStyle(Palette.ink2)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A card grows with its rows. Only the page scrolls, even with very large type.
struct PersonalCard<Content: View>: View {
    var title: String? = nil
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let title {
                Text(title).font(.today(17, bold: true)).foregroundStyle(Palette.ink)
                    .accessibilityAddTraits(.isHeader)
                    .padding(.bottom, Space.xs)
            }
            content
        }
        .padding(.horizontal, Space.m)
        .padding(.vertical, Space.s)
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .bentoSurface()
    }
}

/// Size the index against the actual content area left by the dock, rail and inspector.
enum PersonalLayout {
    static func showsIndex(width: CGFloat, typeSize: DynamicTypeSize) -> Bool {
        width >= (typeSize.isAccessibilitySize ? 900 : 640)
    }

    static func indexWidth(in width: CGFloat) -> CGFloat {
        min(344, max(248, (width * 0.36).rounded()))
    }

    static func columns(width: CGFloat, count: Int, minimum: CGFloat) -> Int {
        guard width.isFinite, width > 0, minimum > 0 else { return 1 }
        return max(1, min(3, count, Int((width + Space.m) / (minimum + Space.m))))
    }
}

extension View {
    /// On paper the selected row is lifted to the same white as the open pane.
    func indexRow(selected: Bool, split: Bool = true) -> some View {
        listRowBackground(
            Group {
                if selected || !split {
                    Color.clear.bentoSurface(radius: 14)
                        .padding(.vertical, 3)
                        .padding(.horizontal, Space.xs)
                }
            }
        )
        .listRowSeparator(.hidden)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    func paperIndex() -> some View {
        listStyle(.plain)
            .scrollContentBackground(.hidden)
            .background(Palette.paper.ignoresSafeArea())
            .contentMargins(.horizontal, 0, for: .scrollContent)
            .listSectionSeparator(.hidden)
            .toolbarBackground(Palette.paper, for: .navigationBar)
    }

    /// Keep native sections and controls, including validation, keyboard placement and focus.
    func personalForm() -> some View {
        paperList()
            .listSectionSpacing(Space.m)
            .environment(\.defaultMinListRowHeight, Space.tapTarget)
            .font(.hf(.item))
            .toolbarBackground(Palette.paper, for: .navigationBar)
    }

    /// Chosen people always carry a check as well as their own colour.
    func personChoice(_ colour: String?, selected: Bool) -> some View {
        padding(3)
            .overlay(Circle().strokeBorder(selected ? Palette.person(colour) : Palette.hairline,
                                           lineWidth: selected ? 2.5 : 1))
            .overlay(alignment: .bottomTrailing) {
                if selected {
                    Image(systemName: "checkmark.circle.fill")
                        .symbolRenderingMode(.palette).foregroundStyle(Palette.row, Palette.ink)
                        .font(.system(size: 17)).background(Palette.row, in: Circle())
                        .accessibilityHidden(true)
                }
            }
    }

    /// A large text field in an editor, with the same shape and inset in each form.
    func personalField() -> some View {
        font(.onest(21, .medium, follows: .title3))
            .foregroundStyle(Palette.ink)
            .padding(Space.s)
            .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
            .bentoSurface(radius: 14)
    }

    func personalSheet() -> some View {
        background(Palette.paper.ignoresSafeArea())
            .toolbarBackground(Palette.paper, for: .navigationBar)
            .pane()
    }

    /// A ruled page uses the same warm brown as the Mac's stationery.
    func ruledRow() -> some View {
        overlay(alignment: .bottom) {
            Rectangle().fill(Palette.person("brown").opacity(0.20))
                .frame(height: 1).accessibilityHidden(true)
        }
    }
}

extension EnvironmentValues {
    /// A mounted detail can be covered by its index. End dictation and keyboard input then too.
    @Entry var personalDetailVisible = true
}

/// Keep the open detail mounted when a tablet window gets too narrow for two useful columns.
/// The same index, including its filters, is then available from the navigation bar.
struct PersonalSplit<Index: View, Detail: View>: View {
    let title: String
    let selection: String?
    @ViewBuilder var index: Index
    @ViewBuilder var detail: Detail
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var showIndex = false

    var body: some View {
        GeometryReader { area in
            let split = PersonalLayout.showsIndex(width: area.size.width, typeSize: typeSize)
            let hidden = !split && showIndex
            HStack(spacing: 0) {
                if split || showIndex {
                    index.frame(width: split ? PersonalLayout.indexWidth(in: area.size.width) : area.size.width)
                    if split { Rectangle().fill(Palette.hairline).frame(width: 1).ignoresSafeArea() }
                }
                detail
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .background(Palette.row.ignoresSafeArea())
                    .frame(width: hidden ? area.size.width : nil)
                    .frame(width: hidden ? 0 : nil)
                    .environment(\.personalDetailVisible, !hidden)
                    .opacity(hidden ? 0 : 1)
                    .allowsHitTesting(!hidden)
                    .accessibilityHidden(hidden)
            }
            .frame(width: area.size.width, alignment: .leading)
            .clipped()
            .toolbar {
                if !split {
                    ToolbarItem(placement: .topBarLeading) {
                        Button { showIndex.toggle() } label: {
                            Image(systemName: showIndex ? "chevron.right" : "sidebar.left")
                        }
                        .accessibilityLabel(showIndex ? "Show selection" : "Browse \(title)")
                    }
                }
            }
            .onChange(of: selection) { _, _ in showIndex = false }
            .onChange(of: split) { _, both in if both { showIndex = false } }
        }
        .background(Palette.paper.ignoresSafeArea())
    }
}
