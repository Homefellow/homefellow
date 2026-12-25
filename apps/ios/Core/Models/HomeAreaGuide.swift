import Foundation

/// IDs refer only to the active groups of the same Home read. A shared
/// selector has no guide. Local review choices never go into the reply.
struct HomeAreaGuide: Codable, Hashable, Sendable {
    enum Action: String, Codable, Sendable {
        case appliance, vehicle, coverage, provider, unsupported

        init(from decoder: Decoder) throws {
            let value = try decoder.singleValueContainer().decode(String.self)
            self = Self(rawValue: value) ?? .unsupported
        }
    }

    struct Prompt: Codable, Hashable, Sendable {
        let action: Action
        let kind: String
        let subject: RowID?
    }

    struct Panel: Codable, Hashable, Sendable {
        let visible: Bool
        let rows: [RowID]
        let suggestions: [Prompt]
    }

    let areas: [String: Panel]
    let bookmarkAreas: [RowID: String]
    let filterUnits: [RowID]

    static let empty = Self(areas: [:], bookmarkAreas: [:], filterUnits: [])
}
