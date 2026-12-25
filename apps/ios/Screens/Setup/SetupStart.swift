import SwiftUI

enum SetupWay: Hashable {
    case start, invite, recover
}

/// A single scroll position and form at every width. Resizing and presenting the keyboard never replace the fields.
struct SetupPage<Content: View>: View {
    var lights = 3
    var welcome = false
    var focusedEntry: String? = nil
    @ViewBuilder var content: () -> Content
    @Environment(\.dynamicTypeSize) private var textSize
    @State private var windowHeight: CGFloat = 0

    var body: some View {
        GeometryReader { area in
            let height = windowHeight > 0 ? windowHeight : area.size.height
            let wide = area.size.width >= (textSize.isAccessibilitySize ? 960 : 720) && area.size.width >= height * 0.96
            let band = max(area.size.width * 0.36, min(area.size.width * 0.6, height * (welcome ? 0.39 : 0.27)))
            let column = wide ? min(area.size.width * (welcome ? 0.45 : 0.35), area.size.width - 440) : 0
            HStack(spacing: 0) {
                if wide {
                    SetupHouse(lit: lights)
                        .frame(width: column)
                        .ignoresSafeArea(edges: [.top, .bottom, .leading])
                }
                ScrollViewReader { proxy in
                    ScrollView {
                        VStack(spacing: 0) {
                            if !wide {
                                SetupHouse(lit: lights)
                                    .frame(height: band)
                            }
                            VStack(alignment: .leading, spacing: Space.m, content: content)
                                .padding(.horizontal, wide ? 32 : Space.margin)
                                .padding(.vertical, Space.l)
                                .frame(maxWidth: welcome ? 510 : 690, alignment: .leading)
                                .frame(maxWidth: .infinity, minHeight: wide ? area.size.height : 0)
                        }
                    }
                    .scrollDismissesKeyboard(.interactively)
                    .scrollBounceBehavior(.basedOnSize)
                    .onChange(of: focusedEntry) { _, id in
                        if let id { proxy.scrollTo(id, anchor: .center) }
                    }
                    .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardDidShowNotification)) { _ in
                        if let focusedEntry { proxy.scrollTo(focusedEntry, anchor: .center) }
                    }
                }
            }
            .background(Palette.paper.ignoresSafeArea())
            .overlay(alignment: .top) {
                if !wide { Palette.night.frame(height: area.safeAreaInsets.top).offset(y: -area.safeAreaInsets.top) }
            }
        }
        .background {
            Color.clear
                .onGeometryChange(for: CGFloat.self, of: { $0.size.height }) { windowHeight = $0 }
                .ignoresSafeArea(.keyboard)
        }
        .foregroundStyle(Palette.ink)
        .tint(Palette.ink)
    }
}

/// The bundled night painting is 2:1. The masks are in image coordinates, independent of the crop.
private struct SetupHouse: View {
    let lit: Int
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    private static let panes = [
        CGRect(x: 0.601, y: 0.594, width: 0.017, height: 0.056),
        CGRect(x: 0.633, y: 0.615, width: 0.022, height: 0.052),
        CGRect(x: 0.697, y: 0.567, width: 0.145, height: 0.144),
        CGRect(x: 0.721, y: 0.392, width: 0.078, height: 0.099)
    ]

    var body: some View {
        GeometryReader { area in
            let w = min(area.size.width * 2.1, max(area.size.width, area.size.height * 2.12))
            let h = w / 2
            let x = max(area.size.width - w, area.size.width * 0.5 - w * 0.745)
            let y = area.size.height - h * 0.86
            if let image = Painting.night.image {
                ZStack(alignment: .topLeading) {
                    Image(uiImage: image).resizable().frame(width: w, height: h)
                    ForEach(Self.panes.indices, id: \.self) { i in
                        let r = Self.panes[i]
                        RoundedRectangle(cornerRadius: 2)
                            .fill(Color(red: 0.07, green: 0.085, blue: 0.21))
                            .frame(width: w * r.width, height: h * r.height)
                            .blur(radius: 0.6)
                            .offset(x: w * r.minX, y: h * r.minY)
                            .opacity(lit >= i ? 0 : 0.94)
                    }
                }
                .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.18)],
                                     startPoint: .top, endPoint: .bottom))
                .offset(x: x, y: y)
                .animation(reduceMotion ? nil : .easeOut(duration: 0.65), value: lit)
            }
        }
        .background(Palette.night)
        .overlay(Palette.night.opacity(lit < 0 ? 0.45 : 0))
        .overlay(alignment: .top) {
            LinearGradient(colors: [Palette.night, Palette.night.opacity(0)], startPoint: .top, endPoint: .bottom)
                .frame(height: 42)
        }.clipped().accessibilityHidden(true)
    }
}

extension View {
    func setupCard() -> some View {
        padding(Space.m)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Palette.row, in: RoundedRectangle(cornerRadius: 21))
            .shadow(color: Color.black.opacity(0.06), radius: 6, y: 3)
    }

    func setupField(_ label: String) -> some View {
        hfText(.lead).textInputAutocapitalization(.words).autocorrectionDisabled()
            .padding(.horizontal, Space.m).frame(minHeight: 54)
            .background(Palette.row, in: RoundedRectangle(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(Palette.ink.opacity(0.18)))
            .accessibilityLabel(label)
    }
}

struct SetupBack: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Label("Back", systemImage: "chevron.left").hfText(.item).frame(minHeight: Space.tapTarget)
        }
    }
}

struct SetupStart: View {
    @Bindable var model: SetupModel
    let choose: (SetupWay) -> Void
    @FocusState private var naming: Bool

    var body: some View {
        SetupPage(welcome: true, focusedEntry: naming ? "household" : nil) {
            Text("Homefellow").hfText(.display).accessibilityAddTraits(.isHeader)
            Text("Your family's week, to-dos and home, in one place.").hfText(.lead).foregroundStyle(Palette.ink2)
            VStack(alignment: .leading, spacing: Space.xs) {
                Text("What do you call your household?").hfText(.item)
                TextField("The Riveras", text: $model.draft.household)
                    .setupField("Household name").focused($naming).submitLabel(.next).onSubmit { choose(.start) }
                Button("Start a household") { choose(.start) }.buttonStyle(.main).padding(.top, Space.xs)
            }.id("household")
            VStack(spacing: 0) {
                way("I have an invite", "envelope.open") { choose(.invite) }
                Divider()
                way("Use a recovery code", "key") { choose(.recover) }
                if !AppleChannel.current.isolated, UIDevice.current.userInterfaceIdiom == .pad {
                    Divider()
                    way("Make this a family screen", "tv") {
                        UserDefaults.standard.set(true, forKey: ScreenMode.becomingKey)
                    }
                }
            }
        }
    }

    private func way(_ title: String, _ symbol: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: Space.s) {
                Image(systemName: symbol).frame(width: 28).accessibilityHidden(true)
                Text(title).hfText(.item).frame(maxWidth: .infinity, alignment: .leading)
                Image(systemName: "chevron.right").foregroundStyle(Palette.ink2).accessibilityHidden(true)
            }
            .frame(minHeight: 52).contentShape(Rectangle())
        }.buttonStyle(.padRow)
    }
}

#Preview {
    SetupStart(model: .shared) { _ in }
}
