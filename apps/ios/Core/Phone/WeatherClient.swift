import Foundation

// Local weather via Open-Meteo (zero API key, zero tracking). Only city-level coordinates rounded to 0.01°
// are ever sent — never the household's address or any personal data. When unset, zero network requests are made.

struct WeatherConfig: Equatable, Hashable, Sendable {
    let place: String
    let lat: String
    let lon: String
    /// `"f"` or `"c"`.
    let unit: String

    static func from(_ household: Household?) -> WeatherConfig? {
        guard let h = household,
              let lat = h.weatherLat, !lat.isEmpty,
              let lon = h.weatherLon, !lon.isEmpty else { return nil }
        let unit = h.weatherUnit ?? (Locale.current.measurementSystem == .us ? "f" : "c")
        return WeatherConfig(place: h.weatherPlace ?? "", lat: lat, lon: lon, unit: unit == "c" ? "c" : "f")
    }
}

struct WeatherPlaceResult: Identifiable, Equatable, Sendable {
    let id: String
    let name: String
    let region: String?
    let country: String?
    let latitude: Double
    let longitude: Double

    /// Short, clean display label saved in `household.weather_place` (e.g. "Chicago, Illinois").
    var label: String {
        let parts = [name, region].compactMap { $0?.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
        if parts.count >= 2 { return parts.joined(separator: ", ") }
        if let c = country, !c.isEmpty, c != name { return "\(name), \(c)" }
        return name
    }

    var coarseLat: String { String(format: "%.2f", (latitude * 100).rounded() / 100) }
    var coarseLon: String { String(format: "%.2f", (longitude * 100).rounded() / 100) }
}

struct DayForecast: Equatable, Hashable, Sendable {
    let day: Day
    let code: Int
    let high: Int
    let low: Int
    let precipChance: Int?
}

struct HourForecast: Equatable, Hashable, Sendable, Identifiable {
    /// Local wall-clock stamp returned by Open-Meteo (`YYYY-MM-DDTHH:MM`).
    let time: String
    let day: Day
    /// Local hour (0–23).
    let hour: Int
    let temp: Int
    let code: Int
    let isDay: Bool
    let precipChance: Int?

    var id: String { time }
}

struct WeatherForecast: Equatable, Sendable {
    let place: String
    let currentTemp: Int
    let currentCode: Int
    let isDay: Bool
    let unit: String
    let days: [DayForecast]
    let hours: [HourForecast]
    let fetchedAt: Date

    init(
        place: String,
        currentTemp: Int,
        currentCode: Int,
        isDay: Bool,
        unit: String,
        days: [DayForecast],
        hours: [HourForecast] = [],
        fetchedAt: Date
    ) {
        self.place = place
        self.currentTemp = currentTemp
        self.currentCode = currentCode
        self.isDay = isDay
        self.unit = unit
        self.days = days
        self.hours = hours
        self.fetchedAt = fetchedAt
    }

    func forecast(for day: Day) -> DayForecast? { days.first { $0.day == day } }

    /// The next `limit` hourly points starting at or after `(day, hour)` in the household's local wall clock.
    func upcomingHours(from day: Day, hour: Int, limit: Int = 8) -> [HourForecast] {
        guard limit > 0 else { return [] }
        return Array(hours.filter { $0.day > day || ($0.day == day && $0.hour >= hour) }.prefix(limit))
    }
}

/// Maps WMO weather interpretation codes (returned by Open-Meteo) to SF Symbols and plain words.
enum WeatherCodes {
    static func describe(code: Int, isDay: Bool = true) -> (symbol: String, label: String) {
        switch code {
        case 0: (isDay ? "sun.max.fill" : "moon.stars.fill", "Clear")
        case 1, 2: (isDay ? "cloud.sun.fill" : "cloud.moon.fill", "Partly cloudy")
        case 3: ("cloud.fill", "Cloudy")
        case 45, 48: ("cloud.fog.fill", "Fog")
        case 51, 53, 55, 56, 57: ("cloud.drizzle.fill", "Drizzle")
        case 61, 63, 65, 66, 67: ("cloud.rain.fill", "Rain")
        case 71, 73, 75, 77: ("cloud.snow.fill", "Snow")
        case 80, 81, 82: ("cloud.heavyrain.fill", "Showers")
        case 85, 86: ("cloud.snow.fill", "Snow showers")
        case 95, 96, 99: ("cloud.bolt.rain.fill", "Storm")
        default: (isDay ? "cloud.sun.fill" : "cloud.moon.fill", "Weather")
        }
    }
}

actor WeatherClient {
    static let shared = WeatherClient()

    private var cachedConfig: WeatherConfig?
    private var cached: WeatherForecast?
    private let freshInterval: TimeInterval = 30 * 60
    private let staleInterval: TimeInterval = 6 * 60 * 60

    func forecast(for config: WeatherConfig, now: Date = .now) async -> WeatherForecast? {
        if cachedConfig == config, let cached, now.timeIntervalSince(cached.fetchedAt) < freshInterval {
            return cached
        }
        let unitParam = config.unit == "c" ? "celsius" : "fahrenheit"
        var comps = URLComponents(string: "https://api.open-meteo.com/v1/forecast")!
        comps.queryItems = [
            URLQueryItem(name: "latitude", value: config.lat),
            URLQueryItem(name: "longitude", value: config.lon),
            URLQueryItem(name: "current", value: "temperature_2m,weather_code,is_day"),
            URLQueryItem(name: "hourly", value: "temperature_2m,weather_code,is_day,precipitation_probability"),
            URLQueryItem(name: "daily", value: "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max"),
            URLQueryItem(name: "temperature_unit", value: unitParam),
            URLQueryItem(name: "timezone", value: "auto"),
            URLQueryItem(name: "forecast_days", value: "7"),
        ]
        guard let url = comps.url else { return nil }
        var req = URLRequest(url: url, timeoutInterval: 10)
        req.cachePolicy = .reloadIgnoringLocalCacheData
        if let (data, resp) = try? await URLSession.shared.data(for: req),
           let http = resp as? HTTPURLResponse, (200..<300).contains(http.statusCode),
           let parsed = Self.parseForecast(data: data, place: config.place, unit: config.unit, fetchedAt: now) {
            cachedConfig = config
            cached = parsed
            return parsed
        }
        // Offline or transient failure: keep recent cache up to 6 hours, otherwise hide quietly.
        if cachedConfig == config, let cached, now.timeIntervalSince(cached.fetchedAt) < staleInterval {
            return cached
        }
        return nil
    }

    func clearCache() {
        cachedConfig = nil
        cached = nil
    }

    static func search(query: String) async throws -> [WeatherPlaceResult] {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard trimmed.count >= 2 else { return [] }
        var comps = URLComponents(string: "https://geocoding-api.open-meteo.com/v1/search")!
        comps.queryItems = [
            URLQueryItem(name: "name", value: trimmed),
            URLQueryItem(name: "count", value: "6"),
            URLQueryItem(name: "language", value: "en"),
            URLQueryItem(name: "format", value: "json"),
        ]
        guard let url = comps.url else { return [] }
        let req = URLRequest(url: url, timeoutInterval: 10)
        let (data, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200..<300).contains(http.statusCode) else { return [] }
        return parseGeocode(data: data)
    }

    // MARK: Pure JSON parsers (unit-tested with zero network)

    nonisolated static func parseGeocode(data: Data) -> [WeatherPlaceResult] {
        struct Response: Decodable {
            struct Item: Decodable {
                let id: Int?
                let name: String
                let admin1: String?
                let country: String?
                let latitude: Double
                let longitude: Double
            }
            let results: [Item]?
        }
        guard let decoded = try? JSONDecoder().decode(Response.self, from: data) else { return [] }
        return (decoded.results ?? []).enumerated().map { idx, item in
            WeatherPlaceResult(
                id: item.id.map(String.init) ?? "\(idx)-\(item.name)",
                name: item.name,
                region: item.admin1,
                country: item.country,
                latitude: item.latitude,
                longitude: item.longitude
            )
        }
    }

    nonisolated static func parseForecast(data: Data, place: String, unit: String, fetchedAt: Date) -> WeatherForecast? {
        struct Response: Decodable {
            struct Current: Decodable {
                let temperature_2m: Double
                let weather_code: Int
                let is_day: Int?
            }
            struct Hourly: Decodable {
                let time: [String]
                let temperature_2m: [Double]
                let weather_code: [Int]
                let is_day: [Int?]?
                let precipitation_probability: [Int?]?
            }
            struct Daily: Decodable {
                let time: [String]
                let weather_code: [Int]
                let temperature_2m_max: [Double]
                let temperature_2m_min: [Double]
                let precipitation_probability_max: [Int?]?
            }
            let current: Current
            let hourly: Hourly?
            let daily: Daily?
        }
        guard let decoded = try? JSONDecoder().decode(Response.self, from: data) else { return nil }
        var days: [DayForecast] = []
        if let d = decoded.daily {
            let count = min(d.time.count, d.weather_code.count, d.temperature_2m_max.count, d.temperature_2m_min.count)
            for i in 0..<count {
                guard let day = Day(d.time[i]) else { continue }
                let precip = (d.precipitation_probability_max != nil && i < d.precipitation_probability_max!.count)
                    ? d.precipitation_probability_max![i] : nil
                days.append(DayForecast(
                    day: day,
                    code: d.weather_code[i],
                    high: Int(d.temperature_2m_max[i].rounded()),
                    low: Int(d.temperature_2m_min[i].rounded()),
                    precipChance: precip
                ))
            }
        }
        var hours: [HourForecast] = []
        if let h = decoded.hourly {
            let count = min(h.time.count, h.temperature_2m.count, h.weather_code.count)
            for i in 0..<count {
                let stamp = h.time[i]
                let parts = stamp.split(separator: "T")
                guard parts.count == 2,
                      let day = Day(String(parts[0])),
                      let hour = Int(parts[1].prefix(2)),
                      (0..<24).contains(hour) else { continue }
                let isDay = (h.is_day != nil && i < h.is_day!.count) ? ((h.is_day![i] ?? 1) != 0) : true
                let precip = (h.precipitation_probability != nil && i < h.precipitation_probability!.count)
                    ? h.precipitation_probability![i] : nil
                hours.append(HourForecast(
                    time: stamp,
                    day: day,
                    hour: hour,
                    temp: Int(h.temperature_2m[i].rounded()),
                    code: h.weather_code[i],
                    isDay: isDay,
                    precipChance: precip
                ))
            }
        }
        return WeatherForecast(
            place: place,
            currentTemp: Int(decoded.current.temperature_2m.rounded()),
            currentCode: decoded.current.weather_code,
            isDay: (decoded.current.is_day ?? 1) != 0,
            unit: unit,
            days: days,
            hours: hours,
            fetchedAt: fetchedAt
        )
    }
}

#if DEBUG
extension WeatherForecast {
    /// Local fixtures keep simulator checks independent of the weather service and time of day.
    static func preview(day: Day, zone: TimeZone, night: Bool) -> WeatherForecast {
        let start = WallTime(.now, in: zone).hour
        let points = [2, 3, 61, 80, 2, 0, 0, 1]
        let rain = [0, 15, 70, 55, 10, 0, 0, 0]
        let days = (0..<7).map { i in
            DayForecast(day: day.adding(days: i), code: points[i], high: [72, 66, 60, 65, 74, 78, 75][i],
                        low: [54, 55, 49, 52, 55, 57, 59][i], precipChance: rain[i])
        }
        let hours = points.indices.map { i in
            HourForecast(time: "\(i)", day: day.adding(days: (start + i) / 24), hour: (start + i) % 24,
                         temp: 68 - i, code: points[i], isDay: !night && i < 5, precipChance: rain[i])
        }
        return WeatherForecast(place: "Chicago, Illinois", currentTemp: 68, currentCode: 2, isDay: !night, unit: "f",
                               days: days, hours: hours, fetchedAt: .now)
    }
}
#endif
