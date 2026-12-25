import Foundation
import Observation

/// A single setting owns only the fields it edits. The town is approximate
/// and changing it keeps any temperature preference already in the household.
enum HouseholdSetting: Sendable {
    case name(String)
    case timeZone(String)
    case weekStarts(String)
    case town(WeatherPlaceResult, defaultUnit: String)
    case weatherUnit(String)
    case weatherOff

    func patch(currentUnit: String?) -> HouseholdChange {
        switch self {
        case .name(let name): HouseholdChange(name: .set(name.trimmingCharacters(in: .whitespacesAndNewlines)))
        case .timeZone(let zone): HouseholdChange(timeZone: .set(zone))
        case .weekStarts(let day): HouseholdChange(weekStarts: .set(day))
        case .town(let place, let unit):
            HouseholdChange(
                weatherPlace: .set(place.label), weatherLat: .set(place.coarseLat),
                weatherLon: .set(place.coarseLon), weatherUnit: currentUnit == nil ? .set(unit) : .keep
            )
        case .weatherUnit(let unit): HouseholdChange(weatherUnit: .set(unit))
        case .weatherOff:
            HouseholdChange(weatherPlace: .clear, weatherLat: .clear, weatherLon: .clear)
        }
    }

    var changesForecast: Bool {
        switch self {
        case .town, .weatherUnit, .weatherOff: true
        case .name, .timeZone, .weekStarts: false
        }
    }

    static func failure(_ error: Error) -> String {
        let words = (error as? CoreRefusal)?.words(for: .saving) ?? "That didn't work. Try again."
        #if os(macOS)
        return words.replacingOccurrences(of: "iPhone", with: "Mac")
        #else
        return words
        #endif
    }
}

/// One per editor. Preserve a request with an uncertain result only while
/// the same person is submitting the same edit on this device.
@MainActor @Observable
final class HouseholdEditor {
    private(set) var failure: String?
    private(set) var saving = false
    @ObservationIgnored private var pending: (access: Int, patch: HouseholdChange, request: CoreRequest<Done>)?

    @discardableResult
    func save(_ setting: HouseholdSetting, in store: HomeStore) async -> Bool {
        guard !saving else { return false }
        saving = true
        defer { saving = false }
        let access = store.accessGeneration
        let patch = setting.patch(currentUnit: store.household?.weatherUnit)
        let request: CoreRequest<Done>
        if let pending, pending.access == access, pending.patch == patch {
            request = pending.request
        } else {
            request = .setHousehold(change: patch)
            pending = (access, patch, request)
        }
        failure = nil
        do {
            try await store.change { try await $0.deliverHousehold(request) }
            pending = nil
            if setting.changesForecast { await WeatherClient.shared.clearCache() }
            return store.accessGeneration == access
        } catch is CancellationError {
            pending = nil
            return false
        } catch {
            guard access == store.accessGeneration else { pending = nil; return false }
            if let refusal = error as? CoreRefusal, refusal.code != .unreadable { pending = nil }
            failure = HouseholdSetting.failure(error)
            return false
        }
    }
}
