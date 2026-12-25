import SwiftUI
import UIKit
import UniformTypeIdentifiers

// A screen's first run (docs/app.md, "The family screen", "A new screen"): what a new iPad shows when it's to be
// the family's screen. There is no account: it shows a code, a grown-up's phone scans it (in reverse, as side by
// side does: the new device shows, the member scans), and the screen joins as the household's own device. Then
// the family's faces come in with the week, and Today. Then, once, how to keep it on this screen with Guided Access.
//
// The code and the listening are side by side's (Core/Phone/SideBySide.swift). Joining as a screen (its own kind
// of device, with no person) is the core's to add; until then this joins as side by side does.

@MainActor
@Observable
final class ScreenJoin {
    static let shared = ScreenJoin()

    enum Stage: Equatable {
        /// Showing the code, waiting for a grown-up's phone.
        case waiting
        /// Joined: the faces coming in, the week arriving.
        case joining
        /// "Keep it on this screen": Guided Access, once after joining, and from the screen's own help.
        case help
        /// A screen, showing the family.
        case done
    }

    var stage: Stage = .done
    /// Shown over the screen once it's running: the help.
    var helpShown = false
    private(set) var near: NearReceiving?

    /// For a place: looks at a stage without joining.
    func lookAt(_ s: Stage) {
        if s == .help { stage = .done; helpShown = true } else { stage = s }
    }

    func listen(store: HomeStore) {
        if stage == .done { stage = .waiting }
        if near == nil { near = NearReceiving(asScreen: true) }
        near?.start(store: store)
    }

    func retry(store: HomeStore) {
        stage = .waiting
        near?.stop()
        near = NearReceiving(asScreen: true)
        near?.start(store: store)
    }

    func stop() { near?.stop() }

    func cancel() {
        stop()
        near = nil
        stage = .done
        UserDefaults.standard.set(false, forKey: ScreenMode.becomingKey)
    }

    /// The household is here: the faces, then the screen, then the help once.
    func joined() {
        UserDefaults.standard.set(false, forKey: ScreenMode.becomingKey)
        stage = .joining
        Task {
            try? await Task.sleep(for: .seconds(3.4))
            stage = .done
            if !UserDefaults.standard.bool(forKey: "screen.helpSeen") {
                UserDefaults.standard.set(true, forKey: "screen.helpSeen")
                helpShown = true
            }
        }
    }
}

/// The first screen: "Make this your family's screen", three steps, and the code.
struct ScreenFirstRun: View {
    @Environment(HomeStore.self) private var store
    private var join: ScreenJoin { .shared }

    var body: some View {
        GeometryReader { geo in
            let m = ScreenMetrics(size: geo.size)
            ZStack {
                ScreenPainting(painting: .night, down: 0.8)
                LinearGradient(colors: [Color(red: 14 / 255, green: 18 / 255, blue: 50 / 255).opacity(0.78), Color(red: 14 / 255, green: 18 / 255, blue: 50 / 255).opacity(0.45),
                                        Color(red: 14 / 255, green: 18 / 255, blue: 50 / 255).opacity(0.1)], startPoint: .leading, endPoint: .trailing)
                switch join.stage {
                case .joining: JoiningView()
                default:
                    ScrollView {
                        Waiting().frame(minHeight: geo.size.height)
                    }.scrollBounceBehavior(.basedOnSize)
                }
            }
            .foregroundStyle(Palette.cream)
            .environment(\.screenMetrics, m)
        }
        .ignoresSafeArea()
        .statusBarHidden(true)
        .persistentSystemOverlays(.hidden)
        .task { join.listen(store: store) }
        .onChange(of: join.near?.state) { _, s in if case .arrived = s { join.joined() } }
        .onDisappear { join.stop() }
    }
}

private struct Waiting: View {
    @Environment(\.screenMetrics) private var m
    private var join: ScreenJoin { .shared }

    var body: some View {
        let layout = m.portrait ? AnyLayout(VStackLayout(alignment: .leading, spacing: m.p(60))) : AnyLayout(HStackLayout(alignment: .center, spacing: m.p(60)))
        VStack(alignment: .leading, spacing: 0) {
            Spacer(minLength: 0)
            layout {
                VStack(alignment: .leading, spacing: 0) {
                    Text("Homefellow").font(.screenDisplay(104, m)).lineLimit(1).minimumScaleFactor(0.55).accessibilityAddTraits(.isHeader)
                    Text("Make this your family's screen.").font(.screen(36, .semibold, m)).padding(.top, m.p(14)).padding(.bottom, m.p(34))
                    VStack(alignment: .leading, spacing: m.p(18)) {
                        step(1, Text("On a grown-up's phone, open ") + Text("Homefellow").bold() + Text("."))
                        step(2, Text("Go to ") + Text("Settings").bold() + Text(", then ") + Text("Devices").bold() + Text(", then ") + Text("Add a device side by side").bold() + Text("."))
                        step(3, Text("Scan this code."))
                    }
                }
                .frame(maxWidth: m.p(640), alignment: .leading)
                if !m.portrait { Spacer(minLength: 0) }
                CodeCard()
                    .frame(maxWidth: .infinity, alignment: m.portrait ? .center : .trailing)
            }
            Spacer(minLength: 0)
            HStack(alignment: .firstTextBaseline) {
                Text("Everyone at home can use this screen. No sign-in needed.")
                    .font(.screen(21, .regular, m)).opacity(0.78)
                Spacer(minLength: m.p(24))
                // Not meant to be a screen: back to setup's first screen.
                if !ScreenMode.debugSwitch {
                    Button("Set up as my own iPad instead") { join.cancel() }
                        .font(.screen(21, .semibold, m)).buttonStyle(.plain)
                }
            }
        }
        .padding(.horizontal, m.p(m.portrait ? 60 : 80))
        .padding(.vertical, m.p(44))
    }

    private func step(_ n: Int, _ text: Text) -> some View {
        HStack(alignment: .top, spacing: m.p(18)) {
            Text("\(n)").font(.screen(24, .semibold, m))
                .frame(width: m.p(52), height: m.p(52))
                .overlay(Circle().strokeBorder(Palette.cream.opacity(0.6), lineWidth: 2))
            text.font(.screen(27, .regular, m)).fixedSize(horizontal: false, vertical: true)
                .padding(.top, m.p(8))
        }
    }
}

/// The code on a cream card, with text-code fallback, retry on failure, and transfer progress.
private struct CodeCard: View {
    @Environment(\.screenMetrics) private var m
    @Environment(HomeStore.self) private var store
    @State private var asText = false
    @State private var copied = false
    private var join: ScreenJoin { .shared }

    var body: some View {
        VStack(spacing: m.p(18)) {
            if case .failed? = join.near?.state {
                    Text("This screen couldn’t connect. Make a new code and try again.").font(.screen(22, .medium, m)).foregroundStyle(Palette.error)
                        .multilineTextAlignment(.center)
                    Button("Try again") { join.retry(store: store) }
                        .font(.screen(22, .semibold, m))
                        .foregroundStyle(Palette.fixedInk)
                        .padding(.horizontal, m.p(24)).padding(.vertical, m.p(12))
                        .background(Capsule().fill(SunUse.mainButton.colour))
                        .buttonStyle(.plain)
            } else if case .working(let s)? = join.near?.state, s != .askingOther(digits: join.near?.confirmation) {
                transferStatus(s)
            } else {
                Group {
                    if let code = join.near?.code, let image = InviteCodeSheet.code(code.text) {
                        Image(uiImage: image).interpolation(.none).resizable().scaledToFit()
                    } else {
                        ProgressView().tint(Palette.fixedInk)
                    }
                }
                .frame(width: m.p(352), height: m.p(352))
                .accessibilityLabel("A code for a grown-up's device to scan")
                if case .working(let s)? = join.near?.state, case .askingOther(let d?) = s {
                    Text("The device shows \(d)").font(.screen(24, .semibold, m)).foregroundStyle(Palette.fixedInk)
                } else {
                    Text("Scan from any grown-up's device in your home.").font(.screen(22, .regular, m)).foregroundStyle(Color(hex: 0x5A6275))
                        .multilineTextAlignment(.center)
                    if let code = join.near?.code {
                        if asText {
                            Text(code.text)
                                .font(.system(size: m.f(16), design: .monospaced))
                                .foregroundStyle(Palette.fixedInk)
                                .multilineTextAlignment(.center)
                                .textSelection(.enabled)
                            Button(copied ? "Copied" : "Copy code") {
                                UIPasteboard.general.setItems([[UTType.plainText.identifier: code.text]],
                                                              options: [.localOnly: true, .expirationDate: Date.now.addingTimeInterval(60)])
                                copied = true
                            }
                            .font(.screen(20, .semibold, m)).foregroundStyle(Palette.fixedInk).buttonStyle(.plain)
                        } else {
                            Button("Can't scan? Show as text") { asText = true }
                                .font(.screen(20, .semibold, m)).foregroundStyle(Color(hex: 0x5A6275)).buttonStyle(.plain)
                        }
                    }
                }
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.horizontal, m.p(34)).padding(.top, m.p(34)).padding(.bottom, m.p(28))
        .frame(maxWidth: m.p(420))
        .background(RoundedRectangle(cornerRadius: m.p(36), style: .continuous).fill(Color(hex: 0xFFFDF7)).shadow(color: .black.opacity(0.4), radius: 40, y: 30))
    }

    @ViewBuilder
    private func transferStatus(_ s: NearJoinStage) -> some View {
        VStack(spacing: m.p(20)) {
            switch s {
            case .askingOther(let d):
                Text(d.map { "The device shows \($0)" } ?? "Waiting for the grown-up's device…")
                    .font(.screen(24, .semibold, m)).foregroundStyle(Palette.fixedInk).multilineTextAlignment(.center)
                ProgressView().tint(Palette.fixedInk)
            case .copy(let have, let total):
                Text("Bringing in your home…").font(.screen(24, .semibold, m)).foregroundStyle(Palette.fixedInk)
                NearProgressBar(have: have, total: total)
            case .loading:
                Text("Opening your home…").font(.screen(24, .semibold, m)).foregroundStyle(Palette.fixedInk)
                NearProgressBar(have: 1, total: 1)
            case .photos(let done, let of):
                Text(NearWords.photosComing(done, of: of)).font(.screen(24, .semibold, m)).foregroundStyle(Palette.fixedInk).multilineTextAlignment(.center)
                NearProgressBar(have: done, total: max(of, 1))
            }
        }
        .frame(minHeight: m.p(220))
    }
}

/// Joined: the household's name, "This is now the kitchen screen", the faces coming in and the week arriving.
private struct JoiningView: View {
    @Environment(\.screenMetrics) private var m
    @Environment(HomeStore.self) private var store
    @State private var shown = 0
    @State private var bar: CGFloat = 0

    var body: some View {
        let family = ScreenReading.family(store.lists)
        let name = store.household?.name ?? ""
        VStack(alignment: .leading, spacing: 0) {
            Text(name).font(.screenDisplay(104, m)).accessibilityAddTraits(.isHeader)
            Text("This is now the family's screen.").font(.screen(36, .semibold, m)).padding(.top, m.p(14))
            HStack(spacing: m.p(20)) {
                ForEach(Array(family.enumerated()), id: \.element.id) { i, p in
                    ScreenFace(person: p, side: m.p(100))
                        .overlay(Circle().strokeBorder(Palette.cream.opacity(0.85), lineWidth: 4))
                        .opacity(i < shown ? 1 : 0)
                        .offset(y: i < shown ? 0 : 14)
                        .scaleEffect(i < shown ? 1 : 0.9)
                }
            }
            .padding(.top, m.p(30))
            Capsule().fill(Palette.cream.opacity(0.2)).frame(width: m.p(520), height: 8)
                .overlay(alignment: .leading) { Capsule().fill(SunUse.mainButton.colour).frame(width: m.p(520) * bar, height: 8) }
                .padding(.top, m.p(34))
            Text("Bringing in \(HomeWords.possessive(HomeWords.inSentence(name))) week…").font(.screen(24, .regular, m)).opacity(0.85).padding(.top, m.p(18))
        }
        .padding(.horizontal, m.p(80))
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .task {
            let reduce = UIAccessibility.isReduceMotionEnabled
            withAnimation(reduce ? nil : .easeInOut(duration: 2.6)) { bar = 1 }
            for i in 1...max(1, family.count) {
                try? await Task.sleep(for: .milliseconds(reduce ? 0 : 320))
                withAnimation(reduce ? nil : .timingCurve(0.3, 0.7, 0.2, 1, duration: 0.5)) { shown = i }
            }
        }
    }
}

// MARK: Keep it on this screen

/// How to keep the iPad in Homefellow, with Apple's Guided Access: shown once after joining, and from the screen's
/// own help (a long press on the clock). Words only: the screen can't turn Guided Access on itself, and uses no
/// private ways to.
struct KeepItOnThisScreen: View {
    @Environment(\.screenMetrics) private var m
    private var join: ScreenJoin { .shared }
    private var photos: RestingPhotosStore { .shared }

    var body: some View {
        ScreenSheetFrame(title: "Keep it on this screen", middle: true, width: min(m.p(900), m.size.width - m.p(60)), onClose: { join.helpShown = false }) {
            VStack(alignment: .leading, spacing: m.p(20)) {
                Text("Homefellow keeps this iPad awake while it's showing. To keep it from leaving Homefellow, use Guided Access, Apple's own lock for one app.")
                    .font(.screen(24, .regular, m)).foregroundStyle(Palette.ink)
                VStack(alignment: .leading, spacing: m.p(14)) {
                    line(1, "In the iPad's Settings, open Accessibility, then Guided Access, and turn it on. Set a passcode only the grown-ups know.")
                    line(2, "In Guided Access, set Display Auto-Lock to Never, or the screen still locks.")
                    line(3, "Back in Homefellow, press the top button (or the Home button) three times, then tap Start.")
                }
                Text("To leave it, press the same button three times and enter the passcode.")
                    .font(.screen(22, .regular, m)).foregroundStyle(Palette.ink2)
                Divider().overlay(Palette.hairline)
                HStack(spacing: m.p(16)) {
                    VStack(alignment: .leading, spacing: m.p(4)) {
                        Text("Resting screen photos").font(.screen(24, .semibold, m)).foregroundStyle(Palette.ink)
                        Text(photos.summary)
                            .font(.screen(20, .regular, m)).foregroundStyle(Palette.ink2)
                    }
                    Spacer()
                    Button("Photo frame") { ScreenModel.shared.openRestingPhotos() }.buttonStyle(.screen)
                }
                HStack {
                    Spacer()
                    Button("Done") { join.helpShown = false }.buttonStyle(.screenMain)
                }
            }
            .padding(.top, m.p(4))
        }
    }

    private func line(_ n: Int, _ text: String) -> some View {
        HStack(alignment: .top, spacing: m.p(16)) {
            Text("\(n)").font(.screen(22, .semibold, m)).foregroundStyle(Palette.ink)
                .frame(width: m.p(44), height: m.p(44)).overlay(Circle().strokeBorder(Palette.ink.opacity(0.3), lineWidth: 2))
            Text(text).font(.screen(23, .regular, m)).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true).padding(.top, m.p(6))
        }
    }
}
