import SwiftUI
import UIKit

// The family screen (docs/app.md, "The family screen"): the layout a device shows when its family-screen setting is
// on: the household's shared iPad on the kitchen counter or the wall, or someone's own iPad if they want it. Full screen with no status bar, kept awake while it's in front; a left rail or a dock at the foot;
// resting after five minutes untouched and dark at night.

struct ScreenRoot: View {
    @Environment(HomeStore.self) private var store
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var model = ScreenModel.shared

    var body: some View {
        GeometryReader { geo in
            let m = ScreenMetrics(size: geo.size)
            ZStack {
                switch model.rest {
                case .awake:
                    awake(edge: NavigationEdge.of(m.size))
                        .transition(.opacity)
                case .resting, .night:
                    ScreenRestView()
                        .transition(.opacity)
                }
                // Personal Ask sessions cannot be resumed or started on a public display.
                // Keep the wake listener unmounted until the screen has its own permitted Ask route.
            }
            .environment(\.screenMetrics, m)
            .animation(reduceMotion ? nil : .easeInOut(duration: 0.8), value: model.rest)
        }
        // Ignore only container safe area so the iPad software keyboard lifts TypeSheet above it.
        .ignoresSafeArea(.container)
        // Dark at night, and dark when woken in the night (a dimmed Today); otherwise the iPad's own look.
        .preferredColorScheme(model.dimmed || model.rest == .night ? .dark : nil)
        .statusBarHidden(true)
        .persistentSystemOverlays(.hidden)
        // Any touch anywhere keeps it awake; one on the resting screen wakes it (ScreenRestView's own tap).
        .simultaneousGesture(TapGesture().onEnded { model.touched() }, including: model.rest == .awake ? .all : .subviews)
        // The household's zone may arrive after the screen first appears.
        .task(id: store.zone) {
            model.start(source: ScreenHousehold(store: store), zone: store.zone)
        }
        .onChange(of: store.revision) { _, _ in Task { await model.reload() } }
        .onChange(of: scenePhase, initial: true) { _, phase in
            // Kept awake while it's a screen and in front: the iPad doesn't dim and lock under it.
            UIApplication.shared.isIdleTimerDisabled = phase == .active
            if phase != .active { Brightness.shared.night(false) } else { model.evaluate() }
        }
        .onDisappear {
            model.stop()
            UIApplication.shared.isIdleTimerDisabled = false
            Brightness.shared.night(false)
        }
    }

    private func awake(edge: NavigationEdge) -> some View {
        ZStack {
            HStack(spacing: 0) {
                if edge == .leading { navigation(edge) }
                VStack(spacing: 0) {
                    Group {
                        switch model.place {
                        case .today: TodayBoardView(wall: true)
                        case .week: ScreenWeekView()
                        case .month: ScreenMonthView()
                        case .chores: ScreenChoresView()
                        case .lists: ScreenListsView()
                        }
                    }
                    if edge == .bottom { navigation(edge) }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .accessibilityHidden(model.sheet != nil || model.reward != nil)
            ScreenOverlays()
        }
    }

    private func navigation(_ edge: NavigationEdge) -> some View {
        let items = ScreenPlace.allCases.filter(model.shows).map {
            ShellItem(id: $0, name: $0.title, symbol: $0.symbol,
                      app: BuiltInApp(rawValue: $0.rawValue))
        }
        return DeviceNavigation(edge: edge, items: items, selection: model.place, wall: true,
                                choose: model.go, head: { EmptyView() }, foot: { EmptyView() })
    }
}

/// Shared destinations use the same paper, heading and raised surface as Today.
/// Only the screen snapshot reaches the content and its actions.
struct ScreenFrame<Content: View>: View {
    let title: String
    @ViewBuilder let content: Content
    @Environment(HomeStore.self) private var store
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        VStack(spacing: m.p(16)) {
            TimelineView(.everyMinute) { _ in
                ViewThatFits(in: .horizontal) {
                    header(compact: false)
                    header(compact: true)
                }
            }
            content
                .padding(m.p(22))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .background(Palette.row, in: RoundedRectangle(cornerRadius: m.p(24), style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: m.p(24), style: .continuous).strokeBorder(Palette.hairline))
        }
        .padding(.horizontal, m.p(24)).padding(.vertical, m.p(18))
        .foregroundStyle(Palette.ink)
        .background(Palette.paper)
    }

    private func header(compact: Bool) -> some View {
        HStack(spacing: m.p(18)) {
            Text(title).font(.screenDisplay(compact ? 34 : 44, m)).accessibilityAddTraits(.isHeader)
                .fixedSize(horizontal: !compact, vertical: true)
            if !compact {
                Text(Wording.longDay(model.today)).font(.screen(18, .semibold, m))
                    .foregroundStyle(Palette.ink2).fixedSize()
            }
            Spacer(minLength: 0)
            if let status = store.status, status.role != "shared", status.familyScreen == true {
                if compact { BackToTheApp(device: status.device).labelStyle(.iconOnly) }
                else { BackToTheApp(device: status.device).fixedSize() }
            }
            if !compact, let w = model.weather {
                let desc = WeatherCodes.describe(code: w.currentCode, isDay: w.isDay)
                Label("\(w.currentTemp)°", systemImage: desc.symbol).font(.screen(24, .semibold, m))
                    .accessibilityLabel("\(w.currentTemp) degrees, \(desc.label)").fixedSize()
            }
            Text(ScreenWords.clock(ScreenClock.now(), zone: model.zone))
                .font(.screen(compact ? 32 : 42, .medium, m)).monospacedDigit().fixedSize()
                .frame(minHeight: 48).contentShape(Rectangle())
                .onLongPressGesture(minimumDuration: 1.2) { model.touched(); ScreenJoin.shared.helpShown = true }
                .accessibilityAction(named: "Keep it on this screen") { ScreenJoin.shared.helpShown = true }
        }
    }
}

enum ScreenPaintings {
    /// The painting for the screen's clock at the household's hour (`-HFHour` still wins in debug builds).
    static func at(_ date: Date, zone: TimeZone) -> Painting {
        #if DEBUG
        if UserDefaults.standard.object(forKey: "HFHour") != nil { return Painting.now(in: zone) }
        #endif
        var c = Calendar(identifier: .gregorian)
        c.timeZone = zone
        return Painting.forHour(c.component(.hour, from: date))
    }
}

/// A painting covering its frame, its middle across and `down` of the way down: a wide band shows the house.
struct ScreenPainting: View {
    let painting: Painting
    var down: CGFloat = 0.72

    var body: some View {
        GeometryReader { geo in
            if let image = painting.image {
                let aspect = image.size.width / max(image.size.height, 1)
                let w = max(geo.size.width, geo.size.height * aspect)
                let h = w / aspect
                Image(uiImage: image)
                    .resizable()
                    .frame(width: w, height: h)
                    .offset(x: -(w - geo.size.width) / 2, y: -(h - geo.size.height) * down)
            }
        }
        .background(painting.sky)
        .clipped()
        .accessibilityHidden(true)
    }
}

/// "Back to the app", on someone's own iPad: turns its family screen off again.
struct BackToTheApp: View {
    let device: String
    @Environment(HomeStore.self) private var store
    @Environment(\.screenMetrics) private var m

    var body: some View {
        Button {
            Task { _ = try? await store.change { [device] in try await $0.setDeviceSettings(device, DeviceSettingsChange(familyScreen: false)) } }
        } label: {
            Label("Back to the app", systemImage: "rectangle.portrait.and.arrow.forward")
                .font(.screen(20, .semibold, m))
                .padding(.horizontal, m.p(20))
                .frame(minHeight: max(48, m.p(54)))
                .background(Capsule().fill(Palette.row))
                .overlay(Capsule().strokeBorder(Palette.hairline, lineWidth: 1))
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
    }
}
