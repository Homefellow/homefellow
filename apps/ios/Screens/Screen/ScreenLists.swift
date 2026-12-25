import SwiftUI

// Lists: things to get or pack, no dates and no reminders. The lists down the side, the chosen one's regulars as
// one-tap chips, its things in two columns, ticked ones folded away below. The screen can add and tick; removing
// things and making lists are for a phone.

struct ScreenListsView: View {
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        let s = model.snapshot
        let list = s.lists.first { $0.id == model.list } ?? s.lists.first
        ScreenFrame(title: "Lists") {
            if let list {
                let layout = m.portrait ? AnyLayout(VStackLayout(alignment: .leading, spacing: m.p(26))) : AnyLayout(HStackLayout(alignment: .top, spacing: m.p(44)))
                layout {
                    ListRail(lists: s.lists, chosen: list.id)
                        .frame(width: m.portrait ? nil : m.p(290))
                    ListMain(list: list, snapshot: s)
                }
            } else {
                Text("No lists yet. Make one on a phone.").font(.screen(26, .medium, m)).foregroundStyle(Palette.ink2)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
    }
}

private struct ListRail: View {
    let lists: [ScreenList]
    let chosen: RowID
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        let buttons = ForEach(lists) { l in
            let on = l.id == chosen
            Button { model.touched(); model.list = l.id; model.tickedShown = false } label: {
                HStack(spacing: m.p(14)) {
                    Image(systemName: l.symbol).font(.system(size: m.f(26)))
                        .frame(width: m.p(52), height: m.p(52))
                        .background(Circle().fill(on ? Palette.sheet.opacity(0.14) : Palette.hairline.opacity(0.5)))
                    Text(l.name).font(.screen(24, .semibold, m)).lineLimit(1).minimumScaleFactor(0.75)
                    Spacer(minLength: 0)
                    Text("\(l.items.count)").font(.screen(21, .medium, m)).opacity(0.75)
                }
                .foregroundStyle(on ? Palette.sheet : Palette.ink)
                .padding(.leading, m.p(16)).padding(.trailing, m.p(20))
                .frame(minHeight: m.p(84))
                .background(RoundedRectangle(cornerRadius: m.p(24), style: .continuous).fill(on ? Palette.ink : .clear))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(on ? .isSelected : [])
        }
        if m.portrait {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: m.p(8)) { buttons }
            }
            .overflowFade()
        } else {
            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: m.p(8)) {
                    buttons
                    Text("Removing things and new lists are for a phone.")
                        .font(.screen(18, .regular, m)).foregroundStyle(Palette.ink2)
                        .padding(.horizontal, m.p(16)).padding(.top, m.p(16))
                }
            }
        }
    }
}

private struct ListMain: View {
    let list: ScreenList
    let snapshot: ScreenSnapshot
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: m.p(14)) {
                Text(list.name).font(.screen(34, .semibold, m)).foregroundStyle(Palette.ink)
                Spacer()
                Button { model.touched(); model.sheet = .type(list.id) } label: { Image(systemName: "keyboard") }
                    .buttonStyle(.screenRound).accessibilityLabel("Type it")
                if ScreenSpeech.offered {
                    Button { model.touched(); model.sheet = .listen(list.id) } label: { Label("Say it", systemImage: "mic.fill") }
                        .buttonStyle(.screenMain)
                }
            }
            .padding(.bottom, m.p(18))
            Rectangle().fill(Palette.hairline).frame(height: 2)
            if !list.often.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: m.p(10)) {
                        Text("Often").font(.screen(20, .medium, m)).foregroundStyle(Palette.ink2).frame(minHeight: m.p(56))
                        ForEach(list.often, id: \.self) { t in
                            Button { model.add(t, to: list.id) } label: {
                                Label(t, systemImage: "plus").font(.screen(22, .medium, m)).foregroundStyle(Palette.ink)
                                    .padding(.leading, m.p(16)).padding(.trailing, m.p(22))
                                    .frame(minHeight: m.p(64))
                                    .overlay(Capsule().strokeBorder(Palette.ink.opacity(0.24), lineWidth: 2))
                                    .contentShape(Capsule())
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel("Add \(t)")
                        }
                    }
                }
                .scrollBounceBehavior(.basedOnSize)
                .overflowFade()
                .padding(.vertical, m.p(16))
            }
            ScrollView {
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: m.p(36), alignment: .leading), count: m.portrait ? 1 : 2), alignment: .leading, spacing: 0) {
                    ForEach(list.items) { it in
                        Button { model.tick(it, in: list.id) } label: { ItemRow(item: it, ticked: false, snapshot: snapshot) }
                            .buttonStyle(.plain)
                            .accessibilityHint("Ticks it off")
                    }
                }
                if list.items.isEmpty {
                    Text("Nothing on \(list.name.lowercased()). Tap the keyboard to add an item.")
                        .font(.screen(26, .regular, m)).foregroundStyle(Palette.ink2).padding(.vertical, m.p(30))
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                if !list.ticked.isEmpty {
                    Button { model.touched(); withAnimation { model.tickedShown.toggle() } } label: {
                        HStack(spacing: m.p(12)) {
                            Text(ListTerms.tickedOff(list.ticked.count))
                            Image(systemName: "chevron.down").rotationEffect(.degrees(model.tickedShown ? 180 : 0))
                        }
                        .font(.screen(22, .semibold, m)).foregroundStyle(Palette.ink2)
                        .frame(maxWidth: .infinity, minHeight: m.p(72), alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    if model.tickedShown {
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: m.p(36), alignment: .leading), count: m.portrait ? 1 : 2), alignment: .leading, spacing: 0) {
                            ForEach(list.ticked) { it in
                                Button { model.untick(it, in: list.id) } label: { ItemRow(item: it, ticked: true, snapshot: snapshot) }
                                    .buttonStyle(.plain)
                                    .accessibilityLabel("Put \(it.text) back")
                            }
                        }
                    }
                }
            }
            .scrollIndicators(.hidden)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }
}

private struct ItemRow: View {
    let item: ScreenItem
    let ticked: Bool
    let snapshot: ScreenSnapshot
    @Environment(\.screenMetrics) private var m

    var body: some View {
        HStack(spacing: m.p(14)) {
            ScreenCheck(done: ticked, side: m.p(42)).opacity(ticked ? 0.5 : 1).frame(width: m.p(60), height: m.p(60))
            Text(item.text).font(.screen(26, .medium, m)).foregroundStyle(Palette.ink)
                .strikethrough(ticked).opacity(ticked ? 0.45 : 1)
                .padding(.horizontal, 4)
            Spacer(minLength: 0)
            ScreenFace(person: snapshot.person(item.by), side: m.p(32)).opacity(0.8)
                .accessibilityLabel(item.by == nil ? "Added here" : "Added by \(snapshot.person(item.by)?.name ?? "")")
        }
        .frame(minHeight: m.p(m.short ? 64 : 72))
        .overlay(alignment: .bottom) { Rectangle().fill(Palette.hairline).frame(height: 1) }
        .contentShape(Rectangle())
    }
}
