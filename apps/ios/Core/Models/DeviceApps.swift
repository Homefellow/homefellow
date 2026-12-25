import Foundation

/// Intersect this installation with the projection sent by this copy. An
/// unknown key, a missing grant or an old personal reply on a wall adds no view.
struct DeviceApps: Equatable, Sendable {
    let active: Set<BuiltInApp>
    let settings: [BuiltInApp]
    let discoverable: Set<BuiltInApp>
    let canManage: Bool
    let frames: Bool

    init(_ household: Household?, wall: Bool, adult: Bool, readOnly: Bool,
         installed: Set<BuiltInApp> = [.lists, .chores, .contacts, .photos]) {
        let permitted = BuiltInApp.allCases.filter {
            installed.contains($0) && household?.apps?[$0.rawValue] != nil &&
                household?.surface($0) == (wall ? .board : .personal)
        }
        active = Set(permitted.filter { household?.enabled($0) == true })
        settings = wall ? [] : permitted
        canManage = !wall && adult && !readOnly && household?.canManageApps == true
        discoverable = canManage ? Set(permitted.filter { household?.apps?[$0.rawValue] == false }) : []
        frames = wall && installed.contains(.photos) && household?.surface(.photos) == .frame && household?.photosEnabled == true
    }
}

/// Personal settings share their longer, platform-specific wording on Apple.
extension BuiltInApp {
    var settingsTitle: String { self == .chores ? "Chores and stars" : title }
    var settingsDetail: String {
        switch self {
        case .lists: "Groceries and shared family lists."
        case .chores: "Kids' chore chart, stars, and reward goals."
        case .contacts: "Addresses and holiday cards, kept off family screens."
        case .photos: "Photos the family picks together, like this year's holiday card."
        }
    }

    static let settingsFooter = "Turning an app off hides it across every phone and Family Screen without deleting anything. Turn it back on anytime."
}
