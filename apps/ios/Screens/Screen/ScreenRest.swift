import SwiftUI

// Resting: after five minutes untouched, the painting at the hour, dimmed, with the time and what's next today on
// it. The words move to another corner every few minutes, and the four places at the foot go, so nothing stays lit
// in one place on an OLED screen. Night: almost black, a dim warm clock and what's on tomorrow, moving slowly.
// It redraws once a minute and does nothing between; a tap anywhere wakes it.

struct ScreenRestView: View {
    @Environment(\.screenMetrics) private var m
    @Environment(HomeStore.self) private var store
    private var model: ScreenModel { .shared }
    private var photos: RestingPhotosStore { .shared }

    var body: some View {
        let night = model.rest == .night
        // This iPad's photos, a household frame's, or a home library album's (FrameSource.swift).
        let slides = photos.slides
        let showPhotos = !night && !slides.isEmpty
        let tickSeconds: TimeInterval = showPhotos && photos.intervalSeconds < 60 ? TimeInterval(max(15, photos.intervalSeconds)) : 60
        let minuteFloor = Date(timeIntervalSince1970: floor(model.restingSince.timeIntervalSince1970 / 60) * 60)
        TimelineView(.periodic(from: minuteFloor, by: tickSeconds)) { _ in
            let now = ScreenClock.now()
            let spot = ScreenRules.spot(ScreenRules.driftSpot(restingSince: model.restingSince, now: now, rest: model.rest))
            let photoIndex = showPhotos
                ? RestingPhotoRules.photoIndex(
                    count: slides.count,
                    restingSince: model.restingSince,
                    now: now,
                    intervalSeconds: photos.intervalSeconds,
                    seed: photos.sessionSeed,
                    shuffle: photos.shuffle
                )
                : nil
            ZStack {
                if night {
                    ScreenInk.nightGround
                } else if let idx = photoIndex, idx < slides.count {
                    RestingPhotoBackdrop(slide: slides[idx], painting: ScreenPaintings.at(now, zone: model.zone))
                    LinearGradient(
                        colors: [
                            Color(red: 10 / 255, green: 14 / 255, blue: 32 / 255).opacity(0.45),
                            Color(red: 10 / 255, green: 14 / 255, blue: 32 / 255).opacity(0.24),
                            Color(red: 10 / 255, green: 14 / 255, blue: 32 / 255).opacity(0.62),
                        ],
                        startPoint: .top,
                        endPoint: .bottom
                    )
                } else {
                    RestPainting(painting: ScreenPaintings.at(now, zone: model.zone))
                    LinearGradient(colors: [Color(red: 10 / 255, green: 14 / 255, blue: 40 / 255).opacity(0.62), Color(red: 10 / 255, green: 14 / 255, blue: 40 / 255).opacity(0.18), .clear],
                                   startPoint: UnitPoint(x: 0, y: 0.4), endPoint: UnitPoint(x: 0.8, y: 0.6))
                }
                GeometryReader { geo in
                    RestBlock(now: now, night: night)
                        .fixedSize()
                        .alignmentGuide(.leading) { _ in 0 }
                        .modifier(Drift(spot: spot, room: geo.size, inset: m.p(80)))
                }
            }
            .animation(UIAccessibility.isReduceMotionEnabled ? nil : .easeInOut(duration: 4), value: spot.x + spot.y * 2)
        }
        .ignoresSafeArea()
        .contentShape(Rectangle())
        // A household frame's or a home library album's photos, read as the screen rests.
        .task(id: "\(photos.source.stored)|\(photos.enabled)|\(store.revision)|\(store.hub?.address ?? "")") { await photos.refreshFrame(store) }
        .onTapGesture { model.wake() }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
        .accessibilityHint("Wakes the screen")
    }
}

/// The painting at the hour, dimmed, behind the resting clock.
private struct RestPainting: View {
    let painting: Painting

    var body: some View {
        ScreenPainting(painting: painting, down: 0.7)
            .brightness(-0.2).saturation(0.9)
            .padding(-30)
    }
}

/// Crossfading full-bleed family photo behind the resting clock and agenda: one of this iPad's, a frame collection's
/// proof, or a home library photo at screen size. Until one is drawn (still coming, or a home library photo that
/// couldn't be fetched), the painting at the hour stays behind the clock, never a black screen; once one has been,
/// a slide that can't be drawn leaves the last photo up.
private struct RestingPhotoBackdrop: View {
    let slide: FrameSlide
    let painting: Painting
    @Environment(HomeStore.self) private var store
    @State private var current: (id: String, image: UIImage)?

    var body: some View {
        ZStack {
            Color.black
            if let current {
                GeometryReader { geo in
                    Image(uiImage: current.image)
                        .resizable()
                        .scaledToFill()
                        .frame(width: geo.size.width, height: geo.size.height)
                        .clipped()
                }
                .id(current.id)
                .transition(.opacity)
            } else {
                RestPainting(painting: painting)
                    .transition(.opacity)
            }
        }
        .animation(UIAccessibility.isReduceMotionEnabled ? nil : .easeInOut(duration: 1.2), value: current?.id)
        .task(id: slide.id) {
            let targetId = slide.id
            let url: URL?
            switch slide {
            case .file(_, let file): url = file
            case .hub(let asset): url = try? await store.hubPhotoFile(asset, size: .display)
            }
            guard let url else { return }
            if let loaded = await Task.detached(priority: .utility, operation: {
                RestingPhotosStore.loadImage(at: url)
            }).value {
                current = (targetId, loaded)
            }
        }
        .accessibilityHidden(true)
    }
}

/// Places the block at one of five spots within the room, inset from the edges.
private struct Drift: ViewModifier {
    let spot: (x: Double, y: Double)
    let room: CGSize
    let inset: CGFloat
    @State private var size: CGSize = .zero

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGSize.self) { $0.size } action: { size = $0 }
            .offset(x: inset + (room.width - size.width - 2 * inset).clamped * spot.x,
                    y: inset + (room.height - size.height - 2 * inset).clamped * spot.y)
    }
}

private extension CGFloat {
    var clamped: CGFloat { Swift.max(0, self) }
}

private struct RestBlock: View {
    let now: Date
    let night: Bool
    @Environment(\.screenMetrics) private var m
    private var model: ScreenModel { .shared }

    var body: some View {
        let s = model.snapshot
        let minute = DayMinute(now, calendar: model.calendar)
        // At night, what's on the day ahead: tomorrow before midnight, today after it.
        let ahead = minute.minutes < 720 ? s.days.first : s.days.dropFirst().first
        let next: [ScreenEvent] = night
            ? Array((ahead?.events ?? []).prefix(3))
            : Array((s.days.first?.events ?? []).filter { $0.allDay || ($0.start ?? minute) >= minute }.prefix(3))
        VStack(alignment: .leading, spacing: 0) {
            Text(ScreenWords.clock(now, zone: model.zone))
                .font(.custom(night ? OnestWeight.regular.face : OnestWeight.regular.face, fixedSize: m.f(night ? 170 : 210)))
                .fontWeight(night ? .light : .regular)
                .monospacedDigit()
                .kerning(-m.f(6))
            HStack(spacing: m.p(18)) {
                Text(dayLine(ahead, afterMidnight: minute.minutes < 720))
                    .font(.screen(night ? 30 : 40, night ? .medium : .semibold, m))
                if let w = model.weather {
                    let desc = WeatherCodes.describe(code: w.currentCode, isDay: w.isDay)
                    HStack(spacing: m.p(8)) {
                        Image(systemName: desc.symbol).font(.system(size: m.f(night ? 26 : 32)))
                        Text("\(w.currentTemp)°").font(.screen(night ? 30 : 38, .medium, m)).monospacedDigit()
                    }
                    .opacity(0.88)
                }
            }
            .padding(.top, m.p(14))
            VStack(alignment: .leading, spacing: m.p(12)) {
                ForEach(next) { e in
                    HStack(spacing: m.p(16)) {
                        Text(e.start.map { ScreenWords.time($0) } ?? "All day").font(.screen(night ? 26 : 30, .semibold, m)).opacity(0.8)
                            .frame(width: m.p(150), alignment: .leading)
                        Circle().fill(night ? ScreenInk.nightWords : dot(e, s)).frame(width: m.p(14), height: m.p(14))
                            .overlay { if !night { Circle().strokeBorder(Palette.cream.opacity(0.6), lineWidth: 2) } }
                        Text(e.busy.map { ScreenWords.busy($0, in: s) } ?? e.title ?? "")
                            .font(.screen(night ? 26 : 30, night ? .regular : .medium, m))
                    }
                }
            }
            .padding(.top, m.p(30))
        }
        .foregroundStyle(night ? ScreenInk.nightWords : Palette.cream)
        .shadow(color: night ? .clear : Color(red: 10 / 255, green: 14 / 255, blue: 40 / 255).opacity(0.5), radius: 8)
    }

    private func dayLine(_ ahead: (day: Day, events: [ScreenEvent])?, afterMidnight: Bool) -> String {
        guard night else { return Wording.longDay(model.today) }
        let word = afterMidnight ? "Today" : "Tomorrow"
        if let a = ahead, let special = a.events.first(where: \.allDay)?.title { return "\(word) is \(special)" }
        return ahead.map { "\(word), \(Wording.longDay($0.day))" } ?? ""
    }

    private func dot(_ e: ScreenEvent, _ s: ScreenSnapshot) -> Color {
        if let b = e.busy { return s.person(b)?.colour.colour ?? Palette.cream }
        if e.whom.count == 1 { return s.person(e.whom[0])?.colour.colour ?? Palette.cream }
        return Palette.cream
    }
}
