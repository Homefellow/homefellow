import SwiftUI

// docs/app.md section 19, the trail: between a question and its answer, what Ask looked at, one chip a lookup. A
// chip comes as its lookup starts and breathes (a soft hairline) while it runs; it settles when it ends, and opens
// what it names. A lookup that found nothing stays as a quiet dashed chip that opens nothing (Settings → About → For
// testing, "Show lookups that found nothing", can hide them). Past five, the trail shows four and "+N". Words come
// from what the lookup was asked and found, never from the question. AskTrailTests.swift checks them.

// MARK: - Views

/// A turn's trail: its label, the chips (folded past five), and under them, while it works, the line in plain words.
struct AskTrailView: View {
    let chips: [TrailChip]
    let working: Bool
    let open: (LookedUp) -> Void
    var debug = false
    var idPrefix = "chip:working"
    @State private var unfolded = false

    var body: some View {
        let (shown, more) = AskTrail.folded(chips, unfolded: unfolded)
        if !chips.isEmpty {
            VStack(alignment: .leading, spacing: Space.xs) {
                Text(AskTrail.label(working: working)).hfText(.small).foregroundStyle(Palette.ink2)
                    .accessibilityAddTraits(.isHeader)
                ChipFlow(spacing: Space.xs) {
                    ForEach(Array(shown.enumerated()), id: \.element.id) { n, chip in
                        AskChipView(chip: chip, open: open, debug: debug)
                            .accessibilityIdentifier("\(idPrefix):\(n)")
                    }
                    if more > 0 {
                        Button("+\(more)") { withAnimation(Motion.or(.easeOut(duration: 0.25), reduce: Motion.reduce)) { unfolded = true } }
                            .hfText(.small)
                            .foregroundStyle(Palette.ink)
                            .padding(.horizontal, Space.s)
                            .frame(minHeight: 34)
                            .overlay(Capsule().stroke(Palette.hairline, lineWidth: 1))
                            .frame(minHeight: Space.tapTarget)
                            .accessibilityLabel("\(more) more")
                    }
                }
            }
        }
    }
}

/// One chip: the thing's face or a symbol, and its words. Running, its hairline breathes (still with Reduce Motion);
/// found, it opens what it names; found nothing, it's dashed and quiet and opens nothing.
struct AskChipView: View {
    let chip: TrailChip
    let open: (LookedUp) -> Void
    var debug = false
    @Environment(HomeStore.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var breathe = false

    var body: some View {
        Button { open(chip.lookup) } label: { label }
            .buttonStyle(.padRow)
            .disabled(!chip.opens)
            .accessibilityElement(children: .combine)
            .accessibilityLabel(accessibilityText)
            .accessibilityHint(chip.opens ? "Opens it" : "")
    }

    private var label: some View {
        HStack(alignment: debug ? .top : .center, spacing: Space.xs) {
            glyph
            VStack(alignment: .leading, spacing: 1) {
                Text(chip.words)
                    .hfText(.small)
                    .foregroundStyle(chip.state == .found ? Palette.ink : chip.state == .running ? Palette.ink2 : Palette.ink3)
                    .lineLimit(debug ? nil : 1)
                if debug {
                    ForEach(AskTrail.debugLines(chip.lookup), id: \.self) { line in
                        Text(line).font(.caption2.monospaced()).foregroundStyle(Palette.ink3)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        }
        .padding(.leading, 5)
        .padding(.trailing, 13)
        .padding(.vertical, debug ? 6 : 0)
        .frame(minHeight: 34)
        .background {
            let shape = RoundedRectangle(cornerRadius: debug ? 16 : 17, style: .continuous)
            switch chip.state {
            case .nothing:
                shape.strokeBorder(Palette.hairline, style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
            case .found:
                shape.strokeBorder(Palette.hairline, lineWidth: 1)
            case .running:
                shape.strokeBorder(Palette.ink.opacity(reduceMotion ? 0.5 : (breathe ? 0.62 : 0.12)), lineWidth: 1)
                    .animation(reduceMotion ? nil : .easeInOut(duration: 0.95).repeatForever(autoreverses: true), value: breathe)
                    .onAppear { breathe = !reduceMotion }
            }
        }
        .contentShape(Rectangle())
        .frame(minHeight: Space.tapTarget)
        .transition(.opacity.combined(with: .scale(scale: 0.94)))
    }

    @ViewBuilder private var glyph: some View {
        switch chip.glyph {
        case .face(let id, let name):
            if let f = store.face(id) {
                PictureView(picture: f.picture, name: f.name, id: f.id, size: .event)
                    .frame(width: 24, height: 24)
            } else {
                PictureView(picture: nil, name: name, id: id, size: .event).frame(width: 24, height: 24)
            }
        default:
            Image(systemName: chip.glyph.symbol)
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(chip.state == .nothing ? Palette.ink3 : Palette.ink2)
                .frame(width: 24, height: 24)
                .background(chip.state == .nothing ? Color.clear : Palette.ink.opacity(0.07), in: Circle())
        }
    }

    private var accessibilityText: String {
        switch chip.state {
        case .running: "\(chip.words), looking"
        case .found: chip.words
        case .nothing: "\(chip.words), found nothing"
        }
    }
}
