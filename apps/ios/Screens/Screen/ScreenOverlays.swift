import SwiftUI
import UIKit

// What opens over the screen: a day by person, "Who did it?", the grown-up's code, saying or typing a list's
// things, the line at the foot with Undo, and the reward moment. Drawn large for a shared screen, with a scrim
// that closes them on a tap.

struct ScreenOverlays: View {
    private var model: ScreenModel { .shared }
    @Environment(\.screenMetrics) private var m

    var body: some View {
        ZStack {
            if model.sheet != nil {
                Color(red: 10 / 255, green: 14 / 255, blue: 36 / 255).opacity(0.42)
                    .ignoresSafeArea()
                    .onTapGesture { model.sheet = nil }
                    .transition(.opacity)
                    .accessibilityHidden(true)
            }
            if let sheet = model.sheet {
                Group {
                    switch sheet {
                    case .day(let d): ScreenDaySheet(day: d)
                    case .addEvent(let d): ScreenEventEditorSheet(initialDay: d)
                    case .editEvent(let e): ScreenEventOpening(event: e).id(e.id)
                    case .who(let t): WhoDidIt(todo: t)
                    case .code(let job): CodePad(job: job)
                    case .listen(let l): ListenSheet(list: l)
                    case .type(let l): TypeSheet(list: l)
                    case .restingPhotos: ScreenRestingPhotosSheet()
                    }
                }
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .id(sheet.id)
            }
            if let toast = model.toast {
                ScreenToastView(toast: toast)
                    .frame(maxHeight: .infinity, alignment: .bottom)
                    .padding(.bottom, m.navRoom + m.p(8))
                    .transition(.opacity.combined(with: .move(edge: .bottom)))
            }
            if let goal = model.reward {
                RewardMoment(goal: goal).transition(.opacity)
            }
            if ScreenJoin.shared.helpShown {
                Color(red: 10 / 255, green: 14 / 255, blue: 36 / 255).opacity(0.42).ignoresSafeArea()
                    .onTapGesture { ScreenJoin.shared.helpShown = false }
                KeepItOnThisScreen().transition(.opacity)
            }
        }
        .animation(UIAccessibility.isReduceMotionEnabled ? .easeOut(duration: 0.2) : .spring(duration: 0.45, bounce: 0.1), value: model.sheet)
        .animation(.easeOut(duration: 0.25), value: model.toast?.id)
        .animation(.easeOut(duration: 0.4), value: model.reward)
    }
}

/// A sheet on the screen: from the foot (`full` nearly the whole screen), or a card in the middle.
struct ScreenSheetFrame<Content: View>: View {
    let title: String?
    var display = false
    var full = false
    var middle = false
    var width: CGFloat?
    var onClose: (() -> Void)? = nil
    @ViewBuilder var content: Content
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let title {
                HStack(spacing: m.p(16)) {
                    Text(title).font(display ? .screenDisplay(50, m) : .screen(34, .semibold, m)).foregroundStyle(Palette.ink)
                        .accessibilityAddTraits(.isHeader)
                    Spacer()
                    Button { (onClose ?? { model.sheet = nil })() } label: {
                        Image(systemName: "xmark").font(.system(size: m.f(28), weight: .semibold)).foregroundStyle(Palette.ink)
                            .frame(width: m.p(72), height: m.p(72)).background(Circle().fill(Palette.hairline.opacity(0.5)))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Close")
                }
                .padding(.horizontal, m.p(32)).padding(.top, m.p(28)).padding(.bottom, m.p(18))
            }
            content
                .padding(.horizontal, m.p(32)).padding(.bottom, m.p(34))
                .frame(maxHeight: full ? .infinity : nil, alignment: .top)
        }
        .frame(width: width ?? (full ? nil : min(m.p(1100), m.size.width - m.p(80))))
        .frame(maxWidth: full ? .infinity : nil, maxHeight: full ? .infinity : nil, alignment: .top)
        .background(
            UnevenRoundedRectangle(topLeadingRadius: m.p(36), bottomLeadingRadius: middle ? m.p(36) : 0, bottomTrailingRadius: middle ? m.p(36) : 0,
                                   topTrailingRadius: m.p(36), style: .continuous)
                .fill(Palette.sheet)
                .shadow(color: .black.opacity(0.25), radius: 25, y: -10)
        )
        .padding(.horizontal, full ? m.p(30) : 0)
        .padding(.top, full ? m.p(m.portrait ? 120 : 50) : 0)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: middle ? .center : .bottom)
        .ignoresSafeArea(.container, edges: .bottom)
        .accessibilityAddTraits(.isModal)
    }
}

// MARK: Who did it?

private struct WhoDidIt: View {
    let todo: RowID
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        let s = model.snapshot
        let title = s.todos.first { $0.id == todo }?.title ?? ""
        ScreenSheetFrame(title: nil, middle: true, width: min(m.p(920), m.size.width - m.p(60))) {
            VStack(spacing: m.p(18)) {
                Text("Who did it?").font(.screen(34, .semibold, m)).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                Text(title).font(.screen(23, .regular, m)).foregroundStyle(Palette.ink2).multilineTextAlignment(.center)
                ScreenFlow(spacing: m.p(26)) {
                    ForEach(s.people.filter { $0.kind != .animal }) { p in
                        Button { model.done(todo, by: p.id) } label: {
                            VStack(spacing: m.p(10)) {
                                ScreenFace(person: p, side: m.p(120))
                                Text(p.name).font(.screen(24, .semibold, m)).foregroundStyle(Palette.ink)
                            }
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(p.name)
                    }
                }
                .padding(.vertical, m.p(6))
                Button("Cancel") { model.sheet = nil }.buttonStyle(.screen)
            }
            .frame(maxWidth: .infinity)
            .padding(.top, m.p(36))
        }
    }
}

// MARK: The grown-up's code

private struct CodePad: View {
    let job: CodeJob
    @Environment(\.screenMetrics) private var m
    @State private var digits = ""
    @State private var line: String?
    @State private var shake = 0
    @State private var waitRemaining = 0
    @State private var countdown: Task<Void, Never>?
    private var model: ScreenModel { .shared }

    private var lockedOut: Bool { waitRemaining > 0 }

    var body: some View {
        let s = model.snapshot
        ScreenSheetFrame(title: nil, middle: true, width: m.p(640)) {
            VStack(spacing: 0) {
                Image(systemName: "lock").font(.system(size: m.f(34), weight: .medium)).foregroundStyle(Palette.ink)
                    .frame(width: m.p(76), height: m.p(76)).background(Circle().fill(Palette.hairline.opacity(0.5)))
                    .padding(.bottom, m.p(16))
                Text("A grown-up's code").font(.screen(34, .semibold, m)).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                Text(why(s)).font(.screen(23, .regular, m)).foregroundStyle(Palette.ink2).multilineTextAlignment(.center)
                    .padding(.top, m.p(10)).padding(.bottom, m.p(18))
                if !s.codeSet {
                    Text("No code is set yet. A grown-up sets one on their phone, in Settings, Devices.")
                        .font(.screen(23, .medium, m)).foregroundStyle(Palette.ink).multilineTextAlignment(.center).padding(.vertical, m.p(20))
                    Button("Close") { model.sheet = nil }.buttonStyle(.screen).padding(.top, m.p(8))
                } else {
                    HStack(spacing: m.p(22)) {
                        ForEach(0..<GrownUpCode.digits, id: \.self) { i in
                            Circle().strokeBorder(Palette.ink, lineWidth: 2.5)
                                .background(Circle().fill(i < digits.count ? Palette.ink : .clear))
                                .frame(width: m.p(24), height: m.p(24))
                        }
                    }
                    .modifier(Shake(times: shake))
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("\(digits.count) of 4 digits")
                    let statusText = lockedOut ? CoreRefusal.waitWords(waitRemaining) : line
                    Text(statusText ?? " ").font(.screen(20, .medium, m)).foregroundStyle(statusText == nil ? .clear : Palette.error)
                        .padding(.top, m.p(12))
                    Grid(horizontalSpacing: m.p(18), verticalSpacing: m.p(18)) {
                        ForEach([[1, 2, 3], [4, 5, 6], [7, 8, 9]], id: \.self) { row in
                            GridRow { ForEach(row, id: \.self) { n in key("\(n)") } }
                        }
                        GridRow {
                            Button("Cancel") { model.sheet = nil }.font(.screen(22, .semibold, m)).foregroundStyle(Palette.ink)
                                .frame(width: m.p(108), height: m.p(108)).buttonStyle(.plain)
                            key("0")
                            Button { if !digits.isEmpty { digits.removeLast() } } label: {
                                Image(systemName: "delete.left").font(.system(size: m.f(30))).foregroundStyle(Palette.ink)
                                    .frame(width: m.p(108), height: m.p(108))
                            }
                            .buttonStyle(.plain).disabled(lockedOut).opacity(lockedOut ? 0.35 : 1).accessibilityLabel("Delete")
                        }
                    }
                    .padding(.top, m.p(12))
                }
                Text("Or do it on \(names(s.grownUps))'s phone.").font(.screen(20, .regular, m)).foregroundStyle(Palette.ink2).padding(.top, m.p(24))
            }
            .frame(maxWidth: .infinity)
            .padding(.top, m.p(36))
        }
        .onDisappear { countdown?.cancel() }
    }

    private func key(_ n: String) -> some View {
        Button {
            guard !lockedOut, digits.count < GrownUpCode.digits else { return }
            digits += n
            line = nil
            if digits.count == GrownUpCode.digits { check() }
        } label: {
            Text(n).font(.screen(40, .medium, m)).foregroundStyle(Palette.ink)
                .frame(width: m.p(108), height: m.p(108))
                .background(Circle().fill(Palette.hairline.opacity(0.5)))
                .opacity(lockedOut ? 0.35 : 1)
        }
        .buttonStyle(.plain)
        .disabled(lockedOut)
    }

    private func check() {
        let entered = digits
        Task { @MainActor in
            switch await model.enter(entered, for: job) {
            case .right: break
            case .wrong:
                line = "That's not it."
                fail()
            case .wait(let seconds):
                let secs = max(1, seconds ?? 60)
                startCountdown(secs)
                line = CoreRefusal.waitWords(secs)
                fail()
            case .noCode:
                line = "No code is set yet."
                fail()
            case .failed(let words):
                line = words
                fail()
            }
        }
    }

    private func startCountdown(_ seconds: Int) {
        countdown?.cancel()
        waitRemaining = seconds
        countdown = Task { @MainActor in
            while waitRemaining > 0 && !Task.isCancelled {
                try? await Task.sleep(for: .seconds(1))
                guard !Task.isCancelled else { return }
                waitRemaining = max(0, waitRemaining - 1)
            }
            if !Task.isCancelled { line = nil }
        }
    }

    private func fail() {
        digits = ""
        withAnimation(.linear(duration: 0.4)) { shake += 1 }
        UINotificationFeedbackGenerator().notificationOccurred(.error)
    }

    private func why(_ s: ScreenSnapshot) -> String {
        switch job {
        case .untick(_, let child, _): "Taking back \(s.person(child)?.name ?? "their")'s star needs a grown-up."
        case .give(let goal, _):
            "Marking \((s.goals.first { $0.id == goal }?.title ?? "it").lowercased()) given needs a grown-up."
        case .addEvent(let draft):
            "Adding \(draft.title.trimmingCharacters(in: .whitespacesAndNewlines)) needs a grown-up."
        case .changeEvent(_, let draft):
            "Changing \(draft.title.trimmingCharacters(in: .whitespacesAndNewlines)) needs a grown-up."
        case .removeEvent(let review):
            "Removing \(review.original.title) needs a grown-up."
        case .managePhotos:
            "Changing this screen's resting photos needs a grown-up."
        }
    }

    private func names(_ n: [String]) -> String {
        switch n.count {
        case 0: "a grown-up"
        case 1: n[0]
        default: n.dropLast().joined(separator: "'s, ") + "'s or " + n.last!
        }
    }
}

private struct Shake: GeometryEffect {
    var times: Int
    var animatableData: CGFloat {
        get { CGFloat(times) }
        set { times = Int(newValue); progress = newValue }
    }
    private var progress: CGFloat = 0
    init(times: Int) { self.times = times; progress = CGFloat(times) }

    func effectValue(size: CGSize) -> ProjectionTransform {
        ProjectionTransform(CGAffineTransform(translationX: 10 * sin(progress * .pi * 6), y: 0))
    }
}

// MARK: Adding to a list

/// Saying it: each pause adds one thing, heard on this iPad and going nowhere else. Nothing tries to understand
/// the words: "peanut butter … dish soap" is two things, "milk and eggs" is one.
private struct ListenSheet: View {
    let list: RowID
    @Environment(\.screenMetrics) private var m
    @State private var heard = ""
    @State private var added: [String] = []
    @Environment(\.scenePhase) private var phase
    @State private var failed = false
    @State private var splitter = ListenSplitter()
    @State private var breathe = false
    @State private var recogniser: SpeechRecogniser?
    private var model: ScreenModel { .shared }

    var body: some View {
        let name = model.snapshot.lists.first { $0.id == list }?.name ?? "the list"
        ScreenSheetFrame(title: "Adding to \(name.lowercased())") {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: m.p(34)) {
                    Image(systemName: "mic.fill").font(.system(size: m.f(64))).foregroundStyle(Palette.fixedInk)
                        .frame(width: m.p(150), height: m.p(150))
                        .background(Circle().fill(SunUse.mainButton.colour))
                        .overlay(Circle().stroke(SunUse.mainButton.colour.opacity(0.7), lineWidth: 3).padding(-m.p(14))
                            .scaleEffect(breathe ? 1.06 : 0.94).opacity(breathe ? 1 : 0.4))
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: m.p(18)) {
                        Text(failed ? "Saying it doesn't work on this iPad. Type it instead." : heard.isEmpty ? (added.isEmpty ? "Listening…" : "Say the next thing, or tap Done.") : heard)
                            .font(.screen(44, heard.isEmpty ? .medium : .semibold, m))
                            .foregroundStyle(heard.isEmpty ? Palette.ink3 : Palette.ink)
                        AddedChips(added: added)
                    }
                }
                .padding(.vertical, m.p(8))
                Text("Each pause adds one thing. What's said is heard on this iPad, and goes nowhere else.")
                    .font(.screen(24, .regular, m)).foregroundStyle(Palette.ink2).padding(.top, m.p(26))
                HStack {
                    Spacer()
                    if failed { Button("Type it") { model.sheet = .type(list) }.buttonStyle(.screen) }
                    Button("Done") { finishListening() }.buttonStyle(.screenMain)
                }
                .padding(.top, m.p(26))
            }
        }
        .task { await listen() }
        .onChange(of: phase) { _, phase in
            if phase == .background, model.sheet == .listen(list) {
                heard = ""
                model.sheet = nil
            }
        }
        .onDisappear { Task { await recogniser?.cancel() } }
    }

    /// Commits any unsettled in-progress speech when Done is tapped, then closes.
    private func finishListening() {
        let pending = heard.trimmingCharacters(in: CharacterSet.whitespacesAndNewlines.union(CharacterSet(charactersIn: ".,!?;")))
        if !pending.isEmpty {
            model.add(pending, to: list)
            heard = ""
        }
        Task { await recogniser?.stop() }
        model.sheet = nil
    }

    private func listen() async {
        if !UIAccessibility.isReduceMotionEnabled {
            withAnimation(.easeInOut(duration: 2.2).repeatForever(autoreverses: true)) { breathe = true }
        }
        let r = ScreenSpeech.recogniser()
        recogniser = r
        guard let r, await r.available(), !Task.isCancelled, model.sheet == .listen(list),
              let stream = try? await r.start(vocabulary: model.snapshot.people.map(\.name)) else { failed = true; return }
        for await event in stream {
            guard !Task.isCancelled, model.sheet == .listen(list) else { return }
            if case .failed = event {
                heard = ""
                failed = true
                return
            }
            model.touched()
            guard case .words(let final, let guess) = event else { continue }
            for thing in splitter.take(final: final) {
                model.add(thing, to: list) { saved in
                    if saved, let t = ScreenListRules.tidy(thing) { added.append(t) }
                }
            }
            heard = guess.isEmpty ? "" : guess
        }
    }
}

/// Turns a recogniser's settled words into things: each new stretch of settled words (what came after a pause)
/// is one thing, its trailing full stop or comma left off.
struct ListenSplitter {
    private var taken = ""

    mutating func take(final: String) -> [String] {
        guard let phrase = ListListener.newPhrase(final: final, taken: taken) else { return [] }
        taken = final
        return [phrase]
    }
}

enum ScreenSpeech {
    /// Whether Say it is offered: on-device speech needs iPadOS 26; below it there's no mic, as on
    /// Android, rather than a mic that fails.
    @MainActor static var offered: Bool {
        #if DEBUG
        if UserDefaults.standard.string(forKey: "HFScreenSpeech") != nil { return true }
        #endif
        if #available(iOS 26, *) { return true }
        return false
    }

    /// A scripted recogniser in walk-throughs (`-HFScreenSpeech "Peanut butter|Dish soap"`), each phrase after a
    /// pause; else Apple's speech on this iPad only.
    @MainActor static func recogniser() -> SpeechRecogniser? {
        #if DEBUG
        if let script = UserDefaults.standard.string(forKey: "HFScreenSpeech") {
            // "_" for a space, since the harness's switches are split at spaces.
            return PhraseSpeech(script.split(separator: "|").map { $0.replacingOccurrences(of: "_", with: " ") })
        }
        #endif
        return OnDeviceSpeech()
    }
}

#if DEBUG
/// Says phrases with a pause between, each a guess letter by letter and then settled, as a recogniser would.
@MainActor
final class PhraseSpeech: SpeechRecogniser {
    let phrases: [String]
    private var feeding: Task<Void, Never>?
    init(_ phrases: [String]) { self.phrases = phrases }
    func available() async -> Bool { true }
    func start(vocabulary: [String]) async throws -> AsyncStream<SpeechEvent> {
        let (stream, c) = AsyncStream<SpeechEvent>.makeStream()
        let phrases = phrases
        feeding = Task {
            var settled = ""
            try? await Task.sleep(for: .milliseconds(900))
            for p in phrases {
                for n in stride(from: 2, through: p.count, by: 2) {
                    c.yield(.words(final: settled, guess: String(p.prefix(n))))
                    try? await Task.sleep(for: .milliseconds(90))
                }
                settled += (settled.isEmpty ? "" : " ") + p
                c.yield(.words(final: settled, guess: ""))
                try? await Task.sleep(for: .milliseconds(900))
            }
        }
        return stream
    }
    func stop() async { feeding?.cancel() }
    func cancel() async { feeding?.cancel() }
}
#endif

/// "Added peanut butter", one chip for each thing added while the sheet is up.
private struct AddedChips: View {
    let added: [String]
    @Environment(\.screenMetrics) private var m

    var body: some View {
        ScreenFlow(spacing: m.p(10)) {
            ForEach(Array(added.enumerated()), id: \.offset) { _, t in
                Label("Added \(t.lowercased())", systemImage: "checkmark")
                    .font(.screen(22, .semibold, m)).foregroundStyle(Palette.ink)
                    .padding(.leading, m.p(14)).padding(.trailing, m.p(20))
                    .frame(minHeight: m.p(52))
                    .background(Capsule().fill(SunUse.justAdded.colour))
            }
        }
    }
}

/// Typing it, with the iPad's own keyboard: each thing added stays listed for the next.
private struct TypeSheet: View {
    let list: RowID
    @Environment(\.screenMetrics) private var m
    @State private var text = ""
    @State private var saving = false
    @State private var added: [String] = []
    @FocusState private var focused: Bool
    private var model: ScreenModel { .shared }

    var body: some View {
        let name = model.snapshot.lists.first { $0.id == list }?.name ?? "the list"
        ScreenSheetFrame(title: "Add to \(name.lowercased())") {
            VStack(alignment: .leading, spacing: m.p(18)) {
                HStack(spacing: m.p(14)) {
                    TextField("Peanut butter", text: $text)
                        .font(.screen(32, .medium, m))
                        .padding(.horizontal, m.p(24))
                        .frame(height: m.p(80))
                        .background(RoundedRectangle(cornerRadius: m.p(22)).fill(Palette.row))
                        .overlay(RoundedRectangle(cornerRadius: m.p(22)).strokeBorder(Palette.ink, lineWidth: 2.5))
                        .focused($focused)
                        .submitLabel(.done)
                        .onSubmit(add)
                        .textInputAutocapitalization(.sentences)
                    Button("Add", action: add).buttonStyle(.screenMain)
                        .disabled(saving || ScreenListRules.tidy(text) == nil)
                }
                Text("Each one added stays here for the next.").font(.screen(24, .regular, m)).foregroundStyle(Palette.ink2)
                AddedChips(added: added)
            }
        }
        .onAppear { focused = true }
    }

    private func add() {
        guard !saving, let t = ScreenListRules.tidy(text) else { return }
        let submitted = text
        saving = true
        model.add(t, to: list) { saved in
            saving = false
            guard saved else { return }
            added.append(t)
            if text == submitted { text = "" }
        }
        focused = true
    }
}

// MARK: The line at the foot

private struct ScreenToastView: View {
    let toast: ScreenToast
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        HStack(spacing: m.p(22)) {
            Text(toast.text).font(.screen(24, .semibold, m))
            if toast.undo != nil {
                Button("Undo") { model.undoToast() }
                    .font(.screen(24, .semibold, m))
                    .padding(.horizontal, m.p(22)).frame(minHeight: m.p(52))
                    .background(Capsule().fill(Palette.sheet.opacity(0.16)))
                    .buttonStyle(.plain)
            }
        }
        .foregroundStyle(Palette.sheet)
        .padding(.leading, m.p(28)).padding(.trailing, m.p(toast.undo == nil ? 28 : 18)).padding(.vertical, m.p(14))
        .background(Capsule().fill(Palette.ink).shadow(color: .black.opacity(0.25), radius: 15, y: 12))
        .accessibilityElement(children: .contain)
        .onAppear { UIAccessibility.post(notification: .announcement, argument: toast.text) }
    }
}

// MARK: The reward moment

/// A goal reached: the child's face with the ring of light, a few stars falling once, and words that say what
/// happens next. One moment, then it waits on the chart until a grown-up marks it given.
private struct RewardMoment: View {
    let goal: ScreenGoal
    @Environment(\.screenMetrics) private var m
    @State private var fall = false
    @State private var ring = 0
    private var model: ScreenModel { .shared }

    var body: some View {
        let s = model.snapshot
        let child = s.person(goal.child)
        ZStack {
            Palette.night.opacity(0.9).background(.ultraThinMaterial).ignoresSafeArea()
            if !UIAccessibility.isReduceMotionEnabled {
                GeometryReader { geo in
                    ForEach(0..<18, id: \.self) { i in
                        Image(systemName: "star.fill").font(.system(size: 40)).foregroundStyle(SunUse.ringOfLight.colour)
                            .rotationEffect(.degrees(fall ? Double((i % 2 == 0 ? 1 : -1) * (90 + i * 13)) : 0))
                            .position(x: geo.size.width * CGFloat((i * 53) % 100) / 100, y: fall ? geo.size.height + CGFloat(i % 5) * 120 : -60)
                            .opacity(fall ? 0 : 1)
                            .animation(.timingCurve(0.3, 0.1, 0.6, 1, duration: 2.6).delay(Double(i % 6) * 0.18), value: fall)
                    }
                }
                .allowsHitTesting(false)
            }
            VStack(spacing: 0) {
                if let child {
                    ScreenFace(person: child, side: m.p(230)).ringOfLight(trigger: ring)
                } else {
                    HStack(spacing: m.p(26)) {
                        ForEach(s.children) { k in ScreenFace(person: k, side: m.p(170)).ringOfLight(trigger: ring) }
                    }
                }
                Text(child.map { "\($0.name) reached \(goal.title.lowercased())" } ?? "\(goal.title), together")
                    .font(.screenDisplay(76, m)).multilineTextAlignment(.center)
                    .padding(.top, m.p(44)).padding(.bottom, m.p(10))
                Text("\(ScreenWords.stars(goal.stars)). \(grownUps(s.grownUps)) will mark it given.")
                    .font(.screen(30, .regular, m)).opacity(0.9).multilineTextAlignment(.center)
                Button("Back to chores") { model.reward = nil; model.go(.chores) }
                    .font(.screen(23, .semibold, m))
                    .padding(.horizontal, m.p(26)).frame(minHeight: m.p(64))
                    .overlay(Capsule().strokeBorder(Palette.cream.opacity(0.5), lineWidth: 2))
                    .buttonStyle(.plain)
                    .padding(.top, m.p(40))
            }
            .foregroundStyle(Palette.cream)
            .padding(m.p(40))
        }
        .onAppear {
            fall = true
            ring += 1
            UINotificationFeedbackGenerator().notificationOccurred(.success)
        }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
    }

    private func grownUps(_ n: [String]) -> String {
        switch n.count {
        case 0: "A grown-up"
        case 1: n[0]
        default: n.dropLast().joined(separator: ", ") + " or " + n.last!
        }
    }
}
