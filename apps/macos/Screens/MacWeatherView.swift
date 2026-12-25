import SwiftUI

// Weather presentation on macOS (ADR 006):
// - Natural multicolor SF Symbols, never monochrome grey, never boxed in a heavy card.
// - Proportional, clickable readout in Today's header opening an hourly + 7-day forecast popover.
// - Compact inline icon + High/Low chip for Calendar Week and Today's 3-Day glance headers.

/// Renders a WMO weather code as a cheerful, legible multicolor SF Symbol.
struct MacWeatherSymbol: View {
    let code: Int
    var isDay: Bool = true
    var size: CGFloat = 20

    var body: some View {
        let info = WeatherCodes.describe(code: code, isDay: isDay)
        let light = MacPalette.person(isDay ? "orange" : "violet")
        Image(systemName: info.symbol)
            .font(.system(size: size, weight: .medium))
            .symbolRenderingMode(.palette)
            .foregroundStyle(code == 0 ? light : MacPalette.person("slate"), code < 3 ? light : MacPalette.person("blue"))
            .accessibilityLabel(info.label)
    }
}

/// Proportional, unboxed weather readout in Today's header; clicking opens the hourly & 7-day popover.
struct MacWeatherHeaderButton: View {
    let forecast: WeatherForecast
    let today: Day
    let zone: TimeZone
    var canOpenSettings: Bool = true

    @State private var showingPopover = false
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        let info = WeatherCodes.describe(code: forecast.currentCode, isDay: forecast.isDay)
        let todayRange = forecast.forecast(for: today) ?? forecast.days.first

        Button { showingPopover.toggle() } label: {
            HStack(spacing: MacSpace.xs) {
                MacWeatherSymbol(code: forecast.currentCode, isDay: forecast.isDay, size: 22)
                VStack(alignment: .leading, spacing: 1) {
                    HStack(alignment: .firstTextBaseline, spacing: 5) {
                        Text("\(forecast.currentTemp)°")
                            .font(.custom("Onest-SemiBold", size: 17))
                            .foregroundStyle(MacPalette.ink)
                            .monospacedDigit()
                        Text(info.label)
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink2)
                            .lineLimit(1)
                    }
                    if let range = todayRange {
                        HStack(spacing: 4) {
                            Text("H:\(range.high)° L:\(range.low)°")
                                .macText(.small)
                                .foregroundStyle(MacPalette.ink2)
                                .monospacedDigit()
                            if !forecast.place.isEmpty {
                                Text("· \(shortPlace(forecast.place))")
                                    .macText(.small)
                                    .foregroundStyle(MacPalette.ink2)
                                    .lineLimit(1)
                            }
                        }
                    }
                }
            }
            .padding(.horizontal, MacSpace.xs)
            .padding(.vertical, 5)
            .contentShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
        }
        .buttonStyle(.macTileHover(.rounded(10)))
        .help("Forecast for \(forecast.place.isEmpty ? "your town" : forecast.place)")
        .accessibilityElement(children: .combine)
        .accessibilityLabel(accessibilityWords(info.label, range: todayRange))
        .accessibilityHint("Shows hourly and seven-day forecast")
        .popover(isPresented: $showingPopover, arrowEdge: .bottom) {
            MacWeatherPopover(
                forecast: forecast,
                today: today,
                zone: zone,
                canOpenSettings: canOpenSettings,
                onChangeTown: {
                    showingPopover = false
                    openSettings()
                }
            )
        }
    }

    private func shortPlace(_ place: String) -> String {
        place.split(separator: ",").first.map(String.init) ?? place
    }

    private func accessibilityWords(_ label: String, range: DayForecast?) -> String {
        var parts = ["\(forecast.currentTemp) degrees, \(label)"]
        if let range { parts.append("high \(range.high), low \(range.low)") }
        if !forecast.place.isEmpty { parts.append(forecast.place) }
        return parts.joined(separator: ", ")
    }
}

/// Compact inline weather chip for Calendar Week and 3-Day column headers.
struct MacWeatherDayChip: View {
    let day: DayForecast

    var body: some View {
        HStack(spacing: 3) {
            MacWeatherSymbol(code: day.code, isDay: true, size: 13)
            Text("\(day.high)°")
                .macText(.small)
                .foregroundStyle(MacPalette.ink)
                .monospacedDigit()
            Text("/\(day.low)°")
                .macText(.small)
                .foregroundStyle(MacPalette.ink2)
                .monospacedDigit()
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("\(WeatherCodes.describe(code: day.code).label), high \(day.high), low \(day.low)")
    }
}

/// Hourly and 7-day forecast popover anchored from Today's header weather readout.
struct MacWeatherPopover: View {
    let forecast: WeatherForecast
    let today: Day
    let zone: TimeZone
    let canOpenSettings: Bool
    let onChangeTown: () -> Void

    var body: some View {
        let info = WeatherCodes.describe(code: forecast.currentCode, isDay: forecast.isDay)
        let nowHour = WallTime(.now, in: zone).hour
        let upcoming = forecast.upcomingHours(from: today, hour: nowHour, limit: 8)
        let todayRange = forecast.forecast(for: today) ?? forecast.days.first

        VStack(alignment: .leading, spacing: MacSpace.m) {
            let painting = forecast.isDay ? MacAssets.bannerPainting(hour: min(max(nowHour, 5), 20)) : "plate-night"
            VStack(alignment: .leading, spacing: MacSpace.xxs) {
                Text(forecast.place.isEmpty ? "Local forecast" : forecast.place)
                    .macText(.heading).lineLimit(2)
                Text("\(forecast.currentTemp)°\(forecast.unit.uppercased())")
                    .font(.system(size: 40, weight: .medium, design: .rounded))
                Label(info.label, systemImage: info.symbol).macText(.item)
                if let range = todayRange {
                    Text("H \(range.high)°   L \(range.low)°").macText(.body).monospacedDigit()
                        .accessibilityLabel("High \(range.high)°, low \(range.low)°")
                }
            }
            .foregroundStyle(MacPalette.cream)
            .padding(MacSpace.m)
            .frame(maxWidth: .infinity, minHeight: 142, alignment: .leading)
            .background(LinearGradient(colors: [MacPalette.fixedInk.opacity(0.94), MacPalette.fixedInk.opacity(0.65),
                                                MacPalette.fixedInk.opacity(0.05)], startPoint: .leading, endPoint: .trailing))
            .background {
                if let image = MacAssets.bundledImage(named: painting) {
                    Image(nsImage: image).resizable().scaledToFill()
                }
            }
            .background(MacPalette.fixedInk)
            .clipShape(RoundedRectangle(cornerRadius: 16))
            .accessibilityElement(children: .combine)

            // Hourly strip
            if !upcoming.isEmpty {
                MacHairline()
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    Text("Next few hours")
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                    HStack(spacing: 0) {
                        ForEach(Array(upcoming.enumerated()), id: \.element.id) { idx, h in
                            VStack(spacing: 5) {
                                Text(idx == 0 && h.day == today && h.hour == nowHour ? "Now" : hourLabel(h.hour))
                                    .macText(.small)
                                    .foregroundStyle(idx == 0 ? MacPalette.ink : MacPalette.ink2)
                                MacWeatherSymbol(code: h.code, isDay: h.isDay, size: 15)
                                    .frame(height: 18)
                                Text("\(h.temp)°")
                                    .macText(.item)
                                    .foregroundStyle(MacPalette.ink)
                                    .monospacedDigit()
                                if let rain = h.precipChance, rain > 0 {
                                    Text("\(rain)%")
                                        .font(.custom("Onest-Medium", size: 10))
                                        .foregroundStyle(MacPalette.person("blue"))
                                        .monospacedDigit()
                                } else {
                                    Text(" ")
                                        .font(.custom("Onest-Medium", size: 10))
                                }
                            }
                            .frame(maxWidth: .infinity)
                        }
                    }
                }
            }

            // 7-day forecast
            if !forecast.days.isEmpty {
                MacHairline()
                VStack(alignment: .leading, spacing: 6) {
                    Text("Daily forecast")
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                    let minWeek = forecast.days.map(\.low).min() ?? 0
                    let maxWeek = max(minWeek + 1, forecast.days.map(\.high).max() ?? 100)
                    ForEach(forecast.days, id: \.day) { d in
                        HStack(spacing: MacSpace.xs) {
                            Text(d.day == today ? "Today" : shortWeekday(d.day))
                                .macText(.body)
                                .foregroundStyle(d.day == today ? MacPalette.ink : MacPalette.ink2)
                                .frame(width: 48, alignment: .leading)
                            MacWeatherSymbol(code: d.code, isDay: true, size: 14)
                                .frame(width: 22)
                            if let rain = d.precipChance, rain > 0 {
                                Text("\(rain)%")
                                    .font(.custom("Onest-Medium", size: 10))
                                    .foregroundStyle(MacPalette.person("blue"))
                                    .monospacedDigit()
                                    .frame(width: 36, alignment: .trailing)
                            } else {
                                Color.clear.frame(width: 36, height: 1)
                            }
                            Text("\(d.low)°")
                                .macText(.small)
                                .foregroundStyle(MacPalette.ink2)
                                .monospacedDigit()
                                .frame(width: 36, alignment: .trailing)
                            rangeBar(low: d.low, high: d.high, min: minWeek, max: maxWeek)
                            Text("\(d.high)°")
                                .macText(.small)
                                .foregroundStyle(MacPalette.ink)
                                .monospacedDigit()
                                .frame(width: 36, alignment: .trailing)
                        }
                    }
                }
            }

            // Quiet footer
            MacHairline()
            HStack {
                Text("Updated \(forecast.fetchedAt, style: .time) · Open-Meteo")
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink2)
                Spacer()
                if canOpenSettings {
                    Button("Change town", action: onChangeTown)
                        .buttonStyle(.macPanelLink)
                }
            }
        }
        .padding(MacSpace.m)
        .frame(width: 390)
        .macPopoverPaper()
    }

    private func rangeBar(low: Int, high: Int, min minVal: Int, max maxVal: Int) -> some View {
        let span = CGFloat(max(1, maxVal - minVal))
        let startFrac = CGFloat(low - minVal) / span
        let endFrac = CGFloat(high - minVal) / span
        return GeometryReader { geo in
            let w = max(0, geo.size.width - 6)
            ZStack(alignment: .leading) {
                Capsule().fill(MacPalette.hairline)
                Capsule()
                    .fill(
                        LinearGradient(
                            colors: [MacPalette.person("blue"), MacPalette.person("orange")],
                            startPoint: .leading,
                            endPoint: .trailing
                        )
                    )
                    .frame(width: 6 + w * max(0, endFrac - startFrac))
                    .offset(x: w * startFrac)
            }
        }
        .frame(height: 5)
    }

    private func hourLabel(_ hour: Int) -> String {
        switch hour {
        case 0: "12a"
        case 1...11: "\(hour)a"
        case 12: "12p"
        default: "\(hour - 12)p"
        }
    }

    private func shortWeekday(_ day: Day) -> String {
        let full = TodayWords.weekday(day)
        return String(full.prefix(3))
    }
}
