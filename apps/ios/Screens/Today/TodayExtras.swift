import SwiftUI

struct TodayPhoto: View {
    let wall: Bool
    let fitted: Bool
    let open: () -> Void
    @Environment(HomeStore.self) private var store
    @State private var pick: PhotoPick?

    var body: some View {
        Button(action: open) {
            GeometryReader { geo in
                ZStack(alignment: .bottomLeading) {
                    if let file = pick?.file {
                        PhotoThumbnailView(file: file, side: max(geo.size.width, geo.size.height))
                    } else {
                        HourlyPainting(painting: Painting.now(in: store.zone, nothingNeedsYou: true), windowAbove: 32)
                    }
                    LinearGradient(colors: [.clear, .black.opacity(0.5)], startPoint: .center, endPoint: .bottom)
                    VStack(alignment: .leading, spacing: 3) {
                        if let caption = pick?.caption, !caption.isEmpty {
                            Text(caption).font(.today(wall ? 20 : 16, bold: true)).lineLimit(2)
                        }
                        Text("Photos").font(.today(wall ? 17 : 14))
                    }.foregroundStyle(.white).padding(16)
                }
                .frame(width: geo.size.width, height: geo.size.height).clipped()
            }
        }
        .allowsHitTesting(!wall)
        .frame(height: fitted ? nil : 238)
        .bentoSurface()
        .task(id: store.revision) {
            let collections = (try? await store.read { try await $0.photoCollections() }) ?? []
            let album = collections.first(where: \.isFrame) ?? (wall ? nil : collections.first)
            guard let album, let page = try? await store.read({ try await $0.photoCollection(album.id) }) else {
                pick = nil
                return
            }
            if !Task.isCancelled { pick = page.picksWithProof.first }
        }
    }
}

/// As on the Mac this is a local sticky note. A personal tablet's note never appears in its public layout.
struct TodayNote: View {
    let device: RowID
    let wall: Bool
    let fitted: Bool
    let editable: Bool
    let needsCode: Bool
    @Environment(HomeStore.self) private var store
    @State private var text = ""
    @State private var draft = ""
    @State private var code = ""
    @State private var editing = false
    @State private var saving = false
    @State private var errorText: String?
    private var key: String { "today.note.\(device).\(wall ? "wall" : "personal")" }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Image(systemName: "pin.fill").foregroundStyle(Palette.gold)
                Text("Family note").font(.today(wall ? 19 : 16, bold: true))
                Spacer()
                if editable {
                    Button {
                        draft = text
                        code = ""
                        errorText = nil
                        editing = true
                    } label: { Image(systemName: "pencil").frame(width: 44, height: 44) }
                    .accessibilityLabel("Edit note")
                }
            }
            let message = Text(text.isEmpty ? "Leave a note on this screen." : text)
                .foregroundStyle(text.isEmpty ? Palette.ink2 : Palette.ink)
                .frame(maxWidth: .infinity, alignment: .leading)
            if fitted { ScrollView { message } }
            else { message }
            if !text.isEmpty {
                Text("Only on this screen").font(.today(wall ? 16 : 13)).foregroundStyle(Palette.ink2)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, minHeight: fitted ? 0 : 154, maxHeight: fitted ? .infinity : nil, alignment: .topLeading)
        .bentoSurface(Palette.sunPale)
        .task(id: key) { text = UserDefaults.standard.string(forKey: key) ?? "" }
        .sheet(isPresented: $editing) {
            NavigationStack {
                Form {
                    Section {
                        TextField("Leave a note", text: $draft, axis: .vertical).lineLimit(3...10)
                    } footer: { Text("Only on this screen.") }
                    if needsCode { SecureField("Grown-up code", text: $code).keyboardType(.numberPad) }
                    if let errorText { Text(errorText).foregroundStyle(Palette.error) }
                }
                .navigationTitle("Family note")
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) { Button("Cancel") { editing = false } }
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Save") {
                            saving = true
                            Task {
                                defer { saving = false; code = "" }
                                do {
                                    if needsCode { try await store.read { [code] in try await $0.checkScreenCode(code) } }
                                    guard editing, editable else { return }
                                    text = draft.trimmed
                                    UserDefaults.standard.set(text, forKey: key)
                                    editing = false
                                } catch { errorText = ScreenWords.refusal(error) }
                            }
                        }
                        .disabled(saving || !editable || (needsCode && code.count != 4))
                    }
                }
            }
        }
    }
}

struct TodayForecast: View {
    let weather: WeatherForecast
    let day: Day
    let zone: TimeZone
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .largeTitle) private var degrees: CGFloat = 56
    @ScaledMetric(relativeTo: .body) private var numberWidth: CGFloat = 40

    private var hour: Int { WallTime(.now, in: zone).hour }
    private var painting: Painting {
        guard weather.isDay else { return .night }
        return Painting.forHour(min(max(hour, 5), 20))
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.m) {
                    current
                    let hours = weather.upcomingHours(from: day, hour: hour)
                    if !hours.isEmpty { hourly(hours) }
                    if !weather.days.isEmpty { daily }
                    Text("Updated \(weather.fetchedAt, style: .time) · Open-Meteo")
                        .hfText(.small).foregroundStyle(Palette.ink2)
                        .frame(maxWidth: .infinity)
                }
                .padding(Space.m)
                .frame(maxWidth: 640)
                .frame(maxWidth: .infinity)
            }
            .background(Palette.paper.ignoresSafeArea())
            .foregroundStyle(Palette.ink)
            .navigationTitle(weather.place.isEmpty ? "Weather" : weather.place)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
        }
    }

    private var current: some View {
        let condition = WeatherCodes.describe(code: weather.currentCode, isDay: weather.isDay)
        return VStack(alignment: .leading, spacing: Space.xs) {
            Text("\(weather.currentTemp)°\(weather.unit.uppercased())")
                .font(.system(size: min(degrees, 84), weight: .medium, design: .rounded))
                .minimumScaleFactor(0.6).lineLimit(1)
            Label(condition.label, systemImage: condition.symbol)
                .font(.headline)
            if let today = weather.forecast(for: day) {
                Text("H \(today.high)°   L \(today.low)°")
                    .font(.subheadline.weight(.medium)).monospacedDigit()
                    .accessibilityLabel("High \(today.high)°, low \(today.low)°")
            }
        }
        .foregroundStyle(Palette.cream)
        .padding(20)
        .frame(maxWidth: .infinity, minHeight: 176, alignment: .leading)
        .background {
            PaintingView(painting: painting, lifted: false, windowAbove: 42)
                .overlay {
                    LinearGradient(colors: [Palette.fixedInk.opacity(0.94), Palette.fixedInk.opacity(0.70),
                                            Palette.fixedInk.opacity(typeSize.isAccessibilitySize ? 0.62 : 0.06)],
                                   startPoint: .leading, endPoint: .trailing)
                }
        }
        .clipShape(RoundedRectangle(cornerRadius: 24))
        .accessibilityElement(children: .combine)
    }

    private func hourly(_ hours: [HourForecast]) -> some View {
        VStack(alignment: .leading, spacing: Space.s) {
            Text("Next few hours").hfText(.heading).accessibilityAddTraits(.isHeader)
                .padding(.horizontal, Space.m)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: Space.s) {
                    ForEach(hours) { point in
                        VStack(spacing: Space.xs) {
                            Text(ScreenWords.time(DayMinute(point.hour)))
                                .hfText(.small).foregroundStyle(Palette.ink2)
                            WeatherSymbol(code: point.code, daytime: point.isDay).font(.title3)
                            Text("\(point.temp)°").hfText(.item).monospacedDigit()
                            if let chance = point.precipChance, chance > 0 {
                                precipitation(chance)
                            }
                        }
                        .frame(minWidth: 48)
                        .accessibilityElement(children: .combine)
                    }
                }
            }
            .contentMargins(.horizontal, Space.m, for: .scrollContent)
            .scrollBounceBehavior(.basedOnSize)
        }
        .padding(.vertical, Space.m)
        .background(Palette.row, in: RoundedRectangle(cornerRadius: 20))
    }

    private var daily: some View {
        let low = weather.days.map(\.low).min() ?? 0
        let high = weather.days.map(\.high).max() ?? 0
        let stacked = typeSize > .xLarge
        let layout = stacked ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xs)) : AnyLayout(HStackLayout(spacing: Space.s))
        return VStack(alignment: .leading, spacing: 0) {
            Text("Daily forecast").hfText(.heading).accessibilityAddTraits(.isHeader)
                .padding(.bottom, Space.xs)
            ForEach(weather.days, id: \.day) { d in
                if d.day != weather.days.first?.day { Hairline() }
                layout {
                    HStack(spacing: Space.xs) {
                        Text(d.day == day ? "Today" : TodayWords.weekday(d.day))
                            .hfText(.body).frame(maxWidth: .infinity, alignment: .leading)
                        VStack(spacing: 2) {
                            WeatherSymbol(code: d.code).font(.title3)
                            if let chance = d.precipChance, chance > 0 { precipitation(chance) }
                        }.frame(minWidth: numberWidth)
                    }
                    HStack(spacing: Space.xs) {
                        Text("\(d.low)°").foregroundStyle(Palette.ink2)
                            .frame(minWidth: numberWidth, alignment: .trailing)
                            .accessibilityLabel("Low \(d.low)°")
                        GeometryReader { proxy in
                            let scale = max(0, proxy.size.width - 6) / CGFloat(max(high - low, 1))
                            Capsule().fill(Palette.hairline)
                            Capsule().fill(LinearGradient(colors: [Palette.person("blue"), Palette.person("orange")],
                                                         startPoint: .leading, endPoint: .trailing))
                                .frame(width: 6 + CGFloat(max(0, d.high - d.low)) * scale)
                                .offset(x: CGFloat(d.low - low) * scale)
                        }
                        .frame(minWidth: 32).frame(height: 6)
                        .accessibilityHidden(true)
                        Text("\(d.high)°").frame(minWidth: numberWidth, alignment: .leading)
                            .accessibilityLabel("High \(d.high)°")
                    }
                    .font(.body.weight(.medium)).monospacedDigit()
                }
                .padding(.vertical, Space.s).accessibilityElement(children: .combine)
            }
        }
        .padding(.horizontal, Space.m).padding(.top, Space.m).padding(.bottom, Space.xs)
        .background(Palette.row, in: RoundedRectangle(cornerRadius: 20))
    }

    private func precipitation(_ chance: Int) -> some View {
        HStack(spacing: 2) {
            Image(systemName: "drop.fill").font(.caption2)
            Text("\(chance)%").font(.caption.weight(.medium))
        }
        .foregroundStyle(Palette.person("blue"))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(chance)% chance of precipitation")
    }
}

/// The cloud needs contrast over a white card as well as a dark surface.
struct WeatherSymbol: View {
    let code: Int
    var daytime = true

    var body: some View {
        let desc = WeatherCodes.describe(code: code, isDay: daytime)
        let light = Palette.person(daytime ? "orange" : "violet")
        return Image(systemName: desc.symbol)
            .symbolRenderingMode(.palette)
            .foregroundStyle(code == 0 ? light : Palette.person("slate"), code < 3 ? light : Palette.person("blue"))
            .accessibilityLabel(desc.label)
    }
}

struct TodayCustomize: View {
    let initial: ResolvedTodayBoard
    let needsCode: Bool
    let reload: () async -> Void
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var code = ""
    @State private var draft: [WidgetPlacement] = []
    @State private var preset: String?
    @State private var reset = false
    @State private var saving = false
    @State private var errorText: String?

    var body: some View {
        NavigationStack {
            Form {
                if needsCode { SecureField("Grown-up code", text: $code).keyboardType(.numberPad) }
                if let errorText { Text(errorText).foregroundStyle(Palette.error) }
                Section("Layout for this device") {
                    choice("My cards", nil, active: !reset && preset == nil) { preset = nil; reset = false }
                    ForEach(initial.presets) { p in
                        choice(p.label, p.description, active: preset == p.id) { preset = p.id; reset = false }
                    }
                    choice("Automatic", "Follow the household’s apps.", active: reset) { preset = nil; reset = true }
                }
                if !reset && preset == nil {
                    Section {
                        ForEach($draft) { $item in
                            if let spec = initial.spec(for: item.id) {
                                VStack(spacing: 6) {
                                    Toggle(spec.name, isOn: $item.on)
                                    if item.on {
                                        if spec.variants.count > 1 {
                                            Picker("Style", selection: $item.variant) {
                                                ForEach(spec.variants) { Text($0.label).tag($0.id) }
                                            }
                                        }
                                        if spec.sizes.count > 1 {
                                            Picker("Size", selection: $item.size) {
                                                ForEach(spec.sizes) { Text($0.label).tag($0.size) }
                                            }
                                        }
                                    }
                                }
                            }
                        }.onMove { draft.move(fromOffsets: $0, toOffset: $1) }
                    } header: { Text("Cards") } footer: { Text("Drag to reorder. Phones stack the cards in order.") }
                }
            }
            .navigationTitle("Customize Today").navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await save() } }
                        .disabled(saving || (needsCode && code.count != 4) || (!reset && preset == nil && !draft.contains(where: \.on)))
                }
            }
            .disabled(saving)
            .onAppear { if draft.isEmpty { draft = initial.widgets } }
        }
    }

    private func choice(_ title: String, _ detail: String?, active: Bool, apply: @escaping () -> Void) -> some View {
        Button(action: apply) {
            HStack {
                VStack(alignment: .leading) {
                    Text(title).foregroundStyle(Palette.ink)
                    if let detail { Text(detail).font(.subheadline).foregroundStyle(Palette.ink2) }
                }
                Spacer()
                if active { Image(systemName: "checkmark") }
            }
        }.accessibilityAddTraits(active ? .isSelected : [])
    }

    private func save() async {
        saving = true
        defer { saving = false }
        let board = !reset && preset == nil ? TodayBoard(preset: nil, widgets: draft) : nil
        do {
            _ = try await store.change { [preset, code = needsCode ? code : nil] in
                try await $0.setTodayBoard(board: board, preset: preset, code: code)
            }
            await reload()
            dismiss()
        } catch {
            code = ""
            errorText = ScreenWords.refusal(error)
        }
    }
}
