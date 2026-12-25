import SwiftUI

// The adding sheet's own pieces: the thing taking shape at the top (its picture, its name in Gloock, each answer a
// chip back to its step), a kind's tile, a way in ("Choose from Contacts"), a face to pick, and a quiet capsule.

/// The picture at the top of the sheet and on a tile: a letter or a kind's symbol on its pastel, or an empty ring.
struct AddPicture: View {
    enum Shown: Hashable {
        case letter(String, Pastel), symbol(String, Pastel), wash(String), vehicle(BodyStyle), none
        /// The thing being added, on the colour it will have everywhere: the one its id picks.
        case ownLetter(String, id: String), ownSymbol(String, id: String)
    }
    let shown: Shown
    var side: CGFloat = 60

    var body: some View {
        ZStack {
            switch shown {
            case .letter(let l, let p):
                Circle().fill(p.colour)
                Text(l).font(.custom(OnestWeight.semibold.face, fixedSize: side * 0.42)).foregroundStyle(Palette.fixedInk)
            case .symbol(let s, let p):
                Circle().fill(p.colour)
                Image(systemName: s).font(.system(size: side * 0.42, weight: .medium)).foregroundStyle(Palette.fixedInk)
            case .ownLetter(let l, let id):
                Circle().fill(Palette.fill(for: id))
                Text(l).font(.custom(OnestWeight.semibold.face, fixedSize: side * 0.42)).foregroundStyle(Palette.fixedInk)
            case .ownSymbol(let s, let id):
                Circle().fill(Palette.fill(for: id))
                Image(systemName: s).font(.system(size: side * 0.42, weight: .medium)).foregroundStyle(Palette.fixedInk)
            case .wash(let s):
                Circle().fill(Palette.ink.opacity(0.06))
                Image(systemName: s).font(.system(size: side * 0.42, weight: .regular)).foregroundStyle(Palette.ink)
            case .vehicle(let b):
                Circle().fill(Pastel.sand.colour)
                VehicleArt(style: b, onPastel: true).padding(side * 0.1)
            case .none:
                Circle().strokeBorder(Palette.hairline, style: StrokeStyle(lineWidth: 1.5, dash: [4, 4]))
            }
        }
        .frame(width: side, height: side)
        .accessibilityHidden(true)
    }
}

/// The thing as it takes shape: its picture, its name (or, greyed, an example of one), and what's been said as
/// chips, each going back to its step.
struct ThingHeader: View {
    let picture: AddPicture.Shown
    let name: String?
    let waiting: String
    let said: [(step: AddStep, words: String)]
    let go: (AddStep) -> Void
    /// Once it's saved, the chips say what was said and go nowhere.
    var chipsGo = true
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        // At the largest sizes the picture stands above the name, which gets the whole width.
        let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.s)) : AnyLayout(HStackLayout(alignment: .top, spacing: Space.m))
        layout {
            AddPicture(shown: picture, side: 60)
            VStack(alignment: .leading, spacing: Space.xs) {
                Text(name ?? waiting)
                    .hfText(.title)
                    .foregroundStyle(name == nil ? Palette.ink3 : Palette.ink)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.isHeader)
                if !said.isEmpty {
                    HomeFlowLayout(spacing: Space.xs) {
                        ForEach(Array(said.enumerated()), id: \.offset) { _, s in
                            Button { Haptics.selection(); go(s.step) } label: {
                                Text(s.words)
                                    .font(.onest(14, .medium, follows: .subheadline))
                                    .foregroundStyle(Palette.ink)
                                    .padding(.horizontal, Space.s)
                                    .padding(.vertical, Space.xxs + 2)
                                    .frame(minHeight: 32)
                                    .overlay(Capsule().strokeBorder(Palette.ink.opacity(0.3), lineWidth: 1))
                                    .contentShape(Capsule())
                            }
                            .buttonStyle(.padRow)
                            .disabled(!chipsGo)
                            .accessibilityLabel(chipsGo ? "\(s.words), change" : s.words)
                        }
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.top, Space.xxs)
        }
        .padding(.vertical, Space.xs)
    }
}

/// A kind's tile: its symbol on its pastel over its word, outlined in ink when chosen.
struct KindTile: View {
    let kind: AddKind
    let chosen: Bool
    let action: () -> Void

    var body: some View {
        Button {
            Haptics.selection()
            action()
        } label: {
            VStack(spacing: Space.xs) {
                AddPicture(shown: .symbol(kind.symbol, kind.fill), side: 42)
                Text(kind.label)
                    .font(.onest(14, .medium, follows: .subheadline))
                    .foregroundStyle(Palette.ink)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.vertical, Space.s)
            .padding(.horizontal, Space.xxs)
            .frame(maxWidth: .infinity, minHeight: 88, maxHeight: .infinity)
            .background(RoundedRectangle(cornerRadius: 16, style: .continuous).fill(Palette.row))
            .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous)
                .strokeBorder(chosen ? Palette.ink : Palette.hairline, lineWidth: chosen ? 2 : 1))
            .contentShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        }
        .buttonStyle(.padCard)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// Tiles in a grid: three across, two at the largest text sizes.
struct KindTiles: View {
    let kinds: [AddKind]
    let chosen: String?
    let pick: (AddKind) -> Void
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let across = typeSize.isAccessibilitySize ? 2 : 3
        // A grid whose rows take their tallest tile's height, so "Heating and cooling" on two lines doesn't leave its
        // neighbours short.
        Grid(horizontalSpacing: Space.xs, verticalSpacing: Space.xs) {
            ForEach(Array(stride(from: 0, to: kinds.count, by: across)), id: \.self) { start in
                GridRow {
                    ForEach(kinds[start..<min(start + across, kinds.count)]) { k in
                        KindTile(kind: k, chosen: chosen == k.id) { pick(k) }
                    }
                    ForEach(0..<max(0, start + across - kinds.count), id: \.self) { _ in Color.clear.gridCellUnsizedAxes([.horizontal, .vertical]) }
                }
            }
        }
    }
}

/// A row that leads somewhere: a symbol in a pale circle, its words and a second line, and a chevron.
struct AddWayRow: View {
    let picture: AddPicture.Shown
    let title: String
    var detail: String?
    var chevron = true
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        HStack(spacing: Space.s) {
            if !typeSize.isAccessibilitySize { AddPicture(shown: picture, side: 36) }
            VStack(alignment: .leading, spacing: 2) {
                Text(title).hfText(.item).foregroundStyle(Palette.ink)
                if let detail, !detail.isEmpty { Text(detail).hfText(.body).foregroundStyle(Palette.ink2) }
            }
            Spacer(minLength: 0)
            if chevron {
                Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                    .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
            }
        }
        .frame(minHeight: Space.tapTarget)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

/// One of the family as a face to pick, with a tick when chosen.
struct PickFace: View {
    let entity: EntitySummary
    let chosen: Bool
    let action: () -> Void

    var body: some View {
        Button {
            Haptics.selection()
            action()
        } label: {
            VStack(spacing: Space.xxs) {
                PictureView(picture: entity.picture, name: entity.name, id: entity.id, size: .portrait)
                    .overlay(Circle().strokeBorder(chosen ? Palette.ink : .clear, lineWidth: 2.5).padding(-4))
                    .overlay(alignment: .bottomTrailing) {
                        if chosen {
                            Image(systemName: "checkmark.circle.fill")
                                .font(.system(size: 22, weight: .semibold))
                                .symbolRenderingMode(.palette)
                                .foregroundStyle(Palette.sheet, Palette.ink)
                                .offset(x: 4, y: 4)
                        }
                    }
                Text(entity.linkName).hfText(.small).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true).multilineTextAlignment(.center)
            }
            .padding(.top, 6)
            .frame(maxWidth: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
        .accessibilityLabel(entity.linkName)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// A quiet capsule in ink with an optional symbol: "Something else", "Don't know". At the largest sizes its words
/// wrap and it grows with them, its corners staying round.
struct AddCapsule: View {
    let label: String
    var symbol: String?
    var chosen = false
    let action: () -> Void

    var body: some View {
        Button {
            Haptics.selection()
            action()
        } label: {
            HStack(spacing: Space.xs) {
                if let symbol { Image(systemName: symbol) }
                Text(label).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
            }
            .font(.onest(16, .medium, follows: .body))
            .foregroundStyle(chosen ? Palette.sheet : Palette.ink)
            .padding(.horizontal, Space.m)
            .padding(.vertical, Space.xs)
            .frame(minHeight: Space.tapTarget)
            .background(RoundedRectangle(cornerRadius: 22, style: .continuous).fill(chosen ? Palette.ink : .clear))
            .overlay(RoundedRectangle(cornerRadius: 22, style: .continuous).strokeBorder(Palette.ink.opacity(chosen ? 0 : 0.35), lineWidth: 1))
            .contentShape(RoundedRectangle(cornerRadius: 22, style: .continuous))
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// A question over a step: Onest Lead.
struct AddLead: View {
    let text: String
    var body: some View {
        Text(text).hfText(.lead).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityAddTraits(.isHeader)
    }
}

/// A make as a tile: its name, well set, no logo.
struct NameTile: View {
    static func columns(_ size: DynamicTypeSize) -> Int {
        size.isAccessibilitySize ? 1 : (size >= .xLarge ? 2 : 3)
    }

    let name: String
    let chosen: Bool
    var horizontalInset: CGFloat = Space.xxs
    let action: () -> Void

    var body: some View {
        Button {
            Haptics.selection()
            action()
        } label: {
            Text(name)
                .font(.onest(name.count > 11 ? 14 : 16, .semibold, follows: .subheadline))
                .foregroundStyle(Palette.ink)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, horizontalInset)
                .frame(maxWidth: .infinity, minHeight: 56, maxHeight: .infinity)
                .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Palette.row))
                .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .strokeBorder(chosen ? Palette.ink : Palette.hairline, lineWidth: chosen ? 2 : 1))
                .contentShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// Cells in rows of `across`, each row as tall as its tallest cell.
struct TileGrid<Item: Hashable, Cell: View>: View {
    let items: [Item]
    let across: Int
    @ViewBuilder let cell: (Item) -> Cell

    var body: some View {
        Grid(horizontalSpacing: Space.xs, verticalSpacing: Space.xs) {
            ForEach(Array(stride(from: 0, to: items.count, by: across)), id: \.self) { start in
                GridRow {
                    ForEach(items[start..<min(start + across, items.count)], id: \.self) { cell($0) }
                    ForEach(0..<max(0, start + across - items.count), id: \.self) { _ in Color.clear.gridCellUnsizedAxes([.horizontal, .vertical]) }
                }
            }
        }
    }
}

/// A list's section with no ground, its rows inset by the margins: tiles, leads, capsules.
extension View {
    func bareRow(top: CGFloat = 0, bottom: CGFloat = 0) -> some View {
        listRowBackground(Color.clear)
            .listRowInsets(EdgeInsets(top: top, leading: Space.margin, bottom: bottom, trailing: Space.margin))
            .listRowSeparator(.hidden)
    }
}
